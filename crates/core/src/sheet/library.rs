//! Bibliothek eigener Normblätter: ein Ordner mit `*.normblatt`-Dateien und `Standard.txt`
//! (Kennung der Vorlage für neue Maps).

use super::*;
use std::path::{Path, PathBuf};

static DIR: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

/// Höchstgröße einer Vorlagendatei
pub const MAX_FILE: u64 = 512 * 1024;

const DEFAULT_FILE: &str = "Standard.txt";

/// Ordner der Bibliothek festlegen (die App nimmt ihren Datenordner).
pub fn set_library_dir(p: PathBuf) {
    let _ = DIR.set(p);
}

/// Ordner der Bibliothek: `MINDFREI_NORMBLATT_DIR`, sonst der festgelegte, sonst der
/// plattformübliche Datenordner (`…/Mindfrei/Normblätter`).
pub fn library_dir() -> Option<PathBuf> {
    if let Some(d) = std::env::var_os("MINDFREI_NORMBLATT_DIR") {
        return Some(PathBuf::from(d));
    }
    if let Some(d) = DIR.get() {
        return Some(d.clone());
    }
    data_base().map(|b| b.join("Normblätter"))
}

/// Datenordner von Mindfrei: bei der portablen Fassung neben dem Programm, sonst der plattformübliche.
pub fn data_base() -> Option<PathBuf> {
    if let Some(d) = crate::portable::data_dir() {
        return Some(d);
    }
    let base = if cfg!(target_os = "macos") {
        std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Library/Application Support"))
    } else if cfg!(windows) {
        std::env::var_os("APPDATA").map(PathBuf::from)
    } else {
        std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
    };
    base.map(|b| b.join("Mindfrei"))
}

/// Liest eine Vorlagendatei.
pub fn read_file(path: &Path) -> Result<SheetTemplate, String> {
    let meta = std::fs::metadata(path).map_err(|e| format!("{}: {e}", path.display()))?;
    if meta.len() > MAX_FILE {
        return Err(format!("{}: Datei zu groß für eine Vorlage", path.display()));
    }
    let text = crate::disk::read_text(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let v: Json = serde_json::from_str(&text).map_err(|e| format!("{}: kein gültiges JSON ({e})", path.display()))?;
    SheetTemplate::from_json(&v).map_err(|e| format!("{}: {e}", path.display()))
}

/// Schreibt eine Vorlage als Datei (lesbar eingerückt).
pub fn write_file(t: &SheetTemplate, path: &Path) -> Result<(), String> {
    let text = serde_json::to_string_pretty(&t.to_json()).map_err(|e| e.to_string())?;
    std::fs::write(path, text + "\n").map_err(|e| format!("{}: {e}", path.display()))
}

/// Eigene Vorlagen im Ordner, nach Namen sortiert; unlesbare Dateien werden übergangen.
pub fn user_templates(dir: &Path) -> Vec<SheetTemplate> {
    let Ok(rd) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut out: Vec<SheetTemplate> = rd
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == EXT))
        .filter_map(|p| {
            let stem = p.file_stem()?.to_str()?.to_string();
            let mut t = read_file(&p).ok()?;
            t.id = format!("{USER_PREFIX}{stem}");
            Some(t)
        })
        .collect();
    out.sort_by_cached_key(|t| crate::sorting::key(&t.name));
    out
}

/// Alle Vorlagen: mitgelieferte, dann eigene.
pub fn all_templates(dir: Option<&Path>) -> Vec<SheetTemplate> {
    let mut v = builtin();
    if let Some(d) = dir {
        v.extend(user_templates(d));
    }
    v
}

/// Vorlage nach Kennung oder Namen (ohne Groß/klein).
pub fn find_template(dir: Option<&Path>, key: &str) -> Option<SheetTemplate> {
    let all = all_templates(dir);
    let k = key.trim();
    all.iter().find(|t| t.id.eq_ignore_ascii_case(k)).or_else(|| all.iter().find(|t| t.name.eq_ignore_ascii_case(k))).cloned()
}

/// Dateiname aus dem Namen: Buchstaben, Ziffern, Leerzeichen, - und _; sonst „-“.
fn file_stem_for(name: &str) -> String {
    let s: String = name.chars().map(|c| if c.is_alphanumeric() || matches!(c, ' ' | '-' | '_') { c } else { '-' }).take(60).collect();
    let s = s.trim().trim_matches('-').trim().to_string();
    if s.is_empty() {
        "Vorlage".into()
    } else {
        s
    }
}

fn user_path(dir: &Path, id: &str) -> Result<PathBuf, String> {
    let stem = id.strip_prefix(USER_PREFIX).ok_or_else(|| format!("„{id}“ ist eine mitgelieferte Vorlage und lässt sich nicht ändern"))?;
    if stem.is_empty() || stem.contains(['/', '\\']) || stem.starts_with('.') {
        return Err(format!("ungültige Kennung „{id}“"));
    }
    let p = dir.join(format!("{stem}.{EXT}"));
    if !p.is_file() {
        return Err(format!("Vorlage „{id}“ nicht gefunden"));
    }
    Ok(p)
}

/// Name, den es in der Bibliothek noch nicht gibt: „Name“, „Name (2)“ …
pub fn unique_name(dir: &Path, name: &str) -> String {
    let taken: Vec<String> = all_templates(Some(dir)).iter().map(|t| t.name.to_lowercase()).collect();
    let base = name.trim();
    if !taken.contains(&base.to_lowercase()) {
        return base.to_string();
    }
    (2..).map(|n| format!("{base} ({n})")).find(|c| !taken.contains(&c.to_lowercase())).unwrap_or_else(|| base.to_string())
}

/// Speichert eine eigene Vorlage. Gibt es schon eine eigene mit diesem Namen, wird sie nur mit
/// `overwrite` ersetzt. Gibt die Kennung zurück.
pub fn save_template(dir: &Path, t: &SheetTemplate, overwrite: bool) -> Result<String, String> {
    if t.name.trim().is_empty() {
        return Err("Name der Vorlage fehlt".into());
    }
    if builtin().iter().any(|b| b.name.eq_ignore_ascii_case(t.name.trim())) {
        return Err(format!("„{}“ heißt schon eine mitgelieferte Vorlage", t.name.trim()));
    }
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let existing = user_templates(dir).into_iter().find(|u| u.name.eq_ignore_ascii_case(t.name.trim()));
    let path = match existing {
        Some(u) if overwrite => user_path(dir, &u.id)?,
        Some(_) => return Err(format!("Vorlage „{}“ gibt es schon", t.name.trim())),
        None => {
            let stem = file_stem_for(&t.name);
            let mut p = dir.join(format!("{stem}.{EXT}"));
            let mut n = 2;
            while p.exists() {
                p = dir.join(format!("{stem} ({n}).{EXT}"));
                n += 1;
            }
            p
        }
    };
    let mut t = t.clone();
    t.builtin = false;
    t.name = t.name.trim().to_string();
    write_file(&t, &path)?;
    Ok(format!("{USER_PREFIX}{}", path.file_stem().and_then(|s| s.to_str()).unwrap_or_default()))
}

/// Löscht eine eigene Vorlage (war sie Standard, gilt wieder keine).
pub fn delete_template(dir: &Path, id: &str) -> Result<(), String> {
    let p = user_path(dir, id)?;
    // vorher prüfen: default_template kennt nur vorhandene Vorlagen
    let was_default = default_template(dir).as_deref() == Some(id);
    std::fs::remove_file(&p).map_err(|e| format!("{}: {e}", p.display()))?;
    if was_default {
        set_default_template(dir, None)?;
    }
    Ok(())
}

/// Benennt eine eigene Vorlage um (Datei bleibt, nur der Name im Inhalt ändert sich).
pub fn rename_template(dir: &Path, id: &str, name: &str) -> Result<(), String> {
    let name = clean(name.trim());
    if name.is_empty() {
        return Err("Name der Vorlage fehlt".into());
    }
    let p = user_path(dir, id)?;
    if all_templates(Some(dir)).iter().any(|t| t.id != id && t.name.eq_ignore_ascii_case(&name)) {
        return Err(format!("Vorlage „{name}“ gibt es schon"));
    }
    let mut t = read_file(&p)?;
    t.name = name;
    write_file(&t, &p)
}

/// Kennung der Vorlage für neue Maps, falls festgelegt und vorhanden.
pub fn default_template(dir: &Path) -> Option<String> {
    let id = std::fs::read_to_string(dir.join(DEFAULT_FILE)).ok()?.trim().to_string();
    find_template(Some(dir), &id).map(|t| t.id)
}

pub fn set_default_template(dir: &Path, id: Option<&str>) -> Result<(), String> {
    let f = dir.join(DEFAULT_FILE);
    match id {
        None => match std::fs::remove_file(&f) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(format!("{}: {e}", f.display())),
            _ => Ok(()),
        },
        Some(id) => {
            let t = find_template(Some(dir), id).ok_or_else(|| format!("Vorlage „{id}“ nicht gefunden"))?;
            std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
            std::fs::write(&f, &t.id).map_err(|e| format!("{}: {e}", f.display()))
        }
    }
}

/// Importiert eine Vorlagendatei in die Bibliothek (bei gleichem Namen mit „(2)“ usw.).
pub fn import_template(dir: &Path, path: &Path) -> Result<SheetTemplate, String> {
    let mut t = read_file(path)?;
    t.name = unique_name(dir, &t.name);
    t.id = save_template(dir, &t, false)?;
    Ok(t)
}
