//! Gibt es die Dateien der Liste noch? Ein getrenntes Netzlaufwerk antwortet erst nach vielen Sekunden:
//! Darauf wartet kein Bild. Gefragt wird im Hintergrund, je Ordner einmal; bis zur Antwort gilt eine
//! Datei als vorhanden.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// So lange gilt eine Antwort
const FRESH: Duration = Duration::from_secs(3);

#[derive(Default)]
struct State {
    seen: HashMap<String, (bool, Instant)>,
    /// Ordner, auf deren Antwort gerade jemand wartet
    asked: HashSet<PathBuf>,
}

#[derive(Clone, Default)]
struct Watch(Arc<Mutex<State>>);

static WATCH: LazyLock<Watch> = LazyLock::new(Watch::default);

impl Watch {
    fn state(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn there(&self, file: &str) -> bool {
        self.state().seen.get(file).is_none_or(|s| s.0)
    }

    /// Fragt nach allen Dateien, deren Antwort fehlt oder alt ist; `changed` meldet neue Antworten.
    fn ask(&self, files: &[String], exists: fn(&Path) -> bool, changed: impl Fn() + Clone + Send + 'static) {
        let mut due: BTreeMap<PathBuf, Vec<String>> = BTreeMap::new();
        let mut state = self.state();
        for f in files {
            let dir = Path::new(f).parent().map(Path::to_path_buf).unwrap_or_default();
            if !state.asked.contains(&dir) && state.seen.get(f).is_none_or(|s| s.1.elapsed() >= FRESH) {
                due.entry(dir).or_default().push(f.clone());
            }
        }
        for (dir, files) in due {
            let (watch, changed, of) = (self.clone(), changed.clone(), dir.clone());
            let started = std::thread::Builder::new().name("dateien-da".into()).spawn(move || {
                for f in files {
                    let there = exists(Path::new(&f));
                    let before = watch.state().seen.insert(f, (there, Instant::now()));
                    if before.is_none_or(|b| b.0) != there {
                        changed();
                    }
                }
                watch.state().asked.remove(&of);
            });
            if started.is_ok() {
                state.asked.insert(dir);
            }
        }
    }
}

/// Vor dem Zeichnen der Liste.
pub(in crate::app) fn ask(ctx: &egui::Context, files: &[String]) {
    if !cfg!(test) {
        let ctx = ctx.clone();
        WATCH.ask(files, Path::exists, move || ctx.request_repaint());
    }
}

/// Nach dem Stand der letzten Antwort.
pub(in crate::app) fn there(file: &str) -> bool {
    if cfg!(test) { Path::new(file).exists() } else { WATCH.there(file) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wait(until: impl Fn() -> bool) {
        let start = Instant::now();
        while !until() {
            assert!(start.elapsed() < Duration::from_secs(20), "keine Antwort");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn a_silent_drive_does_not_hold_up_the_list() {
        static GO: Mutex<()> = Mutex::new(());
        static CALLS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        fn exists(p: &Path) -> bool {
            if p.starts_with("/netz") {
                CALLS.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                drop(GO.lock());
            }
            false
        }
        let files: Vec<String> = ["/netz/a.mm", "/netz/b.mm", "/hier/c.mm"].map(String::from).to_vec();
        let watch = Watch::default();
        let silent = GO.lock().unwrap();
        let start = Instant::now();
        for _ in 0..50 {
            // jedes Bild fragt, das Laufwerk hängt trotzdem nur einmal
            watch.ask(&files, exists, || {});
        }
        assert!(start.elapsed() < Duration::from_secs(5));
        wait(|| !watch.there("/hier/c.mm"));
        assert!(watch.there("/netz/a.mm") && watch.there("/netz/b.mm"), "ohne Antwort gilt sie als vorhanden");
        assert!(CALLS.load(std::sync::atomic::Ordering::SeqCst) <= 1);
        drop(silent);
        wait(|| !watch.there("/netz/a.mm") && !watch.there("/netz/b.mm") && watch.state().asked.is_empty());
    }
}
