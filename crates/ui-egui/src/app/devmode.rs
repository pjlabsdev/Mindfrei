//! Entwicklermodus (Datei › Einstellungen › Entwickler): beobachtet jedes Bild der App und schreibt
//! ins Protokoll ([`crate::devlog`]), welche Schaltfläche oder Taste gedrückt wurde und was sie
//! ausgelöst hat. Dafür braucht keine Schaltfläche eigenen Code: Der Klick kommt aus egui, die
//! Wirkung aus den Befehlen und aus dem Vergleich des Zustands vorher und nachher.

use super::*;
use crate::devlog::{self, Kind, Level};
use crate::i18n::{tr, trf};

mod errors;
mod keyboard;
mod names;
mod pace;
pub(in crate::app) mod painted;
mod press;
mod state;
mod system;
#[cfg(test)]
mod tests;
mod wheel;
mod window;
use press::Press;
pub(super) use state::window_shown;
pub(super) use system::note_copied;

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
    /// eigener Ordner für die Logdateien statt des üblichen im Datenordner
    pub(super) dir: Option<PathBuf>,
}

pub(super) const LOG_OFF: &str = "Es läuft kein Protokoll: zuerst den Entwicklermodus einschalten";

/// Bilder, nach denen feststeht, was ein Klick ausgelöst hat: Menüs und Fenster erscheinen erst im
/// Bild danach.
const SETTLE: u32 = 4;

/// Eine Handlung, deren Wirkung noch aussteht.
struct Act {
    /// die Maustaste; `None` bei Tasten und abgelegten Dateien
    press: Option<Press>,
    /// eine einzelne Taste
    key: bool,
    /// Getipptes oder eine gehaltene Taste, solange nichts Neues beginnt
    run: Option<keyboard::Run>,
    /// Bilder, seit sie zu Ende ist
    age: u32,
    before: state::State,
    /// was davor zu lesen war
    painted: painted::Painted,
    times: devlog::Times,
}

impl Act {
    /// Losgelassen oder keine Maustaste: Von jetzt an zählt, was geschieht.
    fn over(&self) -> bool {
        self.run.is_none() && self.press.as_ref().is_none_or(|p| !p.down())
    }

    /// Was es heißt, wenn sich nichts geändert und niemand etwas gemeldet hat.
    fn verdict(&self) -> Option<(Level, Kind, String)> {
        match &self.press {
            Some(p) => p.verdict(),
            None => self.key.then(|| (Level::Debug, Kind::Blocked, tr("Die Taste hat nichts Messbares ausgelöst").into())),
        }
    }
}

/// Zustand des Entwicklermodus in der Oberfläche.
#[derive(Default)]
pub(super) struct DevMode {
    /// was gerade für das Protokoll gilt
    applied: Option<DevOptions>,
    act: Option<Act>,
    /// gedrückt, bevor feststand, was der vorige Klick auslöst
    next: Option<(Pos2, egui::PointerButton)>,
    wheel: Option<wheel::Wheel>,
    painted: painted::Painted,
    /// im letzten Bild war ein Menü offen (egui vergisst es am Anfang jedes Bilds)
    menu: bool,
    /// Eingabefeld, das im letzten Bild die Schreibmarke hatte (bei Esc nimmt egui sie ihm schon am
    /// Anfang des Bilds), und sein Name, soweit bekannt
    field: Option<(egui::Id, Option<String>)>,
    status: String,
    /// zuletzt geschriebener Zustand
    state: String,
    errors: Vec<(&'static str, String)>,
    /// Name der ausgegrauten Schaltfläche, die gerade gedrückt wurde
    pub(super) grey: Option<String>,
    pub(super) win: window::LogWindow,
    /// Bereich der Ansicht: Dort stehen Texte aus der Mindmap
    pub(super) center: Option<Rect>,
    /// die Titelleiste, solange sie zu sehen ist
    pub(super) title: Option<(egui::Id, Rect)>,
    /// was auf der Arbeitsfläche unter dem Zeiger liegt („Punkt 3“)
    pub(super) under: Option<String>,
    /// Bilder seit dem letzten Überblick
    minute: devlog::Minute,
    /// wann zuletzt Einzelheiten zu einem langsamen Bild kamen (egui-Zeit)
    slow_at: Option<f64>,
}

impl DevMode {
    /// Für ein weiteres Fenster: Das Protokoll läuft schon oder ist aus.
    pub(super) fn joined(want: &DevOptions) -> Self {
        DevMode { applied: Some(want.clone()), ..Default::default() }
    }

    /// Ein anderes Fenster stellt das Protokoll um.
    pub(super) fn join(&mut self, want: &DevOptions) {
        self.applied = Some(want.clone());
    }

    fn press(&mut self) -> Option<&mut Press> {
        self.act.as_mut().and_then(|a| a.press.as_mut())
    }
}

/// Ordner der Logdateien.
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn folder(dev: &DevOptions) -> Option<PathBuf> {
    #[cfg(test)]
    let usual = tests::folder;
    #[cfg(not(test))]
    let usual = mindfrei_core::logs::folder;
    dev.dir.clone().or_else(usual)
}

impl Mindfrei {
    /// Schaltet das Protokoll nach den Einstellungen ein, um oder aus.
    pub(super) fn sync_devlog(&mut self) {
        let want = &self.beh.dev;
        if self.dev.applied.as_ref() == Some(want) {
            return;
        }
        let before = self.dev.applied.replace(want.clone());
        let moved = before.as_ref().is_some_and(|b| b.dir != want.dir);
        let mut was = before.is_some_and(|a| a.on);
        // in Tests bleibt der Datenordner, wie er ist
        #[cfg(not(any(test, target_arch = "wasm32")))]
        devlog::check("Protokollordner", mindfrei_core::logs::set_folder(want.dir.as_deref()));
        if was && moved {
            // im neuen Ordner beginnt eine neue Datei
            devlog::stop();
            was = false;
        }
        if want.on {
            devlog::install();
            if was {
                if want.detail == Detail::Problems {
                    // ab hier fehlt sonst auch, was der Klick darauf bewirkt hat
                    devlog::add(Level::Info, Kind::Effect, format!("{} {}", tr("Umfang:"), tr("Nur Probleme")));
                }
                devlog::set_level(want.detail.level());
            } else {
                #[cfg(not(target_arch = "wasm32"))]
                devlog::start(folder(want).as_deref(), want.detail.level());
                #[cfg(target_arch = "wasm32")]
                devlog::start(None, want.detail.level());
                self.dev.status = self.status.clone();
                self.dev.win.restart();
                self.dev.state.clear();
                let own = state::own_settings(self);
                if !own.is_empty() {
                    devlog::add(Level::Debug, Kind::State, trf("Einstellungen, die vom Standard abweichen: {}", &[&own]));
                }
            }
            devlog::set_content(want.content);
        } else if was {
            (self.dev.act, self.dev.wheel) = (None, None);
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
        self.dev.title = None;
        #[cfg(not(target_arch = "wasm32"))]
        let start = std::time::Instant::now();
        #[cfg(not(target_arch = "wasm32"))]
        devlog::busy(true);
        devlog::begin_frame();
        self.frame_ui(root);
        #[cfg(not(target_arch = "wasm32"))]
        {
            devlog::busy(false);
            // ein Dateifenster des Systems hält das Bild an, solange es offen ist
            let asked = native::take_asked();
            let took = start.elapsed();
            self.dev_times(&ctx, took, &devlog::end_frame(took, asked), asked);
        }
        self.dev_after(&ctx);
    }

    /// Was in diesem Bild gedrückt wurde.
    fn dev_before(&mut self, ctx: &egui::Context) {
        self.watch_wheel(ctx);
        self.watch_pointer(ctx);
        let dropped = ctx.input(|i| i.raw.dropped_files.len());
        if dropped > 0 {
            let text = if dropped == 1 { crate::i18n::tr("1 Datei auf das Fenster gezogen").to_string() } else { trf("{} Dateien auf das Fenster gezogen", &[&dropped]) };
            self.begin(ctx, Kind::Click, &text, None);
            devlog::name_action(Kind::Click, &text);
        }
        self.watch_keys(ctx);
    }

    /// Eine neue Handlung; die vorige ist damit sicher zu Ende.
    fn begin(&mut self, ctx: &egui::Context, kind: Kind, text: &str, press: Option<Press>) {
        self.wheel_done(ctx);
        self.settle(ctx, true);
        devlog::begin_action(kind, text);
        // der Zustand davor, sobald er anders ist als beim letzten Mal: Damit lässt sich ein Fehler
        // nachstellen. „Nur Probleme“ schreibt ihn erst, wenn einer kommt
        let now = state::describe(self, ctx);
        if self.dev.state != now || self.beh.dev.detail == Detail::Problems {
            devlog::add_state(&now);
            self.dev.state = now;
        }
        self.dev.act = Some(Act { press, key: false, run: None, age: 0, before: state::State::of(self, ctx), painted: self.dev.painted.clone(), times: Default::default() });
    }

    fn dev_after(&mut self, ctx: &egui::Context) {
        self.dev.menu = ctx.any_popup_open();
        self.name_press(ctx);
        self.dev.painted = painted::Painted::now(ctx, self.dev.win.layer());
        self.name_typing(ctx);
        self.dev_orders(ctx);
        self.log_status();
        if let Some(a) = self.dev.act.as_mut().filter(|a| a.over()) {
            a.age += 1;
            ctx.request_repaint();
        }
        self.wake(ctx);
        self.settle(ctx, false);
        if let Some((at, button)) = self.dev.next.take() {
            self.begin_press(ctx, at, button);
        }
    }

    /// Tippen, gehaltene Tasten und Scrollen enden mit einer Pause, und das muss ein Bild bemerken. Jedes
    /// Bild bittet neu darum: Kommt vorher ein anderes, verfällt die Bitte.
    fn wake(&self, ctx: &egui::Context) {
        let ends = [self.dev.wheel.as_ref().map(wheel::Wheel::end), self.dev.act.as_ref().and_then(|a| a.run.as_ref()).map(keyboard::Run::end)];
        if let Some(end) = ends.into_iter().flatten().reduce(f64::min) {
            let left = end - ctx.input(|i| i.time);
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(left.max(0.0) + 0.05));
        }
    }

    /// Schreibt, was die letzte Handlung ausgelöst hat, sobald es feststeht (`now`: jetzt sofort).
    fn settle(&mut self, ctx: &egui::Context, now: bool) {
        let Some(a) = self.dev.act.take_if(|a| now || a.age >= SETTLE) else { return };
        let mut changes = a.before.changes(&state::State::of(self, ctx));
        // hinter einem Fenster nimmt der Klick nur dessen Feld die Schreibmarke
        let (all, open) = (changes.len(), a.press.as_ref().is_none_or(|p| p.barred.is_none()));
        changes.retain(|c| open || !c.starts_with(tr("Eingabefeld aktiv")));
        let left = changes.len() < all;
        if !changes.is_empty() {
            devlog::add(Level::Info, Kind::Effect, changes.join("; "));
        } else if let Some((level, kind, text)) = a.verdict().filter(|_| a.age > 1 && devlog::tally() == devlog::Tally::default()) {
            if left || a.painted.hash() == self.dev.painted.hash() {
                devlog::add(level, kind, text);
            } else {
                let read = a.painted.changes(&self.dev.painted, |t| names::reading(self, t));
                let text = tr("Die Anzeige hat sich geändert");
                devlog::add(Level::Info, Kind::Effect, if read.is_empty() { text.into() } else { format!("{text}: {}", read.join(", ")) });
            }
        }
        if let Some(t) = a.times.of_action() {
            devlog::add_time(Level::Debug, t);
        }
        devlog::end_action();
    }

    /// Meldungen der Statusleiste und Fehler, die in einem Fenster stehen.
    pub(super) fn log_status(&mut self) {
        if self.dev.status != self.status {
            self.dev.status = self.status.clone();
            if !self.status.is_empty() {
                devlog::add(Level::Info, Kind::Message, devlog::message(&crate::i18n::tr_dyn(&self.status), self.beh.dev.content));
            }
        }
        let errors = self.shown_errors();
        for (place, e) in errors.iter().filter(|e| !self.dev.errors.contains(e)) {
            devlog::error(format!("{}: {}", tr(place), crate::i18n::tr_dyn(e)));
        }
        self.dev.errors = errors;
    }

    /// Hinweis, warum etwas nicht ging ([`Mindfrei::tell`]), auch wenn Hinweise abgeschaltet sind.
    #[track_caller]
    pub(super) fn dev_told(&mut self, kind: notice::Kind, what: Option<&str>, why: &str) {
        if !devlog::on() {
            return;
        }
        let text = what.map_or_else(|| why.to_string(), |w| format!("„{}“: {why}", crate::i18n::tr_dyn(w)));
        match kind {
            notice::Kind::Failed => devlog::error(text),
            notice::Kind::Same => devlog::add(Level::Info, Kind::Blocked, text),
            notice::Kind::Blocked | notice::Kind::Partly => devlog::add(Level::Warn, Kind::Blocked, text),
        }
    }

    /// Laufendes Protokoll in der Statusleiste; ein Klick zeigt es.
    pub(super) fn dev_status(&mut self, ui: &mut egui::Ui, k: &ribbon::Tok) {
        if !self.beh.dev.on {
            return;
        }
        ui.add_space(14.0);
        let text = egui::RichText::new(tr("● Protokoll")).size(12.5).color(k.link());
        if ui.add(egui::Label::new(text).selectable(false).sense(Sense::click())).tip(tr("Der Entwicklermodus schreibt mit. Klicken zeigt das Protokoll.")).clicked() {
            self.run("dev.log");
        }
    }

    /// Beim Beenden: letzte Zeilen schreiben.
    pub(super) fn close_devlog(&mut self) {
        if self.dev.applied.take().is_some_and(|a| a.on) {
            self.close_devlog_times();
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
                Some(p) => self.open_outside(&p),
                None => self.refuse(Some("Logdatei öffnen"), LOG_OFF),
            },
            #[cfg(not(target_arch = "wasm32"))]
            "dev.mail" => self.mail_logs(),
            _ => return false,
        }
        true
    }
}
