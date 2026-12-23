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
mod file;
mod mask;
#[cfg(test)]
mod tests;

#[cfg(not(target_arch = "wasm32"))]
pub(crate) use bridge::panicked;
pub(crate) use bridge::install;
pub(crate) use file::{clear_old, folder_size};
pub(crate) use mask::{hidden, params, scrub};

/// Zeilen, die das Fenster „Protokoll“ zeigt; ältere stehen nur noch in der Datei.
const KEEP: usize = 5000;
/// Zeilen, die ein Absturzbericht mitbekommt.
const TRAIL: usize = 40;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(crate) enum Level {
    Error,
    Warn,
    Info,
    Debug,
}

impl Level {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Level::Error => "ERROR",
            Level::Warn => "WARN",
            Level::Info => "INFO",
            Level::Debug => "DEBUG",
        }
    }
}

/// Worum es in einer Zeile geht.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Kind {
    Program,
    Click,
    Key,
    Command,
    Effect,
    /// etwas wurde verlangt, aber nicht ausgelöst
    Blocked,
    Message,
    Error,
    Window,
    System,
    /// Zustand der App, bevor eine Handlung etwas ändert
    State,
    Mark,
}

impl Kind {
    /// Deutscher Name (wird übersetzt).
    pub(crate) fn name(self) -> &'static str {
        match self {
            Kind::Program => "Programm",
            Kind::Click => "Klick",
            Kind::Key => "Taste",
            Kind::Command => "Befehl",
            Kind::Effect => "Ausgelöst",
            Kind::Blocked => "Nicht ausgelöst",
            Kind::Message => "Meldung",
            Kind::Error => "Fehler",
            Kind::Window => "Dateifenster",
            Kind::System => "System",
            Kind::State => "Zustand",
            Kind::Mark => "Markierung",
        }
    }
}

/// Eine Zeile des Protokolls.
#[derive(Clone, Debug)]
pub(crate) struct Entry {
    /// laufende Nummer, für das Fenster
    pub(crate) seq: u64,
    /// `2026-12-23T21:27:03.123+01:00`
    pub(crate) time: String,
    pub(crate) level: Level,
    pub(crate) kind: Kind,
    /// Nummer der Handlung, zu der die Zeile gehört
    pub(crate) action: Option<u64>,
    pub(crate) text: String,
}

impl Entry {
    /// Uhrzeit ohne Datum und Zeitzone
    pub(crate) fn clock(&self) -> &str {
        self.time.get(11..23).unwrap_or(&self.time)
    }

    pub(crate) fn line(&self) -> String {
        let action = self.action.map_or("-".into(), |n| format!("#{n}"));
        format!("{} {:<5} {action:<5} {:<15} {}", self.time, self.level.name(), tr(self.kind.name()), self.text)
    }
}

/// Was in einer Handlung bisher zusammenkam.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub(crate) struct Tally {
    /// Befehle, die etwas geändert oder ausgeführt haben
    pub(crate) done: usize,
    /// Meldungen an den Benutzer: Gründe, warum etwas nicht ging, und Fehler
    pub(crate) told: usize,
}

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
    /// Zeilen, die auf den Namen der gedrückten Schaltfläche warten: er steht erst am Ende des Bilds fest
    waiting: Option<Vec<Entry>>,
    /// gleichartige Zeilen hintereinander (gezogener Regler): Kennung und Zahl der weggelassenen
    repeat: Option<(String, usize)>,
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
    let system = format!("{} {}", std::env::consts::OS, std::env::consts::ARCH);
    write(Level::Info, Kind::Program, trf("Protokoll beginnt: Mindfrei {}, {}, Sprache {}, Prozess {}", &[&mindfrei_core::build::full(), &system, &crate::i18n::current().code, &std::process::id()]));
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
    finish_click(None);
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
/// kommen nicht in die Datei.
pub(crate) fn add(level: Level, kind: Kind, text: impl Into<String>) {
    if wanted(level) {
        write(level, kind, text.into());
    }
}

/// Wie [`add`], aber gleiche Zeilen (`key`) hintereinander werden zusammengefasst.
pub(crate) fn add_repeating(level: Level, kind: Kind, key: &str, text: impl FnOnce() -> String) {
    if !wanted(level) {
        return;
    }
    let again = with(|l| match l.as_mut().and_then(|l| l.repeat.as_mut()) {
        Some((k, n)) if k == key => {
            *n += 1;
            true
        }
        _ => false,
    });
    if again == Some(false) {
        write(level, kind, text());
        with(|l| {
            if let Some(l) = l {
                l.repeat = Some((key.to_string(), 0));
            }
        });
    }
}

pub(crate) fn error(text: impl Into<String>) {
    add(Level::Error, Kind::Error, text);
}

/// Fehler, die Mindfrei sonst übergeht: Ergebnis weiterreichen und den Grund mitschreiben.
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
    let text = scrub(&text);
    with(|l| {
        let Some(l) = l else { return };
        l.flush_repeat();
        match kind {
            Kind::Command | Kind::Effect | Kind::Window if level >= Level::Info => l.tally.done += 1,
            Kind::Blocked | Kind::Error | Kind::Message => {
                l.tally.told += 1;
                if l.said_before(level, &text) {
                    return;
                }
                if l.open {
                    l.said.push((level, text.clone()));
                }
            }
            _ => {}
        }
        l.push(level, kind, text);
    });
}

impl Log {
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

    fn push(&mut self, level: Level, kind: Kind, text: String) {
        let e = Entry { seq: 0, time: now(), level, kind, action: self.open.then_some(self.action), text };
        match &mut self.waiting {
            Some(w) => w.push(e),
            None => self.commit(e),
        }
    }

    fn commit(&mut self, mut e: Entry) {
        self.seq += 1;
        e.seq = self.seq;
        self.out.line(&e.line());
        if self.ring.len() >= KEEP {
            self.ring.pop_front();
        }
        self.ring.push_back(Arc::new(e));
    }

    fn flush_repeat(&mut self) {
        if let Some((_, n)) = self.repeat.take().filter(|r| r.1 > 0) {
            self.push(Level::Debug, Kind::Command, trf("noch {} gleichartige", &[&n]));
        }
    }

    fn release(&mut self, first: Option<Entry>) {
        let rest = self.waiting.take().unwrap_or_default();
        for e in first.into_iter().chain(rest) {
            self.commit(e);
        }
    }
}

// ---------- Handlungen ----------

/// Ein Klick, dessen Name erst am Ende des Bilds feststeht.
#[derive(Clone, Debug)]
pub(crate) struct Click {
    time: String,
    pub(crate) action: u64,
}

/// Beginnt eine Handlung (Klick, Taste): Was jetzt folgt, bekommt ihre Nummer und wartet, bis
/// [`finish_click`] den Namen nachreicht.
pub(crate) fn begin_action() -> Option<Click> {
    if !on() {
        return None;
    }
    with(|l| {
        let l = l.as_mut()?;
        l.flush_repeat();
        l.release(None);
        l.action += 1;
        l.open = true;
        l.tally = Tally::default();
        l.said.clear();
        l.waiting = Some(Vec::new());
        Some(Click { time: now(), action: l.action })
    })
    .flatten()
}

/// Schreibt den Klick (Stufe, Art, Text) vor alles, was er im selben Bild ausgelöst hat.
pub(crate) fn finish_click(click: Option<(Click, Level, Kind, String)>) {
    let wants = click.as_ref().is_some_and(|c| wanted(c.1));
    with(|l| {
        let Some(l) = l else { return };
        let first = click.filter(|_| wants).map(|(c, level, kind, text)| Entry { seq: 0, time: c.time, level, kind, action: Some(c.action), text: scrub(&text) });
        l.release(first);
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
