//! Wann Mindfrei von selbst nach Updates sucht: beim Starten, beim Schließen eines Fensters, vor dem
//! Beenden und während der Arbeit (Datei › Einstellungen › Updates).

use super::*;
use std::cell::{Cell, RefCell};
use std::time::{Duration, Instant};

/// So viele Sekunden wartet das Beenden höchstens auf die Antwort.
pub(super) const PATIENCE: u64 = 6;
/// Während der Arbeit nicht gleich nach dem Start suchen.
const SETTLE: u64 = 60;
/// Ohne Antwort (kein Netz) frühestens nach dieser Zeit noch einmal suchen.
const RETRY: u64 = 3600;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(in crate::app) enum When {
    #[default]
    Start,
    Close,
    Quit,
    During,
}

/// Wie weit die Suche vor dem Beenden ist.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) enum Bye {
    #[default]
    No,
    /// wartet seit diesem Zeitpunkt auf die Antwort
    Looking(Instant),
    /// es gibt etwas Neues, der Benutzer entscheidet
    Asking,
    Done,
}

thread_local! {
    // alle Fenster laufen auf dem Hauptthread und teilen sich beides
    /// letzter Versuch, auch ohne Antwort
    static TRIED: Cell<Option<Instant>> = const { Cell::new(None) };
    /// zuletzt gemeldete Version
    static TOLD: RefCell<String> = const { RefCell::new(String::new()) };
    static BEGAN: Instant = Instant::now();
}

pub(super) fn note_try() {
    TRIED.set(Some(Instant::now()));
}

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// Sekunden, bis `gap` seit `last` vergangen ist. Liegt `last` in der Zukunft, ging die Uhr falsch.
fn left(last: u64, now: u64, gap: u64) -> u64 {
    now.checked_sub(last).map_or(0, |gone| gap.saturating_sub(gone))
}

impl Updates {
    /// Wird gerade gesucht, geladen oder ist die neue Version schon eingesetzt?
    pub(in crate::app) fn busy(&self) -> bool {
        matches!(self.get(), UpdState::Checking | UpdState::Downloading(..) | UpdState::Installed(_))
    }

    pub(in crate::app) fn look_quietly(&mut self, why: When, wake: impl Fn() + Send + 'static) {
        if !self.show && !self.busy() {
            self.look(true, why, wake);
        }
    }

    /// Vor dem Beenden suchen; `show`: mit Fenster, sonst erscheint es erst, wenn es etwas Neues gibt.
    pub(in crate::app) fn look_before_quitting(&mut self, show: bool, wake: impl Fn() + Send + 'static) {
        self.look(true, When::Quit, wake);
        (self.show, self.bye) = (show, Bye::Looking(Instant::now()));
    }

    /// Gehört das Fenster zum Beenden?
    pub(in crate::app) fn leaving(&self) -> bool {
        self.bye != Bye::No
    }

    pub(in crate::app) fn stop_waiting(&mut self) {
        if self.leaving() && !self.replacing() {
            self.bye = Bye::Done;
        }
    }

    /// Alles geladen: Die Dateien werden gerade ausgetauscht, das Programm darf jetzt nicht enden.
    fn replacing(&self) -> bool {
        matches!(self.get(), UpdState::Downloading(a, b) if a >= b)
    }

    /// Das Fenster soll zu; gehört es zum Beenden, endet damit das Programm.
    pub(super) fn close(&mut self) {
        if self.leaving() {
            self.stop_waiting();
        } else {
            self.show = false;
        }
    }
}

impl Mindfrei {
    /// Ist die Suche zu diesem Anlass eingeschaltet und wieder an der Reihe?
    pub(in crate::app) fn wants_look(&self, when: When) -> bool {
        let look = self.beh.updates;
        let on = match when {
            When::Start => self.auto_update,
            When::Close => look.on_close,
            When::Quit => look.on_quit,
            When::During => return false,
        };
        on && left(self.last_update_check, now(), look.often.secs()) == 0
    }

    /// In jedem Bild: beim Starten und während der Arbeit still suchen.
    pub(in crate::app) fn auto_update_tick(&mut self, ctx: &egui::Context) {
        // Reste früherer Updates auch ohne automatische Prüfung entfernen
        static CLEANUP: std::sync::Once = std::sync::Once::new();
        CLEANUP.call_once(crate::update::cleanup);
        if !std::mem::replace(&mut self.update_checked, true) && self.wants_look(When::Start) {
            self.updates.look_quietly(When::Start, windows::waker(ctx));
        }
        let Some(wait) = self.until_next_look().filter(|_| windows::front() == ctx.viewport_id()) else { return };
        if wait == 0 {
            self.updates.look_quietly(When::During, windows::waker(ctx));
        } else {
            ctx.request_repaint_after(Duration::from_secs(wait));
        }
    }

    /// Sekunden bis zur nächsten Suche während der Arbeit; `None`: aus, oder es läuft gerade eine.
    pub(super) fn until_next_look(&self) -> Option<u64> {
        let gap = self.beh.updates.during.secs()?;
        if self.updates.busy() || self.updates.show || self.updates.leaving() {
            return None;
        }
        let tried = TRIED.get().map_or(0, |t| RETRY.saturating_sub(t.elapsed().as_secs()));
        let settle = SETTLE.saturating_sub(BEGAN.with(Instant::elapsed).as_secs());
        Some(left(self.last_update_check, now(), gap).max(tried).max(settle))
    }

    /// Eine Antwort von GitHub zählt als Suche, ein Fehler nicht. Fehlt nur noch das Paket, auch nicht:
    /// Dann soll die nächste Gelegenheit gleich wieder nachsehen.
    pub(super) fn note_answer(&mut self) {
        if !self.updates.counted && matches!(self.updates.get(), UpdState::UpToDate | UpdState::Available(_)) {
            self.updates.counted = true;
            self.last_update_check = now();
        }
    }

    /// Eine stille Suche hat etwas gefunden: melden, wenn es gerade passt.
    pub(super) fn report(&mut self, ctx: &egui::Context, version: &str) {
        let why = self.updates.why;
        let told = TOLD.with_borrow(|t| t == version);
        if told && matches!(why, When::Close | When::During) {
            // in dieser Sitzung schon gezeigt und weggeklickt
            self.updates.quiet = false;
            return;
        }
        let writing = self.writing_in_map() || why == When::During && ctx.memory(|m| m.focused().is_some());
        if why != When::Quit && (writing || self.present.is_some() || self.modal_open()) {
            return;
        }
        TOLD.set(version.to_string());
        (self.updates.show, self.updates.quiet) = (true, false);
        if why == When::Quit && self.updates.leaving() {
            self.updates.bye = Bye::Asking;
        }
    }

    /// Kann das Programm nach der Suche davor enden?
    pub(in crate::app) fn done_before_quitting(&mut self) -> bool {
        self.note_answer();
        match (self.updates.bye, self.updates.get()) {
            (Bye::No, _) => false,
            (Bye::Done, _) => true,
            (Bye::Looking(_), UpdState::UpToDate | UpdState::Soon(_) | UpdState::Failed(_)) => true,
            (Bye::Looking(since), UpdState::Checking) => since.elapsed().as_secs() > PATIENCE + 2,
            // die neue Version startet beim nächsten Mal
            (Bye::Asking, UpdState::Installed(_)) => true,
            _ => false,
        }
    }
}
