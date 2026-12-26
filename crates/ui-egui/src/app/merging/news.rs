//! „Änderungen anderer“: was seit dem letzten Öffnen und während der Arbeit von anderen kam.

use super::*;
use crate::engine::Session;
use crate::i18n::{tr, trf};
use mindfrei_core::compare::{compare, Change};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// So viele Einträge bleiben in der Liste, die jüngsten zuerst.
const MOST: usize = 50;
/// So lange merkt sich Mindfrei, wie jemand eine Mindmap zuletzt gesehen hat.
const REMEMBERED: Duration = Duration::from_secs(180 * 24 * 3600);

/// Was auf einmal hereinkam.
#[derive(Clone)]
pub(in crate::app) struct Story {
    /// „Anna, 14:05“
    pub title: String,
    pub changes: Vec<Change>,
}

#[derive(Clone, Default)]
pub(in crate::app) struct News {
    pub list: Vec<Story>,
    /// Änderungen, seit die Liste zuletzt offen war
    pub unseen: usize,
}

impl Mindfrei {
    /// Hält fest, was `who` gegenüber `before` geändert hat.
    pub(in crate::app) fn note_news(&mut self, who: &str, before: &crate::model::Map) {
        let who = match known(who) {
            "" => tr("Jemand"),
            who => who,
        };
        let now = mindfrei_core::comments::now();
        self.add_story(format!("{who}, {}", now.rsplit(' ').next().unwrap_or_default()), before);
    }

    fn add_story(&mut self, title: String, before: &crate::model::Map) -> usize {
        let changes = compare(before, &self.s.map);
        let n = changes.len();
        if n > 0 {
            self.news.unseen += n;
            self.news.list.insert(0, Story { title, changes });
            self.news.list.truncate(MOST);
        }
        n
    }

    /// Die Datei hat sich geändert, seit diese Mindmap hier zuletzt offen war. `seen`: der damalige Inhalt.
    pub(super) fn welcome_back(&mut self, ctx: &egui::Context, seen: &[u8]) {
        let who = known(self.s.last_author()).to_string();
        // selbst an einem anderen Rechner gespeichert: das ist nichts Neues
        if !who.is_empty() && who == self.comment_author() {
            return;
        }
        let Ok(old) = Session::from_bytes(seen, self.s.password.as_deref()) else { return };
        let title = if who.is_empty() { tr("Seit dem letzten Öffnen").to_string() } else { trf("Seit dem letzten Öffnen, zuletzt von {}", &[&who]) };
        let n = self.add_story(title, &old.map);
        if n == 0 {
            return;
        }
        self.status = match n {
            1 => tr("Seit dem letzten Öffnen: 1 Änderung").to_string(),
            _ => trf("Seit dem letzten Öffnen: {} Änderungen", &[&n]),
        };
        let page = self.s.map.page_index;
        let nodes = self.news.list[0].changes.iter().filter(|c| c.page == page).map(|c| c.id).collect();
        self.show_fresh(ctx, nodes, &who);
    }
}

/// Name, unter dem andere jemanden kennen. „Ich“ steht in jeder Sprache für jemanden, der keinen
/// eingetragen hat: Bei den anderen hieße es sonst „Ich hat 2 Punkte geändert“.
pub(super) fn known(name: &str) -> &str {
    let me = |l: &crate::i18n::Lang| l.text("Ich") == Some(name);
    if name == "Ich" || crate::i18n::languages().iter().any(me) { "" } else { name }
}

/// Kennzeichen dieses Rechners für die Zeichen „hat die Mindmap offen“: eine Zufallszahl, kein Name.
pub(super) fn place() -> String {
    let Some(file) = folder().map(|d| d.join("Rechner.txt")) else { return String::new() };
    if let Some(t) = std::fs::read_to_string(&file).ok().filter(|t| !t.trim().is_empty()) {
        return t;
    }
    let new = format!("{:?}{}", SystemTime::now(), std::process::id());
    let new = format!("{:016x}", Session::print(new.as_bytes()));
    let _ = file.parent().map(std::fs::create_dir_all);
    let _ = std::fs::write(&file, &new);
    new
}

/// Ordner für das, was sich Mindfrei zu gemeinsamen Mindmaps merkt.
pub(super) fn folder() -> Option<PathBuf> {
    // Tests rühren den Datenordner des Benutzers nicht an
    if cfg!(test) {
        return Some(std::env::temp_dir().join(format!("mindfrei-gesehen-{}", std::process::id())));
    }
    extras::data_dir().map(|d| d.join("Gemeinsam"))
}

/// Hier liegt, wie die Mindmap zuletzt aussah. Geschützte Dateien bleiben darin verschlüsselt.
fn seen_file(path: &Path) -> Option<PathBuf> {
    let full = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    folder().map(|d| d.join(format!("{:016x}.mm", Session::print(full.to_string_lossy().as_bytes()))))
}

pub(super) fn last_seen(path: &Path) -> Option<Vec<u8>> {
    std::fs::read(seen_file(path)?).ok()
}

/// Merkt sich den Inhalt der Datei, wenn das Fenster ihn kennt (`print`). `false`: Sie ist schon wieder anders.
pub(super) fn remember(path: &Path, print: u64) -> bool {
    let Some((file, data)) = seen_file(path).zip(mindfrei_core::disk::read(path).ok()) else { return false };
    if Session::print(&data) != print {
        return false;
    }
    if let Some(dir) = file.parent().filter(|_| !file.exists()) {
        let _ = std::fs::create_dir_all(dir);
        tidy(dir);
    }
    // geht es nicht, fehlt beim nächsten Öffnen nur die Übersicht
    let _ = mindfrei_core::disk::replace(&file, &data);
    true
}

/// Räumt weg, was lange niemand geöffnet hat.
fn tidy(dir: &Path) {
    let old = |p: &PathBuf| std::fs::metadata(p).and_then(|m| m.modified()).ok().and_then(|t| SystemTime::now().duration_since(t).ok()).is_some_and(|a| a > REMEMBERED);
    let all = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path());
    all.filter(|p| p.extension().is_some_and(|e| e == "mm") && old(p)).for_each(|p| _ = std::fs::remove_file(p));
}
