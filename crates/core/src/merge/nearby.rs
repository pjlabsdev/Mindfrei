//! Was neben einer Mindmap im selben Ordner liegt: Konfliktkopien der Cloud und Zeichen anderer, die
//! dieselbe Mindmap gerade offen haben.

use super::*;
use crate::engine::{Result, Session};
use std::path::{Path, PathBuf};

/// Wörter, mit denen Cloud-Dienste ihre Konfliktkopien benennen.
const CONFLICT: [&str; 6] = ["conflict", "konflikt", "conflit", "conflicto", "conflito", "conflitto"];
/// Endung der Zeichen „hat die Mindmap offen“
const SIGN: &str = "mindfrei-offen";
/// Endung der Datei daneben: an welchem Punkt. Für sich, denn Mindfrei 0.7 liest das ganze Zeichen als Namen.
const SPOT: &str = "mindfrei-stelle";
/// So lange gilt ein Zeichen, das niemand erneuert (Sekunden).
pub const SIGN_LASTS: u64 = 15 * 60;
/// Reste eines Absturzes räumt nach dieser Zeit weg, wer sie findet (Sekunden).
const SIGN_LEFT: u64 = 24 * 3600;

/// Name zum Vergleichen: Mac und Windows schreiben „ä“ in Dateinamen verschieden.
fn plain(name: &std::ffi::OsStr) -> String {
    crate::model::composed(&name.to_string_lossy()).into_owned()
}

/// Dateien, die dem Namen nach Kopien von `path` sind („Plan-LAPTOP.mm“, „Plan 2.mm“,
/// „Plan (Konfliktkopie).mm“).
pub fn siblings(path: &Path) -> Vec<PathBuf> {
    let (Some(stem), Some(dir)) = (path.file_stem().map(plain), path.parent()) else { return Vec::new() };
    let copy = |p: &PathBuf| {
        let name = p.file_stem().map(plain).unwrap_or_default();
        let rest = name.strip_prefix(stem.as_str()).and_then(|r| r.chars().next());
        p.extension().is_some_and(|e| e.eq_ignore_ascii_case("mm")) && rest.is_some_and(|c| !c.is_alphanumeric())
    };
    let dir = if dir.as_os_str().is_empty() { Path::new(".") } else { dir };
    let mut all: Vec<PathBuf> = std::fs::read_dir(dir).map(|d| d.flatten().map(|e| e.path()).filter(copy).collect()).unwrap_or_default();
    all.sort();
    all
}

/// Nennt sich die Datei selbst eine Konfliktkopie von `path`? OneDrive hängt dafür nur den Namen des
/// Rechners an: „Plan-LAPTOP.mm“. `computer`: Name dieses Rechners.
pub fn says_conflict(path: &Path, copy: &Path, computer: Option<&str>) -> bool {
    let name = |p: &Path| p.file_stem().map(|s| plain(s).to_lowercase()).unwrap_or_default();
    let (own, copy) = (name(path), name(copy));
    copy.strip_prefix(own.as_str()).is_some_and(|rest| {
        // „-LAPTOP“, beim zweiten Mal „-LAPTOP-2“
        let named = |pc: &str| rest.strip_prefix('-').and_then(|r| r.strip_prefix(pc)).is_some_and(|r| r.trim_start_matches('-').chars().all(|c| c.is_ascii_digit()));
        CONFLICT.iter().any(|w| rest.contains(w)) || computer.map(str::to_lowercase).is_some_and(|pc| !pc.is_empty() && named(&pc))
    })
}

impl Session {
    /// Enthält `copy` Änderungen an dieser Mindmap, die hier fehlen, ausgehend von einem gemeinsamen Stand?
    pub fn has_news(&self, copy: &Path) -> bool {
        let Some(other) = crate::disk::read(copy).ok().and_then(|d| Session::from_bytes(&d, self.password.as_deref()).ok()) else { return false };
        !other.line.stand.within(&self.line.stand) && self.shares_past(&other)
    }

    /// Steht alles aus `copy` schon in der gespeicherten Mindmap? Dann liegt die Konfliktkopie nur noch im Weg.
    pub fn is_spent(&self, copy: &Path) -> bool {
        let Some(other) = crate::disk::read(copy).ok().and_then(|d| Session::from_bytes(&d, self.password.as_deref()).ok()) else { return false };
        !self.dirty && other.line.stand.within(&self.line.stand)
    }

    /// Räumt eine übernommene Konfliktkopie weg: Sie liegt danach im Versionsverlauf dieser Mindmap.
    /// Geht nur, wenn nichts darin noch fehlt und das Ergebnis gespeichert ist.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn put_away(&self, copy: &Path) -> Result<()> {
        let path = self.path.as_deref().ok_or("die Map ist noch nicht gespeichert")?;
        if crate::engine::same_file(path, copy) || self.dirty {
            return Err("zuerst speichern".into());
        }
        let data = crate::disk::read(copy).map_err(|e| crate::disk::failed(copy, &e))?;
        let other = Session::from_bytes(&data, self.password.as_deref())?;
        if !other.line.stand.within(&self.line.stand) {
            return Err("die Kopie enthält noch Änderungen, die hier fehlen".into());
        }
        let dir = crate::more::versions_dir(path);
        std::fs::create_dir_all(&dir).map_err(|e| crate::disk::failed(&dir, &e))?;
        let kept = crate::more::backup_of(copy, &dir)?;
        if std::fs::read(&kept).ok().as_deref() != Some(data.as_slice()) {
            return Err(format!("{}: Kopie unvollständig", kept.display()));
        }
        std::fs::remove_file(copy).map_err(|e| crate::disk::failed(copy, &e))
    }
}

/// Liegt die Datei in einem Ordner, den ein Cloud-Dienst abgleicht, oder auf einem Netzlaufwerk?
pub fn shared_place(path: &Path) -> bool {
    const CLOUD: [&str; 24] = ["mobile documents", "cloudstorage", "icloud", "onedrive", "dropbox", "google drive", "googledrive", "nextcloud", "owncloud", "pcloud", "syncthing", "sharepoint", "proton drive", "synologydrive", "kdrive", "tresorit", "magentacloud", "hidrive", "box sync", "my drive", "meine ablage", "mi unidad", "mon drive", "gvfs"];
    let full = path.to_string_lossy().to_lowercase();
    full.starts_with("\\\\") || full.starts_with("/volumes/") || path.parent().is_some_and(|d| d.iter().any(|c| CLOUD.iter().any(|w| c.to_string_lossy().to_lowercase().starts_with(w))))
}

/// Wo jemand gerade ist.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Spot {
    /// Kennung des Punktes, leer: an keinem
    pub uid: String,
    /// schreibt gerade darin
    pub writing: bool,
}

/// Jemand, der dieselbe Mindmap offen hat.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Person {
    /// leer: kein Name eingetragen
    pub name: String,
    pub spot: Spot,
}

/// Zeichen im Ordner der Mindmap: Hier hat sie jemand offen. Es verschwindet mit dem Wert.
#[derive(Debug)]
pub struct Sign {
    file: PathBuf,
}

impl Sign {
    /// `place`: Kennzeichen dieses Rechners. Bleibt nach einem Absturz ein Zeichen liegen, übernimmt es das
    /// nächste Fenster, und niemand sieht sich selbst.
    pub fn put(path: &Path, name: &str, place: &str) -> std::io::Result<Self> {
        let file = path.with_file_name(format!("{}{:012x}.{SIGN}", start(path), hash(&[place.as_bytes()]) >> 16));
        let s = Sign { file };
        s.renew(name)?;
        Ok(s)
    }

    /// Zeigt, dass die Mindmap weiter offen ist.
    pub fn renew(&self, name: &str) -> std::io::Result<()> {
        std::fs::write(&self.file, name.trim())
    }

    /// Zeigt, an welchem Punkt man gerade ist. Darin steht nur dessen Kennung, kein Text.
    pub fn show_spot(&self, spot: &Spot) -> std::io::Result<()> {
        std::fs::write(self.file.with_extension(SPOT), format!("{}\n{}", spot.uid, if spot.writing { "schreibt" } else { "" }))
    }

    pub fn file(&self) -> &Path {
        &self.file
    }

    /// Die anderen, die `path` offen haben. `own`: Datei des eigenen Zeichens.
    pub fn others(path: &Path, own: Option<&Path>) -> Vec<Person> {
        let begins = start(path);
        let Some(dir) = path.parent() else { return Vec::new() };
        let mut all = Vec::new();
        for f in std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()) {
            let name = f.file_name().map(plain).unwrap_or_default();
            if !name.starts_with(&begins) || f.extension().is_none_or(|e| e != SIGN) || own.is_some_and(|o| o == f) {
                continue;
            }
            let age = std::fs::metadata(&f).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).map_or(0, |a| a.as_secs());
            if age > SIGN_LEFT {
                remove(&f);
            } else if age <= SIGN_LASTS {
                let name: String = std::fs::read_to_string(&f).unwrap_or_default().split_whitespace().collect::<Vec<_>>().join(" ").chars().take(60).collect();
                let person = Person { name, spot: read_spot(&f.with_extension(SPOT)) };
                if !all.contains(&person) {
                    all.push(person);
                }
            }
        }
        all.sort_by(|a, b| (&a.name, &a.spot.uid).cmp(&(&b.name, &b.spot.uid)));
        all
    }
}

impl Drop for Sign {
    fn drop(&mut self) {
        remove(&self.file);
    }
}

fn remove(sign: &Path) {
    let _ = std::fs::remove_file(sign.with_extension(SPOT));
    let _ = std::fs::remove_file(sign);
}

/// Halb abgeglichen oder von einer älteren Version: eben ohne Stelle.
fn read_spot(file: &Path) -> Spot {
    let text = std::fs::read_to_string(file).unwrap_or_default();
    let mut lines = text.lines().map(str::trim);
    let uid = lines.next().unwrap_or_default().chars().take(80).collect();
    Spot { uid, writing: lines.next() == Some("schreibt") }
}

/// So beginnen die Namen der Zeichen zu dieser Datei. Der Punkt versteckt sie auf Mac und Linux.
fn start(path: &Path) -> String {
    format!(".{}.", plain(path.file_name().unwrap_or_default()))
}
