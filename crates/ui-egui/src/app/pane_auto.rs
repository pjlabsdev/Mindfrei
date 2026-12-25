//! Eigenschaften von selbst zeigen: Ein Klick auf einen Punkt, eine Beziehung oder den Schriftkopf
//! blendet die Seitenleiste ein. Die Map bleibt dabei liegen, statt mit der neuen Mitte zu rücken.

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

impl Mindfrei {
    /// Etwas mit Eigenschaften wurde angeklickt.
    pub(super) fn show_pane_soon(&mut self, ctx: &egui::Context) {
        if !self.beh.pane_on_click || self.show_panel || self.zen || self.present.is_some() {
            return;
        }
        let wait = ctx.options(|o| o.input_options.max_double_click_delay).min(WAIT);
        self.pane_auto.due = Some(ctx.input(|i| i.time) + wait);
        ctx.request_repaint_after(std::time::Duration::from_secs_f64(wait));
    }

    /// Vor dem Zeichnen der Seitenleiste: fällige Leiste öffnen und merken, dass sie sich bewegt.
    pub(super) fn pane_tick(&mut self, ctx: &egui::Context) {
        if let Some(due) = self.pane_auto.due {
            let (now, down) = ctx.input(|i| (i.time, i.pointer.any_down()));
            if self.show_panel || (self.no_topic() && self.sel_arrow.is_none() && !self.tb_tools) {
                self.pane_auto.due = None;
            } else if now < due {
                ctx.request_repaint_after(std::time::Duration::from_secs_f64(due - now));
            } else if !down {
                // beim Ziehen warten: sonst rutscht die Ansicht unter dem Zeiger weg
                self.pane_auto.due = None;
                self.show_panel = true;
            }
        }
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
            let mid = on_screen(a.from)?.center().lerp(on_screen(a.to)?.center(), 0.5);
            return Some(Rect::from_center_size(mid, vec2(80.0, 40.0)));
        }
        if self.no_topic() { None } else { on_screen(self.s.sel) }
    }
}

#[cfg(test)]
mod tests;
