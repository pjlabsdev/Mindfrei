//! Befehl zum Zusammenführen zweier Fassungen.

use super::{siblings, Sign};
use crate::engine::{always, cmd, str_param, CommandSpec};
use serde_json::json;

pub fn specs() -> Vec<CommandSpec> {
    vec![cmd!(query "file.mergeVersions", "Fassungen zusammenführen", ["Datei"], None, "{path?: andere Fassung derselben Mindmap, z. B. eine Konfliktkopie aus einem Cloud-Ordner; ohne Angabe die eigene Datei, wenn sie inzwischen jemand geändert hat} – übernimmt fremde Änderungen in die offene Map; haben beide dasselbe geändert, gilt die neuere Fassung, die andere steht als nachverfolgte Änderung daneben (inspect.changes, track.accept, track.reject). Gespeichert wird erst mit file.save", always, |s, p| {
        let r = match str_param(p, "path") {
            Some(path) => s.merge_file(std::path::Path::new(path))?,
            None => s.merge_from_disk()?,
        };
        Ok(r.told())
    }), cmd!(query "inspect.nearby", "Konfliktkopien und Mitarbeitende", ["Datei"], None, "{} – was neben der eigenen Datei liegt: copies (Konfliktkopien mit Änderungen, die hier fehlen; übernehmen mit file.mergeVersions und `path`), open (Namen der anderen, die sie gerade offen haben)", always, |s, _| {
        let path = s.path.clone().ok_or("die Map ist noch nicht gespeichert")?;
        let copies: Vec<String> = siblings(&path).into_iter().filter(|c| s.has_news(c)).map(|c| c.display().to_string()).collect();
        Ok(json!({"copies": copies, "open": Sign::others(&path, None)}))
    })]
}
