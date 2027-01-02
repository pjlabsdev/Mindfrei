//! Protokoll des Entwicklermodus: eine Logdatei, in der steht, welche Schaltfläche wann gedrückt
//! wurde, was sie ausgelöst hat, was nicht und warum, dazu alle Fehlermeldungen.
//!
//! Jede Zeile trägt Uhrzeit mit Zeitzone, Stufe, Nummer der Handlung und Art. Alles, was ein Klick
//! oder Tastendruck auslöst, hat dessen Nummer: `#12` zu suchen zeigt die ganze Kette.
//! Zeilen gehen sofort und einzeln an die Datei, damit auch bei einem Absturz nichts fehlt.
//! Ausgeschaltet kostet das Protokoll nur die Abfrage von [`on`].

use crate::i18n::{tr, trf};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::Arc;

mod bridge;
mod entry;
mod file;
mod machine;
mod mask;
#[cfg(not(target_arch = "wasm32"))]
mod pulse;
#[cfg(test)]
mod tests;
mod times;

#[cfg(not(target_arch = "wasm32"))]
pub(crate) use bridge::panicked;
pub(crate) use bridge::install;
pub(crate) use entry::{Entry, Kind, Level, Tally};
pub(crate) use file::{clear_old, folder_size};
pub(crate) use machine::memory;
pub(crate) use mask::{hidden, message, params, scrub};
#[cfg(not(target_arch = "wasm32"))]
pub(crate) use mask::{anonymous, without_paths};
#[cfg(not(target_arch = "wasm32"))]
pub(crate) use pulse::busy;
#[cfg(test)]
pub(crate) use times::timed;
pub(crate) use times::{add_time, begin_frame, end_frame, mb, ms, Minute, Times};

/// Zeilen, die das Fenster „Protokoll“ zeigt; ältere stehen nur noch in der Datei.
const KEEP: usize = 5000;
/// Zeilen, die ein Absturzbericht mitbekommt.
const TRAIL: usize = 40;

#[derive(Default)]
struct Log {
    level: u8,
    /// Texte aus Mindmaps mitschreiben?
    content: bool,
    out: file::Out,
    ring: VecDeque<Arc<Entry>>,
    seq: u64,
    /// jüngste Handlung und ob ihr noch Zeilen zugeordnet werden
    action: u64,
    open: bool,
    tally: Tally,
    /// was die Handlung schon gemeldet hat: Derselbe Grund steht oft auch in der Statusleiste
    said: Vec<(Level, String)>,
    /// erste Zeile einer Handlung, deren Name noch nicht feststeht, und alles, was seitdem kam
    waiting: Option<(Entry, Vec<Entry>)>,
    /// Klick und Zustand davor, wenn die eingestellte Stufe sie auslässt: Geht danach etwas schief,
    /// gehören sie doch ins Protokoll
    before: Vec<Entry>,
    /// gleichartige Zeilen hintereinander (gezogener Regler): Art, Kennung und Zahl der weggelassenen
    repeat: Option<(Kind, String, usize)>,
}

/// siehe [`level`]; in Tests zählt nur `Log::level`
static LEVEL: AtomicU8 = AtomicU8::new(0);
#[cfg(not(test))]
static LOG: std::sync::Mutex<Option<Log>> = std::sync::Mutex::new(None);

// In Tests hat jeder Test sein eigenes Protokoll: Sie laufen nebeneinander in einem Programm.
#[cfg(test)]
thread_local! {
    static TEST_LOG: std::cell::RefCell<Option<Log>> = const { std::cell::RefCell::new(None) };
}

fn with<R>(f: impl FnOnce(&mut Option<Log>) -> R) -> Option<R> {
    #[cfg(test)]
    return TEST_LOG.with(|l| l.try_borrow_mut().ok().map(|mut l| f(&mut l)));
    #[cfg(not(test))]
    Some(f(&mut LOG.lock().unwrap_or_else(std::sync::PoisonError::into_inner)))
}

/// Feinste Stufe, die geschrieben wird, plus eins; 0 = aus
fn level() -> u8 {
    #[cfg(test)]
    return TEST_LOG.with(|l| l.try_borrow().ok().and_then(|l| l.as_ref().map(|l| l.level))).unwrap_or(0);
    #[cfg(not(test))]
    LEVEL.load(Ordering::Relaxed)
}

/// Läuft das Protokoll?
pub(crate) fn on() -> bool {
    level() != 0
}

fn wanted(l: Level) -> bool {
    (l as u8) < level()
}

/// Beginnt ein neues Protokoll im Ordner `dir` (ohne Ordner nur im Fenster).
pub(crate) fn start(dir: Option<&Path>, level: Level) {
    with(|l| {
        let mut log = Log::default();
        if let Some(d) = dir {
            log.out.open(d);
        }
        *l = Some(log);
    });
    set_level(level);
    // in Tests gehört jedes Protokoll nur seinem Thread
    #[cfg(not(target_arch = "wasm32"))]
    if !cfg!(test) {
        pulse::watch();
    }
    let system = format!("{} {}", std::env::consts::OS, std::env::consts::ARCH);
    let begins = trf("Protokoll beginnt: Mindfrei {}, {}, Sprache {}, Prozess {}", &[&mindfrei_core::build::full(), &system, &crate::i18n::current().code, &std::process::id()]);
    let cores = std::thread::available_parallelism().map_or(0, usize::from);
    let used = memory().map_or("–".into(), mb);
    let machine = trf("Rechner: {}, {} Prozessorkerne, Mindfrei belegt {}", &[&machine::system().unwrap_or(system), &cores, &used]);
    write(Level::Info, Kind::Program, format!("{begins} · {machine}"));
}

pub(crate) fn set_level(level: Level) {
    let n = level as u8 + 1;
    LEVEL.store(n, Ordering::Relaxed);
    with(|l| {
        if let Some(l) = l {
            l.level = n;
        }
    });
    log::set_max_level(if level == Level::Debug { log::LevelFilter::Info } else { log::LevelFilter::Warn });
}

pub(crate) fn set_content(content: bool) {
    with(|l| {
        if let Some(l) = l {
            l.content = content;
        }
    });
}

fn content() -> bool {
    with(|l| l.as_ref().is_some_and(|l| l.content)).unwrap_or_default()
}

pub(crate) fn stop() {
    if !on() {
        return;
    }
    with(|l| {
        if let Some(l) = l {
            l.release();
        }
    });
    end_action();
    write(Level::Info, Kind::Program, tr("Protokoll endet").into());
    LEVEL.store(0, Ordering::Relaxed);
    // in Tests laufen andere Protokolle weiter
    if !cfg!(test) {
        log::set_max_level(log::LevelFilter::Off);
    }
    with(|l| {
        if let Some(l) = l {
            l.flush_repeat();
        }
        *l = None;
    });
}

fn now() -> String {
    #[cfg(not(target_arch = "wasm32"))]
    return chrono::Local::now().format("%Y-%m-%dT%H:%M:%S%.3f%:z").to_string();
    #[cfg(target_arch = "wasm32")]
    String::new()
}

/// Schreibt eine Zeile. `text` ist schon übersetzt; Zeilenumbrüche und der Benutzername im Pfad
/// kommen nicht in die Datei. Bei Fehlern und Absagen steht dabei, welche Stelle im Quelltext sie meldet.
#[track_caller]
pub(crate) fn add(level: Level, kind: Kind, text: impl Into<String>) {
    if wanted(level) {
        write_at(level, kind, text.into(), Some(std::panic::Location::caller()));
    } else {
        left_out(level, kind);
    }
}

/// Was Mindfrei von selbst tut: gehört zu keiner Handlung, auch wenn gerade eine läuft.
pub(crate) fn background(text: impl Into<String>) {
    if !wanted(Level::Debug) {
        return;
    }
    let text = scrub(&text.into());
    with(|l| {
        let Some(l) = l else { return };
        l.flush_repeat();
        let e = Entry { action: None, ..l.entry(Level::Debug, Kind::Background, text) };
        l.take(e);
    });
}

/// Was die eingestellte Stufe auslässt, ist trotzdem geschehen.
fn left_out(level: Level, kind: Kind) {
    if on() {
        with(|l| {
            if let Some(l) = l {
                l.count(level, kind);
            }
        });
    }
}

/// Wie es vor der laufenden Handlung aussah.
pub(crate) fn add_state(text: &str) {
    let text = scrub(text);
    with(|l| {
        let Some(l) = l else { return };
        let e = l.entry(Level::Info, Kind::State, text);
        match &mut l.waiting {
            Some(w) => w.1.push(e),
            None => l.offer(e),
        }
        l.draft();
    });
}

/// Wie [`add`], aber gleiche Zeilen (`key`) hintereinander werden zusammengefasst.
pub(crate) fn add_repeating(level: Level, kind: Kind, key: &str, text: impl FnOnce() -> String) {
    if !wanted(level) {
        return left_out(level, kind);
    }
    let again = with(|l| match l.as_mut().and_then(|l| l.repeat.as_mut()) {
        Some((_, k, n)) if k == key => {
            *n += 1;
            true
        }
        _ => false,
    });
    if again == Some(false) {
        write(level, kind, text());
        with(|l| {
            if let Some(l) = l {
                l.repeat = Some((kind, key.to_string(), 0));
            }
        });
    }
}

#[track_caller]
pub(crate) fn error(text: impl Into<String>) {
    add(Level::Error, Kind::Error, text);
}

/// Fehler, die Mindfrei sonst übergeht: Ergebnis weiterreichen und den Grund mitschreiben.
#[track_caller]
pub(crate) fn check<T, E: std::fmt::Display>(what: &str, r: Result<T, E>) -> Option<T> {
    match r {
        Ok(v) => Some(v),
        Err(e) => {
            if on() {
                error(format!("{}: {e}", tr(what)));
            }
            None
        }
    }
}

fn write(level: Level, kind: Kind, text: String) {
    write_at(level, kind, text, None);
}

fn write_at(level: Level, kind: Kind, text: String, at: Option<entry::Place>) {
    // das Protokoll selbst reicht nur weiter, was woanders geschah
    let at = at.filter(|l| level <= Level::Warn && matches!(kind, Kind::Blocked | Kind::Error) && !["devlog.rs", "bridge.rs", "devmode.rs", "press.rs"].iter().any(|own| l.file().ends_with(own)));
    let text = scrub(&text);
    with(|l| {
        let Some(l) = l else { return };
        l.flush_repeat();
        l.count(level, kind);
        if matches!(kind, Kind::Blocked | Kind::Error | Kind::Message) {
            if l.said_before(level, &text) {
                return;
            }
            if l.open {
                l.said.push((level, text.clone()));
            }
        }
        let e = Entry { at, ..l.entry(level, kind, text) };
        l.take(e);
    });
}

impl Log {
    fn count(&mut self, level: Level, kind: Kind) {
        match kind {
            Kind::Command | Kind::Effect | Kind::Window if level <= Level::Info => self.tally.done += 1,
            Kind::Blocked | Kind::Error | Kind::Message => self.tally.told += 1,
            _ => {}
        }
    }

    /// Steht derselbe Grund schon da? Der Befehl, der Hinweis und die Statusleiste nennen ihn oft alle.
    fn said_before(&self, level: Level, text: &str) -> bool {
        // „node.edit: kein Punkt …“ und „node.edit (Text ändern): kein Punkt …“ meinen dasselbe
        let reason = text.split_once(": ").map(|t| t.1).filter(|t| t.chars().count() > 8).unwrap_or(text);
        let same = |was: Level, s: &str| was <= level && s.contains(reason);
        if self.open {
            return self.said.iter().any(|(was, s)| same(*was, s));
        }
        self.ring.iter().rev().take(3).any(|e| e.action.is_none() && matches!(e.kind, Kind::Blocked | Kind::Error) && same(e.level, &e.text))
    }

    fn entry(&self, level: Level, kind: Kind, text: String) -> Entry {
        Entry { seq: 0, time: now(), level, kind, action: self.open.then_some(self.action), text, at: None }
    }

    fn push(&mut self, level: Level, kind: Kind, text: String) {
        let e = self.entry(level, kind, text);
        self.take(e);
    }

    fn take(&mut self, e: Entry) {
        match &mut self.waiting {
            Some(w) => {
                w.1.push(e);
                self.draft();
            }
            None => self.commit(e),
        }
    }

    /// Was noch wartet, steht vorläufig schon in der Datei: Friert Mindfrei jetzt ein oder wird es
    /// abgeschossen, ist sonst nicht zu sehen, was zuletzt gedrückt wurde.
    fn draft(&mut self) {
        let named = self.waiting.iter().flat_map(|(first, rest)| std::iter::once(first).chain(rest));
        let lines: Vec<String> = self.before.iter().chain(named).map(Entry::line).collect();
        self.out.draft(&lines);
    }

    /// Schreibt die Zeile oder hebt sie auf, bis in derselben Handlung etwas schiefgeht.
    fn offer(&mut self, e: Entry) {
        if (e.level as u8) < self.level {
            self.commit(e);
        } else {
            self.before.push(e);
        }
    }

    fn commit(&mut self, e: Entry) {
        if e.action.is_some() {
            for b in std::mem::take(&mut self.before) {
                self.put(b);
            }
        }
        self.put(e);
    }

    fn put(&mut self, mut e: Entry) {
        self.seq += 1;
        e.seq = self.seq;
        self.out.line(&e.line());
        if self.ring.len() >= KEEP {
            self.ring.pop_front();
        }
        self.ring.push_back(Arc::new(e));
    }

    fn flush_repeat(&mut self) {
        if let Some((kind, _, n)) = self.repeat.take().filter(|r| r.2 > 0) {
            self.push(Level::Debug, kind, trf("noch {} gleichartige", &[&n]));
        }
    }

    /// Schreibt die wartende Handlung unter dem Namen, den sie bis jetzt hat.
    fn release(&mut self) {
        if let Some((first, rest)) = self.waiting.take() {
            self.offer(first);
            for e in rest {
                self.offer(e);
            }
            self.draft();
        }
    }
}

// ---------- Handlungen ----------

/// Beginnt eine Handlung (Klick, Taste): Was jetzt folgt, bekommt ihre Nummer und wartet, bis
/// [`name_action`] den endgültigen Namen nachreicht. Stürzt Mindfrei vorher ab, steht sie mit
/// `text` im Protokoll.
pub(crate) fn begin_action(kind: Kind, text: &str) {
    with(|l| {
        let Some(l) = l else { return };
        l.flush_repeat();
        l.release();
        l.action += 1;
        l.open = true;
        l.tally = Tally::default();
        l.said.clear();
        l.before.clear();
        let first = l.entry(Level::Info, kind, scrub(text));
        l.waiting = Some((first, Vec::new()));
        l.draft();
    });
}

/// Jetzt steht fest, was es war: Die Handlung und alles, was sie bis hierher ausgelöst hat, kommt
/// ins Protokoll.
pub(crate) fn name_action(kind: Kind, text: &str) {
    with(|l| {
        let Some(l) = l else { return };
        if let Some((first, _)) = &mut l.waiting {
            (first.kind, first.text) = (kind, scrub(text));
        }
        l.release();
    });
}

pub(crate) fn tally() -> Tally {
    with(|l| l.as_ref().map(|l| l.tally)).flatten().unwrap_or_default()
}

/// Spätere Zeilen gehören nicht mehr zur letzten Handlung.
pub(crate) fn end_action() {
    with(|l| {
        if let Some(l) = l {
            l.flush_repeat();
            l.open = false;
            l.before.clear();
            l.draft();
        }
    });
}

// ---------- Lesen ----------

/// Zeilen ab der Nummer `after`.
pub(crate) fn entries(after: u64) -> Vec<Arc<Entry>> {
    with(|l| l.as_ref().map(|l| l.ring.iter().skip_while(|e| e.seq <= after).cloned().collect())).flatten().unwrap_or_default()
}

pub(crate) fn last_seq() -> u64 {
    with(|l| l.as_ref().map(|l| l.seq)).flatten().unwrap_or_default()
}

/// Die Logdatei, in die gerade geschrieben wird.
pub(crate) fn path() -> Option<PathBuf> {
    with(|l| l.as_ref().and_then(|l| l.out.path.clone())).flatten()
}

/// Warum die Logdatei nicht geschrieben werden kann.
pub(crate) fn trouble() -> Option<String> {
    with(|l| l.as_ref().and_then(|l| l.out.trouble.clone())).flatten()
}
