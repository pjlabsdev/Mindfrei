//! Beobachtet die Datei der offenen Mindmap: Was andere speichern, kommt von selbst herein.
//! Lesen und Schreiben im Ordner geschieht in einem eigenen Thread, denn Netzlaufwerke können warten lassen.

use super::*;
use crate::engine::Session;
use mindfrei_core::merge::{says_conflict, shared_place, siblings, Person, Sign, Spot};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::time::{Duration, Instant, SystemTime};

/// So oft wird nach der Datei gesehen, zu zweit öfter.
const LOOK: Duration = Duration::from_secs(1);
const LOOK_TOGETHER: Duration = Duration::from_millis(500);
/// So oft wird nach den anderen gesehen, ebenso.
const MEET: Duration = Duration::from_secs(4);
const MEET_TOGETHER: Duration = Duration::from_secs(1);
/// Ein langsames Netzlaufwerk bekommt Pausen: so viel mal so lang, wie das Nachsehen gedauert hat.
const BREATH: u32 = 5;
/// Höchstens so oft geht hinaus, an welchem Punkt man ist: Der Cloud-Dienst gleicht jedes Mal ab.
const SPOT: Duration = Duration::from_secs(2);
/// So oft wird der Ordner nach Konfliktkopien durchgesehen.
const FOLDER: Duration = Duration::from_secs(10);
/// So oft wird das eigene Zeichen erneuert. Jede Erneuerung gleicht der Cloud-Dienst ab.
const RENEW: Duration = Duration::from_secs(5 * 60);

/// So lange wartet das Fenster beim Verlassen darauf, dass das eigene Zeichen verschwindet.
const GOODBYE: Duration = Duration::from_secs(1);

/// Das Fenster fragt `told` in jedem Bild ab: Solange der Thread liest oder schreibt, hält er es nie fest.
/// Sonst friert Mindfrei ein, bis ein langsamer Ordner antwortet.
#[derive(Default)]
struct Desk {
    told: Mutex<Shared>,
    /// eigenes Zeichen im Ordner. Wer beides braucht, nimmt zuerst dieses.
    sign: Mutex<Option<Sign>>,
}

impl Desk {
    fn lock(&self) -> MutexGuard<'_, Shared> {
        self.told.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn sign(&self) -> MutexGuard<'_, Option<Sign>> {
        self.sign.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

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
    /// wie die Datei aussah, als sie hier zuletzt offen war, falls sie sich seitdem geändert hat
    seen: Option<Vec<u8>>,
    others: Vec<Person>,
    /// wo man selbst gerade ist
    here: Spot,
}

impl Shared {
    /// Beim Verlassen: So hat man die Mindmap zuletzt gesehen.
    fn remember(&self) {
        if let (Some(path), Some(print)) = (self.path.as_deref().filter(|p| shared_place(p)), self.print) {
            news::remember(path, print);
        }
    }
}

#[derive(Default)]
pub(in crate::app) struct Watch {
    shared: Arc<Desk>,
    started: bool,
}

impl Drop for Watch {
    fn drop(&mut self) {
        self.leave();
    }
}

impl Watch {
    fn lock(&self) -> MutexGuard<'_, Shared> {
        self.shared.lock()
    }

    /// Nimmt das eigene Zeichen weg, auch beim Beenden der App.
    pub(in crate::app) fn leave(&self) {
        {
            let mut s = self.lock();
            s.remember();
            s.path = None;
        }
        // schreibt der Thread gerade, gibt es vielleicht gleich eines
        if self.shared.sign.try_lock().is_ok_and(|s| s.is_none()) {
            return;
        }
        // der Ordner kann warten lassen, das Fenster nicht
        let (desk, (done, gone)) = (self.shared.clone(), std::sync::mpsc::channel());
        std::thread::spawn(move || {
            *desk.sign() = None;
            _ = done.send(());
        });
        _ = gone.recv_timeout(GOODBYE);
    }

    pub(super) fn is_alone(&self) -> bool {
        self.lock().others.is_empty()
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
            while let Some(pause) = eye.look(&shared, &wake) {
                std::thread::sleep(pause);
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
    /// wann zuletzt nach den anderen gesehen wurde, und wie lange es dauerte
    met: Option<(Instant, Duration)>,
    /// zuletzt gezeigte eigene Stelle und wann
    shown: Option<(Spot, Instant)>,
    renewed: Option<Instant>,
    /// Kopien mit ihrem Stand, die schon gemeldet sind oder beim Öffnen schon da lagen
    known: Vec<(PathBuf, Option<SystemTime>)>,
    /// Prüfsumme des Inhalts, der als zuletzt gesehen gemerkt ist
    kept: Option<u64>,
}

impl Eye {
    /// Sieht nach und sagt, wie lange bis zum nächsten Mal. `None`: Das Fenster gibt es nicht mehr.
    fn look(&mut self, shared: &Weak<Desk>, wake: &dyn Fn()) -> Option<Duration> {
        let desk = shared.upgrade()?;
        let begun = Instant::now();
        let lock = || desk.lock();
        let (path, print, name) = { let s = lock(); (s.path.clone(), s.print, s.name.clone()) };
        if path != self.path {
            *self = Eye { path: path.clone(), ..Eye::default() };
            let old = path.as_deref().filter(|p| shared_place(p)).and_then(news::last_seen);
            *desk.sign() = None;
            let mut s = lock();
            s.others.clear();
            if s.path == path {
                s.seen = old.filter(|o| print.is_some_and(|p| p != Session::print(o)));
                if s.seen.is_some() {
                    wake();
                }
            }
        }
        let Some(path) = path else { return Some(LOOK) };
        if print.is_some() && print != self.kept && shared_place(&path) && print.is_some_and(|p| news::remember(&path, p)) {
            self.kept = print;
        }
        let mark = std::fs::metadata(&path).ok().map(|m| (m.modified().ok(), m.len()));
        if mark.is_some() && mark != self.seen {
            if let Ok(data) = mindfrei_core::disk::read(&path) {
                self.seen = mark;
                if print.is_some_and(|p| p != Session::print(&data)) {
                    crate::devlog::background(crate::i18n::trf("Datei von außen geändert: {}, {}", &[&path.display(), &crate::devlog::mb(data.len() as u64)]));
                    lock().news = Some((path.clone(), data));
                    wake();
                }
            }
        }
        if self.folder.is_none_or(|t| t.elapsed() >= FOLDER) {
            self.look_around(&path, &lock, wake);
        }
        if shared_place(&path) {
            self.meet(&path, &name, &desk, wake);
        }
        let usual = if lock().others.is_empty() { LOOK } else { LOOK_TOGETHER };
        Some(usual.max(begun.elapsed() * BREATH))
    }

    fn look_around<'a>(&mut self, path: &Path, lock: &dyn Fn() -> MutexGuard<'a, Shared>, wake: &dyn Fn()) {
        let first = self.folder.is_none();
        self.folder = Some(Instant::now());
        #[cfg_attr(not(target_os = "macos"), allow(unused_mut))]
        let mut all = siblings(path);
        #[cfg(target_os = "macos")]
        all.extend(icloud::conflicts(path));
        for c in all {
            let changed = std::fs::metadata(&c).and_then(|m| m.modified()).ok();
            let entry = (c, changed);
            if self.known.contains(&entry) {
                continue;
            }
            // „Plan 2.mm“ kann auch eine gewollte Kopie sein: nur melden, wenn sie jetzt erst auftaucht
            if !first || says_conflict(path, &entry.0, copies::computer()) {
                crate::devlog::background(crate::i18n::trf("Mögliche Konfliktkopie gefunden: {}", &[&entry.0.display()]));
                lock().copies.push(entry.0.clone());
                wake();
            }
            self.known.retain(|k| k.0 != entry.0);
            self.known.push(entry);
        }
    }

    /// Zeigt den anderen, dass man da ist und an welchem Punkt, und sieht nach ihnen.
    fn meet(&mut self, path: &Path, name: &str, desk: &Desk, wake: &dyn Fn()) {
        if self.renewed.is_none_or(|t| t.elapsed() >= RENEW) {
            self.renewed = Some(Instant::now());
            let mut sign = desk.sign();
            // inzwischen eine andere Datei offen?
            let here = desk.lock().path.as_deref() == Some(path);
            match &*sign {
                _ if !here => {}
                Some(s) => _ = s.renew(name),
                // ohne Schreibrecht im Ordner eben ohne Zeichen
                None => *sign = Sign::put(path, name, &news::place()).ok(),
            }
        }
        let every = if desk.lock().others.is_empty() { MEET } else { MEET_TOGETHER };
        if self.met.is_none_or(|(at, took)| at.elapsed() >= every.max(took * BREATH)) {
            let begun = Instant::now();
            let own = desk.sign().as_ref().map(|s| s.file().to_path_buf());
            let others = Sign::others(path, own.as_deref());
            self.met = Some((begun, begun.elapsed()));
            let mut s = desk.lock();
            if s.path.as_deref() == Some(path) && s.others != others {
                s.others = others;
                wake();
            }
        }
        // allein stört nur, was der Dienst dafür abgleichen müsste
        let sign = desk.sign();
        let here = { let s = desk.lock(); (!s.others.is_empty() && s.path.as_deref() == Some(path)).then(|| s.here.clone()) };
        let due = |spot: &Spot| self.shown.as_ref().is_none_or(|(old, at)| old != spot && at.elapsed() >= SPOT);
        if let (Some(sign), Some(here)) = (sign.as_ref(), here.filter(due)) {
            _ = sign.show_spot(&here);
            self.shown = Some((here, Instant::now()));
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
        let here = self.spot();
        let (print, name) = (self.s.disk_print(), self.author.trim().to_string());
        // auch offene Fenster mit eigenen Eingaben und das Verschieben von Linien warten lassen
        let resting = self.at_rest() && !self.window_edits() && self.label_edit.is_none() && self.drag_bend.is_none() && self.drag_map.is_none() && self.marquee.is_none();
        let (seen, news, copies) = {
            let mut s = self.watch.lock();
            if s.path != path {
                s.remember();
                *s = Shared { path: path.clone(), ..Shared::default() };
            }
            (s.print, s.name, s.here) = (print, name, here);
            // mitten in einer Eingabe oder beim Ziehen warten
            if !resting || s.news.is_none() && s.copies.is_empty() && s.seen.is_none() {
                return;
            }
            // Kopien erst ansehen, wenn AutoSpeichern den eigenen Stand gesichert hat
            let later = self.autosave && self.s.dirty && !self.s.read_only;
            (s.seen.take(), s.news.take(), if later { Vec::new() } else { std::mem::take(&mut s.copies) })
        };
        if let Some(old) = seen {
            self.welcome_back(ctx, &old);
        }
        if let Some((_, data)) = news.filter(|n| Some(&n.0) == path.as_ref() && print != Some(Session::print(&n.1))) {
            self.take_over(ctx, &data);
        }
        self.sort_copies(copies);
    }

    /// Übernimmt eine Fassung, die jemand anders gerade in dieselbe Datei gespeichert hat.
    pub(in crate::app) fn take_over(&mut self, ctx: &egui::Context, data: &[u8]) {
        self.s.author = self.comment_author();
        // halb abgeglichen, fremd oder ohne gemeinsamen Stand: beim Speichern fragt Mindfrei
        let before = self.s.map.clone();
        let Ok(r) = self.s.take_over(data) else { return };
        self.merged();
        self.autosave_pause_until = 0.0;
        if r.is_empty() {
            return;
        }
        self.status = who_changed(&r);
        self.note_news(&r.author, &before);
        self.show_fresh(ctx, r.nodes, &r.author);
    }

    /// Rahmen um Punkte, die gerade von `who` kamen.
    pub(super) fn show_fresh(&mut self, ctx: &egui::Context, nodes: Vec<NodeId>, who: &str) {
        self.fresh = Fresh { nodes, color: draw::author_color(who), since: ctx.input(|i| i.time) };
    }

    /// Ein anderes Fenster derselben Mindmap sieht nach der Datei: Von ihm kommt, was andere tun.
    pub(in crate::app) fn hear_from(&mut self, o: &Mindfrei) {
        if o.watch.lock().path.is_none() {
            return;
        }
        let others = o.watch.lock().others.clone();
        self.watch.lock().others = others;
        if self.news.list.len() != o.news.list.len() || self.news.list.first().map(|s| &s.title) != o.news.list.first().map(|s| &s.title) {
            self.news = o.news.clone();
            self.fresh = o.fresh.clone();
        }
    }

    /// Die anderen, die dieselbe Mindmap offen haben. Ohne Namen heißen sie „Jemand“.
    pub(in crate::app) fn people(&self) -> Vec<Person> {
        let mut all = self.watch.lock().others.clone();
        for p in all.iter_mut().filter(|p| news::known(&p.name).is_empty()) {
            p.name = crate::i18n::tr("Jemand").to_string();
        }
        all
    }
}

/// „Anna hat 2 Punkte geändert“
fn who_changed(r: &mindfrei_core::merge::Report) -> String {
    use crate::i18n::{tr, trf};
    let who = match news::known(&r.author) {
        "" => tr("Jemand"),
        who => who,
    };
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
#[derive(Clone, Default)]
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
        let past = Instant::now() - FOLDER;
        eye.0.folder = eye.0.folder.map(|_| past);
        eye.0.met = eye.0.met.map(|_| (past, Duration::ZERO));
        eye.0.shown = eye.0.shown.take().map(|(spot, _)| (spot, past));
    }
}

#[cfg(all(test, unix))]
impl Mindfrei {
    /// Der Thread erneuert das eigene Zeichen, und der Ordner antwortet nicht: Die Datei des Zeichens ist
    /// eine Leitung, die niemand liest. Ergebnis: diese Datei und der wartende Thread.
    pub(super) fn look_at_stuck_folder(&self, mut eye: TestEye) -> (PathBuf, std::thread::JoinHandle<()>) {
        let file = self.watch.shared.sign().as_ref().unwrap().file().to_path_buf();
        std::fs::remove_file(&file).unwrap();
        assert!(std::process::Command::new("mkfifo").arg(&file).status().unwrap().success());
        eye.0.renewed = None;
        let desk = Arc::downgrade(&self.watch.shared);
        let stuck = std::thread::spawn(move || _ = eye.0.look(&desk, &|| {}));
        while self.watch.shared.sign.try_lock().is_ok() {
            assert!(!stuck.is_finished());
            std::thread::yield_now();
        }
        (file, stuck)
    }
}

#[cfg(test)]
#[derive(Default)]
pub(super) struct TestEye(Eye);
