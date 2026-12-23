//! Scrollen und Zoomen mit Rad oder Trackpad: eine Zeile je Bewegung, nicht je Bild. Ohne sie wäre
//! nicht zu sehen, warum beim nächsten Klick ein anderer Ausschnitt im Fenster steht.

use super::*;

/// so viele Sekunden Ruhe, dann ist eine Bewegung zu Ende
const PAUSE: f64 = 0.4;

/// Eine laufende Bewegung.
pub(super) struct Wheel {
    place: String,
    before: state::State,
    last: f64,
}

impl Mindfrei {
    pub(super) fn watch_wheel(&mut self, ctx: &egui::Context) {
        let (moving, at, now) = ctx.input(|i| (i.is_scrolling() || i.zoom_delta() != 1.0, i.pointer.latest_pos(), i.time));
        match &mut self.dev.wheel {
            Some(w) if moving => w.last = now,
            Some(w) if now - w.last > PAUSE => self.wheel_done(ctx),
            None if moving => {
                if let Some(at) = at.filter(|p| !self.dev.win.covers(ctx, *p)) {
                    self.dev.wheel = Some(Wheel { place: names::place(self, ctx, at), before: state::State::of(self, ctx), last: now });
                    // das Ende bemerken, auch wenn danach niemand die Maus bewegt
                    ctx.request_repaint_after(std::time::Duration::from_secs_f64(PAUSE * 2.0));
                }
            }
            _ => {}
        }
    }

    /// Schreibt die laufende Bewegung; eine neue Handlung wartet nicht auf ihr Ende.
    pub(super) fn wheel_done(&mut self, ctx: &egui::Context) {
        let Some(w) = self.dev.wheel.take() else { return };
        let changes = w.before.changes(&state::State::of(self, ctx)).join("; ");
        let text = [w.place, changes].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" · ");
        devlog::add(Level::Debug, Kind::Scroll, text);
    }
}
