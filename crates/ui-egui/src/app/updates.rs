//! Oberfläche der Aktualisierung (Hilfe › Nach Updates suchen, automatische Prüfung beim Start).
//! Netzwerk und Austausch laufen in einem Hintergrund-Thread; siehe `crate::update`.

use crate::app::syslook::SysUi as _;
use super::{windows, Mindfrei};
use std::sync::{Arc, Mutex};

mod notes;
mod when;
#[cfg(test)]
pub(super) mod tests;
pub(super) use when::When;

/// Überschrift, solange das Paket fehlt.
const SOON: &str = "Version {} ist erschienen, aber hier noch nicht installierbar.";

#[derive(Clone, Debug, Default)]
pub enum UpdState {
    #[default]
    Idle,
    Checking,
    UpToDate,
    Available(Box<crate::update::Release>),
    /// veröffentlicht, aber das Paket für dieses System fehlt noch
    Soon(Box<crate::update::Release>),
    Downloading(u64, u64),
    Installed(std::path::PathBuf),
    Failed(String),
}

#[derive(Default)]
pub struct Updates {
    pub state: Arc<Mutex<UpdState>>,
    pub show: bool,
    /// still geprüft (beim Start): nur melden, wenn es etwas Neues gibt
    pub quiet: bool,
    /// was die laufende oder letzte Suche ausgelöst hat
    why: When,
    /// Antwort dieser Suche schon als „zuletzt gesucht“ vermerkt
    counted: bool,
    /// Suche vor dem Beenden
    bye: when::Bye,
}

impl Updates {
    /// Woran die letzte Suche oder Installation scheiterte.
    pub(super) fn failure(&self) -> Option<String> {
        match self.get() {
            UpdState::Failed(e) => Some(e),
            _ => None,
        }
    }

    fn get(&self) -> UpdState {
        self.state.lock().map(|s| s.clone()).unwrap_or_default()
    }
    fn set(state: &Arc<Mutex<UpdState>>, v: UpdState) {
        if let Ok(mut s) = state.lock() {
            *s = v;
        }
    }

    pub fn check(&mut self, ctx: &egui::Context, quiet: bool) {
        self.look(quiet, When::Start, windows::waker(ctx));
    }

    fn look(&mut self, quiet: bool, why: When, wake: impl Fn() + Send + 'static) {
        if !quiet {
            // auch während einer stillen Prüfung oder eines Downloads das Fenster zeigen
            self.show = true;
            self.quiet = false;
        }
        if matches!(self.get(), UpdState::Checking | UpdState::Downloading(..)) {
            return;
        }
        (self.quiet, self.why, self.counted) = (quiet, why, false);
        Self::set(&self.state, UpdState::Checking);
        when::note_try();
        // Tests fragen nie im Netz nach, sie setzen die Antwort selbst
        if cfg!(test) {
            return;
        }
        let st = self.state.clone();
        let secs = if why == When::Quit { when::PATIENCE } else { 30 };
        let start = std::time::Instant::now();
        crate::devlog::background(crate::i18n::tr("Suche nach Updates beginnt"));
        std::thread::spawn(move || {
            let place = crate::update::this_install();
            let r = match crate::update::check_within(secs) {
                Ok(Some(rel)) if crate::update::still_building(&rel, place.as_ref()) => UpdState::Soon(Box::new(rel)),
                Ok(Some(rel)) => UpdState::Available(Box::new(rel)),
                Ok(None) => UpdState::UpToDate,
                Err(e) => UpdState::Failed(e),
            };
            let found = match &r {
                UpdState::Available(rel) => crate::i18n::trf("Version {} ist verfügbar.", &[&rel.version]),
                UpdState::Soon(rel) => crate::i18n::trf(SOON, &[&rel.version]),
                UpdState::Failed(e) => crate::i18n::tr_dyn(e).to_string(),
                _ => crate::i18n::tr("Mindfrei ist auf dem neuesten Stand.").to_string(),
            };
            crate::devlog::background(crate::i18n::trf("Suche nach Updates, {}: {}", &[&crate::devlog::ms(start.elapsed()), &found]));
            Self::set(&st, r);
            wake();
        });
    }

    fn install(&mut self, ctx: &egui::Context, rel: crate::update::Release) {
        let Some(place) = crate::update::this_install() else {
            Self::set(&self.state, UpdState::Failed("Installationsort nicht gefunden".into()));
            return;
        };
        let Some(asset) = crate::update::pick_asset(&rel.assets, &place).cloned() else {
            Self::set(&self.state, UpdState::Failed("Für dieses System gibt es in der neuen Version kein Paket – bitte von der Release-Seite laden.".into()));
            return;
        };
        Self::set(&self.state, UpdState::Downloading(0, asset.size));
        let st = self.state.clone();
        let wake = windows::waker(ctx);
        let start = std::time::Instant::now();
        std::thread::spawn(move || {
            let st2 = st.clone();
            let woken = wake.clone();
            let progress = move |a: u64, b: u64| {
                Self::set(&st2, UpdState::Downloading(a, b));
                woken();
            };
            let r = crate::update::download(&rel, &asset, &progress).and_then(|bytes| crate::update::install(&bytes, &place));
            let how = r.as_ref().map_or_else(|e| crate::i18n::tr_dyn(e).to_string(), |_| crate::i18n::tr("Die neue Version ist installiert.").to_string());
            crate::devlog::background(crate::i18n::trf("Update laden und einsetzen, {}: {}", &[&crate::devlog::ms(start.elapsed()), &how]));
            Self::set(&st, match r {
                Ok(p) => UpdState::Installed(p),
                Err(e) => UpdState::Failed(e),
            });
            wake();
        });
    }
}

impl Mindfrei {
    pub(super) fn update_window(&mut self, ctx: &egui::Context) {
        self.note_answer();
        let state = self.updates.get();
        // deb und rpm gehören der Paketverwaltung: dort nur auf die neue Version hinweisen
        let by_system = matches!(state, UpdState::Available(_)) && crate::update::this_install() == Some(crate::update::Install::System);
        // stille Prüfung: Fenster nur, wenn es etwas Neues gibt
        if let UpdState::Available(rel) = &state {
            if self.updates.quiet {
                self.report(ctx, &rel.version);
            }
        }
        if !self.updates.show {
            return;
        }
        use super::dialog::{Dialog, Role};
        let leaving = self.updates.leaving();
        // Schaltflächen unten rechts wie in Office: Aktion des Zustands + Schließen
        let main = match &state {
            UpdState::Available(_) if by_system => None,
            UpdState::Available(_) => Some("Jetzt aktualisieren"),
            UpdState::Installed(_) => Some("Jetzt neu starten"),
            UpdState::Failed(_) | UpdState::Soon(_) => Some("Erneut versuchen"),
            _ => None,
        };
        let has_notes = matches!(&state, UpdState::Available(rel) if !rel.notes.trim().is_empty());
        let mut d = Dialog::new(crate::i18n::tr("Updates")).width(if has_notes { 580.0 } else { 400.0 });
        if let Some(m) = main {
            d = d.button(m, Role::Default);
        }
        let r = d.button(if leaving { "Beenden" } else { "Schließen" }, Role::Cancel).show(ctx, |ui| {
            ui.label(crate::i18n::trf("Installiert: Mindfrei {}", &[&mindfrei_core::build::full()]));
            ui.add_space(6.0);
            match &state {
                UpdState::Idle | UpdState::Checking => {
                    ui.horizontal(|ui| {
                        super::syslook::spinner(ui, 16.0);
                        ui.label(crate::i18n::tr("Suche auf GitHub nach einer neuen Version …"));
                    });
                    if leaving {
                        super::dialog::hint(ui, crate::i18n::tr("Danach wird Mindfrei beendet."));
                    }
                }
                UpdState::UpToDate => {
                    ui.label(crate::app::dialog::lead(ui, crate::i18n::tr("Mindfrei ist auf dem neuesten Stand.")));
                }
                UpdState::Available(rel) => {
                    ui.label(crate::app::dialog::lead(ui, crate::i18n::trf("Version {} ist verfügbar.", &[&rel.version])));
                    if !rel.notes.trim().is_empty() {
                        notes::show(ui, &rel.notes);
                    }
                    if by_system {
                        ui.label(crate::i18n::tr(crate::update::SYSTEM_HINT));
                    }
                    if !rel.page.is_empty() {
                        ui.hyperlink_to(crate::i18n::tr("Release-Seite"), &rel.page);
                    }
                }
                UpdState::Soon(rel) => {
                    ui.label(crate::app::dialog::lead(ui, crate::i18n::trf(SOON, &[&rel.version])));
                    ui.label(crate::i18n::tr("Das Paket für dieses System wird noch hochgeladen. Meist ist es eine Stunde nach der Veröffentlichung da."));
                    if !rel.page.is_empty() {
                        ui.hyperlink_to(crate::i18n::tr("Release-Seite"), &rel.page);
                    }
                }
                UpdState::Downloading(a, b) => {
                    ui.label(crate::i18n::tr("Lade die neue Version …"));
                    super::progress::download(ui, *a, *b);
                }
                UpdState::Installed(_) => {
                    ui.label(crate::app::dialog::lead(ui, crate::i18n::tr("Die neue Version ist installiert.")));
                    ui.label(crate::i18n::tr("Ungespeicherte Änderungen werden vor dem Neustart gespeichert."));
                }
                UpdState::Failed(e) => {
                    ui.label(crate::app::dialog::lead(ui, crate::i18n::tr("Aktualisierung nicht möglich")));
                    ui.label(crate::i18n::tr_dyn(e));
                }
            }
            if leaving {
                return;
            }
            ui.add_space(6.0);
            ui.sys_checkbox(&mut self.auto_update, crate::i18n::tr("Beim Starten nach Updates suchen"));
        });
        let open = !r.cancel;
        let action: Option<u8> = match r.pressed {
            Some("Jetzt aktualisieren") => Some(1),
            Some("Jetzt neu starten") => Some(2),
            Some("Erneut versuchen") => Some(3),
            _ => None,
        };
        match action {
            Some(1) => {
                if let UpdState::Available(rel) = state {
                    self.updates.install(ctx, *rel);
                }
            }
            Some(2) => {
                if let UpdState::Installed(p) = &state {
                    if !self.keep_changes_for_restart() || !windows::keep_all(self.twin) {
                        self.refuse(Some("Jetzt neu starten"), "Bitte zuerst speichern");
                    } else if let Err(e) = restart(p) {
                        self.failed(&format!("Neustart fehlgeschlagen: {e}"));
                    } else {
                        self.allow_close = true;
                        if !windows::leave_all(ctx) {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                    }
                }
            }
            Some(3) => self.updates.check(ctx, false),
            _ => {}
        }
        if !open {
            self.updates.close();
        }
    }
}

/// Startet die neue Fassung. Sie soll selbst laufen und nicht an dieses Programm weitergeben.
fn restart(new: &std::path::Path) -> Result<(), String> {
    super::one_program::resign();
    crate::update::relaunch(new).inspect_err(|_| super::one_program::stay())
}
