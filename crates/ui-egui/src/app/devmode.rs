//! Entwicklermodus (Datei › Einstellungen › Entwickler): beobachtet jedes Bild der App und schreibt
//! ins Protokoll ([`crate::devlog`]), welche Schaltfläche oder Taste gedrückt wurde und was sie
//! ausgelöst hat. Dafür braucht keine Schaltfläche eigenen Code: Der Klick kommt aus egui, die
//! Wirkung aus den Befehlen und aus dem Vergleich des Zustands vorher und nachher.

use super::*;
use crate::devlog::{self, Kind, Level};
use crate::i18n::{tr, trf};

mod errors;
mod names;
mod state;
#[cfg(test)]
mod tests;
mod window;
pub(super) use state::window_shown;

/// Wie viel im Protokoll steht.
#[derive(Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, Debug)]
pub(super) enum Detail {
    /// auch Abfragen, Teilschritte und Meldungen der Bibliotheken
    #[default]
    All,
    /// Klicks, Tasten, Befehle und ihre Wirkung
    Normal,
    /// nur was nicht ging
    Problems,
}

impl Detail {
    fn level(self) -> Level {
        match self {
            Detail::All => Level::Debug,
            Detail::Normal => Level::Info,
            Detail::Problems => Level::Warn,
        }
    }
}

/// Einstellungen des Entwicklermodus.
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct DevOptions {
    pub(super) on: bool,
    pub(super) detail: Detail,
    /// Texte aus Mindmaps mitschreiben statt nur ihrer Länge
    pub(super) content: bool,
}

/// Bilder, nach denen feststeht, was ein Klick ausgelöst hat: Menüs und Fenster erscheinen erst im
/// Bild danach.
const SETTLE: u32 = 4;
/// ab dieser Dauer steht ein Bild als langsam im Protokoll
const SLOW_MS: u128 = 250;

/// Eine Handlung, deren Wirkung noch aussteht.
struct Act {
    click: devlog::Click,
    /// steht schon im Protokoll
    written: bool,
    /// auf einem Bedienelement; ein Klick ins Leere muss nichts auslösen
    control: bool,
    /// auf einer ausgegrauten Schaltfläche
    grey: bool,
    age: u32,
    before: state::State,
    /// Texte im Fenster vor dem Klick
    texts: Option<u64>,
    seen: Seen,
}

/// Was in diesem Bild gedrückt wurde.
enum Seen {
    /// `place` von vor dem Klick: Er kann Register, Seite und Fenster wechseln.
    Pointer { at: Pos2, id: Option<egui::Id>, button: &'static str, place: String },
    Keys(String),
    Dropped(usize),
}

/// Zustand des Entwicklermodus in der Oberfläche.
#[derive(Default)]
pub(super) struct DevMode {
    /// was gerade für das Protokoll gilt
    applied: Option<DevOptions>,
    act: Option<Act>,
    /// Text der Schaltfläche unter der gedrückten Maustaste und alle Texte im Fenster
    pressed: Option<(String, u64)>,
    /// im letzten Bild war ein Menü offen (egui vergisst es am Anfang jedes Bilds)
    menu: bool,
    status: String,
    errors: Vec<(&'static str, String)>,
    pub(super) win: window::LogWindow,
    /// Bereich der Ansicht: Dort stehen Texte aus der Mindmap
    pub(super) center: Option<Rect>,
}

/// Ordner der Logdateien.
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn folder() -> Option<PathBuf> {
    #[cfg(test)]
    return tests::folder();
    #[cfg(not(test))]
    extras::data_dir().map(|d| d.join("Protokolle"))
}

impl Mindfrei {
    /// Schaltet das Protokoll nach den Einstellungen ein, um oder aus.
    pub(super) fn sync_devlog(&mut self) {
        let want = &self.beh.dev;
        if self.dev.applied.as_ref() == Some(want) {
            return;
        }
        let was = self.dev.applied.replace(want.clone()).is_some_and(|a| a.on);
        if want.on {
            devlog::install();
            if was {
                devlog::set_level(want.detail.level());
            } else {
                #[cfg(not(target_arch = "wasm32"))]
                devlog::start(folder().as_deref(), want.detail.level());
                #[cfg(target_arch = "wasm32")]
                devlog::start(None, want.detail.level());
                self.dev.status = self.status.clone();
                self.dev.win.restart();
            }
            devlog::set_content(want.content);
        } else if was {
            self.dev.act = None;
            devlog::stop();
        }
    }

    /// Ein Bild der App unter Beobachtung.
    pub(super) fn watched_frame(&mut self, root: &mut egui::Ui) {
        self.sync_devlog();
        if !devlog::on() {
            self.frame_ui(root);
            return;
        }
        let ctx = root.ctx().clone();
        self.dev_before(&ctx);
        #[cfg(not(target_arch = "wasm32"))]
        let start = std::time::Instant::now();
        self.frame_ui(root);
        #[cfg(not(target_arch = "wasm32"))]
        {
            // ein Dateifenster des Systems hält das Bild an, solange es offen ist
            let asked = native::take_asked();
            let ms = start.elapsed().as_millis();
            if ms > SLOW_MS && !asked {
                devlog::add(Level::Warn, Kind::System, trf("Langsam: Ein Bild hat {} ms gedauert", &[&ms]));
            }
        }
        self.dev_after(&ctx);
    }

    fn dev_before(&mut self, ctx: &egui::Context) {
        let Some(seen) = self.what_was_pressed(ctx) else { return };
        // die vorige Handlung ist jetzt sicher zu Ende
        self.settle(ctx, true);
        let control = match &seen {
            Seen::Pointer { id, .. } => id.is_some(),
            Seen::Keys(_) | Seen::Dropped(_) => false,
        };
        let Some(click) = devlog::begin_action() else { return };
        self.dev.act = Some(Act { click, written: false, control, grey: false, age: 0, before: state::State::of(self, ctx), texts: self.dev.pressed.as_ref().map(|p| p.1), seen });
    }

    /// Klick, Tastenkürzel oder abgelegte Datei in diesem Bild; Getipptes zählt nicht.
    fn what_was_pressed(&mut self, ctx: &egui::Context) -> Option<Seen> {
        let (at, button, drop, keys) = ctx.input(|i| {
            let p = &i.pointer;
            let button = if p.button_double_clicked(egui::PointerButton::Primary) {
                Some("Doppelklick")
            } else if p.primary_clicked() {
                Some("Klick")
            } else if p.secondary_clicked() {
                Some("Rechtsklick")
            } else {
                None
            };
            (p.interact_pos(), button, i.raw.dropped_files.len(), names::keys(i))
        });
        if let (Some(at), Some(button)) = (at, button) {
            let clicked = ctx.viewport(|v| v.interact_widgets.clicked);
            // Klicks im Protokoll selbst gehören nicht hinein
            if self.dev.win.holds(ctx, at) {
                return None;
            }
            return Some(Seen::Pointer { at, id: clicked.filter(|&id| names::is_control(self, ctx, id)), button, place: names::place(self, ctx, at) });
        }
        if drop > 0 {
            return Some(Seen::Dropped(drop));
        }
        keys.map(Seen::Keys)
    }

    fn dev_after(&mut self, ctx: &egui::Context) {
        self.dev.menu = ctx.any_popup_open();
        self.name_action(ctx);
        // solange die Maustaste gedrückt ist: wie es vor dem Klick aussah
        if ctx.input(|i| i.pointer.any_down()) {
            let at = ctx.input(|i| i.pointer.press_origin());
            self.dev.pressed = Some((at.map(|p| names::painted_at(self, ctx, p)).unwrap_or_default(), names::texts_hash(ctx)));
        }
        self.new_messages();
        if let Some(a) = &mut self.dev.act {
            a.age += 1;
            ctx.request_repaint();
        }
        self.settle(ctx, false);
    }

    /// Reicht den Namen der gedrückten Schaltfläche nach.
    fn name_action(&mut self, ctx: &egui::Context) {
        let Some(mut a) = self.dev.act.take() else { return };
        if !a.written {
            a.written = true;
            let (level, kind, text) = match &a.seen {
                Seen::Keys(k) => (Level::Info, Kind::Key, k.clone()),
                Seen::Dropped(n) => (Level::Info, Kind::Click, trf("{} Dateien auf das Fenster gezogen", &[n])),
                Seen::Pointer { at, id, button, place } => {
                    a.grey = id.is_none() && names::is_grey(ctx, *at);
                    let painted = self.dev.pressed.as_ref().map(|p| p.0.as_str()).unwrap_or_default();
                    let name = names::name(self, ctx, *id, *at, painted);
                    let button = if *button == "Klick" { String::new() } else { format!("{} ", tr(button)) };
                    (Level::Info, Kind::Click, format!("{button}{name} · {place} · x={:.0} y={:.0}", at.x, at.y))
                }
            };
            devlog::finish_click(Some((a.click.clone(), level, kind, text)));
        }
        self.dev.act = Some(a);
    }

    /// Schreibt, was die letzte Handlung ausgelöst hat, sobald es feststeht.
    fn settle(&mut self, ctx: &egui::Context, now: bool) {
        if !self.dev.act.as_ref().is_some_and(|a| a.written && (now || a.age >= SETTLE)) {
            return;
        }
        let Some(a) = self.dev.act.take() else { return };
        let changes = a.before.changes(&state::State::of(self, ctx));
        let tally = devlog::tally();
        if !changes.is_empty() {
            devlog::add(Level::Info, Kind::Effect, changes.join("; "));
        } else if a.grey && tally.told == 0 {
            devlog::add(Level::Warn, Kind::Blocked, tr("Die Schaltfläche ist gerade ausgegraut"));
        } else if tally == devlog::Tally::default() && a.control {
            // `now`: Dieses Bild ist noch nicht gezeichnet, da gibt es nichts zu vergleichen
            if !now && a.texts.is_some_and(|t| t != names::texts_hash(ctx)) {
                devlog::add(Level::Info, Kind::Effect, tr("Die Anzeige hat sich geändert"));
            } else {
                devlog::add(Level::Warn, Kind::Blocked, tr("Der Klick hat nichts Messbares ausgelöst"));
            }
        }
        devlog::end_action();
        self.dev.pressed = None;
    }

    /// Meldungen der Statusleiste und Fehler, die in einem Fenster stehen.
    fn new_messages(&mut self) {
        if self.dev.status != self.status {
            self.dev.status = self.status.clone();
            if !self.status.is_empty() {
                devlog::add(Level::Info, Kind::Message, crate::i18n::tr_dyn(&self.status));
            }
        }
        let errors = self.shown_errors();
        for (place, e) in errors.iter().filter(|e| !self.dev.errors.contains(e)) {
            devlog::error(format!("{}: {}", tr(place), crate::i18n::tr_dyn(e)));
        }
        self.dev.errors = errors;
    }

    /// Laufendes Protokoll in der Statusleiste; ein Klick zeigt es.
    pub(super) fn dev_status(&mut self, ui: &mut egui::Ui, k: &ribbon::Tok) {
        if !self.beh.dev.on {
            return;
        }
        ui.add_space(14.0);
        let text = egui::RichText::new(tr("● Protokoll")).size(12.5).color(k.accent);
        if ui.add(egui::Label::new(text).selectable(false).sense(Sense::click())).tip(tr("Der Entwicklermodus schreibt mit. Klicken zeigt das Protokoll.")).clicked() {
            self.run("dev.log");
        }
    }

    /// Beim Beenden: letzte Zeilen schreiben.
    pub(super) fn close_devlog(&mut self) {
        if self.dev.applied.take().is_some_and(|a| a.on) {
            devlog::stop();
        }
    }

    /// Befehle des Entwicklermodus; `false`, wenn `id` keiner ist.
    pub(super) fn run_dev(&mut self, id: &str) -> bool {
        match id {
            "dev.mode" => {
                self.beh.dev.on = !self.beh.dev.on;
                self.status = tr(if self.beh.dev.on { "Entwicklermodus ist an: Mindfrei schreibt ein Protokoll" } else { "Entwicklermodus ist aus" }).into();
            }
            "dev.log" => {
                self.beh.dev.on = true;
                self.dev.win.open = true;
            }
            #[cfg(not(target_arch = "wasm32"))]
            "dev.file" => match devlog::path() {
                Some(p) => open_with_system(&p),
                None => self.status = tr("Es läuft kein Protokoll: zuerst den Entwicklermodus einschalten").into(),
            },
            _ => return false,
        }
        true
    }
}
