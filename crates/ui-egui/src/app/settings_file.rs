//! Schutz der Einstellungsdatei. eframe schreibt `app.ron` direkt: Bricht das ab (Stromausfall, volle
//! Platte), bleibt eine leere oder halbe Datei, und Mindfrei begänne ohne ein Wort mit den
//! Standardwerten. Darum liegt daneben eine Kopie des letzten lesbaren Stands, aus der Mindfrei die
//! Einstellungen beim Start zurückholt.

use super::Settings;
use mindfrei_core::disk;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime};

/// So oft wird die Sicherung höchstens erneuert.
const PAUSE: Duration = Duration::from_secs(600);

/// Was beim Start mit der Datei war.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Found {
    /// lesbar oder noch gar nicht da
    Fine,
    /// beschädigt, aus der Sicherung wiederhergestellt
    Restored,
    /// beschädigt, und es gibt keine brauchbare Sicherung
    Lost,
}

struct Kept {
    path: PathBuf,
    found: Found,
    /// Stand der Datei, der schon gesichert ist, und wann zuletzt nachgesehen wurde
    saved: Option<SystemTime>,
    looked: Instant,
}

static KEPT: Mutex<Option<Kept>> = Mutex::new(None);

/// Vor dem ersten Lesen der Einstellungen: sichern oder zurückholen.
pub(crate) fn guard(options: &eframe::NativeOptions) {
    let path = options.persistence_path.clone().or_else(|| {
        let id = options.viewport.app_id.as_deref().unwrap_or("Mindfrei");
        eframe::storage_dir(id).map(|d| d.join("app.ron"))
    });
    let Some(path) = path else { return };
    let found = check(&path);
    let kept = Kept { saved: changed(&path), path, found, looked: Instant::now() };
    *KEPT.lock().unwrap_or_else(|e| e.into_inner()) = Some(kept);
}

/// Was der Start ergab, für den Hinweis im Fenster; danach gilt es als gemeldet.
pub(crate) fn take_found() -> Found {
    let mut kept = KEPT.lock().unwrap_or_else(|e| e.into_inner());
    kept.as_mut().map_or(Found::Fine, |k| std::mem::replace(&mut k.found, Found::Fine))
}

/// Während der Arbeit: ab und zu den zuletzt geschriebenen Stand sichern, bevor ein neuer kommt.
pub(crate) fn keep() {
    let mut kept = KEPT.lock().unwrap_or_else(|e| e.into_inner());
    let Some(k) = kept.as_mut().filter(|k| k.looked.elapsed() >= PAUSE) else { return };
    k.looked = Instant::now();
    let now = changed(&k.path);
    if now != k.saved && back_up(&k.path) {
        k.saved = now;
    }
}

fn changed(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}

fn backup_of(path: &Path) -> PathBuf {
    path.with_extension("sicherung.ron")
}

/// Lässt sich das als Einstellungen lesen?
fn readable(bytes: &[u8]) -> bool {
    let Ok(all) = ron::de::from_bytes::<HashMap<String, String>>(bytes) else { return false };
    // ohne eigenen Eintrag stehen nur Fensterlage und Ähnliches darin
    all.get(eframe::APP_KEY).is_none_or(|s| ron::from_str::<Settings>(s).is_ok())
}

/// Sichert die Datei, wenn sie lesbar ist. Eine gute Sicherung ersetzt nie eine kaputte Datei.
fn back_up(path: &Path) -> bool {
    let Some(bytes) = disk::read(path).ok().filter(|b| readable(b)) else { return false };
    let to = backup_of(path);
    std::fs::read(&to).is_ok_and(|old| old == bytes) || disk::replace(&to, &bytes).is_ok()
}

fn check(path: &Path) -> Found {
    let bytes = match disk::read(path) {
        Ok(b) => b,
        // noch nie gestartet, von Hand gelöscht oder gerade nicht lesbar: nichts anfassen
        Err(_) => return Found::Fine,
    };
    if readable(&bytes) {
        back_up(path);
        return Found::Fine;
    }
    // die beschädigte Datei bleibt zum Nachsehen liegen
    if !bytes.is_empty() {
        let _ = disk::replace(&path.with_extension("defekt.ron"), &bytes);
    }
    let good = disk::read(backup_of(path)).ok().filter(|b| readable(b));
    if good.is_some_and(|b| disk::replace(path, &b).is_ok()) { Found::Restored } else { Found::Lost }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(author: &str) -> Vec<u8> {
        let s = Settings { author: Some(author.into()), ..Default::default() };
        let all = HashMap::from([(eframe::APP_KEY.to_string(), ron::to_string(&s).unwrap())]);
        ron::to_string(&all).unwrap().into_bytes()
    }

    #[test]
    fn a_damaged_settings_file_comes_back_from_its_backup() {
        let dir = std::env::temp_dir().join(format!("mindfrei-einstellungen-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("app.ron");
        // der erste Start: nichts da, nichts angelegt
        assert_eq!(check(&path), Found::Fine);
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);

        let good = file("Ada");
        std::fs::write(&path, &good).unwrap();
        assert_eq!(check(&path), Found::Fine);
        assert_eq!(std::fs::read(backup_of(&path)).unwrap(), good);

        // leer, abgeschnitten, kein Text, lesbare Hülle mit unlesbarem Inhalt
        let shell = ron::to_string(&HashMap::from([(eframe::APP_KEY.to_string(), "(author: 5".to_string())])).unwrap();
        for bad in [&b""[..], &good[..good.len() / 2], b"\xff\0\xfe", shell.as_bytes()] {
            std::fs::write(&path, bad).unwrap();
            assert!(!back_up(&path), "eine kaputte Datei ersetzt nie die Sicherung");
            assert_eq!(check(&path), Found::Restored);
            assert_eq!(std::fs::read(&path).unwrap(), good);
        }
        assert_eq!(std::fs::read(path.with_extension("defekt.ron")).unwrap(), shell.as_bytes());

        // ein neuer Stand wird zur neuen Sicherung
        let newer = file("Bo");
        std::fs::write(&path, &newer).unwrap();
        assert!(back_up(&path));
        assert_eq!(std::fs::read(backup_of(&path)).unwrap(), newer);

        // ohne brauchbare Sicherung sagt Mindfrei, dass die Standardwerte gelten
        std::fs::write(&path, "").unwrap();
        std::fs::write(backup_of(&path), "x").unwrap();
        assert_eq!(check(&path), Found::Lost);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
