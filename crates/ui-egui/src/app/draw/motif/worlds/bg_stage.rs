//! Hintergründe für Singen, Tanzen, Computer, Film und Theater.

use super::super::ideas::feast_things::rose_at;
use super::stage_things::{clef, note};
use super::tech_things::reel;
use super::*;

impl Scene<'_> {
    /// Geschwungene Notenzeilen.
    pub(super) fn bg_staves(&self, pen: &mut dyn Pen, area: Rect) {
        let (s, cells) = self.cells(area.expand(60.0 * self.z), 240.0, 150.0);
        let wine = h(0xb8406f);
        for c in &cells {
            let y = |t: f32| 0.5 + 0.09 * (t * TAU).sin();
            if c.iy.rem_euclid(2) == 0 {
                for n in -2..=2 {
                    let v: Vec<Pos2> = (0..=20).map(|m| m as f32 / 20.0).map(|t| c.p + vec2(t, y(t) + 0.035 * n as f32) * s).collect();
                    pen.polyline(&v, s * 0.004, self.tone(wine, 0.28), false);
                }
                for k in 0..3u32 {
                    let t = 0.12 + 0.3 * k as f32 + 0.1 * c.seed.f(k);
                    let q = c.p + vec2(t, y(t) + 0.0175 * ((c.seed.f(k + 5) * 7.0).floor() - 3.0)) * s;
                    let col = self.tone(wine, 0.3);
                    pen.polygon(&ellipse(q, dir(-0.35), s * 0.02, s * 0.015), col);
                    pen.polyline(&[q + vec2(0.017, 0.0) * s, q + vec2(0.017, -0.11) * s], s * 0.006, col, false);
                }
            } else {
                let q = self.spot_at(c, s);
                match (c.seed.f(0) * 6.0) as u32 {
                    0 => clef(&mut Ink { pen, c: q, r: s * 0.12 }, self.tone(h(0xe3a93f), 0.3)),
                    1 | 2 => note(&mut Ink { pen, c: q, r: s * 0.07 }, self.tone([h(0xb8406f), h(0x7f6fc0)][(c.seed.f(3) * 2.0) as usize % 2], 0.26)),
                    3 => Ink { pen, c: q, r: s }.heart(self.tone(wine, 0.2), 0.0, 0.0, 0.05),
                    _ => {}
                }
            }
        }
    }

    /// Tanzschritte mit Pfeilen, Rosen und Konfettipunkte.
    pub(super) fn bg_dance(&self, pen: &mut dyn Pen, area: Rect) {
        let (s, cells) = self.cells(area.expand(50.0 * self.z), 190.0, 220.0);
        let red = h(0xc62f3d);
        for c in &cells {
            let q = self.spot_at(c, s);
            match (c.seed.f(0) * 6.0) as u32 {
                0 | 1 => {
                    // Paar Sohlen auf einem Kreisbogen
                    let a0 = c.seed.f(3) * TAU;
                    for n in 0..4 {
                        let t = a0 + n as f32 * 0.8;
                        let o = q + dir(t) * s * 0.17;
                        let d = normal(dir(t + 0.2 * (n as f32 - 1.0)));
                        let col = self.tone(if n % 2 == 0 { red } else { h(0xe0a040) }, 0.26);
                        pen.polygon(&ellipse(o + d * s * 0.024, d, s * 0.036, s * 0.018), col);
                        pen.circle(o - d * s * 0.032, s * 0.014, col, None);
                    }
                    let v: Vec<Pos2> = (0..=16).map(|n| a0 + 0.15 + 2.1 * n as f32 / 16.0).map(|t| q + dir(t) * s * 0.1).collect();
                    dashed_polyline(pen, &v, s * 0.007, self.tone(red, 0.32), Some((s * 0.024, s * 0.018)));
                }
                2 => {
                    leaf(pen, q, q + vec2(0.09, 0.05) * s, s * 0.018, self.tone(h(0x6f9a50), 0.32));
                    rose_at(&mut Ink { pen, c: q, r: s }, 0.0, 0.0, 0.05, self.tone(red, 0.32));
                }
                3 => {
                    let v: Vec<Pos2> = (0..=30).map(|n| n as f32 / 30.0).map(|t| q + vec2(0.36 * (t - 0.5), 0.05 * (t * TAU * 1.5).sin()) * s).collect();
                    pen.polyline(&v, s * 0.016, self.tone(h(0xf0a090), 0.32), false);
                }
                _ => {}
            }
        }
    }

    /// Schreibtischfläche: Fenster, Zeiger, Klammern und Bits.
    pub(super) fn bg_desktop(&self, pen: &mut dyn Pen, area: Rect) {
        let (s, cells) = self.cells(area.expand(20.0 * self.z), 26.0, 3200.0);
        for c in &cells {
            pen.circle(c.p, s * 0.04, self.tone(h(0x5d7186), 0.24), None);
        }
        let (s, cells) = self.cells(area.expand(50.0 * self.z), 200.0, 200.0);
        let (slate, blue) = (h(0x5d7186), h(0x2f6fd0));
        for c in &cells {
            let q = self.spot_at(c, s);
            match (c.seed.f(0) * 8.0) as u32 {
                0 | 1 => {
                    let size = vec2(0.34, 0.24) * s;
                    let r = Rect::from_center_size(q, size);
                    pen.rect(r, s * 0.016, self.tone(Color32::WHITE, 0.6), Some((s * 0.006, self.tone(slate, 0.3))));
                    pen.rect(Rect::from_min_size(r.min, vec2(size.x, s * 0.044)), s * 0.016, self.tone(slate, 0.24), None);
                    for (k, col) in [h(0xff6b5e), h(0xffc94a), h(0x5fd07a)].into_iter().enumerate() {
                        pen.circle(r.min + vec2(0.024 + 0.026 * k as f32, 0.022) * s, s * 0.008, self.tone(col, 0.7), None);
                    }
                    for k in 0..4u32 {
                        let y = 0.075 + 0.036 * k as f32;
                        let x = if k % 3 == 0 { 0.03 } else { 0.06 };
                        pen.polyline(&[r.min + vec2(x, y) * s, r.min + vec2(x + 0.07 + 0.14 * c.seed.f(k + 3), y) * s], s * 0.01, self.tone([blue, h(0x3f9a6a), h(0xd9782f), slate][k as usize], 0.36), false);
                    }
                }
                2 => {
                    // Mauszeiger
                    let v: Vec<Pos2> = [(0.0, 0.0), (0.0, 0.15), (0.036, 0.115), (0.062, 0.17), (0.086, 0.158), (0.06, 0.106), (0.106, 0.104)].iter().map(|(x, y)| q + vec2(*x, *y) * s).collect();
                    pen.fill_shape(&v, self.tone(slate, 0.36));
                }
                3 => {
                    for m in [-1.0, 1.0] {
                        pen.polyline(&[q + vec2(0.06 * m, -0.06) * s, q + vec2(0.11 * m, 0.0) * s, q + vec2(0.06 * m, 0.06) * s], s * 0.016, self.tone(blue, 0.3), false);
                    }
                    pen.polyline(&[q + vec2(0.02, -0.07) * s, q + vec2(-0.02, 0.07) * s], s * 0.016, self.tone(blue, 0.3), false);
                }
                4 => {
                    for a in 0..5u32 {
                        for b in 0..2u32 {
                            let o = q + vec2(0.05 * a as f32, 0.07 * b as f32) * s;
                            let col = self.tone(h(0x3f9a6a), 0.32);
                            if c.seed.f(a * 2 + b + 9) < 0.5 {
                                pen.polyline(&[o - vec2(0.0, 0.02) * s, o + vec2(0.0, 0.02) * s], s * 0.009, col, false);
                            } else {
                                closed(pen, &ellipse(o, vec2(0.0, 1.0), s * 0.02, s * 0.012), s * 0.008, col);
                            }
                        }
                    }
                }
                _ => {}
            }
        }
    }

    /// Dunkler Saal: Lichtstrahlen, Sterne, Spulen, Popcorn.
    pub(super) fn bg_cinema(&self, pen: &mut dyn Pen, area: Rect) {
        let (s, cells) = self.cells(area.expand(60.0 * self.z), 200.0, 200.0);
        let (gold, cream) = (h(0xe3b04a), h(0xf7efe4));
        for c in &cells {
            for k in 0..3u32 {
                let q = c.p + vec2(c.seed.f(k + 10), c.seed.f(k + 14)) * s;
                pen.circle(q, s * 0.005, self.tone(gold, 0.36), None);
            }
            // Filmstreifen quer durch jede dritte Reihe
            if c.iy.rem_euclid(3) == 1 {
                let y = |t: f32| 0.5 + 0.07 * (t * TAU).sin();
                for (d, w, col) in [(0.0, 0.15, self.tone(Color32::BLACK, 0.36)), (0.0, 0.08, self.tone(cream, 0.07))] {
                    let v: Vec<Pos2> = (0..=16).map(|n| n as f32 / 16.0).map(|t| c.p + vec2(t, y(t) + d) * s).collect();
                    pen.polyline(&v, s * w, col, false);
                }
                for n in 0..12 {
                    let t = (n as f32 + 0.5) / 12.0;
                    for m in [-1.0, 1.0] {
                        let q = c.p + vec2(t, y(t) + 0.058 * m) * s;
                        pen.rect(Rect::from_center_size(q, vec2(0.03, 0.018) * s), s * 0.004, self.tone(cream, 0.16), None);
                    }
                }
                continue;
            }
            let q = self.spot_at(c, s);
            match (c.seed.f(0) * 6.0) as u32 {
                0 => reel(&mut Ink { pen, c: q, r: s * 0.12 }, 0.0, 0.0, 1.0, self.tone(cream, 0.13), self.theme.background),
                1 => Ink { pen, c: q, r: s * 0.06 }.star(self.tone(gold, 0.36), 0.0, 0.0, 1.0, 5, 0.45),
                2 => {
                    for (x, y, k) in [(0.0, 0.0, 0.026), (0.03, -0.014, 0.022), (0.014, 0.024, 0.02)] {
                        pen.circle(q + vec2(x, y) * s, s * k, self.tone(h(0xffe9a8), 0.22), None);
                    }
                }
                _ => {}
            }
        }
    }

    /// Damast: Rauten mit Lilien, golden schimmernd.
    pub(super) fn bg_damask(&self, pen: &mut dyn Pen, area: Rect) {
        let (s, cells) = self.cells(area.expand(20.0 * self.z), 96.0, 520.0);
        let (silk, gold) = (self.tone(h(0xb8283c), 0.3), self.tone(h(0xe0b352), 0.17));
        for c in &cells {
            let q = c.p + vec2(if c.iy.rem_euclid(2) == 0 { 0.5 } else { 0.0 }, 0.5) * s;
            let mut i = Ink { pen, c: q, r: s * 0.36 };
            for m in [-1.0, 1.0] {
                i.curve(silk, 0.07, [(0.0, 1.2), (0.9 * m, 0.7), (0.9 * m, -0.3), (0.0, -1.0)]);
                i.curve(silk, 0.12, [(0.0, 0.5), (0.56 * m, 0.3), (0.62 * m, -0.24), (0.26 * m, -0.24)]);
                i.leaf(silk, (0.0, 0.62), (0.4 * m, 0.92), 0.1);
            }
            i.leaf(silk, (0.0, 0.5), (0.0, -0.66), 0.17);
            i.dot(gold, 0.0, 0.6, 0.09);
            i.dot(gold, 0.0, -0.82, 0.06);
        }
    }
}
