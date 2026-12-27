//! Zieldateien des Exports planen und schreiben: nie die offene Quelldatei, nie ungefragt
//! fremde Dateien ersetzen. Kern, Stapelexport und Oberfläche nutzen dieselben Helfer.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// Umgang mit Dateien, die unter einem Zielnamen schon liegen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Overwrite {
    /// Nur die ausdrücklich gewählte Datei darf ersetzt werden (bei einer einzigen Ausgabe);
    /// nummerierte Namen wie `Plan-2.svg` müssen frei sein.
    Chosen,
    /// Alle Zielnamen dürfen ersetzt werden (ausdrückliche Zustimmung zu genau diesen Dateien).
    All,
    /// Nichts ersetzen: bei einer Kollision einen freien Namen wie `Plan (2).pdf` wählen.
    Rename,
}

/// Zeigen `a` und `b` auf dieselbe vorhandene Datei? Berücksichtigt relative Pfade,
/// Verknüpfungen und (über die Dateikennung) unterschiedliche Groß-/Kleinschreibung.
pub fn same_file(a: &Path, b: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        match (std::fs::metadata(a), std::fs::metadata(b)) {
            (Ok(x), Ok(y)) => x.dev() == y.dev() && x.ino() == y.ino(),
            _ => false,
        }
    }
    #[cfg(not(unix))]
    {
        match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
            (Ok(x), Ok(y)) => x == y || x.to_string_lossy().to_lowercase() == y.to_string_lossy().to_lowercase(),
            _ => false,
        }
    }
}

/// Fehlertext, wenn ein Ziel die geöffnete Quelle wäre.
fn source_error(t: &Path) -> String {
    format!("{} ist die geöffnete Datei – zum Sichern „Speichern“ oder „Speichern unter“ verwenden", t.display())
}

/// Name mit Zusatz „ (n)“ vor der Endung: `Plan.pdf` → `Plan (2).pdf`.
fn with_suffix(path: &Path, n: usize) -> PathBuf {
    if n <= 1 {
        return path.to_path_buf();
    }
    let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let name = match path.extension() {
        Some(e) => format!("{stem} ({n}).{}", e.to_string_lossy()),
        None => format!("{stem} ({n})"),
    };
    path.with_file_name(name)
}

/// Tatsächliche Zieldateien für `total` Teile unter `path` (bei mehreren `-1`, `-2` …).
/// Bricht ab, wenn eines davon eine der `sources` ist oder – je nach `mode` – schon belegt ist
/// (auf der Platte oder in `reserved`, den Namen früherer Einträge eines Stapels).
pub fn plan(path: &Path, total: usize, sources: &[PathBuf], mode: Overwrite, reserved: &HashSet<PathBuf>) -> Result<Vec<PathBuf>, String> {
    let total = total.max(1);
    for n in 1..=10_000 {
        let base = with_suffix(path, n);
        let targets: Vec<PathBuf> = (0..total).map(|i| super::numbered_path(&base, i, total)).collect();
        let is_source = |t: &PathBuf| sources.iter().any(|s| same_file(t, s));
        if mode != Overwrite::Rename {
            if let Some(t) = targets.iter().find(|t| is_source(t)) {
                return Err(source_error(t));
            }
        }
        let busy: Vec<&PathBuf> = targets.iter().filter(|t| reserved.contains(*t) || (!replaceable(mode, total) && t.exists()) || is_source(t)).collect();
        if busy.is_empty() {
            return Ok(targets);
        }
        if mode != Overwrite::Rename {
            let names: Vec<String> = busy.iter().map(|t| t.display().to_string()).collect();
            return Err(format!("Diese Dateien gibt es schon: {}", names.join(", ")));
        }
    }
    Err(format!("{}: kein freier Name", path.display()))
}

/// Darf ein vorhandenes Ziel ersetzt werden?
fn replaceable(mode: Overwrite, total: usize) -> bool {
    match mode {
        Overwrite::All => true,
        Overwrite::Chosen => total <= 1,
        Overwrite::Rename => false,
    }
}

/// Vorhandene Ziele aus `targets` (für eine Rückfrage, die genau diese Dateien nennt).
pub fn existing(targets: &[PathBuf]) -> Vec<PathBuf> {
    targets.iter().filter(|t| t.exists()).cloned().collect()
}

/// `parts` nach `targets` schreiben (aus `plan`). Nicht ersetzbare Ziele werden exklusiv angelegt,
/// damit eine inzwischen entstandene Datei unberührt bleibt; bei einem Fehler werden die in
/// diesem Aufruf neu angelegten Dateien wieder entfernt.
pub fn write(targets: &[PathBuf], parts: &[Vec<u8>], mode: Overwrite) -> Result<(), String> {
    crate::watch::task("Export schreiben", || put(targets, parts, mode), |_| Some(parts.iter().map(Vec::len).sum()))
}

fn put(targets: &[PathBuf], parts: &[Vec<u8>], mode: Overwrite) -> Result<(), String> {
    use std::io::Write;
    let replace = replaceable(mode, parts.len());
    let mut created: Vec<&PathBuf> = Vec::new();
    let mut result = Ok(());
    for (t, bytes) in targets.iter().zip(parts) {
        let r = if replace {
            crate::disk::output(t, bytes)
        } else {
            std::fs::OpenOptions::new().write(true).create_new(true).open(t).and_then(|mut f| {
                created.push(t);
                f.write_all(bytes)
            })
        };
        if let Err(e) = r {
            result = Err(crate::disk::failed(t, &e));
            break;
        }
    }
    if result.is_err() {
        for t in created {
            let _ = std::fs::remove_file(t);
        }
    }
    result
}
