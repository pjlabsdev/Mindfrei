//! Oberfläche der Aktualisierung (Hilfe › Nach Updates suchen, automatische Prüfung beim Start).
//! Netzwerk und Austausch laufen in einem Hintergrund-Thread; siehe `crate::update`.

use crate::app::syslook::SysUi as _;
use super::{windows, Mindfrei};
use std::sync::{Arc, Mutex};

#[derive(Clone, Debug, Default)]
pub enum UpdState {
    #[default]
    Idle,
    Checking,
    UpToDate,
    Available(Box<crate::update::Release>),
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
        if !quiet {
            // auch während einer stillen Prüfung oder eines Downloads das Fenster zeigen
            self.show = true;
            self.quiet = false;
        }
        if matches!(self.get(), UpdState::Checking | UpdState::Downloading(..)) {
            return;
        }
        self.quiet = quiet;
        Self::set(&self.state, UpdState::Checking);
        let st = self.state.clone();
        let wake = windows::waker(ctx);
        std::thread::spawn(move || {
            let r = match crate::update::check() {
                Ok(Some(rel)) => UpdState::Available(Box::new(rel)),
                Ok(None) => UpdState::UpToDate,
                Err(e) => UpdState::Failed(e),
            };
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
        std::thread::spawn(move || {
            let st2 = st.clone();
            let woken = wake.clone();
            let progress = move |a: u64, b: u64| {
                Self::set(&st2, UpdState::Downloading(a, b));
                woken();
            };
            let r = crate::update::download(&rel, &asset, &progress).and_then(|bytes| crate::update::install(&bytes, &place));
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
        let state = self.updates.get();
        // deb und rpm gehören der Paketverwaltung: dort nur auf die neue Version hinweisen
        let by_system = matches!(state, UpdState::Available(_)) && crate::update::this_install() == Some(crate::update::Install::System);
        // stille Prüfung: Fenster nur, wenn es etwas Neues gibt
        if self.updates.quiet && matches!(state, UpdState::Available(_)) {
            self.updates.show = true;
            self.updates.quiet = false;
        }
        if !self.updates.show {
            return;
        }
        use super::dialog::{Dialog, Role};
        // Schaltflächen unten rechts wie in Office: Aktion des Zustands + Schließen
        let main = match &state {
            UpdState::Available(_) if by_system => None,
            UpdState::Available(_) => Some("Jetzt aktualisieren"),
            UpdState::Installed(_) => Some("Jetzt neu starten"),
            UpdState::Failed(_) => Some("Erneut versuchen"),
            _ => None,
        };
        let mut d = Dialog::new(crate::i18n::tr("Updates")).width(400.0);
        if let Some(m) = main {
            d = d.button(m, Role::Default);
        }
        let r = d.button("Schließen", Role::Cancel).show(ctx, |ui| {
            ui.label(crate::i18n::trf("Installiert: Mindfrei {}", &[&mindfrei_core::build::full()]));
            ui.add_space(6.0);
            match &state {
                UpdState::Idle | UpdState::Checking => {
                    ui.horizontal(|ui| {
                        super::syslook::spinner(ui, 16.0);
                        ui.label(crate::i18n::tr("Suche auf GitHub nach einer neuen Version …"));
                    });
                }
                UpdState::UpToDate => {
                    ui.label(crate::app::dialog::lead(ui, crate::i18n::tr("Mindfrei ist auf dem neuesten Stand.")));
                }
                UpdState::Available(rel) => {
                    ui.label(crate::app::dialog::lead(ui, crate::i18n::trf("Version {} ist verfügbar.", &[&rel.version])));
                    if !rel.notes.trim().is_empty() {
                        egui::ScrollArea::vertical().max_height(180.0).show(ui, |ui| {
                            ui.label(rel.notes.trim());
                        });
                    }
                    if by_system {
                        ui.label(crate::i18n::tr(crate::update::SYSTEM_HINT));
                    }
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
            ui.add_space(6.0);
            ui.sys_checkbox(&mut self.auto_update, crate::i18n::tr("Bei jedem Start nach Updates suchen"));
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
            self.updates.show = false;
        }
    }

    /// Bei jedem Start einmal still prüfen.
    pub(super) fn auto_update_tick(&mut self, ctx: &egui::Context) {
        // Reste früherer Updates auch ohne automatische Prüfung entfernen
        static CLEANUP: std::sync::Once = std::sync::Once::new();
        CLEANUP.call_once(crate::update::cleanup);
        // Tests fragen nie im Netz nach: ein gefundenes Update öffnete sonst mitten im Test sein Fenster
        if self.start_check_due() && !cfg!(test) {
            self.updates.check(ctx, true);
        }
    }

    /// Steht die Prüfung dieses Starts noch aus? Danach gilt sie als erledigt.
    fn start_check_due(&mut self) -> bool {
        self.auto_update && !std::mem::replace(&mut self.update_checked, true)
    }
}

/// Startet die neue Fassung. Sie soll selbst laufen und nicht an dieses Programm weitergeben.
fn restart(new: &std::path::Path) -> Result<(), String> {
    super::one_program::resign();
    crate::update::relaunch(new).inspect_err(|_| super::one_program::stay())
}

#[cfg(test)]
mod tests {
    use super::super::settings::Settings;
    use super::*;

    #[test]
    fn every_start_looks_for_updates_once() {
        let ctx = egui::Context::default();
        let mut app = Mindfrei::with_settings(&ctx, Settings::default());
        assert!(app.start_check_due());
        assert!(!app.start_check_due(), "nur einmal je Start");
        // gleich danach neu gestartet, mit den gespeicherten Einstellungen
        let mut again = Mindfrei::with_settings(&ctx, app.current_settings());
        assert!(again.start_check_due());
        let mut off = Mindfrei::with_settings(&ctx, Settings { auto_update: false, ..Settings::default() });
        assert!(!off.start_check_due());
    }
}
