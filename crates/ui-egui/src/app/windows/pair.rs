//! „Nebeneinander anzeigen“ wie in Word: zwei Fenster teilen sich den Bildschirm, und auf Wunsch
//! scrollen und zoomen sie gemeinsam.

use super::*;

/// Schmaler wird ein Fenster nur für „Nebeneinander“ auf kleinen Bildschirmen.
const NARROWEST: f32 = 640.0;

pub(super) struct Pair {
    /// die beiden Fenster mit Platz und Größe davor (`None`: maximiert oder unbekannt)
    of: [(ViewportId, Option<Rect>); 2],
    /// gemeinsam scrollen
    together: bool,
}

/// Steht das Fenster, das gerade zeichnet, neben einem anderen, und scrollen beide gemeinsam?
pub(in crate::app) fn paired() -> Option<bool> {
    desk(|d| {
        let own = d.drawing()?;
        d.pair.as_ref().filter(|p| p.has(own)).map(|p| p.together)
    })
}

impl Pair {
    fn has(&self, id: ViewportId) -> bool {
        self.of.iter().any(|w| w.0 == id)
    }

    /// Das zweite Fenster zu `id`.
    pub(super) fn other(&self, id: ViewportId) -> ViewportId {
        if self.of[0].0 == id { self.of[1].0 } else { self.of[0].0 }
    }
}

/// Linke und rechte Hälfte des Bildschirms, auf dem `at` liegt.
fn halves(at: Rect, screen: Vec2) -> [Rect; 2] {
    // egui nennt nur die Größe des Bildschirms; weitere stehen meist daneben
    let left = (at.center().x / screen.x).floor() * screen.x;
    let top = if cfg!(target_os = "macos") { 25.0 } else { 0.0 };
    // unten bleibt Platz für Dock oder Taskleiste
    let half = vec2(screen.x / 2.0, screen.y - top - 48.0);
    [0.0, half.x].map(|x| Rect::from_min_size(pos2(left + x, top), half))
}

fn place(ctx: &egui::Context, id: ViewportId, r: Rect) {
    for c in [
        ViewportCommand::Maximized(false),
        ViewportCommand::MinInnerSize(vec2(r.width().clamp(NARROWEST, 760.0), 500.0)),
        ViewportCommand::OuterPosition(r.min),
        ViewportCommand::InnerSize(r.size()),
    ] {
        ctx.send_viewport_cmd_to(id, c);
    }
    ctx.request_repaint_of(id);
}

impl Desk {
    /// Das Fenster, das gerade gezeichnet wird.
    fn drawing(&self) -> Option<ViewportId> {
        self.slots.iter().find(|s| s.app.is_none()).map(|s| s.id)
    }

    /// Das Fenster schließt: Das andere bekommt seinen Platz zurück.
    pub(super) fn unpair(&mut self, ctx: &egui::Context, id: ViewportId) {
        if let Some(p) = self.pair.take_if(|p| p.has(id)) {
            for (w, before) in p.of.into_iter().filter(|w| w.0 != id && known(w.0)) {
                back(ctx, w, before);
            }
        }
    }

    /// Nach dem Bild des vordersten Fensters `id`, dessen Ausschnitt vorher `before` war: Das andere bewegt sich
    /// genauso über den Bildschirm, auch beim Zoomen.
    pub(super) fn scroll_along(&mut self, ctx: &egui::Context, id: ViewportId, before: (Vec2, f32)) {
        if front() != id {
            return;
        }
        let Some(other) = self.pair.as_ref().filter(|p| p.together && p.has(id)).map(|p| p.other(id)) else { return };
        let Some(now) = self.at(id).and_then(|s| s.app.as_ref()).filter(|a| a.view == View::Map).map(|a| (a.pan, a.zoom)) else { return };
        if now == before || before.1 <= 0.0 {
            return;
        }
        let Some(a) = self.at(other).and_then(|s| s.app.as_mut()).filter(|a| a.view == View::Map) else { return };
        let by = now.1 / before.1;
        let zoom = (a.zoom * by).clamp(*a.zoom_range().start(), *a.zoom_range().end());
        a.pan = a.pan * (zoom / a.zoom) + (now.0 - before.0 * by);
        a.zoom = zoom;
        (a.fit_next, a.fit_grow) = (false, false);
        if known(other) {
            ctx.request_repaint_of(other);
        }
    }
}

fn back(ctx: &egui::Context, id: ViewportId, before: Option<Rect>) {
    match before {
        Some(r) => place(ctx, id, r),
        None => ctx.send_viewport_cmd_to(id, ViewportCommand::Maximized(true)),
    }
    ctx.send_viewport_cmd_to(id, ViewportCommand::MinInnerSize(vec2(760.0, 500.0)));
}

/// Platz und Größe eines Fensters, wenn es nicht den ganzen Bildschirm füllt.
fn spot(ctx: &egui::Context, id: ViewportId) -> Option<Rect> {
    ctx.input(|i| {
        let v = i.raw.viewports.get(&id)?;
        if v.maximized == Some(true) || v.fullscreen == Some(true) {
            return None;
        }
        Some(Rect::from_min_size(v.outer_rect?.min, v.inner_rect?.size()))
    })
}

impl Mindfrei {
    /// „Nebeneinander anzeigen“: mit dem Fenster, das davor vorne war. Noch einmal: wieder wie zuvor.
    pub(in crate::app) fn side_by_side(&mut self) {
        let Some(ctx) = self.ctx.clone() else { return };
        let Some(own) = desk(|d| d.drawing()) else { return };
        if let Some(p) = desk(|d| d.pair.take()) {
            let on = p.has(own);
            p.of.into_iter().filter(|w| known(w.0)).for_each(|(id, r)| back(&ctx, id, r));
            if on {
                return;
            }
        }
        let other = desk(|d| d.slots.iter().rev().map(|s| s.id).filter(|id| *id != own).max_by_key(|id| *id == d.before));
        let Some(other) = other else { return self.refuse(None, gates::ONE_WINDOW) };
        let screen = ctx.input(|i| i.viewport().monitor_size).filter(|s| s.x > 0.0 && s.y > 0.0);
        let of = [(own, spot(&ctx, own)), (other, spot(&ctx, other))];
        desk(|d| d.pair = Some(Pair { of, together: true }));
        match screen {
            Some(screen) if !(cfg!(target_os = "linux") && on_wayland()) => {
                let at = ctx.input(|i| i.viewport().outer_rect).unwrap_or(Rect::from_min_size(Pos2::ZERO, screen));
                raise(&ctx, other);
                for ((id, _), r) in of.into_iter().zip(halves(at, screen)) {
                    if known(id) {
                        place(&ctx, id, r);
                    }
                }
                raise(&ctx, own);
            }
            // dort darf kein Programm seine Fenster selbst anordnen
            _ => self.tell(notice::Kind::Partly, Some("Nebeneinander anzeigen"), "Die Fenster scrollen jetzt gemeinsam. Nebeneinander stellen lassen sie sich hier nur von Hand."),
        }
    }

    pub(in crate::app) fn scroll_together(&mut self) {
        desk(|d| {
            if let Some(p) = &mut d.pair {
                p.together = !p.together;
            }
        });
    }
}
