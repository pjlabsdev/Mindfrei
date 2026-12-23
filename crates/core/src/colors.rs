//! Eigene Farbvorlagen: benannte Farben, die für jede Map zur Verfügung stehen. Sie liegen als
//! `Farben.json` im Datenordner (`[{"name": "Firmenblau", "color": "#1a4f8b"}, …]`), damit App,
//! Kommandozeile und MCP-Server dieselben Farben sehen (Befehle `color.*`).

use crate::engine::{always, str_param, CommandSpec, Result, Session};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value as Json};
use std::path::{Path, PathBuf};

/// Höchstzahl eigener Farben
pub const MAX_COLORS: usize = 200;
/// Höchstlänge eines Namens
pub const MAX_NAME: usize = 60;
const MAX_FILE: u64 = 256 * 1024;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedColor {
    pub name: String,
    /// `#rrggbb`
    pub color: String,
}

static FILE: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

/// Datei der eigenen Farben festlegen; sie gilt vor `MINDFREI_FARBEN`, damit Tests nie die
/// Farben des Benutzers anfassen.
pub fn set_file(p: PathBuf) {
    let _ = FILE.set(p);
}

/// Datei der eigenen Farben: die festgelegte, sonst `MINDFREI_FARBEN`, sonst im
/// plattformüblichen Datenordner (neben den Normblättern).
pub fn file() -> Option<PathBuf> {
    if let Some(f) = FILE.get() {
        return Some(f.clone());
    }
    if let Some(f) = std::env::var_os("MINDFREI_FARBEN") {
        return Some(PathBuf::from(f));
    }
    crate::sheet::data_base().map(|b| b.join("Farben.json"))
}

/// Nur `#rrggbb` (klein geschrieben): „Keine Farbe“ ist keine Vorlage.
fn norm(color: &str) -> Result<String> {
    let c = color.trim();
    let digits = c.strip_prefix('#').unwrap_or(c);
    if digits.len() != 6 || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("Farbe als #rrggbb".into());
    }
    Ok(format!("#{}", digits.to_ascii_lowercase()))
}

fn clean_name(name: &str) -> Result<String> {
    let n: String = name.chars().filter(|c| !c.is_control()).take(MAX_NAME).collect();
    let n = n.trim().to_string();
    if n.is_empty() {
        return Err("Name der Farbe fehlt".into());
    }
    Ok(n)
}

fn same(a: &str, b: &str) -> bool {
    a.trim().to_lowercase() == b.trim().to_lowercase()
}

/// Liest die eigenen Farben; gibt es die Datei noch nicht, ist die Liste leer. Ungültige
/// Einträge werden übergangen.
pub fn load(file: &Path) -> Result<Vec<SavedColor>> {
    let meta = match std::fs::metadata(file) {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(format!("{}: {e}", file.display())),
    };
    if meta.len() > MAX_FILE {
        return Err(format!("{}: Datei zu groß", file.display()));
    }
    let text = std::fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))?;
    let list: Vec<SavedColor> = serde_json::from_str(&text).map_err(|e| format!("{}: kein gültiges JSON ({e})", file.display()))?;
    let mut out: Vec<SavedColor> = Vec::new();
    for c in list {
        let (Ok(name), Ok(color)) = (clean_name(&c.name), norm(&c.color)) else { continue };
        if out.len() < MAX_COLORS && !out.iter().any(|o| same(&o.name, &name)) {
            out.push(SavedColor { name, color });
        }
    }
    Ok(out)
}

/// Schreibt über eine Nebendatei, damit ein Abbruch die alte Liste nicht zerstört.
pub(crate) fn store<T: Serialize>(file: &Path, list: &[T]) -> Result<()> {
    if let Some(d) = file.parent() {
        std::fs::create_dir_all(d).map_err(|e| format!("{}: {e}", d.display()))?;
    }
    let text = serde_json::to_string_pretty(list).map_err(|e| e.to_string())?;
    let tmp = file.with_extension(format!("{}.tmp", std::process::id()));
    std::fs::write(&tmp, text + "\n").map_err(|e| format!("{}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, file).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        format!("{}: {e}", file.display())
    })
}

/// Speichert eine Farbe unter einem Namen. Gibt es den Namen schon, ändert nur `replace` ihn.
pub fn save(file: &Path, name: &str, color: &str, replace: bool) -> Result<SavedColor> {
    let c = SavedColor { name: clean_name(name)?, color: norm(color)? };
    let mut list = load(file)?;
    match list.iter().position(|o| same(&o.name, &c.name)) {
        Some(i) if replace => list[i] = c.clone(),
        Some(_) => return Err(format!("Farbe „{}“ gibt es schon", c.name)),
        None if list.len() >= MAX_COLORS => return Err(format!("höchstens {MAX_COLORS} eigene Farben")),
        None => list.push(c.clone()),
    }
    store(file, &list)?;
    Ok(c)
}

pub fn rename(file: &Path, name: &str, to: &str) -> Result<SavedColor> {
    let to = clean_name(to)?;
    let mut list = load(file)?;
    let i = list.iter().position(|o| same(&o.name, name)).ok_or_else(|| format!("Farbe „{}“ nicht gefunden", name.trim()))?;
    if list.iter().enumerate().any(|(j, o)| j != i && same(&o.name, &to)) {
        return Err(format!("Farbe „{to}“ gibt es schon"));
    }
    list[i].name = to;
    store(file, &list)?;
    Ok(list.swap_remove(i))
}

pub fn delete(file: &Path, name: &str) -> Result<()> {
    let mut list = load(file)?;
    let n = list.len();
    list.retain(|o| !same(&o.name, name));
    if list.len() == n {
        return Err(format!("Farbe „{}“ nicht gefunden", name.trim()));
    }
    store(file, &list)
}

fn path() -> Result<PathBuf> {
    file().ok_or_else(|| "kein Ordner für eigene Farben (MINDFREI_FARBEN setzen)".to_string())
}

fn need<'a>(p: &'a Json, key: &str) -> Result<&'a str> {
    str_param(p, key).ok_or_else(|| format!("`{key}` fehlt"))
}

fn spec(id: &'static str, label: &'static str, params: &'static str, run: fn(&mut Session, &Json) -> Result<Json>) -> CommandSpec {
    CommandSpec { id, label, menu: &[], shortcut: None, params, enabled: always, undoable: false, run }
}

pub fn specs() -> Vec<CommandSpec> {
    vec![
        spec("color.list", "Eigene Farben auflisten", "{} – gespeicherte Farbvorlagen: [{name, color: \"#rrggbb\"}]", |_, _| Ok(json!(load(&path()?)?))),
        spec("color.save", "Eigene Farbe speichern", "{name: string, color: \"#rrggbb\", replace?: bool (vorhandene mit diesem Namen ersetzen)}", |_, p| {
            let replace = p.get("replace").and_then(Json::as_bool).unwrap_or(false);
            Ok(json!(save(&path()?, need(p, "name")?, need(p, "color")?, replace)?))
        }),
        spec("color.rename", "Eigene Farbe umbenennen", "{name: string, to: neuer Name}", |_, p| Ok(json!(rename(&path()?, need(p, "name")?, need(p, "to")?)?))),
        spec("color.delete", "Eigene Farbe löschen", "{name: string}", |_, p| {
            let name = need(p, "name")?;
            delete(&path()?, name)?;
            Ok(json!({"deleted": name}))
        }),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn save_rename_replace_delete() {
        let dir = std::env::temp_dir().join(format!("mindfrei-farben-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let f = dir.join("neu").join("Farben.json");
        assert_eq!(load(&f), Ok(vec![]));
        save(&f, " Firmenblau ", "#1A4F8B", false).unwrap();
        save(&f, "Rot", "c00000", false).unwrap();
        assert_eq!(load(&f).unwrap()[0], SavedColor { name: "Firmenblau".into(), color: "#1a4f8b".into() });
        assert!(save(&f, "firmenblau", "#000000", false).is_err(), "Name schon vergeben");
        save(&f, "Firmenblau", "#000001", true).unwrap();
        assert!(rename(&f, "Rot", "FIRMENBLAU").is_err());
        rename(&f, "Rot", "rot").unwrap();
        delete(&f, "Firmenblau").unwrap();
        assert!(delete(&f, "Firmenblau").is_err());
        assert_eq!(load(&f).unwrap(), vec![SavedColor { name: "rot".into(), color: "#c00000".into() }]);
        for bad in ["none", "#12345", "#+12345", "blau", "#äöü"] {
            assert!(save(&f, "x", bad, false).is_err(), "{bad}");
        }
        assert!(save(&f, "  ", "#ffffff", false).is_err());
        // beschädigte Datei: melden statt überschreiben
        std::fs::write(&f, "{kaputt").unwrap();
        assert!(save(&f, "Neu", "#ffffff", false).is_err());
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "{kaputt");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
