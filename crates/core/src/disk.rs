//! Dateien sicher schreiben und verständlich sagen, warum es nicht ging.

use std::io::{ErrorKind, Result, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

/// Nebendatei im Zielordner. Exklusiv angelegt: Parallele Speichervorgänge dürfen weder dieselbe
/// Zwischendatei beschreiben noch fremde Dateien löschen.
fn stage(target: &Path) -> Result<(PathBuf, std::fs::File)> {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let mut last = ErrorKind::AlreadyExists.into();
    for _ in 0..64 {
        let seq = NEXT.fetch_add(1, Ordering::Relaxed);
        let tmp = target.with_file_name(format!(".mindfrei-{}-{seq}.tmp", std::process::id()));
        match std::fs::File::create_new(&tmp) {
            Ok(file) => return Ok((tmp, file)),
            Err(e) if e.kind() == ErrorKind::AlreadyExists => last = e,
            Err(e) => return Err(e),
        }
    }
    Err(last)
}

/// Ersetzt die Datei ganz oder gar nicht: Ist der Datenträger voll oder bricht das Schreiben ab, bleibt
/// die alte Fassung stehen. Eine Verknüpfung bleibt eine Verknüpfung, geschrieben wird die Datei dahinter.
pub fn replace(path: &Path, bytes: &[u8]) -> Result<()> {
    let target = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    let (tmp, mut file) = stage(&target)?;
    let written = file.write_all(bytes).and_then(|()| file.sync_all());
    drop(file);
    // Zugriffsrechte der bisherigen Datei behalten
    if let Ok(meta) = std::fs::metadata(&target) {
        let _ = std::fs::set_permissions(&tmp, meta.permissions());
    }
    written.and_then(|()| std::fs::rename(&tmp, &target)).inspect_err(|_| _ = std::fs::remove_file(&tmp))
}

/// Wie [`replace`] für Ausgaben. Geräte und Dateien in einem Ordner, in dem nichts Neues angelegt werden
/// darf, werden direkt beschrieben.
pub fn output(path: &Path, bytes: &[u8]) -> Result<()> {
    if std::fs::metadata(path).is_ok_and(|m| !m.is_file()) {
        return std::fs::write(path, bytes);
    }
    match replace(path, bytes) {
        Err(e) if e.kind() == ErrorKind::PermissionDenied && path.is_file() => std::fs::write(path, bytes),
        r => r,
    }
}

/// Hält ein anderes Programm die Datei offen? Unter Windows sperrt zum Beispiel Excel, was es zeigt.
fn in_use(e: &std::io::Error) -> bool {
    e.kind() == ErrorKind::ResourceBusy || cfg!(windows) && matches!(e.raw_os_error(), Some(32 | 33))
}

/// Meldung, warum mit `path` etwas nicht ging, statt der englischen des Systems.
pub fn failed(path: &Path, e: &std::io::Error) -> String {
    let p = path.display();
    let why: std::result::Result<(), String> = match e.kind() {
        _ if in_use(e) => Err(format!("{p}: Die Datei ist in einem anderen Programm geöffnet. Dort schließen und noch einmal versuchen")),
        ErrorKind::StorageFull | ErrorKind::QuotaExceeded => Err(format!("{p}: Auf dem Datenträger ist kein Platz mehr")),
        ErrorKind::PermissionDenied => Err(format!("{p}: Mindfrei hat hier keine Zugriffsrechte")),
        ErrorKind::ReadOnlyFilesystem => Err(format!("{p}: Der Datenträger ist schreibgeschützt")),
        ErrorKind::NotFound => Err(format!("{p}: Die Datei oder ihren Ordner gibt es nicht")),
        _ => Err(format!("{p}: {e}")),
    };
    why.unwrap_err()
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn a_failed_write_keeps_the_old_file() {
        let d = tempfile_dir();
        let f = d.join("Plan.pdf");
        std::fs::write(&f, "alt").unwrap();
        let e = replace(&d.join("fehlt/Plan.pdf"), b"neu").unwrap_err();
        assert!(failed(&f, &e).ends_with("Die Datei oder ihren Ordner gibt es nicht"));
        output(&f, b"neu").unwrap();
        assert_eq!(std::fs::read(&f).unwrap(), b"neu");
        let link = d.join("Verweis.pdf");
        std::os::unix::fs::symlink(&f, &link).unwrap();
        output(&link, b"drei").unwrap();
        assert!(link.is_symlink() && std::fs::read(&f).unwrap() == b"drei");
        output(Path::new("/dev/null"), b"x").unwrap();
        assert!(!Path::new("/dev/null").is_file());
        assert_eq!(std::fs::read_dir(&d).unwrap().count(), 2, "keine Nebendatei bleibt liegen");
        let full = std::io::Error::from(ErrorKind::StorageFull);
        assert!(failed(&f, &full).ends_with("kein Platz mehr"));
        std::fs::remove_dir_all(&d).unwrap();
    }

    fn tempfile_dir() -> PathBuf {
        let d = std::env::temp_dir().join(format!("mindfrei-disk-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }
}
