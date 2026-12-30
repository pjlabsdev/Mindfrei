//! Hintergründe für Sport.

use super::super::ideas::outing_things::pine;
use super::ball_things::bicycle;
use super::*;

impl Scene<'_> {
    /// Verschneiter Hang mit Schwüngen, Tannen und Slalomstangen.
    pub(super) fn bg_slope(&self, pen: &mut dyn Pen, area: Rect) {
        let (s, cells) = self.cells(area.expand(60.0 * self.z), 210.0, 190.0);
        let (track, fir) = (self.tone(h(0x7fb0d0), 0.42), h(0x3f7a72));
        for c in &cells {
            // Schwünge laufen über die Zellen weiter hangabwärts
            for d in [0.0, 0.035] {
                let v: Vec<Pos2> = (0..=20).map(|n| n as f32 / 20.0).map(|t| c.p + vec2(0.5 + 0.17 * (t * TAU).sin() + d, t) * s).collect();
                if c.ix.rem_euclid(2) == 0 {
                    pen.polyline(&v, s * 0.008, track, false);
                }
            }
            for k in 0..3u32 {
                let q = c.p + vec2(c.seed.f(k + 10), c.seed.f(k + 14)) * s;
                pen.circle(q, s * (0.008 + 0.01 * c.seed.f(k + 18)), Color32::WHITE, None);
            }
            let q = self.spot_at(c, s);
            match (c.seed.f(0) * 6.0) as u32 {
                0 | 1 => {
                    for (x, k) in [(-0.08, 0.15), (0.07, 0.19)] {
                        pen.polygon(&ellipse(q + vec2(x, 0.1) * s, vec2(1.0, 0.0), s * 0.07, s * 0.014), Color32::WHITE);
                        pine(pen, q + vec2(x, 0.1) * s, s * k, self.tone(fir, 0.3 + 0.1 * c.seed.f(4)));
                    }
                }
                2 => {
                    for (x, col) in [(-0.08, h(0xe9573f)), (0.1, h(0x2f7fb0))] {
                        let o = q + vec2(x, 0.0) * s;
                        pen.polyline(&[o, o - vec2(0.0, 0.15) * s], s * 0.008, self.tone(col, 0.5), false);
                        pen.polygon(&[o - vec2(0.0, 0.15) * s, o + vec2(0.07, -0.13) * s, o + vec2(0.07, -0.07) * s, o - vec2(0.0, 0.09) * s], self.tone(col, 0.36));
                    }
                }
                _ => {}
            }
        }
    }

    /// Zufällige Mitte einer Zelle.
    pub(super) fn spot_at(&self, c: &Cell, s: f32) -> Pos2 {
        c.p + vec2(0.24 + 0.52 * c.seed.f(1), 0.24 + 0.52 * c.seed.f(2)) * s
    }

    /// Riffelblech.
    pub(super) fn bg_gym(&self, pen: &mut dyn Pen, area: Rect) {
        let (s, cells) = self.cells(area.expand(20.0 * self.z), 34.0, 2600.0);
        let light = self.tone(h(0x9aa3b0), 0.13);
        for c in &cells {
            let d = if (c.ix + c.iy).rem_euclid(2) == 0 { vec2(1.0, 1.0) } else { vec2(1.0, -1.0) }.normalized();
            let q = c.p + vec2(0.5, 0.5) * s;
            leaf(pen, q - d * s * 0.34, q + d * s * 0.34, s * 0.07, light);
        }
        let (s, cells) = self.cells(area.expand(60.0 * self.z), 260.0, 130.0);
        for c in cells.iter().filter(|c| c.seed.f(0) < 0.32) {
            // Hantelscheiben
            let q = self.spot_at(c, s);
            let col = self.tone(if c.seed.f(3) < 0.5 { h(0xf0452f) } else { h(0xffd23f) }, 0.2);
            pen.circle(q, s * 0.13, self.tone(h(0x000000), 0.28), Some((s * 0.018, col)));
            pen.circle(q, s * 0.03, self.theme.background, Some((s * 0.01, col)));
        }
    }

    /// Fußspuren, Pfeile und Zielkaros.
    pub(super) fn bg_steps(&self, pen: &mut dyn Pen, area: Rect) {
        let (s, cells) = self.cells(area.expand(60.0 * self.z), 190.0, 220.0);
        let clay = h(0xd2573f);
        for c in &cells {
            let q = self.spot_at(c, s);
            let d = dir(-0.5 + c.seed.f(3));
            match (c.seed.f(0) * 6.0) as u32 {
                0 | 1 => {
                    for n in 0..4 {
                        let o = q + d * s * (n as f32 - 1.5) * 0.12 + normal(d) * s * if n % 2 == 0 { 0.03 } else { -0.03 };
                        let col = self.tone(clay, 0.12 + 0.05 * n as f32);
                        pen.polygon(&ellipse(o + d * s * 0.018, d, s * 0.034, s * 0.017), col);
                        pen.circle(o - d * s * 0.034, s * 0.015, col, None);
                    }
                }
                2 => {
                    for n in 0..3 {
                        let o = q + d * s * 0.07 * n as f32;
                        pen.polyline(&[o - d * s * 0.05 + normal(d) * s * 0.06, o, o - d * s * 0.05 - normal(d) * s * 0.06], s * 0.018, self.tone(h(0x7fb45a), 0.24 + 0.08 * n as f32), false);
                    }
                }
                3 => {
                    for a in 0..6 {
                        for b in 0..2 {
                            if (a + b) % 2 == 0 {
                                let o = q + vec2(a as f32, b as f32) * s * 0.032;
                                pen.rect(Rect::from_min_size(o, vec2(s, s) * 0.032), 0.0, self.tone(h(0x2c2320), 0.16), None);
                            }
                        }
                    }
                }
                _ => {}
            }
        }
    }

    /// Sandplatz: weiße Linien, Abdrücke und Bälle.
    pub(super) fn bg_court(&self, pen: &mut dyn Pen, area: Rect) {
        let (s, cells) = self.cells(area.expand(20.0 * self.z), 320.0, 90.0);
        let white = self.tone(Color32::WHITE, 0.5);
        for c in &cells {
            let at = |x: f32, y: f32| c.p + vec2(x, y) * s;
            pen.rect(Rect::from_min_max(at(0.07, 0.1), at(0.93, 0.9)), 0.0, self.tone(h(0xd9855a), 0.16), None);
            for v in [vec![at(0.07, 0.1), at(0.93, 0.1), at(0.93, 0.9), at(0.07, 0.9), at(0.07, 0.1)], vec![at(0.07, 0.2), at(0.93, 0.2)], vec![at(0.07, 0.8), at(0.93, 0.8)], vec![at(0.27, 0.2), at(0.27, 0.8)], vec![at(0.73, 0.2), at(0.73, 0.8)], vec![at(0.27, 0.5), at(0.73, 0.5)], vec![at(0.5, 0.06), at(0.5, 0.94)]] {
                pen.polyline(&v, s * 0.008, white, false);
            }
            for k in 0..2u32 {
                let q = c.p + vec2(0.1 + 0.8 * c.seed.f(k + 3), 0.14 + 0.72 * c.seed.f(k + 6)) * s;
                if c.seed.f(k + 9) < 0.5 {
                    pen.polygon(&ellipse(q + vec2(0.012, 0.014) * s, vec2(1.0, 0.0), s * 0.02, s * 0.008), self.tone(h(0x7a3a1c), 0.3));
                    pen.circle(q, s * 0.017, self.tone(h(0xdcee54), 0.8), None);
                } else {
                    pen.polygon(&ellipse(q, dir(c.seed.f(k + 12) * PI), s * 0.03, s * 0.011), self.tone(h(0x9a4f2c), 0.2));
                }
            }
        }
    }

    /// Gemähter Rasen in Streifen mit Feldlinien.
    pub(super) fn bg_pitch(&self, pen: &mut dyn Pen, area: Rect) {
        let (s, cells) = self.cells(area.expand(20.0 * self.z), 120.0, 420.0);
        for c in &cells {
            if c.ix.rem_euclid(2) == 0 {
                pen.rect(Rect::from_min_size(c.p, vec2(s + 0.5, s + 0.5)), 0.0, self.tone(h(0x57a85c), 0.55), None);
            }
            for k in 0..5u32 {
                let q = c.p + vec2(c.seed.f(k + 1), c.seed.f(k + 7)) * s;
                pen.polyline(&[q, q - vec2(0.01 - 0.02 * c.seed.f(k + 12), 0.05) * s], s * 0.012, self.tone(h(0x2f7a3c), 0.4), false);
            }
        }
        let (s, cells) = self.cells(area.expand(20.0 * self.z), 620.0, 40.0);
        let white = self.tone(Color32::WHITE, 0.36);
        for c in &cells {
            let at = |x: f32, y: f32| c.p + vec2(x, y) * s;
            let w = s * 0.007;
            pen.polyline(&[at(0.04, 0.05), at(0.96, 0.05), at(0.96, 0.95), at(0.04, 0.95), at(0.04, 0.05)], w, white, false);
            pen.polyline(&[at(0.5, 0.05), at(0.5, 0.95)], w, white, false);
            pen.circle(at(0.5, 0.5), s * 0.13, Color32::TRANSPARENT, Some((w, white)));
            for m in [0.0, 1.0] {
                let x = |t: f32| if m > 0.0 { 1.0 - t } else { t };
                pen.polyline(&[at(x(0.04), 0.26), at(x(0.19), 0.26), at(x(0.19), 0.74), at(x(0.04), 0.74)], w, white, false);
                pen.polyline(&[at(x(0.04), 0.38), at(x(0.1), 0.38), at(x(0.1), 0.62), at(x(0.04), 0.62)], w, white, false);
            }
        }
    }

    /// Wellen, Räder und Schritte in drei Farben.
    pub(super) fn bg_three(&self, pen: &mut dyn Pen, area: Rect) {
        let (s, cells) = self.cells(area.expand(50.0 * self.z), 170.0, 260.0);
        for c in &cells {
            let q = self.spot_at(c, s);
            match (c.seed.f(0) * 5.0) as u32 {
                0 => {
                    for n in 0..3 {
                        let o = q + vec2(0.0, 0.045 * n as f32) * s;
                        let v: Vec<Pos2> = (0..=24).map(|m| m as f32 / 24.0).map(|t| o + vec2(0.3 * (t - 0.5), 0.012 * (t * TAU * 2.0).sin()) * s).collect();
                        pen.polyline(&v, s * 0.014, self.tone(h(0x2c86b8), 0.26 - 0.06 * n as f32), false);
                    }
                }
                1 => bicycle(&mut Ink { pen, c: q, r: s * 0.11 }, self.tone(h(0xef8a2c), 0.34), self.tone(h(0x51646f), 0.26)),
                2 => {
                    let d = dir(-0.4 + 0.8 * c.seed.f(3));
                    for n in 0..4 {
                        let o = q + d * s * (n as f32 - 1.5) * 0.11 + normal(d) * s * if n % 2 == 0 { 0.03 } else { -0.03 };
                        pen.polygon(&ellipse(o + d * s * 0.018, d, s * 0.032, s * 0.016), self.tone(h(0x4aa35a), 0.28));
                        pen.circle(o - d * s * 0.032, s * 0.014, self.tone(h(0x4aa35a), 0.28), None);
                    }
                }
                _ => {}
            }
        }
    }
}
