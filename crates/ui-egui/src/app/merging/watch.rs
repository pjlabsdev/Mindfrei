//! Beobachtet die Datei der offenen Mindmap: Was andere speichern, kommt von selbst herein.
//! Lesen und Schreiben im Ordner geschieht in einem eigenen Thread, denn Netzlaufwerke können warten lassen.

use super::*;
use crate::engine::Session;
use mindfrei_core::merge::{says_conflict, shared_place, siblings, Sign};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::time::{Duration, Instant, SystemTime};

/// So oft wird nach der Datei gesehen.
const LOOK: Duration = Duration::from_secs(2);
/// So oft wird der Ordner durchgesehen: Konfliktkopien und wer noch da ist.
const FOLDER: Duration = Duration::from_secs(10);
/// So oft wird das eigene Zeichen erneuert. Jede Erneuerung gleicht der Cloud-Dienst ab.
const RENEW: Duration = Duration::from_secs(5 * 60);

/// Was Fenster und Thread einander sagen.
#[derive(Default)]
struct Shared {
    path: Option<PathBuf>,
    /// Prüfsumme des Inhalts, den das Fenster kennt
    print: Option<u64>,
    name: String,
    /// neuer Inhalt der Datei
    news: Option<(PathBuf, Vec<u8>)>,
    /// mögliche Konfliktkopien, die das Fenster noch nicht angesehen hat
    copies: Vec<PathBuf>,
    others: Vec<String>,
    sign: Option<Sign>,
}

#[derive(Default)]
pub(in crate::app) struct Watch {
    shared: Arc<Mutex<Shared>>,
    started: bool,
}

impl Drop for Watch {
    fn drop(&mut self) {
        self.leave();
    }
}

impl Watch {
    fn lock(&self) -> MutexGuard<'_, Shared> {
        self.shared.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Nimmt das eigene Zeichen weg, auch beim Beenden der App.
    pub(in crate::app) fn leave(&self) {
        let mut s = self.lock();
        (s.path, s.sign) = (None, None);
    }

    #[cfg(test)]
    pub(in crate::app) fn is_on(&self) -> bool {
        self.lock().path.is_some()
    }

    fn start(&mut self, ctx: &egui::Context) {
        // Tests sehen selbst nach, sonst hinge ihr Ergebnis an der Uhr
        if self.started || cfg!(any(test, target_arch = "wasm32")) {
            return;
        }
        self.started = true;
        let (shared, wake) = (Arc::downgrade(&self.shared), windows::waker(ctx));
        std::thread::spawn(move || {
            let mut eye = Eye::default();
            while eye.look(&shared, &wake) {
                std::thread::sleep(LOOK);
            }
        });
    }
}

/// Gedächtnis des Threads.
#[derive(Default)]
struct Eye {
    path: Option<PathBuf>,
    /// Zeit und Größe beim letzten Lesen
    seen: Option<(Option<SystemTime>, u64)>,
    folder: Option<Instant>,
    renewed: Option<Instant>,
    /// Kopien mit ihrem Stand, die schon gemeldet sind oder beim Öffnen schon da lagen
    known: Vec<(PathBuf, Option<SystemTime>)>,
}

impl Eye {
    /// `false`: Das Fenster gibt es nicht mehr.
    fn look(&mut self, shared: &Weak<Mutex<Shared>>, wake: &dyn Fn()) -> bool {
        let Some(shared) = shared.upgrade() else { return false };
        let lock = || shared.lock().unwrap_or_else(PoisonError::into_inner);
        let (path, print, name) = { let s = lock(); (s.path.clone(), s.print, s.name.clone()) };
        if path != self.path {
            *self = Eye { path: path.clone(), ..Eye::default() };
            let mut s = lock();
            s.others.clear();
            s.sign = None;
        }
        let Some(path) = path else { return true };
        let mark = std::fs::metadata(&path).ok().map(|m| (m.modified().ok(), m.len()));
        if mark.is_some() && mark != self.seen {
            if let Ok(data) = mindfrei_core::disk::read(&path) {
                self.seen = mark;
                if print.is_some_and(|p| p != Session::print(&data)) {
                    lock().news = Some((path.clone(), data));
                    wake();
                }
            }
        }
        if self.folder.is_none_or(|t| t.elapsed() >= FOLDER) {
            self.look_around(&path, &name, &lock, wake);
        }
        true
    }

    fn look_around<'a>(&mut self, path: &Path, name: &str, lock: &dyn Fn() -> MutexGuard<'a, Shared>, wake: &dyn Fn()) {
        let first = self.folder.is_none();
        self.folder = Some(Instant::now());
        for c in siblings(path) {
            let changed = std::fs::metadata(&c).and_then(|m| m.modified()).ok();
            let entry = (c, changed);
            if self.known.contains(&entry) {
                continue;
            }
            // „Plan 2.mm“ kann auch eine gewollte Kopie sein: nur melden, wenn sie jetzt erst auftaucht
            if !first || says_conflict(path, &entry.0) {
                lock().copies.push(entry.0.clone());
                wake();
            }
            self.known.retain(|k| k.0 != entry.0);
            self.known.push(entry);
        }
        if !shared_place(path) {
            return;
        }
        if self.renewed.is_none_or(|t| t.elapsed() >= RENEW) {
            self.renewed = Some(Instant::now());
            let mut s = lock();
            // inzwischen eine andere Datei offen?
            if s.path.as_deref() == Some(path) {
                match &s.sign {
                    Some(sign) => _ = sign.renew(name),
                    // ohne Schreibrecht im Ordner eben ohne Zeichen
                    None => s.sign = Sign::put(path, name).ok(),
                }
            }
        }
        let mut s = lock();
        let others = Sign::others(path, s.sign.as_ref());
        if s.others != others {
            s.others = others;
            wake();
        }
    }
}

impl Mindfrei {
    /// Einmal je Bild: dem Thread sagen, was offen ist, und übernehmen, was er gefunden hat.
    pub(in crate::app) fn watch_tick(&mut self, ctx: &egui::Context) {
        // eine wiederhergestellte Mindmap gehört noch zu keiner Datei; von mehreren Fenstern derselben Mindmap
        // sieht nur eines nach, die anderen bekommen den Stand von ihm
        let path = self.s.path.clone().filter(|_| self.recovery_file.is_none() && !windows::kept_by_another(self.twin, self.window));
        if path.is_some() {
            self.watch.start(ctx);
        }
        let (print, name) = (self.s.disk_print(), self.comment_author());
        // auch offene Fenster mit eigenen Eingaben und das Verschieben von Linien warten lassen
        let resting = self.at_rest() && !self.window_edits() && self.label_edit.is_none() && self.drag_bend.is_none() && self.drag_map.is_none() && self.marquee.is_none();
        let (news, copies) = {
            let mut s = self.watch.lock();
            if s.path != path {
                *s = Shared { path: path.clone(), ..Shared::default() };
            }
            (s.print, s.name) = (print, name);
            // mitten in einer Eingabe oder beim Ziehen warten
            if !resting || s.news.is_none() && s.copies.is_empty() {
                return;
            }
            (s.news.take(), std::mem::take(&mut s.copies))
        };
        if let Some((_, data)) = news.filter(|n| Some(&n.0) == path.as_ref() && print != Some(Session::print(&n.1))) {
            self.take_over(ctx, &data);
        }
        let asked = &self.conflict_copies;
        // schreibgeschützt geöffnet: Das Ergebnis ließe sich nicht speichern
        let copies: Vec<PathBuf> = copies.into_iter().filter(|c| !self.s.read_only && !asked.contains(c) && self.s.has_news(c)).collect();
        self.conflict_copies.extend(copies);
    }

    /// Übernimmt eine Fassung, die jemand anders gerade in dieselbe Datei gespeichert hat.
    pub(in crate::app) fn take_over(&mut self, ctx: &egui::Context, data: &[u8]) {
        self.s.author = self.comment_author();
        // halb abgeglichen, fremd oder ohne gemeinsamen Stand: beim Speichern fragt Mindfrei
        let Ok(r) = self.s.take_over(data) else { return };
        self.merged();
        self.autosave_pause_until = 0.0;
        if r.is_empty() {
            return;
        }
        self.status = who_changed(&r);
        self.fresh = Fresh { nodes: r.nodes, color: draw::author_color(&r.author), since: ctx.input(|i| i.time) };
    }

    /// Namen der anderen, die dieselbe Mindmap offen haben, für die Statusleiste.
    pub(in crate::app) fn others_here(&self) -> Option<String> {
        let names: Vec<String> = self.watch.lock().others.iter().map(|n| if n.is_empty() { crate::i18n::tr("jemand").to_string() } else { n.clone() }).collect();
        (!names.is_empty()).then(|| crate::i18n::trf("Auch geöffnet: {}", &[&names.join(", ")]))
    }
}

/// „Anna hat 2 Punkte geändert“
fn who_changed(r: &mindfrei_core::merge::Report) -> String {
    use crate::i18n::{tr, trf};
    let who = if r.author.is_empty() { tr("Jemand").to_string() } else { r.author.clone() };
    let mut told = match r.changed + r.added + r.removed {
        0 => trf("{} hat gespeichert", &[&who]),
        1 => trf("{} hat 1 Punkt geändert", &[&who]),
        n => trf("{} hat {} Punkte geändert", &[&who, &n]),
    };
    if r.conflicts > 0 {
        told = format!("{told}. {}", trf("Von beiden geändert: {}, die andere Fassung steht unter „Überprüfen“", &[&r.conflicts]));
    }
    told
}

/// Punkte, die gerade von jemand anderem kamen: Ein Rahmen in dessen Farbe zeigt sie eine Weile.
#[derive(Default)]
pub(in crate::app) struct Fresh {
    nodes: Vec<NodeId>,
    color: Color32,
    since: f64,
}

/// So lange bleibt der Rahmen, das letzte Stück davon verblasst er (Sekunden).
const SHOWN: f64 = 6.0;
const FADES: f64 = 1.5;

impl Fresh {
    pub(in crate::app) fn paint(&mut self, painter: &egui::Painter, rect: impl Fn(NodeId) -> Option<Rect>) {
        if self.nodes.is_empty() {
            return;
        }
        let ctx = painter.ctx();
        let left = self.since + SHOWN - ctx.input(|i| i.time);
        if left <= 0.0 {
            self.nodes.clear();
            return;
        }
        let fading = left < FADES && motion::on();
        let color = if fading { self.color.gamma_multiply((left / FADES) as f32) } else { self.color };
        for r in self.nodes.iter().filter_map(|&n| rect(n)) {
            painter.rect_stroke(r.expand(4.0), CornerRadius::same(8), Stroke::new(2.0, color), StrokeKind::Outside);
        }
        if fading {
            ctx.request_repaint();
        } else {
            let wait = if motion::on() { left - FADES } else { left };
            ctx.request_repaint_after(Duration::from_secs_f64(wait.max(0.01)));
        }
    }
}

#[cfg(test)]
impl Mindfrei {
    /// Ein Blick des Threads, im Test von Hand.
    pub(super) fn look_now(&self, eye: &mut TestEye) {
        eye.0.look(&Arc::downgrade(&self.watch.shared), &|| {});
        eye.0.folder = eye.0.folder.map(|_| Instant::now() - FOLDER);
    }
}

#[cfg(test)]
#[derive(Default)]
pub(super) struct TestEye(Eye);
