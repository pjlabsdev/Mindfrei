//! Befehl zum Zusammenführen zweier Fassungen.

use crate::engine::{always, cmd, str_param, CommandSpec};

pub fn specs() -> Vec<CommandSpec> {
    vec![cmd!(query "file.mergeVersions", "Fassungen zusammenführen", ["Datei"], None, "{path?: andere Fassung derselben Mindmap, z. B. eine Konfliktkopie aus einem Cloud-Ordner; ohne Angabe die eigene Datei, wenn sie inzwischen jemand geändert hat} – übernimmt fremde Änderungen in die offene Map; haben beide dasselbe geändert, gilt die neuere Fassung, die andere steht als nachverfolgte Änderung daneben (inspect.changes, track.accept, track.reject). Gespeichert wird erst mit file.save", always, |s, p| {
        let r = match str_param(p, "path") {
            Some(path) => s.merge_file(std::path::Path::new(path))?,
            None => s.merge_from_disk()?,
        };
        Ok(r.told())
    })]
}
