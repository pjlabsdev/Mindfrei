//! Eigene Vorlagen: Mindmaps im Datenordner unter `Vorlagen`, die unter „Neu“ stehen.

use crate::engine::{always, cmd, str_param, CommandSpec, Result, Session};
use crate::model::Map;
use serde_json::{json, Value as Json};
use std::path::{Path, PathBuf};

static DIR: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

/// Ordner festlegen; er gilt vor `MINDFREI_TEMPLATES`, damit Tests nie den des Benutzers anfassen.
pub fn set_dir(p: PathBuf) {
    let _ = DIR.set(p);
}

pub fn dir() -> Option<PathBuf> {
    DIR.get().cloned().or_else(|| std::env::var_os("MINDFREI_TEMPLATES").map(PathBuf::from)).or_else(|| crate::sheet::data_base().map(|b| b.join("Vorlagen")))
}

/// Eine eigene Vorlage: der Dateiname ist ihr Name.
#[derive(Clone, Debug, PartialEq)]
pub struct Own {
    pub name: String,
    pub path: PathBuf,
}

/// Alle eigenen Vorlagen, nach Namen sortiert.
pub fn list_in(dir: &Path) -> Vec<Own> {
    let Ok(rd) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut out: Vec<Own> = rd
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file() && p.extension().is_some_and(|e| e.eq_ignore_ascii_case("mm")))
        .filter_map(|p| Some(Own { name: p.file_stem()?.to_str().filter(|n| !n.starts_with('.'))?.to_string(), path: p }))
        .collect();
    out.sort_by_cached_key(|t| crate::sorting::key(&t.name));
    out
}

pub fn list() -> Vec<Own> {
    dir().map(|d| list_in(&d)).unwrap_or_default()
}

fn find(dir: &Path, name: &str) -> Result<Own> {
    list_in(dir).into_iter().find(|t| t.name.to_lowercase() == name.trim().to_lowercase()).ok_or_else(|| format!("die eigene Vorlage „{}“ gibt es nicht (siehe inspect.templates)", name.trim()))
}

pub fn load(dir: &Path, name: &str) -> Result<Map> {
    let t = find(dir, name)?;
    let text = crate::disk::read_text(&t.path).map_err(|e| crate::disk::failed(&t.path, &e))?;
    crate::mm::parse(&text).map_err(|e| e.0)
}

/// Name, der auf jedem System als Dateiname taugt.
fn file_name(name: &str) -> String {
    let t: String = crate::model::clean_text(name).chars().map(|c| if c.is_control() || r#"/\:*?"<>|"#.contains(c) { '-' } else { c }).take(60).collect();
    t.trim_matches(|c: char| c == '.' || c.is_whitespace()).to_string()
}

/// Speichert die Map als Vorlage und gibt ihren Namen zurück.
pub fn save(dir: &Path, name: &str, m: &Map, overwrite: bool) -> Result<String> {
    let name = file_name(name);
    if name.is_empty() {
        return Err("Name der Vorlage fehlt".into());
    }
    let old = find(dir, &name).ok();
    if old.is_some() && !overwrite {
        return Err(format!("die Vorlage „{name}“ gibt es schon – mit `overwrite: true` ersetzen"));
    }
    // ein Kennwort und offene Änderungen gehören zum Dokument, nicht zur Vorlage
    let mut m = m.settled(crate::track::Verdict::Accept);
    crate::props::put(&mut m, crate::props::P_MODIFY, None);
    std::fs::create_dir_all(dir).map_err(|e| crate::disk::failed(dir, &e))?;
    let path = old.map_or_else(|| dir.join(format!("{name}.mm")), |o| o.path);
    crate::disk::replace(&path, crate::mm::write(&m).as_bytes()).map_err(|e| crate::disk::failed(&path, &e))?;
    Ok(name)
}

fn folder() -> Result<PathBuf> {
    dir().ok_or_else(|| "der Datenordner ist nicht bekannt".into())
}

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(query "template.save", "Als Vorlage speichern", ["Datei"], None, "{name?: string, overwrite?: bool} – die Mindmap mit Inhalt und Aussehen als eigene Vorlage unter „Neu“ ablegen; öffnen mit file.new {own: name}; ohne name fragt die Oberfläche", always, |s: &mut Session, p: &Json| {
            let Some(name) = str_param(p, "name") else {
                s.ui_requests.push(crate::engine::UiRequest::Dialog("template"));
                return Ok(json!({}));
            };
            let name = save(&folder()?, name, &s.map, p.get("overwrite").and_then(Json::as_bool) == Some(true))?;
            Ok(json!({"own": name}))
        }),
        cmd!(query "template.delete", "Eigene Vorlage löschen", [], None, "{name: string} – löscht eine eigene Vorlage endgültig", always, |_, p| {
            let t = find(&folder()?, str_param(p, "name").ok_or("`name` fehlt")?)?;
            std::fs::remove_file(&t.path).map_err(|e| crate::disk::failed(&t.path, &e))?;
            Ok(json!({}))
        }),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_map_becomes_a_template_without_its_password() {
        let dir = std::env::temp_dir().join(format!("mindfrei-vorlagen-{}", std::process::id()));
        let mut m = Map::new("Protokoll");
        m.add_child(0, "Teilnehmer");
        crate::props::put(&mut m, crate::props::P_MODIFY, Some("a$b"));
        assert!(list_in(&dir).is_empty());
        assert_eq!(save(&dir, " Woche: 1/2. ", &m, false).unwrap(), "Woche- 1-2");
        assert!(save(&dir, "woche- 1-2", &m, false).is_err(), "nicht still ersetzen");
        save(&dir, "woche- 1-2", &m, true).unwrap();
        assert_eq!(list_in(&dir).len(), 1);
        let back = load(&dir, "Woche- 1-2").unwrap();
        assert!(back.count() == 2 && !crate::props::is_guarded(&back));
        assert!(save(&dir, "..", &m, false).is_err() && load(&dir, "../x").is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
