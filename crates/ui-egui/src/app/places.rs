//! Ordner des Benutzers (Dokumente, Schreibtisch, Cloud), Vorgaben für Name und Ort beim
//! Speichern und Exportieren, und der Weg von einer Datei in den Dateimanager.

use super::*;
use icons::Icon;
use std::path::Path;

/// Ein Ort auf der Seite Speichern unter.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Place {
    /// Schlüssel für die Übersetzung; Cloud-Ordner tragen ihren Eigennamen
    pub(super) label: String,
    pub(super) icon: Icon,
    pub(super) dir: PathBuf,
}

pub(super) fn home() -> Option<PathBuf> {
    let var = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
    std::env::var_os(var).map(PathBuf::from).filter(|p| p.is_absolute())
}

/// Zeile `XDG_DOCUMENTS_DIR="$HOME/Dokumente"` aus `user-dirs.dirs` (Linux).
fn xdg_dir(config: &str, key: &str, home: &Path) -> Option<PathBuf> {
    let line = config.lines().find_map(|l| l.trim().strip_prefix(key)?.strip_prefix('='))?;
    let v = line.trim().trim_matches('"');
    let p = match v.strip_prefix("$HOME") {
        Some(rest) => home.join(rest.trim_start_matches('/')),
        None => PathBuf::from(v),
    };
    // abgeschaltete Ordner zeigen auf den Benutzerordner selbst
    (p.is_absolute() && p != home).then_some(p)
}

/// Ordner in `home`; unter Windows liegt er mit der OneDrive-Sicherung in OneDrive.
fn user_dir(home: &Path, xdg: &str, key: &str, names: &[&str]) -> Option<PathBuf> {
    let cloud = if cfg!(windows) { std::env::var_os("OneDrive").map(PathBuf::from) } else { None };
    let in_cloud = cloud.iter().flat_map(|c| names.iter().map(move |n| c.join(n)));
    xdg_dir(xdg, key, home).into_iter().chain(in_cloud).chain(names.iter().map(|n| home.join(n))).find(|p| p.is_dir())
}

fn xdg_config(home: &Path) -> String {
    if cfg!(any(windows, target_os = "macos")) {
        return String::new();
    }
    let dir = std::env::var_os("XDG_CONFIG_HOME").map_or_else(|| home.join(".config"), PathBuf::from);
    std::fs::read_to_string(dir.join("user-dirs.dirs")).unwrap_or_default()
}

pub(super) fn documents() -> Option<PathBuf> {
    let home = home()?;
    user_dir(&home, &xdg_config(&home), "XDG_DOCUMENTS_DIR", &["Documents", "Dokumente"]).or(Some(home))
}

/// Alle Orte, die es auf diesem Rechner gibt.
pub(super) fn places() -> Vec<Place> {
    home().map(|h| places_in(&h, &xdg_config(&h))).unwrap_or_default()
}

fn places_in(home: &Path, xdg: &str) -> Vec<Place> {
    let mut out: Vec<Place> = Vec::new();
    for (label, key, names) in [
        ("Dokumente", "XDG_DOCUMENTS_DIR", ["Documents", "Dokumente"]),
        ("Schreibtisch", "XDG_DESKTOP_DIR", ["Desktop", "Schreibtisch"]),
        ("Downloads", "XDG_DOWNLOAD_DIR", ["Downloads", "Download"]),
    ] {
        if let Some(dir) = user_dir(home, xdg, key, &names) {
            out.push(Place { label: label.into(), icon: Icon::Folder, dir });
        }
    }
    out.push(Place { label: "Dieser Computer".into(), icon: Icon::Computer, dir: home.into() });
    let mut cloud = |label: String, dir: PathBuf| {
        if dir.is_dir() && !out.iter().any(|p| p.dir == dir) {
            out.push(Place { label, icon: Icon::Cloud, dir });
        }
    };
    cloud("iCloud Drive".into(), home.join("Library/Mobile Documents/com~apple~CloudDocs"));
    for dir in ["OneDrive", "OneDriveCommercial"].iter().filter_map(std::env::var_os).map(PathBuf::from).filter(|_| cfg!(windows)) {
        cloud(dir.file_name().map_or("OneDrive".into(), |n| n.to_string_lossy().into_owned()), dir);
    }
    // macOS legt angebundene Dienste als „OneDrive-Persönlich“, „GoogleDrive-…“ ab
    let mut more: Vec<PathBuf> = std::fs::read_dir(home.join("Library/CloudStorage")).into_iter().flatten().flatten().map(|e| e.path()).collect();
    more.sort();
    for dir in more.into_iter().chain([home.join("OneDrive"), home.join("Dropbox"), home.join("Nextcloud")]) {
        cloud(dir.file_name().unwrap_or_default().to_string_lossy().into_owned(), dir);
    }
    out
}

/// Zeigt die Datei im Dateimanager des Systems.
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn reveal(path: &Path) {
    if cfg!(test) {
        return;
    }
    #[cfg(target_os = "macos")]
    crate::devlog::check("Dateispeicherort öffnen", std::process::Command::new("open").arg("-R").arg(path).spawn());
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt as _;
        // der Explorer liest den Pfad nur, wenn allein er in Anführungszeichen steht
        crate::devlog::check("Dateispeicherort öffnen", std::process::Command::new("explorer").raw_arg(format!("/select,\"{}\"", path.display())).spawn());
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    open_with_system(path.parent().unwrap_or(path));
}

impl Mindfrei {
    /// Vorgeschlagener Dateiname ohne Endung: wie die Datei heißt, sonst das zentrale Thema.
    pub(super) fn doc_name(&self) -> String {
        let file = self.s.path.as_ref().and_then(|p| p.file_stem()).map(|n| n.to_string_lossy().into_owned());
        file.filter(|n| !n.is_empty()).unwrap_or_else(|| sanitize(&self.s.map.nodes[self.s.map.root].text))
    }

    /// Ordner, in dem Speichern und Exportieren beginnen: neben der Datei, sonst der eingestellte.
    pub(super) fn save_dir(&self) -> Option<PathBuf> {
        let own = self.s.path.as_ref().and_then(|p| p.parent()).map(PathBuf::from);
        own.into_iter().chain(self.beh.save_dir.clone()).find(|d| d.is_dir()).or_else(documents)
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn reveal_file(&mut self) {
        match &self.s.path {
            Some(p) => reveal(p),
            None => self.status = "Die Mindmap ist noch nicht gespeichert".into(),
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn copy_file_path(&mut self) {
        match &self.s.path {
            Some(p) => {
                self.pending_copy = Some(p.display().to_string());
                self.status = "Pfad kopiert".into();
            }
            None => self.status = "Die Mindmap ist noch nicht gespeichert".into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn linux_folder_names_come_from_the_system() {
        let home = Path::new(if cfg!(windows) { "C:\\Users\\a" } else { "/home/a" });
        let c = "# Kommentar\nXDG_DESKTOP_DIR=\"$HOME/\"\nXDG_DOCUMENTS_DIR=\"$HOME/Büro/Dokumente\"\n";
        assert_eq!(xdg_dir(c, "XDG_DOCUMENTS_DIR", home), Some(home.join("Büro/Dokumente")));
        assert_eq!(xdg_dir(c, "XDG_DESKTOP_DIR", home), None);
        assert_eq!(xdg_dir(c, "XDG_DOWNLOAD_DIR", home), None);
    }

    #[test]
    fn only_places_that_exist() {
        let home = std::env::temp_dir().join(format!("mindfrei-orte-{}", std::process::id()));
        for d in ["Documents", "Dropbox", "Library/CloudStorage/GoogleDrive-a"] {
            std::fs::create_dir_all(home.join(d)).unwrap();
        }
        let labels: Vec<String> = places_in(&home, "").into_iter().filter(|p| p.dir.starts_with(&home)).map(|p| p.label).collect();
        assert_eq!(labels, ["Dokumente", "Dieser Computer", "GoogleDrive-a", "Dropbox"]);
        std::fs::remove_dir_all(&home).unwrap();
    }
}
