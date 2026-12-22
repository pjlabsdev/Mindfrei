//! Zeilen der Gantt-Ansicht (aus dem Kern) und das Zeichnen der Sammelbalken.

use super::*;
pub(super) use crate::plan::{rows, Row};

/// Sammelbalken: schmaler Balken mit Spitzen an beiden Enden.
pub(super) fn draw_summary(p: &egui::Painter, bar: Rect, progress: f32, color: Color32, bg: Color32) {
    let line = Rect::from_min_max(bar.min + vec2(0.0, 2.0), pos2(bar.right(), bar.top() + 8.0));
    p.rect_filled(line, 0.0, draw::mix(bg, color, 0.55));
    p.rect_filled(Rect::from_min_size(line.min, vec2(line.width() * progress.clamp(0.0, 1.0), line.height())), 0.0, color);
    let w = (bar.width() / 2.0).min(6.0);
    for (x, dir) in [(line.left(), 1.0), (line.right(), -1.0)] {
        p.add(egui::Shape::convex_polygon(vec![pos2(x, line.top()), pos2(x + dir * w, line.top()), pos2(x, bar.bottom())], color, Stroke::NONE));
    }
}
