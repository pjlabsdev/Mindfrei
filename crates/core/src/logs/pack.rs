//! Alle Protokolle in einer Zip-Datei, etwa als Anhang einer E-Mail.

use super::{list, name, FOLDER, NONE};
use crate::engine::Result;
use std::io::Write as _;
use std::path::{Path, PathBuf};

/// Größere Anhänge weisen viele Postfächer ab.
const MOST: usize = 18 * 1024 * 1024;

#[derive(Debug)]
pub struct Packed {
    pub path: PathBuf,
    /// eingepackte Dateien
    pub files: usize,
    /// ältere, die nicht mehr hineinpassten
    pub left_out: usize,
    pub bytes: usize,
}

/// Packt alle Protokolle aus `dir` und die Absturzberichte `extra` nach `to`, ohne Angabe in den
/// Ordner der Protokolle; ältere Pakete dort fallen weg. Wird es zu groß, fehlen die ältesten.
pub fn pack(dir: &Path, extra: &[PathBuf], to: Option<&Path>) -> Result<Packed> {
    let mut files: Vec<PathBuf> = list(dir).into_iter().rev().map(|l| l.1).collect();
    if files.is_empty() {
        return Err(NONE.into());
    }
    let reports = extra.iter().filter(|p| p.is_file()).count();
    files.splice(0..0, extra.iter().filter(|p| p.is_file()).cloned());
    let all = files.len();
    let bytes = loop {
        let bytes = zipped(&files)?;
        if bytes.len() <= MOST || files.len() <= reports + 1 {
            break bytes;
        }
        // die neuesten stehen vorn
        files.truncate((files.len() * 2 / 3).max(reports + 1));
    };
    let path = match to {
        Some(p) => p.to_path_buf(),
        None => {
            for old in std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| own(p)) {
                let _ = std::fs::remove_file(old);
            }
            dir.join(format!("Mindfrei-{FOLDER}_{}.zip", chrono::Local::now().format("%Y-%m-%d_%H-%M-%S")))
        }
    };
    crate::disk::output(&path, &bytes).map_err(|e| crate::disk::failed(&path, &e))?;
    Ok(Packed { path, files: files.len(), left_out: all - files.len(), bytes: bytes.len() })
}

/// Ein früheres Paket
fn own(p: &Path) -> bool {
    let n = name(p);
    n.starts_with(&format!("Mindfrei-{FOLDER}_")) && n.ends_with(".zip")
}

fn zipped(files: &[PathBuf]) -> Result<Vec<u8>> {
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let how = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    for f in files {
        // die laufende Datei wächst weiter: was jetzt darin steht, zählt
        let bytes = crate::disk::read(f).map_err(|e| crate::disk::failed(f, &e))?;
        z.start_file(name(f), how).map_err(|e| e.to_string())?;
        z.write_all(&bytes).map_err(|e| e.to_string())?;
    }
    Ok(z.finish().map_err(|e| e.to_string())?.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_log_is_in_the_archive() {
        let d = std::env::temp_dir().join(format!("mindfrei-paket-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        assert!(pack(&d, &[], None).unwrap_err().contains("noch kein Protokoll"));
        for n in ["Mindfrei_a.log", "Mindfrei_b.log", "Notizen.txt", "Mindfrei-Protokolle_alt.zip"] {
            std::fs::write(d.join(n), n).unwrap();
        }
        let crash = d.join("Absturzbericht.txt");
        std::fs::write(&crash, "Stelle: x.rs:1").unwrap();
        let p = pack(&d, &[crash, d.join("fehlt.txt")], None).unwrap();
        assert_eq!((p.files, p.left_out), (3, 0));
        let z = zip::ZipArchive::new(std::fs::File::open(&p.path).unwrap()).unwrap();
        let mut names: Vec<String> = z.file_names().map(|n| n.unwrap().to_string()).collect();
        names.sort();
        assert_eq!(names, ["Absturzbericht.txt", "Mindfrei_a.log", "Mindfrei_b.log"]);
        // das alte Paket ist weg, fremde Dateien bleiben
        assert!(!d.join("Mindfrei-Protokolle_alt.zip").exists() && d.join("Notizen.txt").exists());
        let _ = std::fs::remove_dir_all(d);
    }
}
