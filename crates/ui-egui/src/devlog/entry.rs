//! Eine Zeile des Protokolls: Stufe, Art, Nummer der Handlung und Text.

use crate::i18n::tr;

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
    Drag,
    Scroll,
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
    /// wie lange etwas gedauert hat
    Time,
    /// was Mindfrei von selbst tut, ohne Klick oder Taste
    Background,
}

impl Kind {
    /// Deutscher Name (wird übersetzt).
    pub(crate) fn name(self) -> &'static str {
        match self {
            Kind::Program => "Programm",
            Kind::Click => "Klick",
            Kind::Drag => "Ziehen",
            Kind::Scroll => "Scrollen",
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
            Kind::Time => "Dauer",
            Kind::Background => "Hintergrund",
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
    /// Stelle im Quelltext, von der ein Fehler oder eine Absage kommt
    pub(crate) at: Option<Place>,
}

pub(crate) type Place = &'static std::panic::Location<'static>;

impl Entry {
    /// Uhrzeit ohne Datum und Zeitzone
    pub(crate) fn clock(&self) -> &str {
        self.time.get(11..23).unwrap_or(&self.time)
    }

    pub(crate) fn line(&self) -> String {
        let action = self.action.map_or("-".into(), |n| format!("#{n}"));
        let at = self.at.map_or(String::new(), |l| format!(" [{}:{}]", l.file().replace('\\', "/"), l.line()));
        format!("{} {:<5} {action:<5} {:<15} {}{at}", self.time, self.level.name(), tr(self.kind.name()), self.text)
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
