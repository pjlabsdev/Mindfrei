//! Bilddateien, die im Finder, im Explorer oder im Dateimanager kopiert wurden: Eingefügt werden die Bilder,
//! nicht ihre Dateinamen.

use super::*;
use mindfrei_core::model::composed;
use std::path::{Path, PathBuf};

/// Merkt sich zwischen den Bildern, ob auf eine Taste zum Einfügen schon etwas kam.
#[derive(Default)]
pub(in crate::app) struct Keys {
    heard: bool,
    /// bis dahin zählt kein Loslassen: Gedrückt wurde womöglich in einem anderen Fenster
    ignore_until: f64,
}

impl Keys {
    /// Wurde Einfügen gedrückt, ohne dass etwas kam? egui behält die Taste für sich und meldet nur Text und
    /// Bilder. Liegen im Explorer kopierte Dateien bereit, bleibt nur das Loslassen einer Taste, deren
    /// Drücken niemand gesehen hat.
    pub(in crate::app) fn swallowed(&mut self, ctx: &egui::Context) -> bool {
        use egui::{Event, Key};
        ctx.input(|i| {
            let mut found = false;
            for e in &i.events {
                match e {
                    Event::Paste(_) | Event::PasteImage(_) | Event::Key { key: Key::V | Key::Insert, pressed: true, .. } => self.heard = true,
                    Event::Key { key: Key::V | Key::Insert, pressed: false, .. } => found |= !std::mem::take(&mut self.heard) && i.time >= self.ignore_until,
                    Event::WindowFocused(_) => self.ignore_until = i.time + 0.5,
                    _ => {}
                }
            }
            found
        })
    }
}

/// Die kopierten Bilddateien, wenn nichts anderes in der Zwischenablage liegt: keine anderen Dateien und
/// kein Text außer ihren Namen.
pub(super) fn pictures(text: Option<&str>) -> Option<Vec<PathBuf>> {
    let files = match (copied(), text) {
        (Some(files), _) => files,
        // unter Wayland gibt es nur den Text: die Adressen oder Pfade der Dateien
        (None, Some(t)) => listed(t)?,
        (None, None) => return None,
    };
    let all = !files.is_empty() && files.iter().all(|f| mindfrei_core::more::is_image(f));
    (all && text.is_none_or(|t| only_names(t, &files))).then_some(files)
}

/// Dateien, die der Text Zeile für Zeile mit vollem Pfad nennt und die es gibt.
fn listed(text: &str) -> Option<Vec<PathBuf>> {
    let lines = || text.lines().map(str::trim).filter(|l| !l.is_empty());
    let files: Vec<PathBuf> = lines().map_while(path_of).filter(|p| p.is_absolute() && p.is_file()).collect();
    (files.len() == lines().count()).then_some(files)
}

fn path_of(line: &str) -> Option<PathBuf> {
    if line.starts_with("file:") { mindfrei_core::links::uri_list(line).pop() } else { Some(line.into()) }
}

/// Nennt der Text nur diese Dateien, mit Pfad, Name oder Name ohne Endung (der Finder kann sie ausblenden)?
/// Bei mehreren Dateien gibt der Mac nur den Namen der ersten heraus.
fn only_names(text: &str, files: &[PathBuf]) -> bool {
    let lines: Vec<&str> = text.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    let names = |line: &str, f: &Path| {
        // der Mac schreibt Umlaute in Pfaden als zwei Zeichen
        let same = |part: Option<&std::ffi::OsStr>| part.is_some_and(|p| composed(p.to_string_lossy().trim()) == composed(line));
        same(f.file_name()) || same(f.file_stem()) || path_of(line).is_some_and(|p| p == f)
    };
    matches!(lines.len(), n if n == 1 || n == files.len()) && lines.iter().all(|l| files.iter().any(|f| names(l, f)))
}

/// Dateien in der Zwischenablage des Systems; `None`: Sie lässt sich danach nicht fragen.
fn copied() -> Option<Vec<PathBuf>> {
    #[cfg(test)]
    return COPIED.with(|c| c.borrow().clone());
    #[cfg(all(not(test), not(target_arch = "wasm32")))]
    {
        if cfg!(target_os = "linux") && windows::on_wayland() {
            return None;
        }
        Some(rich::board(|b| b.get().file_list()).unwrap_or_default())
    }
    #[cfg(all(not(test), target_arch = "wasm32"))]
    Some(Vec::new())
}

#[cfg(test)]
thread_local! {
    static COPIED: std::cell::RefCell<Option<Vec<PathBuf>>> = const { std::cell::RefCell::new(Some(Vec::new())) };
}

/// Tests legen hier Dateien ab; `None` ist ein System, das sie nicht nennt.
#[cfg(test)]
pub(in crate::app) fn set_copied(files: Option<Vec<PathBuf>>) {
    COPIED.with(|c| *c.borrow_mut() = files);
}

impl Mindfrei {
    /// Ein Bild kommt wie ein Bildschirmfoto an das ausgewählte Thema, mehrere bekommen je einen Unterpunkt.
    pub(super) fn paste_pictures(&mut self, files: &[PathBuf]) {
        self.commit_edit();
        match files {
            [one] => self.insert_image(Ok(one.to_string_lossy().into_owned())),
            _ => self.add_files(self.s.sel, files),
        }
    }
}
