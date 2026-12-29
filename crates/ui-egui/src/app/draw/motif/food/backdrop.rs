//! Hintergründe der Ernährungs-Designs: Gemüsebeet, Zitrusscheiben, Schiefertafel, Karostoff.

use super::*;

impl Scene<'_> {
    pub(in super::super) fn food_backdrop(&self, pen: &mut dyn Pen, o: Food, area: Rect) {
        match o {
            Food::Harvest => self.bg_beds(pen, area),
            Food::Citrus => self.bg_citrus(pen, area),
            Food::Chalkboard => self.bg_slate(pen, area),
            Food::Table => self.bg_gingham(pen, area),
        }
    }

    /// Beete im Schnitt: über der Erde Grün, darunter Möhren, Rüben und Zwiebeln.
    fn bg_beds(&self, pen: &mut dyn Pen, area: Rect) {
        let (s, cells) = self.cells(area.expand(60.0 * self.z), 190.0, 260.0);
        let soil = self.tone(Color32::from_rgb(0xa0, 0x74, 0x40), 0.3);
        let grain = self.tone(Color32::from_rgb(0xa0, 0x74, 0x40), 0.22);
        let green = self.tone(Color32::from_rgb(0x6f, 0x9e, 0x3f), 0.26);
        for c in &cells {
            // Erdlinie läuft über die Zellgrenzen glatt weiter
            let y = |t: f32| c.p.y + s * (0.5 + 0.035 * (t * std::f32::consts::TAU).sin());
            let ground: Vec<Pos2> = (0..=10).map(|k| k as f32 / 10.0).map(|t| pos2(c.p.x + t * s, y(t))).collect();
            pen.polyline(&ground, s * 0.008, soil, false);
            for k in 0..4u32 {
                let t = c.seed.f(20 + k);
                pen.circle(pos2(c.p.x + t * s, y(t) + s * (0.04 + 0.12 * c.seed.f(30 + k))), s * 0.006, grain, None);
            }
            if c.seed.f(0) > 0.62 {
                continue;
            }
            let t = 0.2 + 0.6 * c.seed.f(1);
            let q = pos2(c.p.x + t * s, y(t));
            let u = s * (0.12 + 0.04 * c.seed.f(2));
            let up = vec2(0.0, -1.0);
            match (c.seed.f(3) * 4.0) as u32 {
                0 => {
                    let col = self.tone(self.hue(2), 0.2);
                    pen.polygon(&[q + vec2(-0.34, 0.0) * u, q + vec2(-0.2, -0.12) * u, q + vec2(0.2, -0.12) * u, q + vec2(0.34, 0.0) * u, q + vec2(0.05, 1.5) * u, q + vec2(-0.05, 1.5) * u], col);
                    for a in [-0.5, 0.0, 0.5] {
                        frond(pen, q - vec2(0.0, 0.1 * u), (up + vec2(a, 0.0)) * u, green);
                    }
                }
                1 => {
                    let col = self.tone(self.hue(5), 0.18);
                    pen.circle(q + vec2(0.0, 0.3 * u), u * 0.48, col, None);
                    pen.polygon(&[q + vec2(-0.2, 0.7) * u, q + vec2(0.2, 0.7) * u, q + vec2(0.0, 1.45) * u], col);
                    for a in [-0.6, 0.0, 0.6] {
                        leaf(pen, q, q + (up + vec2(a, 0.0)) * u * 1.05, u * 0.2, green);
                    }
                }
                2 => {
                    // Salatkopf
                    for a in [-1.3, 1.3, -0.8, 0.8, -0.3, 0.3, 0.0f32] {
                        leaf(pen, q, q + vec2(a.sin(), -a.cos()) * u * 1.05, u * 0.3, self.tone(Color32::from_rgb(0x8f, 0xba, 0x4a), 0.2 + 0.05 * a.abs()));
                    }
                }
                _ => {
                    // Keimling
                    pen.polyline(&[q, q + up * u * 0.7], u * 0.08, green, false);
                    for a in [-0.8, 0.8] {
                        leaf(pen, q + up * u * 0.66, q + vec2(a, -1.1) * u, u * 0.17, green);
                    }
                }
            }
        }
    }

    /// Blasse Scheiben, Blätter und Tropfen.
    fn bg_citrus(&self, pen: &mut dyn Pen, area: Rect) {
        let (s, cells) = self.cells(area.expand(60.0 * self.z), 175.0, 240.0);
        let green = self.tone(Color32::from_rgb(0x7d, 0xb5, 0x45), 0.24);
        for c in &cells {
            let q = c.p + vec2(0.3 + 0.4 * c.seed.f(1), 0.3 + 0.4 * c.seed.f(2)) * s;
            let col = self.hue(1 + (c.seed.f(3) * 5.0) as usize);
            let turn = c.seed.f(4) * std::f32::consts::TAU;
            let dir = vec2(turn.cos(), turn.sin());
            if c.seed.f(0) < 0.42 {
                let r = s * (0.13 + 0.09 * c.seed.f(5));
                pen.circle(q, r, self.tone(col, 0.32), None);
                pen.circle(q, r * 0.9, self.tone(Color32::WHITE, 0.6), None);
                let n = 9;
                for i in 0..n {
                    let at = |t: f32, k: f32| {
                        let a = turn + (i as f32 + t) / n as f32 * std::f32::consts::TAU;
                        q + vec2(a.cos(), a.sin()) * r * k
                    };
                    pen.polygon(&[at(0.5, 0.14), at(0.1, 0.72), at(0.26, 0.82), at(0.5, 0.84), at(0.74, 0.82), at(0.9, 0.72)], self.tone(col, 0.25));
                }
            } else if c.seed.f(0) < 0.68 {
                for a in [-0.45, 0.45] {
                    let tip = q + (dir + normal(dir) * a) * s * 0.17;
                    leaf(pen, q, tip, s * 0.04, green);
                    pen.polyline(&[q, q.lerp(tip, 0.85)], s * 0.005, self.theme.background, false);
                }
            } else {
                for k in 0..3u32 {
                    let p = q + vec2(c.seed.f(10 + k) - 0.5, c.seed.f(14 + k) - 0.5) * s * 0.5;
                    drop(pen, p, vec2(0.0, 1.0), s * (0.012 + 0.014 * c.seed.f(18 + k)), self.tone(col, 0.4));
                }
            }
        }
    }

    /// Gewischte Schiefertafel mit Kreidezeichnungen.
    fn bg_slate(&self, pen: &mut dyn Pen, area: Rect) {
        let (s, cells) = self.cells(area.expand(80.0 * self.z), 150.0, 300.0);
        for c in &cells {
            // Wischspuren
            let q = c.p + vec2(c.seed.f(1), c.seed.f(2)) * s;
            let l = s * (0.7 + 0.9 * c.seed.f(3));
            let bow = (c.seed.f(5) - 0.5) * s * 0.5;
            let v = bezier_points([q, q + vec2(l * 0.3, bow), q + vec2(l * 0.7, bow), q + vec2(l, bow * 0.4)], 12);
            for w in [0.5, 0.38, 0.26, 0.14] {
                pen.polyline(&v, s * w, Color32::from_white_alpha(2), false);
            }
            for k in 0..3u32 {
                pen.circle(c.p + vec2(c.seed.f(20 + k), c.seed.f(25 + k)) * s, s * 0.004, Color32::from_white_alpha(50), None);
            }
        }
        for c in cells.iter().filter(|c| c.seed.f(6) < 0.62) {
            let q = c.p + vec2(0.35 + 0.3 * c.seed.f(7), 0.35 + 0.3 * c.seed.f(8)) * s;
            // Nachbarn zeigen Verschiedenes
            let k = (c.ix * 2 + c.iy * 5).rem_euclid(DOODLES as i32) as usize;
            doodle(pen, k, q, s * 0.44, s * 0.0095, self.tone(Color32::from_rgb(0xf4, 0xf1, 0xe6), 0.17));
        }
    }

    /// Tischdecke mit Vichykaro.
    fn bg_gingham(&self, pen: &mut dyn Pen, area: Rect) {
        let (s, cells) = self.cells(area, 44.0, 2400.0);
        let (Some(a), Some(b)) = (cells.first(), cells.last()) else { return };
        let (one, both) = (self.tone(self.hue(0), 0.12), self.tone(self.hue(0), 0.23));
        let h = s / 2.0;
        for k in 0..=(b.ix - a.ix) {
            pen.rect(Rect::from_min_max(pos2(a.p.x + k as f32 * s, area.top()), pos2(a.p.x + k as f32 * s + h, area.bottom())).intersect(area), 0.0, one, None);
        }
        for k in 0..=(b.iy - a.iy) {
            let y = a.p.y + k as f32 * s;
            pen.rect(Rect::from_min_max(pos2(area.left(), y), pos2(area.right(), y + h)).intersect(area), 0.0, one, None);
        }
        for c in &cells {
            let r = Rect::from_min_size(c.p, vec2(h, h)).intersect(area);
            if r.is_positive() {
                pen.rect(r, 0.0, both, None);
            }
        }
    }
}
