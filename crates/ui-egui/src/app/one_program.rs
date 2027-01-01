//! Nur ein laufendes Mindfrei unter Windows und Linux, wie bei Word: Ein Doppelklick auf eine Datei
//! startet dort immer das Programm. Läuft es schon, reicht der neue Start seine Dateien weiter und endet;
//! ohne Datei geht ein weiteres Fenster auf. Auf dem Mac sorgt das System dafür (open_files.rs).
//!
//! Wer die Sperrdatei im Datenordner hält, ist das laufende Programm. Daneben steht, wo es zuhört: ein Port,
//! den nur dieser Rechner erreicht, und ein zufälliges Wort, das nur lesen kann, wer den Ordner lesen darf.
//! Klappt etwas davon nicht, startet Mindfrei wie jedes andere Programm für sich.

use std::fs::{File, TryLockError};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

/// Längste Nachricht: viele Pfade, aber nichts Endloses.
const MAX_BYTES: u64 = 1 << 20;
/// So lange darf das laufende Programm starten oder enden, während ein zweites wartet.
const PATIENCE: Duration = Duration::from_secs(20);

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Answer {
    Taken,
    /// Das laufende Programm reagiert nicht, etwa weil dort ein Dateifenster des Systems offen ist.
    Busy,
}

/// Sperre und Adresse des laufenden Programms.
struct Seat {
    _lock: File,
    address: PathBuf,
}

impl Drop for Seat {
    /// Zuerst die Adresse: Ein gerade gestarteter Prozess kann die Sperre einen Augenblick mit halten, und
    /// bis sie frei ist, soll der nächste Start warten statt den alten Platz anzusprechen.
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.address);
    }
}

static SEAT: Mutex<Option<Seat>> = Mutex::new(None);

/// Dateien, mit denen das Programm gestartet wurde.
pub(super) fn start_files() -> Vec<PathBuf> {
    let here = std::env::current_dir().unwrap_or_default();
    std::env::args_os()
        .skip(1)
        .map(PathBuf::from)
        .filter(|p| p.extension().is_some_and(|e| crate::import::IMPORT_EXT.contains(&e.to_string_lossy().to_lowercase().as_str())))
        .map(|p| here.join(p))
        .collect()
}

/// Vor dem Start der Oberfläche aufrufen. `true`: Ein laufendes Mindfrei hat übernommen, dieses kann enden.
pub fn handed_over() -> bool {
    if cfg!(target_os = "macos") {
        return false;
    }
    let Some(dir) = super::extras::data_dir() else { return false };
    let (seat, done) = join(&dir, &screen(), &start_files(), super::open_files::from_other_start);
    set_seat(seat);
    done
}

fn set_seat(seat: Option<Seat>) {
    *SEAT.lock().unwrap_or_else(PoisonError::into_inner) = seat;
}

/// Das Programm endet oder startet neu: Der nächste Start gilt nicht mehr ihm.
pub(super) fn resign() {
    set_seat(None);
}

/// Der Neustart hat nicht geklappt, das Programm läuft doch weiter.
pub(super) fn stay() {
    if let Some(dir) = super::extras::data_dir().filter(|_| !cfg!(target_os = "macos")) {
        set_seat(sit(&dir, &screen(), super::open_files::from_other_start).ok().flatten());
    }
}

/// Rechner und Bildschirm: Mit gemeinsamem Datenordner soll nichts auf einem fremden Bildschirm aufgehen.
fn screen() -> String {
    let mut h = DefaultHasher::new();
    std::fs::read_to_string("/proc/sys/kernel/hostname").ok().hash(&mut h);
    for v in ["COMPUTERNAME", "SESSIONNAME", "DISPLAY", "WAYLAND_DISPLAY"] {
        std::env::var_os(v).hash(&mut h);
    }
    format!("{:016x}", h.finish())
}

/// Übergibt die Dateien an das laufende Programm oder wird selbst dazu.
fn join(dir: &Path, name: &str, files: &[PathBuf], take: fn(Vec<PathBuf>) -> Answer) -> (Option<Seat>, bool) {
    let start = Instant::now();
    while start.elapsed() < PATIENCE {
        match sit(dir, name, take) {
            Ok(Some(seat)) => return (Some(seat), false),
            Ok(None) => {}
            Err(_) => return (None, false),
        }
        match send(&address(dir, name), files) {
            Some(Answer::Taken) => return (None, true),
            Some(Answer::Busy) => return (None, false),
            // startet oder endet gerade
            None => std::thread::sleep(Duration::from_millis(50)),
        }
    }
    (None, false)
}

fn address(dir: &Path, name: &str) -> PathBuf {
    dir.join(format!("laeuft-{name}.txt"))
}

/// Sperrt und hört zu. `None`: Das tut schon ein anderes Programm.
fn sit(dir: &Path, name: &str, take: fn(Vec<PathBuf>) -> Answer) -> std::io::Result<Option<Seat>> {
    std::fs::create_dir_all(dir)?;
    let lock = File::options().create(true).truncate(false).write(true).open(dir.join(format!("laeuft-{name}.lock")))?;
    match lock.try_lock() {
        Ok(()) => {}
        Err(TryLockError::WouldBlock) => return Ok(None),
        Err(TryLockError::Error(e)) => return Err(e),
    }
    let address = address(dir, name);
    // von einem Absturz übrig
    let _ = std::fs::remove_file(&address);
    let ear = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
    let mut word = [0u8; 16];
    getrandom::getrandom(&mut word).map_err(|e| std::io::Error::other(e.to_string()))?;
    let word: String = word.iter().map(|b| format!("{b:02x}")).collect();
    write_private(&address, &format!("{}\n{word}\n", ear.local_addr()?.port()))?;
    std::thread::Builder::new().name("weitere-starts".into()).spawn(move || {
        for s in ear.incoming().flatten() {
            let _ = hear(s, &word, take);
        }
    })?;
    Ok(Some(Seat { _lock: lock, address }))
}

/// Nur für den eigenen Benutzer lesbar, und nie halb geschrieben zu sehen.
fn write_private(path: &Path, text: &str) -> std::io::Result<()> {
    let part = path.with_extension("neu");
    let _ = std::fs::remove_file(&part);
    let mut o = File::options();
    o.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
    o.open(&part)?.write_all(text.as_bytes())?;
    std::fs::rename(part, path)
}

/// Eine Nachricht: das Wort, dann die Pfade als JSON. Fremde bekommen keine Antwort.
fn hear(mut s: TcpStream, word: &str, take: fn(Vec<PathBuf>) -> Answer) -> std::io::Result<()> {
    s.set_read_timeout(Some(Duration::from_secs(2)))?;
    s.set_write_timeout(Some(Duration::from_secs(2)))?;
    let mut lines = BufReader::new(s.try_clone()?.take(MAX_BYTES)).lines();
    if lines.next().transpose()?.as_deref() != Some(word) {
        return Ok(());
    }
    let Some(files) = lines.next().transpose()?.and_then(|l| serde_json::from_str::<Vec<PathBuf>>(&l).ok()) else { return Ok(()) };
    let answer = match take(files) {
        Answer::Taken => "ja\n",
        Answer::Busy => "nein\n",
    };
    s.write_all(answer.as_bytes())
}

/// `None`: Dort hört gerade niemand zu.
fn send(address: &Path, files: &[PathBuf]) -> Option<Answer> {
    let text = std::fs::read_to_string(address).ok()?;
    let (port, word) = text.trim_end().split_once('\n')?;
    let mut s = TcpStream::connect_timeout(&SocketAddr::from((Ipv4Addr::LOCALHOST, port.parse().ok()?)), Duration::from_secs(2)).ok()?;
    s.set_read_timeout(Some(PATIENCE)).ok()?;
    // ein Pfad, der kein Text ist, lässt sich nicht weitergeben
    let Ok(files) = serde_json::to_string(files) else { return Some(Answer::Busy) };
    s.write_all(format!("{word}\n{files}\n").as_bytes()).ok()?;
    let mut answer = String::new();
    BufReader::new(s.take(16)).read_line(&mut answer).ok()?;
    match answer.trim_end() {
        "ja" => Some(Answer::Taken),
        "nein" => Some(Answer::Busy),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    static GOT: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

    fn take(files: Vec<PathBuf>) -> Answer {
        if files.is_empty() {
            return Answer::Busy;
        }
        GOT.lock().unwrap().extend(files);
        Answer::Taken
    }

    #[test]
    fn a_second_start_hands_its_files_over() {
        let dir = std::env::temp_dir().join(format!("mindfrei-einmal-{}", std::process::id()));
        let files = [PathBuf::from("/tmp/Plan ä.mm"), PathBuf::from("/tmp/Zwei.mm")];
        // von einem Absturz übrig: gilt nicht
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(address(&dir, "a"), "1\nalt\n").unwrap();
        let (first, done) = join(&dir, "a", &files, take);
        assert!(first.is_some() && !done && GOT.lock().unwrap().is_empty());

        let (seat, done) = join(&dir, "a", &files, take);
        assert!(seat.is_none() && done);
        assert_eq!(*GOT.lock().unwrap(), files);
        // reagiert es nicht, startet das zweite für sich
        let (seat, done) = join(&dir, "a", &[], take);
        assert!(seat.is_none() && !done);

        // ohne das Wort hört niemand zu
        let at = std::fs::read_to_string(address(&dir, "a")).unwrap();
        let port = at.lines().next().unwrap();
        std::fs::write(address(&dir, "fremd"), format!("{port}\nfalsch\n")).unwrap();
        assert_eq!(send(&address(&dir, "fremd"), &files), None);
        assert_eq!(GOT.lock().unwrap().len(), 2);

        // ein anderer Bildschirm ist ein anderes Programm, und nach dem Ende ist der Platz frei
        assert!(join(&dir, "b", &files, take).0.is_some());
        let held = first.as_ref().unwrap()._lock.try_clone().unwrap();
        drop(first);
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(200));
            drop(held);
        });
        assert!(join(&dir, "a", &files, take).0.is_some());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
