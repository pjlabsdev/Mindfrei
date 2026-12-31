//! Dateien sicher schreiben und verständlich sagen, warum es nicht ging.

use std::io::{ErrorKind, Result, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

mod decode;
pub use decode::{decode, decode_xml};

/// Nebendatei im Zielordner. Exklusiv angelegt: Parallele Speichervorgänge dürfen weder dieselbe
/// Zwischendatei beschreiben noch fremde Dateien löschen.
fn stage(target: &Path, start: &str) -> Result<(PathBuf, std::fs::File)> {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let mut last = ErrorKind::AlreadyExists.into();
    for _ in 0..64 {
        let seq = NEXT.fetch_add(1, Ordering::Relaxed);
        let tmp = target.with_file_name(format!("{start}mindfrei-{}-{seq}.tmp", std::process::id()));
        match std::fs::File::create_new(&tmp) {
            Ok(file) => return Ok((tmp, file)),
            Err(e) if e.kind() == ErrorKind::AlreadyExists => last = e,
            Err(e) => return Err(e),
        }
    }
    Err(last)
}

/// Wie [`stage`], am Ende ohne das Merkmal „versteckt“. Manche Netzlaufwerke setzen es bei jedem Namen mit
/// Punkt am Anfang, und beim Umbenennen bliebe es am Dokument: Dort heißt die Nebendatei `~mindfrei-…`.
fn stage_visible(target: &Path, hidden: &dyn Fn(&Path) -> bool) -> Result<(PathBuf, std::fs::File)> {
    let (tmp, file) = stage(target, ".")?;
    // ein Dokument, das jemand selbst versteckt hat, darf es bleiben
    if !hidden(&tmp) || hidden(target) {
        return Ok((tmp, file));
    }
    drop(file);
    let _ = std::fs::remove_file(&tmp);
    stage(target, "~")
}

/// Trägt die Datei das Merkmal „versteckt“? Unter Linux gibt es keines, dort zählt nur der Name.
fn marked_hidden(path: &Path) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_HIDDEN: u32 = 0x2;
        std::fs::metadata(path).is_ok_and(|m| m.file_attributes() & FILE_ATTRIBUTE_HIDDEN != 0)
    }
    #[cfg(target_os = "macos")]
    {
        use std::os::macos::fs::MetadataExt;
        const UF_HIDDEN: u32 = 0x8000;
        std::fs::metadata(path).is_ok_and(|m| m.st_flags() & UF_HIDDEN != 0)
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let _ = path;
        false
    }
}

/// Ersetzt die Datei ganz oder gar nicht: Ist der Datenträger voll oder bricht das Schreiben ab, bleibt
/// die alte Fassung stehen. Eine Verknüpfung bleibt eine Verknüpfung, geschrieben wird die Datei dahinter.
///
/// Manche Netzlaufwerke verweigern das Ersetzen durch Umbenennen. Dann wird die alte Fassung zuerst
/// beiseitegelegt; geht auch das nicht, wird die Datei selbst überschrieben, mit einer Sicherung der
/// alten Fassung auf diesem Rechner und einer Kontrolle des Geschriebenen.
pub fn replace(path: &Path, bytes: &[u8]) -> Result<()> {
    replace_by(path, bytes, &Ways { rename: &|a, b| std::fs::rename(a, b), write: &write_into, keep: crate::sheet::data_base().map(|d| d.join("Sicherungen")), hidden: &marked_hidden })
}

/// Zugriffe, die ein Netzlaufwerk verweigern kann; Tests setzen hier eigene ein.
struct Ways<'a> {
    rename: &'a dyn Fn(&Path, &Path) -> Result<()>,
    write: &'a dyn Fn(&Path, &[u8]) -> Result<()>,
    /// Ordner für die Sicherung, solange die Datei selbst überschrieben wird
    keep: Option<PathBuf>,
    hidden: &'a dyn Fn(&Path) -> bool,
}

fn replace_by(path: &Path, bytes: &[u8], ways: &Ways) -> Result<()> {
    let target = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    let old = std::fs::metadata(&target).ok().filter(std::fs::Metadata::is_file);
    // eine schreibgeschützte Datei soll auf keinem Umweg überschrieben werden
    let detour = old.as_ref().is_some_and(|m| !m.permissions().readonly());
    let refused = match staged(&target, bytes, old.as_ref(), ways.hidden) {
        Ok(tmp) => {
            let mut r = (ways.rename)(&tmp, &target);
            // Virenscanner und Netzlaufwerke halten Dateien oft nur für einen Moment fest
            for wait in [40, 120] {
                if !r.as_ref().is_err_and(|e| detour && (in_use(e) || refuses(e))) {
                    break;
                }
                pause(wait);
                r = (ways.rename)(&tmp, &target);
            }
            if let Err(e) = &r {
                if detour && refuses(e) {
                    if let Some(done) = swap_aside(&tmp, &target, ways) {
                        return done;
                    }
                }
                let _ = std::fs::remove_file(&tmp);
            }
            r
        }
        Err(e) => Err(e),
    };
    match refused {
        Err(e) if detour && refuses(&e) => write_in_place(&target, bytes, ways).unwrap_or(Err(e)),
        r => r,
    }
}

/// Fertige Zwischendatei neben dem Ziel, mit dessen Zugriffsrechten.
fn staged(target: &Path, bytes: &[u8], old: Option<&std::fs::Metadata>, hidden: &dyn Fn(&Path) -> bool) -> Result<PathBuf> {
    let (tmp, mut file) = stage_visible(target, hidden)?;
    let written = file.write_all(bytes).and_then(|()| flush(&file));
    drop(file);
    if let Some(m) = old {
        let _ = std::fs::set_permissions(&tmp, m.permissions());
    }
    written.map(|()| tmp.clone()).inspect_err(|_| _ = std::fs::remove_file(&tmp))
}

/// Auf den Datenträger schreiben. Netzlaufwerke, die das nicht kennen, haben die Daten schon.
fn flush(file: &std::fs::File) -> Result<()> {
    match file.sync_all() {
        // ENOTTY, ENOTSUP und EOPNOTSUPP auf dem Mac und unter Linux
        Err(e) if matches!(e.kind(), ErrorKind::Unsupported | ErrorKind::InvalidInput) || cfg!(unix) && matches!(e.raw_os_error(), Some(25 | 45 | 95 | 102)) => Ok(()),
        r => r,
    }
}

fn pause(ms: u64) {
    if cfg!(not(target_arch = "wasm32")) {
        std::thread::sleep(std::time::Duration::from_millis(ms));
    }
}

/// Lehnt der Ordner das Anlegen oder Ersetzen ab? Volle oder verschwundene Datenträger zählen nicht.
fn refuses(e: &std::io::Error) -> bool {
    !in_use(e) && matches!(e.kind(), ErrorKind::PermissionDenied | ErrorKind::AlreadyExists | ErrorKind::Unsupported | ErrorKind::ReadOnlyFilesystem)
}

/// Alte Fassung umbenennen, neue an ihre Stelle setzen. `None`: ging nicht, alles steht wie zuvor.
fn swap_aside(tmp: &Path, target: &Path, ways: &Ways) -> Option<Result<()>> {
    let aside = tmp.with_extension("alt");
    if aside.exists() || (ways.rename)(target, &aside).is_err() {
        return None;
    }
    if (ways.rename)(tmp, target).is_ok() {
        let _ = std::fs::remove_file(&aside);
        return Some(Ok(()));
    }
    if (ways.rename)(&aside, target).is_ok() || std::fs::copy(&aside, target).is_ok() {
        return None;
    }
    let _ = std::fs::remove_file(tmp);
    Some(Err(kept(&aside)))
}

fn kept(copy: &Path) -> std::io::Error {
    std::io::Error::other(format!("Das Speichern ist abgebrochen. Die vorige Fassung liegt hier: {}", copy.display()))
}

/// Überschreibt die Datei selbst. `None`: ging nicht, die alte Fassung steht unverändert da.
fn write_in_place(target: &Path, bytes: &[u8], ways: &Ways) -> Option<Result<()>> {
    let old = std::fs::read(target).ok()?;
    let dir = ways.keep.as_ref()?;
    std::fs::create_dir_all(dir).ok()?;
    let (copy, mut file) = stage(&dir.join("x"), ".").ok()?;
    let saved = file.write_all(&old).and_then(|()| flush(&file));
    drop(file);
    let write = |b: &[u8]| (ways.write)(target, b).is_ok() && std::fs::read(target).is_ok_and(|now| now == b);
    let done = if saved.is_err() {
        None
    } else if write(bytes) {
        Some(Ok(()))
    } else if std::fs::read(target).is_ok_and(|now| now == old) || write(&old) {
        None
    } else {
        // die Endung der Map, damit sich die Sicherung öffnen lässt
        let named = target.extension().map(|x| copy.with_extension(x)).filter(|to| std::fs::rename(&copy, to).is_ok());
        return Some(Err(kept(&named.unwrap_or(copy))));
    };
    let _ = std::fs::remove_file(&copy);
    done
}

fn write_into(target: &Path, bytes: &[u8]) -> Result<()> {
    let mut f = std::fs::OpenOptions::new().write(true).open(target)?;
    f.write_all(bytes)?;
    f.set_len(bytes.len() as u64)?;
    flush(&f)
}

/// Wie [`replace`] für Ausgaben. Geräte werden direkt beschrieben, ebenso Dateien in einem Ordner, in dem
/// nichts Neues angelegt werden darf und für die es keine Sicherung geben kann.
pub fn output(path: &Path, bytes: &[u8]) -> Result<()> {
    if std::fs::metadata(path).is_ok_and(|m| !m.is_file()) {
        return std::fs::write(path, bytes);
    }
    match replace(path, bytes) {
        Err(e) if e.kind() == ErrorKind::PermissionDenied && path.is_file() => std::fs::write(path, bytes),
        r => r,
    }
}

/// Kein gewöhnlicher Inhalt: ein Gerät oder eine Leitung (Pipe, Socket) zwischen Programmen
const NO_FILE: &str = "Das ist ein Gerät oder eine Pipe, keine Datei";

/// Liest eine Datei, die jemand ausgesucht hat. Ein Gerät oder eine Pipe wird abgelehnt: Darauf wartete
/// das Programm sonst ohne Ende, oder der Speicher liefe voll.
pub fn read(path: impl AsRef<Path>) -> Result<Vec<u8>> {
    let path = path.as_ref();
    if std::fs::metadata(path).is_ok_and(|m| !m.is_file() && !m.is_dir()) {
        return Err(std::io::Error::new(ErrorKind::InvalidInput, NO_FILE));
    }
    std::fs::read(path)
}

/// Wie [`read`], als Text in UTF-8.
pub fn read_text(path: impl AsRef<Path>) -> Result<String> {
    String::from_utf8(read(path)?).map_err(|e| std::io::Error::new(ErrorKind::InvalidData, e))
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
        ErrorKind::InvalidData => Err(format!("{p}: Das ist keine lesbare Textdatei")),
        _ => Err(format!("{p}: {e}")),
    };
    why.unwrap_err()
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn devices_and_pipes_are_refused() {
        let d = std::env::temp_dir().join(format!("mindfrei-pipe-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let pipe = d.join("Plan.mm");
        if std::process::Command::new("mkfifo").arg(&pipe).status().is_ok_and(|s| s.success()) {
            assert!(crate::engine::Session::open(&pipe).is_err_and(|e| e.ends_with(NO_FILE)));
            assert!(read_text(&pipe).is_err());
        }
        assert!(read("/dev/zero").is_err());
        std::fs::write(d.join("a.txt"), "ä").unwrap();
        assert_eq!(read_text(d.join("a.txt")).unwrap(), "ä");
        std::fs::remove_dir_all(d).unwrap();
    }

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

    fn no(kind: ErrorKind) -> Result<()> {
        Err(kind.into())
    }

    /// Ein Netzlaufwerk, das Schritt für Schritt mehr verweigert.
    #[test]
    fn a_share_that_refuses_to_replace_still_saves() {
        let d = std::env::temp_dir().join(format!("mindfrei-share-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let keep = Some(d.join("Sicherungen"));
        let f = d.join("Plan.mm");
        let is = |want: &[u8]| std::fs::read(&f).unwrap() == want;
        let files = || std::fs::read_dir(&d).unwrap().filter(|x| x.as_ref().unwrap().path().is_file()).count();
        let copies = || std::fs::read_dir(d.join("Sicherungen")).map_or(0, Iterator::count);
        std::fs::write(&f, "eine lange alte Fassung").unwrap();

        // nur das Überschreiben beim Umbenennen
        let no_replace = |a: &Path, b: &Path| if b.exists() { no(ErrorKind::PermissionDenied) } else { std::fs::rename(a, b) };
        replace_by(&f, b"zwei", &Ways { rename: &no_replace, write: &|_, _| panic!("nicht nötig"), keep: keep.clone(), hidden: &marked_hidden }).unwrap();
        assert!(is(b"zwei") && files() == 1);

        // jedes Umbenennen: direkt, mit Sicherung, die danach wieder weg ist
        let never = |_: &Path, _: &Path| no(ErrorKind::PermissionDenied);
        replace_by(&f, b"drei", &Ways { rename: &never, write: &write_into, keep: keep.clone(), hidden: &marked_hidden }).unwrap();
        assert!(is(b"drei") && files() == 1 && copies() == 0);

        // ohne Sicherung wird nicht überschrieben
        assert!(replace_by(&f, b"vier", &Ways { rename: &never, write: &write_into, keep: None, hidden: &marked_hidden }).is_err());
        assert!(is(b"drei"));

        // das Schreiben bricht einmal mittendrin ab: Die alte Fassung kommt zurück
        let tries = std::cell::Cell::new(0);
        let breaks = |p: &Path, b: &[u8]| {
            tries.set(tries.get() + 1);
            if tries.get() > 1 { write_into(p, b) } else { std::fs::write(p, &b[..1]).and(no(ErrorKind::ConnectionReset)) }
        };
        assert!(replace_by(&f, b"vier", &Ways { rename: &never, write: &breaks, keep: keep.clone(), hidden: &marked_hidden }).is_err());
        assert!(is(b"drei") && copies() == 0 && files() == 1);

        // die Verbindung bleibt weg: Die Meldung nennt die Sicherung
        let gone = |p: &Path, _: &[u8]| std::fs::write(p, "x").and(no(ErrorKind::ConnectionReset));
        let e = replace_by(&f, b"vier", &Ways { rename: &never, write: &gone, keep: keep.clone(), hidden: &marked_hidden }).unwrap_err().to_string();
        let copy = PathBuf::from(e.split_once("liegt hier: ").unwrap().1);
        assert!(std::fs::read(&copy).unwrap() == b"drei" && copy.extension().unwrap() == "mm");

        // beiseitegelegt, dann reißt die Verbindung ab: zurück an den alten Platz
        std::fs::write(&f, "drei").unwrap();
        let once = std::cell::Cell::new(0);
        let half = |a: &Path, b: &Path| {
            once.set(once.get() + 1);
            if matches!(once.get(), 4 | 6) { std::fs::rename(a, b) } else { no(ErrorKind::PermissionDenied) }
        };
        assert!(replace_by(&f, b"vier", &Ways { rename: &half, write: &write_into, keep: None, hidden: &marked_hidden }).is_err());
        assert!(is(b"drei") && files() == 1);

        // volle Platte ist kein Grund für einen Umweg
        let full = |_: &Path, _: &Path| no(ErrorKind::StorageFull);
        assert!(replace_by(&f, b"vier", &Ways { rename: &full, write: &write_into, keep, hidden: &marked_hidden }).is_err());
        assert!(is(b"drei") && files() == 1);
        std::fs::remove_dir_all(&d).unwrap();
    }

    /// Ein Netzlaufwerk, das jede Datei mit Punkt am Anfang als versteckt markiert.
    #[test]
    fn a_share_that_hides_dotfiles_does_not_hide_the_document() {
        let d = std::env::temp_dir().join(format!("mindfrei-versteckt-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let f = d.join("Plan.mm");
        let from = std::cell::RefCell::new(String::new());
        let rename = |a: &Path, b: &Path| {
            *from.borrow_mut() = a.file_name().unwrap().to_string_lossy().into_owned();
            std::fs::rename(a, b)
        };
        let dot = |p: &Path| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.'));
        let save = |hidden: &dyn Fn(&Path) -> bool| replace_by(&f, b"neu", &Ways { rename: &rename, write: &|_, _| panic!("nicht nötig"), keep: None, hidden }).unwrap();
        // neu angelegt und überschrieben
        for _ in 0..2 {
            save(&dot);
            assert!(from.borrow().starts_with("~mindfrei-"), "{}", from.borrow());
        }
        // von Hand versteckt: bleibt so
        save(&|_| true);
        assert!(from.borrow().starts_with(".mindfrei-"));
        save(&marked_hidden);
        assert!(from.borrow().starts_with(".mindfrei-"));
        assert_eq!(std::fs::read_dir(&d).unwrap().count(), 1, "keine Nebendatei bleibt liegen");
        std::fs::remove_dir_all(&d).unwrap();
    }

    fn tempfile_dir() -> PathBuf {
        let d = std::env::temp_dir().join(format!("mindfrei-disk-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }
}
