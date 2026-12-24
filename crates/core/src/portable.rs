//! Portable Fassung: Liegt `portable.txt` neben dem Programm, bleiben Einstellungen, eigene Farben,
//! Vorlagen und Sicherungen im Ordner `Data` daneben statt im Profil des Benutzers.

use std::path::{Path, PathBuf};

/// Diese Datei liegt im portablen Paket neben dem Programm.
pub const MARKER: &str = "portable.txt";
/// Ordner für alles, was Mindfrei sich merkt.
pub const DATA: &str = "Data";

/// Datenordner der portablen Fassung; `None` bei jeder anderen Installation.
pub fn data_dir() -> Option<PathBuf> {
    static DIR: std::sync::OnceLock<Option<PathBuf>> = std::sync::OnceLock::new();
    DIR.get_or_init(|| data_dir_beside(std::env::current_exe().ok()?.parent()?)).clone()
}

/// Ordner für alles, was sich Mindfrei merkt: portabel neben dem Programm, sonst im Profil.
pub fn app_data_dir() -> Option<PathBuf> {
    data_dir().or_else(|| data_dir_named("Mindfrei"))
}

fn data_dir_named(name: &str) -> Option<PathBuf> {
    #[cfg(target_os = "macos")]
    {
        std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Library/Application Support").join(name))
    }
    #[cfg(target_os = "windows")]
    {
        std::env::var_os("APPDATA").map(|h| PathBuf::from(h).join(name))
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
            .map(|d| d.join(name))
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = name;
        None
    }
}

/// Ohne Schreibrecht im Ordner (etwa auf einem schreibgeschützten Stick) gilt der übliche
/// Datenordner, sonst gingen Einstellungen und Sicherungen still verloren.
fn data_dir_beside(program: &Path) -> Option<PathBuf> {
    if !program.join(MARKER).is_file() {
        return None;
    }
    let dir = program.join(DATA);
    std::fs::create_dir_all(&dir).ok()?;
    let probe = dir.join(format!(".schreibprobe-{}", std::process::id()));
    std::fs::write(&probe, b"").ok()?;
    let _ = std::fs::remove_file(&probe);
    Some(dir)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("mindfrei-portable-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn only_with_the_marker() {
        let d = folder("kennung");
        assert_eq!(data_dir_beside(&d), None);
        assert!(!d.join(DATA).exists());
        std::fs::write(d.join(MARKER), "").unwrap();
        assert_eq!(data_dir_beside(&d), Some(d.join(DATA)));
        assert_eq!(std::fs::read_dir(d.join(DATA)).unwrap().count(), 0, "die Schreibprobe bleibt nicht liegen");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn falls_back_when_the_folder_is_not_usable() {
        let d = folder("gesperrt");
        std::fs::write(d.join(MARKER), "").unwrap();
        // eine Datei an der Stelle des Ordners: Anlegen schlägt auf jedem System fehl
        std::fs::write(d.join(DATA), "").unwrap();
        assert_eq!(data_dir_beside(&d), None);
        let _ = std::fs::remove_dir_all(&d);
    }
}
