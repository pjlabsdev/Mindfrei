//! Projektmanagement-Designs: feine Linien, klare Flächen, kein Schmuck.

use super::*;

/// Eckenradius der rechtwinkligen Linien; None = geschwungene Linie.
pub(super) fn corner(o: Plan) -> Option<f32> {
    match o {
        Plan::Energy | Plan::Shop => None,
        Plan::Structure | Plan::Phases | Plan::Control => Some(6.0),
        Plan::Corporate | Plan::Board | Plan::Plant | Plan::Machine | Plan::Site => Some(0.0),
    }
}

/// Halbe Breite des Zeichens am Linienende vor einem Text (0 = keines).
pub(super) fn mark(o: Plan, z: f32) -> f32 {
    match o {
        Plan::Plant | Plan::Control => 2.2 * z,
        _ => 0.0,
    }
}

impl Scene<'_> {
    /// Sehr schwaches Raster; die übrigen Designs lassen die Fläche leer.
    pub(super) fn plan_backdrop(&self, pen: &mut dyn Pen, o: Plan, area: Rect) {
        if !o.grid() {
            return;
        }
        let (s, cells) = self.cells(area, 80.0, 900.0);
        let (Some(a), Some(b)) = (cells.first(), cells.last()) else { return };
        let (fine, strong) = if o == Plan::Control { (0.022, 0.05) } else { (0.045, 0.09) };
        let ink = if o == Plan::Control { Color32::WHITE } else { self.hue(0) };
        // erst die feinen, darüber die kräftigeren Linien
        for heavy in [false, true] {
            let c = self.tone(ink, if heavy { strong } else { fine });
            for k in (0..=(b.ix - a.ix + 1) * 4).filter(|k| (k % 4 == 0) == heavy) {
                let x = a.p.x + k as f32 * s / 4.0;
                pen.polyline(&[pos2(x, area.top()), pos2(x, area.bottom())], 0.8, c, false);
            }
            for k in (0..=(b.iy - a.iy + 1) * 4).filter(|k| (k % 4 == 0) == heavy) {
                let y = a.p.y + k as f32 * s / 4.0;
                pen.polyline(&[pos2(area.left(), y), pos2(area.right(), y)], 0.8, c, false);
            }
        }
    }

    pub(super) fn plan_edge(&self, pen: &mut dyn Pen, o: Plan, pts: &[Pos2], w: f32, col: Color32, small: bool) {
        let z = self.z;
        match corner(o) {
            Some(r) if r > 0.0 => pen.polyline(&round_corners(pts, r * z), w, col, false),
            _ => pen.polyline(pts, w, col, false),
        }
        let Some(&b) = pts.last().filter(|_| small) else { return };
        match o {
            Plan::Plant => pen.rect(Rect::from_center_size(b, vec2(4.4, 4.4) * z), 0.0, self.hue(0), None),
            Plan::Control => pen.circle(b, 2.2 * z, self.hue(0), None),
            _ => {}
        }
    }

    pub(super) fn plan_node(&self, pen: &mut dyn Pen, o: Plan, p: &Plate) {
        let z = self.z;
        let r = p.r;
        if p.is_text() {
            if let Some(f) = p.fill {
                pen.rect(r, 2.0 * z, f, None);
            }
            return;
        }
        let root = p.depth == 0;
        let small = p.depth >= 2;
        let line = p.stroke.map(|s| s.1);
        // Farbkante an der Seite, die zur Mitte zeigt
        let edge = |k: f32| {
            let k = k * z;
            if p.left { Rect::from_min_max(pos2(r.right() - k, r.top()), r.max) } else { Rect::from_min_max(r.min, pos2(r.left() + k, r.bottom())) }
        };
        let foot = |k: f32| Rect::from_min_max(pos2(r.left(), r.bottom() - k * z), r.max);
        p.fill(pen);
        match o {
            Plan::Structure if small => {
                // Rahmen neutral, die Kante in der Farbe des Teilprojekts
                p.outline(pen, z, mix(self.theme.background, self.theme.text, 0.24));
                pen.rect(edge(3.0), 0.0, line.unwrap_or(self.theme.text), None);
            }
            Plan::Board if !root => {
                if let Some(c) = line {
                    pen.rect(foot(2.0), 0.0, c, None);
                }
            }
            Plan::Plant => {
                let c = line.unwrap_or(self.hue(0));
                pen.rect(if root { foot(3.0) } else { edge(4.0) }, 0.0, c, None);
            }
            Plan::Machine if !root => {
                p.stroke(pen);
                if small {
                    return;
                }
                // Eckmarken wie an einem Zeichnungsrahmen
                let (k, w, c) = (6.0 * z, 2.4 * z, line.unwrap_or(self.theme.text));
                for (q, sx, sy) in [(r.left_top(), 1.0, 1.0), (r.right_top(), -1.0, 1.0), (r.left_bottom(), 1.0, -1.0), (r.right_bottom(), -1.0, -1.0)] {
                    pen.polyline(&[q + vec2(sx * k, 0.0), q, q + vec2(0.0, sy * k)], w, c, false);
                }
            }
            Plan::Site if !root => {
                if small {
                    p.stroke(pen);
                } else if let Some(c) = line {
                    p.outline(pen, 0.9 * z, mix(self.theme.background, Color32::BLACK, 0.16));
                    pen.rect(foot(3.0), 0.0, c, None);
                }
            }
            Plan::Control if !root => pen.rect(edge(3.0), 0.0, line.unwrap_or(self.hue(0)), None),
            _ => p.stroke(pen),
        }
    }
}
