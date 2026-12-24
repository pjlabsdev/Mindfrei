//! Logdateien des Entwicklermodus: wo sie liegen, und wie Befehl und MCP darin lesen. Geschrieben
//! werden sie von der Oberfläche.

use crate::engine::Result;
use serde_json::{json, Value as Json};
use std::path::{Path, PathBuf};

/// Unterordner im Datenordner
pub const FOLDER: &str = "Protokolle";
pub const PREFIX: &str = "Mindfrei_";
/// Grund, solange es nichts zu lesen gibt
pub const NONE: &str = "es gibt noch kein Protokoll (Datei › Einstellungen › Entwickler)";
const LEVELS: [&str; 4] = ["ERROR", "WARN", "INFO", "DEBUG"];

pub fn folder() -> Option<PathBuf> {
    crate::portable::app_data_dir().map(|d| d.join(FOLDER))
}

/// Logdateien im Ordner, älteste zuerst; fremde Dateien zählen nicht.
pub fn list(dir: &Path) -> Vec<(std::time::SystemTime, PathBuf, u64)> {
    let mut list: Vec<_> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| {
            let n = e.file_name().to_string_lossy().into_owned();
            n.starts_with(PREFIX) && n.ends_with(".log")
        })
        .filter_map(|e| {
            // Windows trägt Größe und Zeit einer offenen Datei erst spät in den Ordner ein: die Datei fragen
            let m = std::fs::metadata(e.path()).ok().filter(|m| m.is_file())?;
            Some((m.modified().ok()?, e.path(), m.len()))
        })
        .collect();
    // in derselben Sekunde: „…_2“ vor „…_10“
    list.sort_by_cached_key(|(time, path, _)| (*time, path.as_os_str().len(), path.clone()));
    list
}

fn name(p: &Path) -> String {
    p.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

/// Zeilen aus einer Logdatei in `dir` (ohne `file` der neuesten), gefiltert nach `level`, `action`
/// und `query`; höchstens die letzten `limit`.
pub fn read(dir: &Path, p: &Json) -> Result<Json> {
    let logs = list(dir);
    let text = |k: &str| p.get(k).and_then(Json::as_str).map(str::trim).filter(|s| !s.is_empty());
    // nur Namen aus der Liste: nie eine Datei außerhalb des Ordners
    let path = match text("file") {
        Some(f) => &logs.iter().find(|l| name(&l.1) == f).ok_or_else(|| format!("keine Logdatei „{f}“"))?.1,
        None => &logs.last().ok_or(NONE)?.1,
    };
    let level = match text("level") {
        None => LEVELS.len(),
        Some(l) => 1 + LEVELS.iter().position(|x| x.eq_ignore_ascii_case(l)).ok_or("level: error, warn, info oder debug")?,
    };
    let action = p.get("action").and_then(Json::as_u64).map(|n| format!("#{n}"));
    let query = text("query").map(str::to_lowercase);
    let limit = p.get("limit").and_then(Json::as_u64).unwrap_or(200).clamp(1, 5000) as usize;
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let all = String::from_utf8_lossy(&bytes);
    let fits = |line: &&str| {
        let mut words = line.split_whitespace().skip(1);
        let (lv, act) = (words.next().unwrap_or_default(), words.next().unwrap_or_default());
        LEVELS[..level].contains(&lv) && action.as_ref().is_none_or(|a| a == act) && query.as_ref().is_none_or(|q| line.to_lowercase().contains(q.as_str()))
    };
    let found: Vec<&str> = all.lines().filter(fits).collect();
    Ok(json!({
        "file": name(path),
        "start": all.lines().next().unwrap_or_default(),
        "matches": found.len(),
        "lines": &found[found.len().saturating_sub(limit)..],
        "files": logs.iter().rev().map(|l| json!({"file": name(&l.1), "bytes": l.2})).collect::<Vec<_>>(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_are_filtered_and_stay_in_the_folder() {
        let d = std::env::temp_dir().join(format!("mindfrei-logs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        assert!(read(&d, &json!({})).unwrap_err().contains("noch kein Protokoll"));
        std::fs::write(d.join("andere.log"), "x").unwrap();
        let text = "t INFO  -     Programm  Protokoll beginnt\nt INFO  #1    Klick  „Fett“\nt WARN  #1    Nicht ausgelöst  gesperrt\nt ERROR #12   Fehler  kaputt\n";
        std::fs::write(d.join("Mindfrei_a.log"), text).unwrap();
        let n = |p: Json| read(&d, &p).unwrap()["matches"].as_u64().unwrap();
        assert_eq!((n(json!({})), n(json!({"level": "warn"})), n(json!({"action": 1})), n(json!({"query": "FETT"}))), (4, 2, 2, 1));
        let r = read(&d, &json!({"limit": 1})).unwrap();
        assert!(r["lines"][0].as_str().unwrap().contains("kaputt") && r["start"].as_str().unwrap().contains("beginnt"));
        assert!(read(&d, &json!({"file": "andere.log"})).is_err() && read(&d, &json!({"file": "../x"})).is_err() && read(&d, &json!({"level": "x"})).is_err());
        let _ = std::fs::remove_dir_all(d);
    }
}
