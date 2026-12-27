//! Vorschaubilder der Liste: Jede Datei wird im Hintergrund gelesen, je Ordner nacheinander, damit ein
//! getrenntes Netzlaufwerk nichts aufhält. Gezeichnet wird eine schlanke Kopie: tiefe Ebenen
//! eingeklappt, Fotos klein. Keine Vorschau gibt es für Dateien mit Kennwort, sehr große Dateien und
//! solche, die nur in der Cloud liegen: Für ein Bildchen lädt Mindfrei nichts herunter.

use crate::app::ribbon::Shot;
use crate::app::Mindfrei;
use mindfrei_core::{engine::Session, model::Map};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, SystemTime};

/// Größere Dateien bleiben ohne Vorschau
const MAX_BYTES: u64 = 20 * 1024 * 1024;
/// So viele Punkte zeigt eine Vorschau höchstens
const MAX_NODES: usize = 250;
/// Längste Seite eines Fotos in der Vorschau
const PHOTO: u32 = 240;
/// So lange gilt ein Stand, danach wird gefragt, ob sich die Datei geändert hat
const FRESH: Duration = Duration::from_secs(5);

/// Woran eine Änderung der Datei zu erkennen ist
type Stamp = Option<(SystemTime, u64)>;

struct Seen {
    stamp: Stamp,
    map: Option<Arc<Map>>,
    asked: Instant,
}

#[derive(Default)]
struct State {
    seen: HashMap<String, Seen>,
    /// Ordner, aus denen gerade gelesen wird
    busy: HashSet<PathBuf>,
}

static STATE: LazyLock<Mutex<State>> = LazyLock::new(Mutex::default);

fn state() -> MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Angeordnete Vorschau je Datei mit der Map, aus der sie entstand
pub(in crate::app) type Shots = HashMap<String, (Arc<Map>, Arc<Shot>)>;

/// Vor dem Zeichnen der Liste: liest, was fehlt oder sich geändert haben kann.
pub(in crate::app) fn ask(ctx: &egui::Context, files: &[String]) {
    let mut due: BTreeMap<PathBuf, Vec<String>> = BTreeMap::new();
    let mut state = state();
    state.seen.retain(|f, s| files.contains(f) || s.asked.elapsed() < Duration::from_secs(60));
    for f in files {
        let dir = Path::new(f).parent().map(Path::to_path_buf).unwrap_or_default();
        if !state.busy.contains(&dir) && state.seen.get(f).is_none_or(|s| s.asked.elapsed() >= FRESH) {
            due.entry(dir).or_default().push(f.clone());
        }
    }
    for (dir, files) in due {
        let (ctx, of) = (ctx.clone(), dir.clone());
        let work = move || {
            for f in files {
                refresh(&f, &ctx);
            }
            self::state().busy.remove(&of);
        };
        if cfg!(test) {
            drop(state);
            work();
            state = self::state();
        } else if std::thread::Builder::new().name("vorschau".into()).spawn(work).is_ok() {
            state.busy.insert(dir);
        }
    }
}

/// Liest eine Datei neu, wenn sie sich geändert hat.
fn refresh(file: &str, ctx: &egui::Context) {
    let path = Path::new(file);
    let stamp = stamp(path);
    if let Some(s) = state().seen.get_mut(file) {
        s.asked = Instant::now();
        if s.stamp == stamp {
            return;
        }
    }
    // eine beschädigte Datei darf den Faden nicht mitnehmen, sonst bliebe ihr Ordner für immer belegt
    let map = stamp.and_then(|_| std::panic::catch_unwind(|| read(path)).ok().flatten()).map(Arc::new);
    state().seen.insert(file.to_string(), Seen { stamp, map, asked: Instant::now() });
    ctx.request_repaint();
}

/// `None`, wenn es die Datei nicht gibt oder sie keine Vorschau bekommt.
fn stamp(path: &Path) -> Stamp {
    let m = std::fs::metadata(path).ok()?;
    (m.is_file() && m.len() <= MAX_BYTES && !only_in_cloud(&m)).then_some((m.modified().ok()?, m.len()))
}

/// Platzhalter eines Cloud-Ordners: Lesen lüde die Datei erst herunter.
#[cfg(windows)]
fn only_in_cloud(m: &std::fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt as _;
    // FILE_ATTRIBUTE_OFFLINE, RECALL_ON_OPEN, RECALL_ON_DATA_ACCESS
    m.file_attributes() & (0x1000 | 0x4_0000 | 0x40_0000) != 0
}

#[cfg(target_os = "macos")]
fn only_in_cloud(m: &std::fs::Metadata) -> bool {
    use std::os::macos::fs::MetadataExt as _;
    // SF_DATALESS
    m.st_flags() & 0x4000_0000 != 0
}

#[cfg(not(any(windows, target_os = "macos")))]
fn only_in_cloud(_: &std::fs::Metadata) -> bool {
    false
}

fn read(path: &Path) -> Option<Map> {
    let mut map = Session::open(path).ok()?.map;
    map.pages.clear();
    slim(&mut map, path.parent());
    Some(map)
}

/// Klappt Ebenen ein, bis wenige Punkte bleiben, und verkleinert die Fotos.
fn slim(map: &mut Map, dir: Option<&Path>) {
    let mut level = vec![map.root];
    let mut shown = 0;
    while !level.is_empty() {
        shown += level.len();
        let next: Vec<_> = level.iter().filter(|&&id| !map.nodes[id].folded).flat_map(|&id| map.nodes[id].children.iter().copied()).collect();
        if shown + next.len() > MAX_NODES {
            for id in level {
                map.nodes[id].folded = true;
            }
            break;
        }
        level = next;
    }
    for id in 0..map.nodes.len() {
        let Some(key) = map.nodes[id].image.clone() else { continue };
        if !mindfrei_core::media::is_clipart(&key) {
            map.nodes[id].image = small(&key, dir).map(Into::into);
        }
    }
}

/// Foto als kleines eingebettetes Bild; `None`, wenn es nicht zu lesen ist.
fn small(key: &str, dir: Option<&Path>) -> Option<String> {
    let bytes = match mindfrei_core::media::data_uri_bytes(key) {
        Some((bytes, _)) => bytes,
        None => {
            let path = dir.map_or_else(|| PathBuf::from(key), |d| d.join(key));
            stamp(&path)?;
            mindfrei_core::media::upright(mindfrei_core::disk::read(&path).ok()?)
        }
    };
    let img = image::load_from_memory(&bytes).ok()?;
    let img = if img.width().max(img.height()) > PHOTO { img.thumbnail(PHOTO, PHOTO) } else { img };
    let mut out = std::io::Cursor::new(Vec::new());
    img.write_to(&mut out, image::ImageFormat::Png).ok()?;
    Some(format!("data:image/png;base64,{}", mindfrei_core::media::base64_encode(out.get_ref())))
}

impl Mindfrei {
    /// Vorschau einer Datei der Liste. Angeordnet wird je Bild höchstens eine neue, sonst stockt die
    /// Seite beim ersten Öffnen.
    pub(in crate::app) fn recent_shot(&mut self, p: &egui::Painter, file: &str, may_arrange: &mut bool) -> Option<Arc<Shot>> {
        let map = state().seen.get(file)?.map.clone()?;
        if let Some((of, shot)) = self.recent_shots.get(file) {
            if Arc::ptr_eq(of, &map) {
                return Some(shot.clone());
            }
        }
        if !std::mem::take(may_arrange) {
            p.ctx().request_repaint();
            return None;
        }
        let shot = Arc::new(Shot::wrapped(self, p, (*map).clone()));
        self.recent_shots.insert(file.to_string(), (map, shot.clone()));
        Some(shot)
    }
}

#[cfg(test)]
mod tests;
