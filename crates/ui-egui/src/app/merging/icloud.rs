//! iCloud Drive legt eine zweite Fassung nicht immer neben die Datei, sondern hält sie verborgen
//! (`NSFileVersion`). Mindfrei holt sie als Konfliktkopie hervor.

use objc2_foundation::{NSFileVersion, NSString, NSURL};
use std::path::{Path, PathBuf};

fn versions(path: &Path) -> Vec<objc2::rc::Retained<NSFileVersion>> {
    let Some(p) = path.to_str() else { return Vec::new() };
    let url = NSURL::fileURLWithPath(&NSString::from_str(p));
    NSFileVersion::unresolvedConflictVersionsOfItemAtURL(&url).map(|v| v.to_vec()).unwrap_or_default()
}

fn content(v: &NSFileVersion) -> Option<Vec<u8>> {
    let file = v.URL().path()?.to_string();
    // noch nicht heruntergeladen: beim nächsten Blick
    v.hasLocalContents().then(|| mindfrei_core::disk::read(Path::new(&file)).ok())?
}

/// Kopien der verborgenen Fassungen, jede unter einem Namen, der sie als Konfliktkopie ausweist.
pub(super) fn conflicts(path: &Path) -> Vec<PathBuf> {
    let found = versions(path);
    if found.is_empty() {
        return Vec::new();
    }
    let dir = std::env::temp_dir().join(format!("mindfrei-icloud-{}", std::process::id()));
    if std::fs::create_dir_all(&dir).is_err() {
        return Vec::new();
    }
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    let copy = |v: &objc2::rc::Retained<NSFileVersion>| {
        let data = content(v)?;
        let from: String = v.localizedNameOfSavingComputer().map(|n| n.to_string()).unwrap_or_default().chars().filter(|c| !matches!(c, '/' | ':' | '\0')).take(40).collect();
        let print = crate::engine::Session::print(&data);
        let file = dir.join(format!("{stem} (iCloud-Konflikt {from} {:04x}).mm", print & 0xffff));
        // unverändert liegen lassen, sonst gälte sie jedes Mal als neu
        if std::fs::read(&file).ok().as_deref() != Some(data.as_slice()) {
            std::fs::write(&file, &data).ok()?;
        }
        Some(file)
    };
    found.iter().filter_map(copy).collect()
}

/// Die Fassung mit diesem Inhalt ist eingearbeitet und liegt im Versionsverlauf: für iCloud erledigt.
pub(super) fn settle(path: &Path, data: &[u8]) {
    for v in versions(path) {
        if content(&v).as_deref() == Some(data) {
            v.setResolved(true);
            let _ = v.removeAndReturnError();
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_plain_file_has_no_hidden_versions() {
        let f = std::env::temp_dir().join(format!("mindfrei-fassung-{}.mm", std::process::id()));
        std::fs::write(&f, "x").unwrap();
        assert!(super::conflicts(&f).is_empty());
        super::settle(&f, b"x");
        std::fs::remove_file(&f).unwrap();
    }
}
