//! Sammelbalken über zusammengehörigen Aufgaben: Aussehen (einstellbar) und Zeichnen.

use super::*;
use serde::{Deserialize, Serialize};

/// Form der Sammelbalken
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SummaryShape {
    /// dünne Linie mit kurzen Strichen an beiden Enden
    #[default]
    Line,
    /// schmaler, blasser Balken
    Slim,
    /// kräftiger Balken mit Spitzen an beiden Enden
    Bold,
}

/// Ob und wie Sammelbalken erscheinen (Einstellungen › Gantt).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SummaryBars {
    pub show: bool,
    pub shape: SummaryShape,
    /// grau statt in der Farbe des Astes
    pub grey: bool,
    /// erledigten Teil dunkler zeigen
    pub progress: bool,
}

impl Default for SummaryBars {
    fn default() -> Self {
        SummaryBars { show: true, shape: SummaryShape::Line, grey: false, progress: true }
    }
}

impl SummaryBars {
    /// Zeichnet den Balken in die Fläche `bar`; `color` ist die Farbe des Astes, `grey` das Grau dafür.
    pub(super) fn draw(self, p: &egui::Painter, bar: Rect, progress: f32, (color, grey): (Color32, Color32), bg: Color32) {
        if !self.show {
            return;
        }
        let color = if self.grey { grey } else { color };
        let progress = if self.progress { progress.clamp(0.0, 1.0) } else { 0.0 };
        let done = |r: Rect| Rect::from_min_size(r.min, vec2(r.width() * progress, r.height()));
        match self.shape {
            SummaryShape::Line => {
                let pale = draw::mix(bg, color, 0.5);
                let line = Rect::from_x_y_ranges(bar.x_range(), bar.center().y - 1.0..=bar.center().y + 1.0);
                p.rect_filled(line, 0.0, pale);
                p.rect_filled(done(line), 0.0, draw::mix(bg, color, 0.9));
                let w = (bar.width() / 2.0).min(1.5);
                for x in [bar.left(), bar.right() - w] {
                    p.rect_filled(Rect::from_min_size(pos2(x, bar.center().y - 4.0), vec2(w, 8.0)), 0.0, pale);
                }
            }
            SummaryShape::Slim => {
                let line = Rect::from_x_y_ranges(bar.x_range(), bar.center().y - 3.0..=bar.center().y + 3.0);
                p.rect_filled(line, 3.0, draw::mix(bg, color, 0.3));
                p.rect_filled(done(line), 3.0, draw::mix(bg, color, 0.65));
            }
            SummaryShape::Bold => {
                let line = Rect::from_min_max(bar.min + vec2(0.0, 2.0), pos2(bar.right(), bar.top() + 8.0));
                p.rect_filled(line, 0.0, draw::mix(bg, color, 0.55));
                p.rect_filled(done(line), 0.0, color);
                let w = (bar.width() / 2.0).min(6.0);
                for (x, dir) in [(line.left(), 1.0), (line.right(), -1.0)] {
                    p.add(egui::Shape::convex_polygon(vec![pos2(x, line.top()), pos2(x + dir * w, line.top()), pos2(x, bar.bottom())], color, Stroke::NONE));
                }
            }
        }
    }
}
