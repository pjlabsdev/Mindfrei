//! Eigenschaften von selbst zeigen: Ein Klick auf einen Punkt, eine Beziehung oder den Schriftkopf
//! blendet die Seitenleiste ein, ist nichts mehr ausgewählt, geht sie wieder. Die Map bleibt dabei liegen, statt mit der neuen Mitte zu rücken.

use super::*;
use crate::layout::Layout;

/// Abstand des angeklickten Objekts zur hereinfahrenden Leiste
const GAP: f32 = 24.0;
/// höchstens so lange wartet die Leiste auf einen zweiten Klick (Sekunden). Kommt er später, stört
/// sie nicht: Die Map bleibt unter dem Zeiger liegen.
const WAIT: f64 = 0.3;

#[derive(Default)]
pub(super) struct PaneAuto {
    /// ab dann einblenden: vorher könnte noch der zweite Klick eines Doppelklicks kommen
    due: Option<f64>,
    /// ab dann ausblenden, wenn weiter nichts ausgewählt ist
    leave: Option<f64>,
    /// gab es im letzten Bild etwas, wovon die Leiste Eigenschaften zeigt?
    had_subject: bool,
    /// war die Leiste im letzten Bild offen?
    was_open: Option<bool>,
    /// Leiste fährt gerade herein oder hinaus
    slide: Option<Slide>,
}

struct Slide {
    /// Arbeitsfläche im letzten Bild
    area: Option<Rect>,
    moved: bool,
}

/// Zeitpunkt, ab dem kein zweiter Klick eines Doppelklicks mehr abgewartet wird.
fn after_double_click(ctx: &egui::Context) -> f64 {
    let wait = ctx.options(|o| o.input_options.max_double_click_delay).min(WAIT);
    ctx.input(|i| i.time) + wait
}

/// Ist `at` erreicht? Beim Ziehen warten: sonst rutscht die Ansicht unter dem Zeiger weg.
fn is_due(ctx: &egui::Context, at: f64) -> bool {
    let (now, down) = ctx.input(|i| (i.time, i.pointer.any_down()));
    if now < at {
        ctx.request_repaint_after(std::time::Duration::from_secs_f64(at - now));
    }
    now >= at && !down
}

impl Mindfrei {
    /// Etwas mit Eigenschaften wurde angeklickt.
    pub(super) fn show_pane_soon(&mut self, ctx: &egui::Context) {
        if !self.beh.pane_on_click || self.show_panel || self.zen || self.present.is_some() {
            return;
        }
        self.pane_auto.due = Some(after_double_click(ctx));
    }

    /// Ist etwas ausgewählt, wovon die Seitenleiste Eigenschaften zeigt?
    fn has_subject(&self) -> bool {
        self.tb_tools || self.picked_arrow().is_some() || !self.no_topic()
    }

    /// Auswahl gerade aufgehoben: Leiste nach kurzem Warten schließen. Wer sie ohne Auswahl selbst
    /// öffnet, behält sie.
    fn hide_pane_tick(&mut self, ctx: &egui::Context) {
        let subject = self.has_subject();
        let lost = std::mem::replace(&mut self.pane_auto.had_subject, subject) && !subject;
        if subject || !self.show_panel || !self.beh.pane_auto_hide {
            self.pane_auto.leave = None;
        } else if lost {
            self.pane_auto.leave = Some(after_double_click(ctx));
        }
        if self.pane_auto.leave.is_some_and(|at| is_due(ctx, at)) {
            self.pane_auto.leave = None;
            self.show_panel = false;
        }
    }

    /// Vor dem Zeichnen der Seitenleiste: fällige Leiste öffnen oder schließen und merken, dass sie sich bewegt.
    pub(super) fn pane_tick(&mut self, ctx: &egui::Context) {
        if let Some(due) = self.pane_auto.due {
            if self.show_panel || !self.has_subject() {
                self.pane_auto.due = None;
            } else if is_due(ctx, due) {
                self.pane_auto.due = None;
                self.show_panel = true;
            }
        }
        self.hide_pane_tick(ctx);
        let was = self.pane_auto.was_open.replace(self.show_panel);
        if self.view != View::Map {
            self.pane_auto.slide = None;
        } else if was.is_some_and(|w| w != self.show_panel) {
            self.pane_auto.slide = Some(Slide { area: self.canvas_rect, moved: false });
        }
    }

    /// Solange die Leiste fährt: Map an ihrer Stelle halten. Nur was die Leiste verdecken würde,
    /// schiebt sie vor sich her.
    pub(super) fn hold_map(&mut self, area: Rect, layout: &Layout) {
        let Some(slide) = self.pane_auto.slide.as_mut() else { return };
        let Some(before) = slide.area.replace(area).filter(|_| !self.fit_next) else {
            // die Ansicht wird ohnehin neu eingepasst
            self.pane_auto.slide = None;
            return;
        };
        let dx = before.center().x - area.center().x;
        if dx == 0.0 {
            if slide.moved {
                self.pane_auto.slide = None;
            }
            return;
        }
        slide.moved = true;
        self.pan.x += dx;
        let Some(r) = self.pane_subject(area, layout) else { return };
        let (left, right) = (area.left() + GAP, area.right() - GAP);
        if area.right() < before.right() && r.left() < before.right() && r.width() <= right - left {
            self.pan.x += (right - r.right()).min(0.0);
        }
    }

    /// Wo auf dem Bildschirm liegt, wovon die Leiste die Eigenschaften zeigt?
    fn pane_subject(&self, area: Rect, layout: &Layout) -> Option<Rect> {
        if self.tb_tools {
            return self.tb_cells.iter().map(|c| c.0).reduce(|a, b| a.union(b));
        }
        let origin = area.center() + self.pan;
        let on_screen = |id: NodeId| {
            let r = layout.get(id)?.rect;
            Some(Rect::from_min_size(origin + vec2(r.x, r.y) * self.zoom, vec2(r.w, r.h) * self.zoom))
        };
        if let Some(i) = self.picked_arrow() {
            let a = &self.s.map.arrows[i];
            let (from, to) = mindfrei_core::route::arrow_ends(layout, &self.s.map, a)?;
            let mid = on_screen(from)?.center().lerp(on_screen(to)?.center(), 0.5);
            return Some(Rect::from_center_size(mid, vec2(80.0, 40.0)));
        }
        if self.no_topic() { None } else { on_screen(self.s.sel) }
    }
}

#[cfg(test)]
mod tests;
