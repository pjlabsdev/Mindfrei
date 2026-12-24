//! Raster für neue Maps: eine Zeile `sichtbar|Einstellungen` in `Raster.txt` im Datenordner,
//! damit App, Kommandozeile und MCP-Server dasselbe Raster einsetzen (`grid.setDefault`,
//! `file.new`). Eine leere Datei heißt „ab Werk“, eine fehlende „noch nie festgelegt“.

use super::GridSetup;
use crate::engine::Result;
use crate::model::Map;
use std::path::{Path, PathBuf};

static FILE: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

/// Datei festlegen; sie gilt vor `MINDFREI_RASTER`, damit Tests nie die des Benutzers anfassen.
pub fn set_file(p: PathBuf) {
    let _ = FILE.set(p);
}

/// Datei mit dem Raster für neue Maps: die festgelegte, sonst `MINDFREI_RASTER`, sonst im
/// plattformüblichen Datenordner (neben den Normblättern).
pub fn file() -> Option<PathBuf> {
    if let Some(f) = FILE.get() {
        return Some(f.clone());
    }
    if let Some(f) = std::env::var_os("MINDFREI_RASTER") {
        return Some(PathBuf::from(f));
    }
    crate::sheet::data_base().map(|b| b.join("Raster.txt"))
}

/// Raster der Map, so wie es als Standard gespeichert wird (`None` = ab Werk).
pub fn of_map(m: &Map) -> Option<String> {
    let st = &m.style;
    (st.grid_setup != GridSetup::default() || !st.grid).then(|| format!("{}|{}", st.grid, st.grid_setup.encode()))
}

/// Gespeicherter Standard; `None` = ab Werk.
pub fn load(file: &Path) -> Option<String> {
    let t = std::fs::read_to_string(file).ok()?;
    let t = t.trim();
    (!t.is_empty()).then(|| t.to_string())
}

pub fn store(file: &Path, grid: Option<&str>) -> Result<()> {
    if let Some(d) = file.parent() {
        std::fs::create_dir_all(d).map_err(|e| format!("{}: {e}", d.display()))?;
    }
    std::fs::write(file, grid.unwrap_or("")).map_err(|e| format!("{}: {e}", file.display()))
}

/// Setzt einen gespeicherten Standard in die Map ein.
pub fn apply(m: &mut Map, grid: &str) {
    let (show, setup) = grid.split_once('|').unwrap_or(("true", grid));
    m.style.grid = show != "false";
    m.style.grid_setup = GridSetup::decode(setup);
}
