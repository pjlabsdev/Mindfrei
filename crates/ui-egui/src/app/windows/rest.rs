//! Auf dem Mac läuft das Programm weiter, wenn die letzte Mindmap geschlossen ist: Die Menüleiste
//! bleibt, und Neu, Öffnen, eine Datei aus dem Finder oder ein Klick auf das Symbol im Dock zeigen wieder
//! ein Fenster. Bis dahin steht im versteckten ersten Fenster eine leere Mindmap bereit.

use super::*;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Rest {
    No,
    /// dieses Fenster war das letzte
    Wanted(ViewportId),
    /// kein Fenster zu sehen
    Yes,
}

/// Klick auf das Symbol im Dock, ohne dass ein Fenster zu sehen ist
static REOPEN: AtomicBool = AtomicBool::new(false);

/// So lange braucht der Mac, um das Vollbild zu verlassen; vorher versteckt bliebe der Bildschirm schwarz.
const LEAVE_FULLSCREEN: f64 = 1.5;

#[cfg(any(target_os = "macos", test))]
pub(super) fn click_dock() {
    REOPEN.store(true, Ordering::Relaxed);
}

#[cfg(target_os = "macos")]
pub(in crate::app) fn reopen(ctx: &egui::Context) {
    click_dock();
    wake_front(ctx);
}

/// Läuft das Programm gerade ohne Fenster?
pub(in crate::app) fn resting() -> bool {
    desk(|d| d.rest == Rest::Yes)
}

/// Bleibt das Programm offen, wenn dieses Fenster schließt?
pub(in crate::app) fn outlives() -> bool {
    desk(|d| d.slots.len() > 1 || d.stays && !d.slots.is_empty())
}

static LOOKED: AtomicU64 = AtomicU64::new(0);

/// Zählt, wie oft die Oberfläche nach Dateien und Menüs gesehen hat.
pub(in crate::app) fn looked() -> u64 {
    LOOKED.load(Ordering::Relaxed)
}

/// Vor dem Bild des ersten Fensters.
pub(super) fn wake_up(ctx: &egui::Context) {
    LOOKED.fetch_add(1, Ordering::Relaxed);
    let reopen = REOPEN.swap(false, Ordering::Relaxed);
    if !resting() {
        // Dateien aus dem Finder holt nur ein Fenster ab, das zu sehen ist
        if reopen || open_files::waiting() || menubar::waiting() {
            raise(ctx, front());
        }
    } else if reopen {
        desk(|d| {
            if let Some(a) = d.at(ViewportId::ROOT).and_then(|s| s.app.as_mut()) {
                a.backstage = Some(backstage::Page::Home);
            }
        });
        refresh(ctx);
    }
}

/// Versteckt das erste Fenster, aus dem Vollbild erst nach dessen Ende.
pub(super) fn hide_first(d: &mut Desk, ctx: &egui::Context) {
    let (full, now) = ctx.input(|i| (i.raw.viewports.get(&ViewportId::ROOT).is_some_and(|v| v.fullscreen == Some(true)), i.time));
    if cfg!(target_os = "macos") && full {
        ctx.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::Fullscreen(false));
        d.hide_at = Some(now + LEAVE_FULLSCREEN);
    } else {
        ctx.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::Visible(false));
    }
}

/// Nach jedem Bild des ersten Fensters: verstecken, sobald das Vollbild verlassen ist.
pub(super) fn hide_when_due(ctx: &egui::Context) {
    let now = ctx.input(|i| i.time);
    desk(|d| match d.hide_at {
        Some(at) if now >= at => {
            d.hide_at = None;
            ctx.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::Visible(false));
        }
        Some(at) => ctx.request_repaint_after(std::time::Duration::from_secs_f64((at - now).max(0.02))),
        None => {}
    });
}

/// Nach dem Bild von `id`: schlafen legen oder wieder zeigen.
pub(super) fn settle(ctx: &egui::Context, id: ViewportId) {
    match desk(|d| d.rest) {
        Rest::Wanted(last) if last == id => lie_down(ctx, id),
        Rest::Yes if id == ViewportId::ROOT => {
            let show = desk(|d| d.at(id).and_then(|s| s.app.as_ref()).is_some_and(|a| a.has_something_to_show()));
            if show {
                desk(|d| (d.rest, d.hide_at) = (Rest::No, None));
                ctx.send_viewport_cmd_to(id, ViewportCommand::Visible(true));
                raise(ctx, id);
            }
        }
        _ => {}
    }
}

fn lie_down(ctx: &egui::Context, id: ViewportId) {
    let old = desk(|d| d.slots.pop()).and_then(|s| s.app);
    let Some(old) = old else { return };
    let settings = old.current_settings();
    let last_file = settings.last_file.clone();
    let mut a = Mindfrei::build(ctx, settings);
    a.dev = devmode::DevMode::joined(&a.beh.dev);
    a.update_checked = true;
    a.do_pending(Pending::Template(0));
    // gilt als unberührt: Was als Nächstes aufgeht, nimmt dieses Fenster
    (a.document, a.status) = (0, String::new());
    OPEN.lock().unwrap_or_else(PoisonError::into_inner).retain(|x| *x != id);
    desk(|d| {
        d.finish(Some(old));
        d.slots.push(Slot::new(ViewportId::ROOT, a, ViewportBuilder::default(), IdTypeMap::default()));
        (d.rest, d.last_file) = (Rest::Yes, last_file);
        set_front(ViewportId::ROOT);
        d.look_after_close(ctx);
    });
    refresh(ctx);
}

impl Mindfrei {
    /// Ist seit dem Schließen etwas geschehen, das ein Fenster braucht? Ein abgebrochenes „Öffnen“ nicht.
    fn has_something_to_show(&self) -> bool {
        self.document != 0 || self.backstage.is_some() || self.wants_window || self.notice.is_some() || self.updates.show || self.modal_open()
    }

    /// Datei › Schließen: das Fenster, wenn das Programm danach weiterläuft, sonst nur die Mindmap.
    pub(in crate::app) fn close_map(&mut self, ctx: &egui::Context) {
        if self.beh.own_window && outlives() {
            ctx.send_viewport_cmd(ViewportCommand::Close);
        } else {
            self.replace_with(Pending::Template(0));
        }
    }
}
