//! Logdateien: je Start eine, bei 10 MB geht es in der nächsten weiter; die ältesten fallen weg.

use std::io::{Seek as _, SeekFrom, Write as _};
use mindfrei_core::logs::{list as logs, PREFIX};
use std::path::{Path, PathBuf};

/// ab dieser Größe beginnt eine neue Datei
const MAX_BYTES: u64 = 10 * 1024 * 1024;
/// so viele Dateien bleiben liegen
const MAX_FILES: usize = 20;

#[derive(Default)]
pub(super) struct Out {
    pub(super) path: Option<PathBuf>,
    pub(super) trouble: Option<String>,
    file: Option<std::fs::File>,
    dir: PathBuf,
    base: String,
    part: usize,
    bytes: u64,
    limit: u64,
    /// ab hier ist die Datei vorläufig
    draft: Option<u64>,
    /// erste Zeile: Version und System stehen in jeder Datei, auch in einer Fortsetzung
    head: Option<String>,
}

impl Out {
    pub(super) fn open(&mut self, dir: &Path) {
        self.open_with(dir, MAX_BYTES);
    }

    pub(super) fn open_with(&mut self, dir: &Path, limit: u64) {
        self.dir = dir.to_path_buf();
        self.limit = limit;
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.base = format!("{PREFIX}{}", chrono::Local::now().format("%Y-%m-%d_%H-%M-%S"));
        }
        self.next();
    }

    fn next(&mut self) {
        self.file = None;
        let opened = std::fs::create_dir_all(&self.dir).and_then(|()| loop {
            self.part += 1;
            let name = if self.part == 1 { format!("{}.log", self.base) } else { format!("{}_{}.log", self.base, self.part) };
            let path = self.dir.join(name);
            // nie in die Datei eines zweiten Fensters schreiben
            match std::fs::OpenOptions::new().write(true).create_new(true).open(&path) {
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists && self.part < 1000 => {}
                r => break r.map(|f| (f, path)),
            }
        });
        match opened {
            Ok((f, path)) => {
                self.file = Some(f);
                self.path = Some(path);
                self.bytes = 0;
                prune(&self.dir, MAX_FILES, self.path.as_deref());
            }
            Err(e) => {
                self.path = None;
                self.trouble = Some(e.to_string());
            }
        }
    }

    /// Ungepuffert: Nach einem Absturz steht auch die letzte Zeile in der Datei.
    pub(super) fn line(&mut self, line: &str) {
        self.undo_draft();
        if self.bytes > 0 && self.bytes + line.len() as u64 > self.limit {
            self.next();
            if let Some(h) = self.head.clone() {
                self.write(&h);
            }
        }
        self.head.get_or_insert_with(|| line.to_string());
        self.write(line);
    }

    /// Zeilen, die sich noch ändern können. Sie bleiben nur stehen, wenn Mindfrei jetzt einfriert
    /// oder beendet wird; die nächste Zeile ersetzt sie.
    pub(super) fn draft(&mut self, lines: &[String]) {
        self.undo_draft();
        self.draft = Some(self.bytes);
        for l in lines {
            self.write(l);
        }
    }

    fn undo_draft(&mut self) {
        let Some(at) = self.draft.take().filter(|at| *at != self.bytes) else { return };
        let Some(f) = &mut self.file else { return };
        if f.set_len(at).and_then(|()| f.seek(SeekFrom::Start(at))).is_ok() {
            self.bytes = at;
        }
    }

    fn write(&mut self, line: &str) {
        let Some(f) = &mut self.file else { return };
        match f.write_all(format!("{line}\n").as_bytes()) {
            Ok(()) => self.bytes += line.len() as u64 + 1,
            // volle Platte: nicht bei jeder Zeile erneut versuchen, das Fenster zeigt den Grund
            Err(e) => {
                self.trouble = Some(e.to_string());
                self.file = None;
            }
        }
    }
}

fn prune(dir: &Path, keep: usize, current: Option<&Path>) {
    let list = logs(dir);
    let extra = list.len().saturating_sub(keep);
    for (_, p, _) in list.iter().filter(|l| Some(l.1.as_path()) != current).take(extra) {
        let _ = std::fs::remove_file(p);
    }
}

/// Zahl und Größe der Logdateien im Ordner.
pub(crate) fn folder_size(dir: &Path) -> (usize, u64) {
    let list = logs(dir);
    (list.len(), list.iter().map(|l| l.2).sum())
}

/// Löscht alle Logdateien außer der laufenden.
pub(crate) fn clear_old(dir: &Path, current: Option<&Path>) {
    prune(dir, 0, current);
}
