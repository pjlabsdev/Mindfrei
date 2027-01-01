//! Mehrere Mindmaps nebeneinander: jede in einem eigenen Fenster mit eigener [`Mindfrei`], alle in einem
//! Prozess. So bleibt es ein Symbol im Dock, und Einstellungen gelten sofort in jedem Fenster.
//!
//! Das erste Fenster gehört eframe und lebt so lange wie das Programm. Schließt es jemand, während
//! andere offen sind, wird es nur versteckt. Es bleibt für egui das Elternfenster aller anderen: Nur sein
//! Durchlauf ([`host`]) legt Fenster an und räumt sie ab, deshalb weckt [`refresh`] es auch dann,
//! wenn niemand es sieht.
//!
//! Alle Fenster teilen sich einen `egui::Context`. Was darin nicht je Fenster getrennt ist, tauscht
//! [`Desk::enter`] vor jedem Bild aus: `ctx.data` und die Trefferflächen der Zeichnung.

use super::*;
use egui::util::IdTypeMap;
use egui::{ViewportBuilder, ViewportCommand, ViewportId};
use std::cell::RefCell;
use std::sync::{Mutex, PoisonError};

mod pair;
mod quit;
mod rest;
#[cfg(windows)]
mod session_end;
mod share;
mod start;
mod switch;
mod twin;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod look_tests;
#[cfg(test)]
mod twin_tests;
pub(super) use pair::paired;
pub(super) use quit::{keep_all, leave_all};
#[cfg(any(target_os = "macos", windows, test))]
pub(super) use quit::system_quits;
#[cfg(target_os = "macos")]
pub(super) use rest::reopen;
pub(super) use rest::{looked, resting};
pub(super) use switch::{names, only_one};
pub(super) use twin::{drafts_of_twins, has_more, kept_by_another, Twin};

/// So weit versetzt erscheint ein neues Fenster neben dem vorigen.
const STEP: Vec2 = vec2(32.0, 32.0);
const SIZE: [f32; 2] = [1360.0, 860.0];

/// Womit ein neues Fenster beginnt.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Start {
    Template(usize),
    File(PathBuf),
    /// die nächste Sicherung nach einem Absturz
    Recovery,
    /// Mindfrei wurde noch einmal gestartet
    Again,
    /// ein weiteres Fenster für dieselbe Mindmap
    Twin,
}

struct Slot {
    id: ViewportId,
    /// `None`, solange das Fenster gerade gezeichnet wird
    app: Option<Box<Mindfrei>>,
    /// `ctx.data` dieses Fensters, solange ein anderes an der Reihe ist
    data: IdTypeMap,
    hits: draw::Hits,
    builder: ViewportBuilder,
    /// gemeinsame Einstellungen, wie sie nach dem letzten Bild waren
    shared: String,
    path: Option<PathBuf>,
    title: String,
}

/// Alle offenen Fenster; in der Reihenfolge, in der sie aufgingen.
struct Desk {
    slots: Vec<Slot>,
    next: u64,
    /// Fenster, die nach diesem Bild aufgehen
    wanted: Vec<Start>,
    quit: quit::Quit,
    /// geschlossene Fenster, deren Druckauftrag noch unterwegs ist
    printing: Vec<Box<Mindfrei>>,
    /// Das Programm läuft ohne Fenster weiter (Mac).
    stays: bool,
    rest: rest::Rest,
    /// dann verschwindet das erste Fenster
    hide_at: Option<f64>,
    /// Zeit der letzten Eingabe für das erste Fenster, daran erkennt [`quit::postpone`] ein Bild
    fed_at: Option<f64>,
    /// Das Fenster, das zuletzt gezeichnet hat
    drawn: ViewportId,
    /// Datei des zuletzt geschlossenen Fensters, für den nächsten Start
    last_file: Option<String>,
    /// zwei Fenster nebeneinander
    pair: Option<pair::Pair>,
    /// das Fenster, das vor dem jetzigen vorne war
    before: ViewportId,
}

thread_local! {
    // egui ruft jedes Fenster auf dem Hauptthread auf
    static DESK: RefCell<Desk> = const { RefCell::new(Desk { slots: Vec::new(), next: 1, wanted: Vec::new(), quit: quit::Quit::No, printing: Vec::new(), stays: cfg!(target_os = "macos"), rest: rest::Rest::No, hide_at: None, fed_at: None, drawn: ViewportId::ROOT, last_file: None, pair: None, before: ViewportId::ROOT }) };
}

/// Das Fenster, das zuletzt vorne war. Auch von anderen Threads gelesen.
#[cfg(not(test))]
static FRONT: Mutex<ViewportId> = Mutex::new(ViewportId::ROOT);
#[cfg(test)]
thread_local! {
    // Tests laufen nebeneinander, jeder mit seinen Fenstern
    static FRONT: std::cell::Cell<ViewportId> = const { std::cell::Cell::new(ViewportId::ROOT) };
}
/// Alle Fenster außer dem ersten, die egui kennt. Für eine unbekannte Kennung legte es ein leeres Fenster an.
static OPEN: Mutex<Vec<ViewportId>> = Mutex::new(Vec::new());

fn desk<R>(f: impl FnOnce(&mut Desk) -> R) -> R {
    DESK.with_borrow_mut(f)
}

pub(super) fn front() -> ViewportId {
    #[cfg(test)]
    return FRONT.get();
    #[cfg(not(test))]
    *FRONT.lock().unwrap_or_else(PoisonError::into_inner)
}

fn set_front(id: ViewportId) {
    #[cfg(test)]
    FRONT.set(id);
    #[cfg(not(test))]
    {
        *FRONT.lock().unwrap_or_else(PoisonError::into_inner) = id;
    }
}

/// Gibt es Fenster? In Tests ohne Fenster und im Export nicht.
pub(super) fn running() -> bool {
    desk(|d| !d.slots.is_empty())
}

/// Weckt aus einem anderen Thread das Fenster, in dessen Bild `waker` aufgerufen wurde. `request_repaint`
/// allein meint dort immer das erste Fenster.
pub(super) fn waker(ctx: &egui::Context) -> impl Fn() + Send + Clone + 'static {
    let (ctx, id) = (ctx.clone(), ctx.viewport_id());
    move || wake(&ctx, id)
}

/// Wie [`waker`] für ein bestimmtes Fenster, auch wenn es gerade versteckt ist.
fn waker_of(ctx: &egui::Context, id: ViewportId) -> impl Fn() + Send + Clone + 'static {
    let ctx = ctx.clone();
    move || {
        wake(&ctx, id);
        refresh(&ctx);
    }
}

/// Hat [`host`] das Fenster schon angemeldet? Vorher und nach dem Schließen darf es niemand ansprechen.
fn known(id: ViewportId) -> bool {
    id == ViewportId::ROOT || OPEN.lock().unwrap_or_else(PoisonError::into_inner).contains(&id)
}

fn wake(ctx: &egui::Context, id: ViewportId) {
    // inzwischen geschlossen?
    if known(id) {
        ctx.request_repaint_of(id);
    } else {
        // ein Druckauftrag kann noch laufen, darum kümmert sich das erste
        refresh(ctx);
    }
}

/// Für Menüleiste, Finder und einen weiteren Start, aus jedem Thread: weckt das vorderste Fenster und das erste, das es
/// notfalls aus dem Dock holt ([`Windows::logic`]).
pub(super) fn wake_front(ctx: &egui::Context) {
    wake(ctx, front());
    refresh(ctx);
}

/// Aus jedem Thread: Jedes Fenster zeichnet sich neu.
#[cfg(target_os = "linux")]
pub(super) fn wake_all(ctx: &egui::Context) {
    let ids = OPEN.lock().unwrap_or_else(PoisonError::into_inner).clone();
    ids.into_iter().for_each(|id| ctx.request_repaint_of(id));
    ctx.request_repaint_of(ViewportId::ROOT);
}

/// Lässt das erste Fenster die Liste der Fenster neu lesen, auch wenn es versteckt ist.
fn refresh(ctx: &egui::Context) {
    ctx.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::RequestPaintWhileHidden);
    ctx.request_repaint_of(ViewportId::ROOT);
}

/// Holt ein Fenster nach vorne, auch aus dem Dock oder der Taskleiste. Ein neues kommt von selbst nach vorne.
fn raise(ctx: &egui::Context, id: ViewportId) {
    if !known(id) {
        return refresh(ctx);
    }
    ctx.send_viewport_cmd_to(id, ViewportCommand::Minimized(false));
    ctx.send_viewport_cmd_to(id, ViewportCommand::Focus);
    ctx.request_repaint_of(id);
}

fn viewport(window: u64) -> ViewportId {
    // Tests laufen nebeneinander und teilen sich `OPEN`
    let test = cfg!(test).then(|| std::thread::current().id());
    ViewportId::from_hash_of(("mindfrei-fenster", window, test))
}

/// Neues Fenster, sobald dieses Bild fertig ist.
pub(super) fn open(start: Start) {
    desk(|d| d.wanted.push(start));
}

/// Dieselbe Datei, auch über einen anderen Weg geschrieben.
fn same_file(a: &std::path::Path, b: &std::path::Path) -> bool {
    a == b || matches!((a.canonicalize(), b.canonicalize()), (Ok(a), Ok(b)) if a == b)
}

/// Ist die Datei in einem anderen Fenster offen, kommt dieses nach vorne.
pub(super) fn show_open(ctx: &egui::Context, path: &std::path::Path) -> bool {
    let id = desk(|d| d.slots.iter().filter(|s| s.app.is_some()).find(|s| s.path.as_deref().is_some_and(|p| same_file(p, path))).map(|s| s.id));
    if let Some(id) = id {
        raise(ctx, id);
    }
    id.is_some()
}

/// Gehört die Datei einer anderen Mindmap, die gerade offen ist? Ein zweites Fenster derselben zählt nicht.
pub(super) fn taken_elsewhere(app: &Mindfrei, path: &std::path::Path) -> bool {
    let is = |a: &Mindfrei| a.s.path.as_deref().is_some_and(|p| same_file(p, path));
    let (own, group) = (is(app), app.group());
    !own && desk(|d| d.slots.iter().filter_map(|s| s.app.as_deref()).any(|a| (group.is_none() || a.group() != group) && is(a)))
}

/// Etwas in allen anderen Fenstern tun.
pub(super) fn others(mut f: impl FnMut(&mut Mindfrei)) {
    desk(|d| d.slots.iter_mut().filter_map(|s| s.app.as_deref_mut()).for_each(&mut f));
}

/// Fenster von Mindfrei: Windows und Linux ohne Systemrahmen mit eigenen Knöpfen, macOS mit den
/// Ampel-Knöpfen in der eigenen Titelleiste.
pub fn window() -> ViewportBuilder {
    let mut w = ViewportBuilder::default().with_app_id("Mindfrei").with_title("Mindfrei").with_inner_size(SIZE).with_min_inner_size([760.0, 500.0]);
    // App-Icon (Fenster, Taskleiste, Dock) – auf macOS die Kachel auf Apples Raster
    if let Ok(icon) = eframe::icon_data::from_png_bytes(crate::app_icon::png(false)) {
        w = w.with_icon(std::sync::Arc::new(icon));
    }
    if cfg!(target_os = "macos") {
        w.with_fullsize_content_view(true).with_titlebar_shown(false).with_title_shown(false)
    } else {
        w.with_decorations(false)
    }
}

/// Ein Fenster wie das gezeigte, ein Stück versetzt; aus einem maximierten wieder ein maximiertes.
fn beside(ctx: &egui::Context) -> ViewportBuilder {
    let (inner, outer, screen, maximized, whole) = ctx.input(|i| {
        let v = i.viewport();
        (v.inner_rect, v.outer_rect, v.monitor_size, v.maximized == Some(true), v.fullscreen == Some(true))
    });
    let w = window();
    if maximized && !whole {
        return w.with_maximized(true);
    }
    let Some(size) = inner.map(|r| r.size()).filter(|s| !whole && s.x >= 760.0 && s.y >= 500.0) else { return w };
    let w = w.with_inner_size(size);
    let at = outer.map(|r| r.min + STEP);
    // ragte es über den Rand, sucht das System einen Platz
    match at.filter(|at| screen.is_none_or(|m| at.x + size.x <= m.x && at.y + size.y <= m.y)) {
        Some(at) => w.with_position(at),
        None => w,
    }
}

/// Wayland kann Fenster nicht verstecken.
fn cannot_hide() -> bool {
    cfg!(target_os = "linux") && on_wayland()
}

pub(super) fn on_wayland() -> bool {
    ["WAYLAND_DISPLAY", "WAYLAND_SOCKET"].iter().any(|v| std::env::var_os(v).is_some_and(|v| !v.is_empty()))
}

impl Slot {
    fn new(id: ViewportId, app: Mindfrei, builder: ViewportBuilder, data: IdTypeMap) -> Self {
        let mut s = Slot { id, shared: app.shared_settings(), app: Some(Box::new(app)), data, hits: Default::default(), builder, path: None, title: String::new() };
        s.note();
        s
    }

    /// Was andere Fenster von diesem wissen wollen, auch während es zeichnet.
    fn note(&mut self) {
        if let Some(a) = &self.app {
            (self.path, self.title) = (a.s.path.clone(), a.window_title());
        }
    }
}

impl Desk {
    fn at(&mut self, id: ViewportId) -> Option<&mut Slot> {
        self.slots.iter_mut().find(|s| s.id == id)
    }

    /// Tauscht den Zustand des Fensters in den gemeinsamen Kontext, danach wieder zurück.
    fn swap(&mut self, ctx: &egui::Context, id: ViewportId) {
        if let Some(s) = self.at(id) {
            draw::swap_hits(&mut s.hits);
            // das erste Fenster behält das Original, denn das sichert egui beim Beenden
            if id != ViewportId::ROOT {
                ctx.data_mut(|d| std::mem::swap(d, &mut s.data));
            }
        }
    }

    fn enter(&mut self, ctx: &egui::Context, id: ViewportId) -> Option<Box<Mindfrei>> {
        let app = self.at(id)?.app.take()?;
        self.swap(ctx, id);
        // egui führt laufende Bewegungen für alle Fenster gemeinsam. Mit denen des anderen zögen beide
        // hin und her und kämen nie an; so steht hier alles gleich am Ziel.
        if std::mem::replace(&mut self.drawn, id) != id {
            ctx.clear_animations();
        }
        Some(app)
    }

    fn leave(&mut self, ctx: &egui::Context, id: ViewportId, app: Box<Mindfrei>) {
        self.swap(ctx, id);
        if let Some(s) = self.at(id) {
            s.app = Some(app);
            s.note();
        }
        self.share(ctx, id);
        self.twins(ctx, id);
    }

    /// Nimmt ein Fenster vom Schreibtisch; das letzte bleibt, bis eframe das Programm beendet. Auf dem Mac
    /// läuft es ohne Fenster weiter ([`rest`]).
    fn close(&mut self, ctx: &egui::Context, id: ViewportId) {
        if self.slots.len() < 2 && self.stays {
            if id == ViewportId::ROOT {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                rest::hide_first(self, ctx);
            }
            self.rest = rest::Rest::Wanted(id);
            return;
        }
        if self.slots.len() < 2 {
            if self.look_first(ctx, updates::When::Close) {
                return;
            }
            if id != ViewportId::ROOT {
                self.quit = quit::Quit::Now;
                ctx.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::Close);
                refresh(ctx);
            }
            return;
        }
        if id == ViewportId::ROOT {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            if cannot_hide() {
                return self.move_in(ctx);
            }
            rest::hide_first(self, ctx);
        }
        self.unpair(ctx, id);
        OPEN.lock().unwrap_or_else(PoisonError::into_inner).retain(|x| *x != id);
        if let Some(i) = self.slots.iter().position(|s| s.id == id) {
            let app = self.slots.remove(i).app;
            self.finish(app);
        }
        if let Some(next) = self.slots.last().map(|s| s.id).filter(|_| front() == id) {
            set_front(next);
        }
        self.look_after_close(ctx);
        refresh(ctx);
    }

    /// Wer gleich nach „Drucken“ schließt, bekommt seinen Ausdruck trotzdem.
    fn finish(&mut self, app: Option<Box<Mindfrei>>) {
        self.printing.extend(app.filter(|a| a.printing.busy()));
    }

    /// Das erste Fenster lässt sich nicht verstecken: Es zeigt weiter, was im jüngsten anderen war, und
    /// dafür schließt dieses.
    fn move_in(&mut self, ctx: &egui::Context) {
        let Some(mut last) = self.slots.pop() else { return };
        self.pair = None;
        OPEN.lock().unwrap_or_else(PoisonError::into_inner).retain(|x| *x != last.id);
        let old = self.at(ViewportId::ROOT).and_then(|r| r.app.take());
        self.finish(old);
        if let Some(root) = self.at(ViewportId::ROOT) {
            if let Some(app) = &mut last.app {
                // Titel und Symbol gehören zum Fenster, nicht zur Mindmap
                app.last_title.clear();
                app.icon_dark = None;
            }
            ctx.data_mut(|d| *d = last.data);
            (root.app, root.hits, root.shared) = (last.app, last.hits, last.shared);
            root.note();
        }
        set_front(ViewportId::ROOT);
        self.look_after_close(ctx);
        ctx.request_repaint();
    }
}

/// Im Bild des ersten Fensters: alle anderen anmelden. Was hier fehlt, schließt egui.
fn host(ctx: &egui::Context) {
    let all: Vec<_> = desk(|d| d.slots.iter().filter(|s| s.id != ViewportId::ROOT).map(|s| (s.id, s.builder.clone())).collect());
    for (id, builder) in all {
        ctx.show_viewport_deferred(id, builder, move |ui, _| frame(id, ui));
        let mut open = OPEN.lock().unwrap_or_else(PoisonError::into_inner);
        if !open.contains(&id) {
            open.push(id);
        }
    }
}

/// Ein Bild des Fensters `id` und was danach mit den Fenstern geschieht.
fn frame(id: ViewportId, ui: &mut egui::Ui) {
    let ctx = ui.ctx().clone();
    if front() == id {
        desk(|d| d.settle_twins(&ctx, id));
    }
    let Some(mut app) = desk(|d| d.enter(&ctx, id)) else {
        // das versteckte erste Fenster endet erst mit dem Programm
        if ctx.input(|i| i.viewport().close_requested()) && desk(|d| d.quit != quit::Quit::Now) {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
        }
        return;
    };
    let before = (app.pan, app.zoom);
    app.watched_frame(ui);
    let leaving = std::mem::take(&mut app.leaving);
    let asking = app.confirm || app.disk_conflict;
    if leaving == Leaving::Stays && ctx.input(|i| i.viewport().minimized == Some(true)) {
        // die Rückfrage soll man sehen
        raise(&ctx, id);
    }
    // vor dem Ablegen: Ein Fenster, das nicht aufgeht, meldet sich hier
    let wanted = desk(|d| std::mem::take(&mut d.wanted));
    let new: Vec<Mindfrei> = wanted.into_iter().filter_map(|w| app.new_window(&ctx, w)).collect();
    desk(|d| {
        d.leave(&ctx, id, app);
        d.scroll_along(&ctx, id, before);
        for app in new {
            d.add(&ctx, app);
        }
        d.after(&ctx, id, leaving, asking);
    });
    rest::settle(&ctx, id);
}

impl Desk {
    fn add(&mut self, ctx: &egui::Context, app: Mindfrei) {
        let id = viewport(app.window);
        let slot = Slot::new(id, app, beside(ctx), ctx.data(|d| d.clone()));
        self.slots.push(slot);
        set_front(id);
        refresh(ctx);
    }
}

/// Was eframe aufruft: verteilt Bilder, Menüleiste und Sichern auf die Fenster.
pub struct Windows;

impl Windows {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let app = Mindfrei::new(cc);
        #[cfg(windows)]
        session_end::listen(cc);
        desk(|d| {
            // von einem ersten Versuch mit einer anderen Grafikschnittstelle
            d.slots.clear();
            d.slots.push(Slot::new(ViewportId::ROOT, app, ViewportBuilder::default(), IdTypeMap::default()));
        });
        Windows
    }
}

impl eframe::App for Windows {
    fn logic(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        quit::postpone(ctx);
        rest::wake_up(ctx);
    }

    fn ui(&mut self, root: &mut egui::Ui, _: &mut eframe::Frame) {
        // zuerst zeichnen: Was dabei aufgeht oder schließt, gilt schon in diesem Bild
        frame(ViewportId::ROOT, root);
        host(root.ctx());
        rest::hide_when_due(root.ctx());
    }

    fn raw_input_hook(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        let id = raw.viewport_id;
        if id == ViewportId::ROOT {
            desk(|d| d.fed_at = raw.time);
        }
        // das versteckte erste Fenster hält sich noch kurz für das vorderste
        if raw.focused && desk(|d| d.at(id).is_some()) {
            if front() != id {
                desk(|d| d.before = front());
            }
            set_front(id);
        }
        // die Menüleiste des Mac gilt dem Fenster, das vorne ist
        if front() == id {
            let app = desk(|d| d.at(id).and_then(|s| s.app.take()));
            if let Some(mut app) = app {
                app.menubar_input(ctx, raw);
                desk(|d| d.at(id).map(|s| s.app = Some(app)));
            }
        }
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        settings_file::keep();
        let front = front();
        desk(|d| {
            // jedes Fenster kennt die Ansicht seiner Datei, gesichert werden alle
            let mut views = returning::FileViews::default();
            for a in d.slots.iter_mut().filter_map(|s| s.app.as_mut()) {
                a.keep_view();
                returning::join(&mut views, &a.returning.views);
            }
            let app = |s: &Slot| s.app.as_ref().map(|a| a.current_settings());
            if let Some(mut s) = d.slots.iter().find(|s| s.id == front).or(d.slots.first()).and_then(app) {
                if d.rest == rest::Rest::Yes {
                    s.last_file.clone_from(&d.last_file);
                }
                s.file_views = views;
                eframe::set_value(storage, eframe::APP_KEY, &s);
            }
        });
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        one_program::resign();
        mindfrei_core::speech::stop();
        #[cfg(target_os = "linux")]
        drops::wayland::stop();
        let (slots, printing) = desk(|d| (std::mem::take(&mut d.slots), std::mem::take(&mut d.printing)));
        for mut app in slots.into_iter().filter_map(|s| s.app).chain(printing) {
            app.finish_printing(std::time::Duration::from_secs(20));
            app.close_devlog();
        }
    }
}
