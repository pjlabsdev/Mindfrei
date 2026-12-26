//! Gespeicherte Makros (`Makros.json`).

use super::*;

const MAX_FILE: u64 = 4 << 20;
/// Höchstlänge eines Namens
const MAX_NAME: usize = 60;

/// Lesen, Ändern und Schreiben gehören zusammen.
static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn lock() -> std::sync::MutexGuard<'static, ()> {
    LOCK.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

static FILE: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

/// Datei der Makros festlegen; sie gilt vor `MINDFREI_MAKROS`.
pub fn set_file(p: PathBuf) {
    let _ = FILE.set(p);
}

/// Die festgelegte Datei, sonst `MINDFREI_MAKROS`, sonst im Datenordner neben den Farbvorlagen.
pub fn file() -> Option<PathBuf> {
    if let Some(f) = FILE.get() {
        return Some(f.clone());
    }
    if let Some(f) = std::env::var_os("MINDFREI_MAKROS") {
        return Some(PathBuf::from(f));
    }
    crate::sheet::data_base().map(|b| b.join("Makros.json"))
}

fn clean_name(name: &str) -> Result<String> {
    let n: String = name.chars().filter(|c| !c.is_control()).take(MAX_NAME).collect();
    let n = n.trim().to_string();
    if n.is_empty() { Err("Name des Makros fehlt".into()) } else { Ok(n) }
}

fn same(a: &str, b: &str) -> bool {
    a.trim().to_lowercase() == b.trim().to_lowercase()
}

fn check(steps: &[Step]) -> Result<()> {
    if steps.is_empty() {
        return Err("Das Makro hat keine Schritte".into());
    }
    if steps.len() > MAX_STEPS {
        return Err(format!("höchstens {MAX_STEPS} Schritte je Makro"));
    }
    for (i, st) in steps.iter().enumerate() {
        if !allowed(&st.cmd) {
            return Err(format!("Schritt {}: „{}“ ist in einem Makro nicht erlaubt", i + 1, st.cmd));
        }
        if !st.params.is_null() && !st.params.is_object() {
            return Err(format!("Schritt {}: `params` muss ein Objekt sein", i + 1));
        }
    }
    Ok(())
}

pub(super) fn find(list: &[Macro], name: &str) -> Result<Macro> {
    list.iter().find(|m| same(&m.name, name)).cloned().ok_or_else(|| format!("Makro „{}“ nicht gefunden", name.trim()))
}

/// Liest die Makros; gibt es die Datei noch nicht, ist die Liste leer.
pub fn load(file: &Path) -> Result<Vec<Macro>> {
    let meta = match std::fs::metadata(file) {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(format!("{}: {e}", file.display())),
    };
    if meta.len() > MAX_FILE {
        return Err(format!("{}: Datei zu groß", file.display()));
    }
    let text = crate::disk::read_text(file).map_err(|e| format!("{}: {e}", file.display()))?;
    serde_json::from_str(&text).map_err(|e| format!("{}: kein gültiges JSON ({e})", file.display()))
}

/// Speichert ein Makro. Gibt es den Namen schon, ändert nur `replace` es.
pub fn save(file: &Path, name: &str, steps: Vec<Step>, replace: bool) -> Result<Macro> {
    check(&steps)?;
    let m = Macro { name: clean_name(name)?, steps };
    let _guard = lock();
    let mut list = load(file)?;
    match list.iter().position(|o| same(&o.name, &m.name)) {
        Some(i) if replace => list[i] = m.clone(),
        Some(_) => return Err(format!("Makro „{}“ gibt es schon", m.name)),
        None if list.len() >= MAX_MACROS => return Err(format!("höchstens {MAX_MACROS} Makros")),
        None => list.push(m.clone()),
    }
    list.sort_by_cached_key(|m| crate::sorting::key(&m.name));
    store(file, &list)?;
    Ok(m)
}

fn store(file: &Path, list: &[Macro]) -> Result<()> {
    // größer als beim Lesen erlaubt: lieber jetzt melden, als die Liste später nicht mehr zu öffnen
    if serde_json::to_string_pretty(list).map_err(|e| e.to_string())?.len() as u64 >= MAX_FILE {
        return Err("Die Makros werden zu groß (höchstens 4 MB)".into());
    }
    crate::colors::store(file, list)
}

pub fn rename(file: &Path, name: &str, to: &str) -> Result<Macro> {
    let to = clean_name(to)?;
    let _guard = lock();
    let mut list = load(file)?;
    let i = list.iter().position(|o| same(&o.name, name)).ok_or_else(|| format!("Makro „{}“ nicht gefunden", name.trim()))?;
    if list.iter().enumerate().any(|(j, o)| j != i && same(&o.name, &to)) {
        return Err(format!("Makro „{to}“ gibt es schon"));
    }
    list[i].name = to;
    let m = list[i].clone();
    list.sort_by_cached_key(|m| crate::sorting::key(&m.name));
    store(file, &list)?;
    Ok(m)
}

pub fn delete(file: &Path, name: &str) -> Result<()> {
    let _guard = lock();
    let mut list = load(file)?;
    let n = list.len();
    list.retain(|o| !same(&o.name, name));
    if list.len() == n {
        return Err(format!("Makro „{}“ nicht gefunden", name.trim()));
    }
    store(file, &list)
}
