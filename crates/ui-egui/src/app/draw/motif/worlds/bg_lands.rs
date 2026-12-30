//! Hintergründe für Natur und Länder.

use super::super::ideas::outing_things::pine;
use super::east_things::{cherry, fuji, torii};
use super::land_things::{camel_body, hydrangea, whale_tail};
use super::lands::{fern, frond};
use super::nature_things::{hibiscus, toadstool};
use super::wild_things::{bloom, butterfly, monstera};
use super::*;

impl Scene<'_> {
    /// Stämme von Birke, Buche und Fichte, dazwischen Farn und Pilze.
    pub(super) fn bg_forest(&self, pen: &mut dyn Pen, area: Rect) {
        let (s, cells) = self.cells(area.expand(60.0 * self.z), 200.0, 200.0);
        for c in &cells {
            for k in 0..2u32 {
                let q = c.p + vec2(0.1 + 0.5 * k as f32 + 0.3 * c.seed.f(k + 3), 0.3 + 0.5 * c.seed.f(k + 6)) * s;
                let up = 0.2 + 0.12 * c.seed.f(k + 9);
                let mut i = Ink { pen, c: q, r: s };
                match (c.seed.f(k + 12) * 6.0) as u32 {
                    0 | 1 => pine(i.pen, q, s * (up + 0.04), self.tone(h(0x3f7a56), 0.24)),
                    2 => {
                        // Birke
                        let crown = self.tone(h(0xd9b94a), 0.26);
                        for (x, y, r) in [(-0.05, -up, 0.06), (0.05, -up, 0.06), (0.0, -up - 0.06, 0.07)] {
                            i.dot(crown, x, y, r);
                        }
                        i.line(self.tone(Color32::WHITE, 0.9), 0.02, &[(0.0, 0.0), (0.0, -up)]);
                        for m in 0..3 {
                            i.line(self.tone(h(0x33302c), 0.4), 0.006, &[(0.0, -0.04 - 0.05 * m as f32), (0.008, -0.04 - 0.05 * m as f32)]);
                        }
                    }
                    3 => i.tree(self.tone(h(0x7a5a3a), 0.36), self.tone(h(0x7fae4a), 0.28), 0.0, 0.0, up + 0.06),
                    4 => fern(i.pen, q, q + vec2(0.07, -0.13) * s, 0.2, self.tone(h(0x5f9348), 0.32)),
                    _ if k == 0 => toadstool(&mut i, 0.0, 0.0, 0.06, self.tone(h(0xcf3a2c), 0.36), false),
                    _ => {}
                }
            }
        }
    }

    /// Große Wedel und Blüten.
    pub(super) fn bg_palms(&self, pen: &mut dyn Pen, area: Rect) {
        let (s, cells) = self.cells(area.expand(120.0 * self.z), 230.0, 150.0);
        for c in &cells {
            let q = self.spot_at(c, s);
            let t = c.seed.f(3) * TAU;
            match (c.seed.f(0) * 5.0) as u32 {
                0..=2 => frond(pen, q - dir(t) * s * 0.24, q + dir(t) * s * 0.26, 0.14 - 0.28 * c.seed.f(5), self.tone([h(0x3f9a63), h(0x6fb87a), h(0xe9a77a)][(c.seed.f(4) * 3.0) as usize % 3], 0.2)),
                3 => hibiscus(&mut Ink { pen, c: q, r: s * 0.08 }, 0.0, 0.0, 1.0, self.tone(h(0xf07f98), 0.4)),
                _ => {}
            }
        }
    }

    /// Dichtes Blattwerk im Dunkeln, Lianen und Glühwürmchen.
    pub(super) fn bg_jungle(&self, pen: &mut dyn Pen, area: Rect) {
        let (s, cells) = self.cells(area.expand(120.0 * self.z), 190.0, 220.0);
        let greens = [h(0x2f8a50), h(0x5fae5a), h(0x1f6a58)];
        for c in &cells {
            for k in 0..2u32 {
                let q = c.p + vec2(c.seed.f(k + 1), c.seed.f(k + 4)) * s;
                let t = c.seed.f(k + 7) * TAU;
                let col = self.tone(greens[(c.seed.f(k + 10) * 3.0) as usize % 3], 0.22);
                match (c.seed.f(k + 13) * 4.0) as u32 {
                    0 => {
                        let d = dir(t) * 1.5;
                        monstera(&mut Ink { pen, c: q, r: s * 0.12 }, (-d.x, -d.y), (d.x, d.y), col, self.theme.background);
                    }
                    1 => frond(pen, q, q + dir(t) * s * 0.4, 0.14, col),
                    2 => {
                        smooth_leaf(pen, q, q + dir(t) * s * 0.3, s * 0.06, col);
                        pen.polyline(&[q, q + dir(t) * s * 0.26], s * 0.006, self.tone(h(0x9fd68a), 0.2), false);
                    }
                    _ => {}
                }
            }
            for k in 0..2u32 {
                let q = c.p + vec2(c.seed.f(k + 20), c.seed.f(k + 23)) * s;
                pen.circle(q, s * 0.016, h(0xfff08a).gamma_multiply(0.12), None);
                pen.circle(q, s * 0.006, h(0xfff3a0).gamma_multiply(0.6), None);
            }
        }
    }

    /// Wiese mit verstreuten Blumen und Schmetterlingen.
    pub(super) fn bg_meadow(&self, pen: &mut dyn Pen, area: Rect) {
        let (s, cells) = self.cells(area.expand(40.0 * self.z), 120.0, 420.0);
        let green = self.tone(h(0x6fa04c), 0.36);
        for c in &cells {
            let q = self.spot_at(c, s);
            match (c.seed.f(0) * 8.0) as u32 {
                0..=2 => {
                    let col = [h(0xe0608e), h(0x5f86ea), h(0xf7b51f), h(0x9a7ae0), h(0xe8543f)][(c.seed.f(3) * 5.0) as usize % 5];
                    pen.polyline(&bezier_points([q, q + vec2(0.01, 0.06) * s, q + vec2(-0.02, 0.12) * s, q + vec2(0.0, 0.2) * s], 8), s * 0.012, green, false);
                    leaf(pen, q + vec2(-0.006, 0.15) * s, q + vec2(0.07, 0.09) * s, s * 0.014, green);
                    bloom(&mut Ink { pen, c: q, r: s * 0.07 }, (0.0, 0.0), 1.0, 7, 0.26, self.tone(col, 0.36), self.tone(h(0xffd25a), 0.6));
                }
                3 => butterfly(&mut Ink { pen, c: q, r: s * 0.06 }, self.tone([h(0xf7a13f), h(0x7fb2ea)][(c.seed.f(4) * 2.0) as usize % 2], 0.36), self.tone(h(0x5a4a3a), 0.3)),
                4 | 5 => {
                    for n in -2..=2 {
                        let x = n as f32;
                        leaf(pen, q + vec2(x * 0.012, 0.0) * s, q + vec2(x * 0.038, -0.09) * s, s * 0.008, green);
                    }
                }
                _ => {}
            }
        }
    }

    /// Atlantik von oben: Wellen, kleine Inseln, Walfluken.
    pub(super) fn bg_ocean(&self, pen: &mut dyn Pen, area: Rect) {
        let sea = h(0x3a93b8);
        let (s, cells) = self.cells(area.expand(20.0 * self.z), 90.0, 620.0);
        for c in cells.iter().filter(|c| c.seed.f(0) < 0.55) {
            let q = self.spot_at(c, s);
            let v: Vec<Pos2> = (0..=16).map(|n| n as f32 / 16.0).map(|t| q + vec2(0.4 * (t - 0.5), 0.03 * (t * TAU * 1.5).sin()) * s).collect();
            pen.polyline(&v, s * 0.018, self.tone(sea, 0.2), false);
        }
        let (s, cells) = self.cells(area.expand(60.0 * self.z), 260.0, 130.0);
        for c in &cells {
            let q = self.spot_at(c, s);
            match (c.seed.f(0) * 6.0) as u32 {
                0 => {
                    let ring = |k: f32| -> Vec<Pos2> { (0..40).map(|n| n as f32 / 40.0 * TAU).map(|t| q + dir(t) * s * k * (1.0 + 0.16 * (t * 3.0 + 6.0 * c.seed.f(4)).sin() + 0.06 * (t * 7.0).cos()) * vec2(1.4, 0.8)).collect() };
                    pen.fill_shape(&ring(0.13), self.tone(Color32::WHITE, 0.7));
                    pen.fill_shape(&ring(0.115), self.tone(h(0x7fb85f), 0.42));
                    pen.fill_shape(&ring(0.05), self.tone(h(0x4f8f4c), 0.36));
                    pen.circle(q, s * 0.022, self.tone(h(0x5fb8c8), 0.7), None);
                }
                1 => {
                    let mut i = Ink { pen, c: q, r: s * 0.09 };
                    whale_tail(&mut i, self.tone(h(0x24506b), 0.32));
                    i.curve(self.tone(sea, 0.4), 0.12, [(-0.8, 0.76), (-0.4, 0.6), (0.4, 0.92), (0.8, 0.72)]);
                }
                2 => hydrangea(&mut Ink { pen, c: q, r: s * 0.045 }, 0.0, 0.0, 1.0, self.tone(h(0x5f7fd8), 0.3)),
                _ => {}
            }
        }
    }

    /// Dünen, kleine Pyramiden und eine Karawane.
    pub(super) fn bg_dunes(&self, pen: &mut dyn Pen, area: Rect) {
        let (s, cells) = self.cells(area.expand(60.0 * self.z), 280.0, 140.0);
        let sand = h(0xd9a24a);
        for c in &cells {
            let y = |t: f32, d: f32| 0.62 + d + 0.07 * (t * TAU).sin();
            let q = self.spot_at(c, s);
            if c.seed.f(0) < 0.3 {
                let (mut i, x) = (Ink { pen, c: c.p, r: s }, 0.3 + 0.3 * c.seed.f(1));
                i.poly(self.tone(sand, 0.2), &[(x, 0.4), (x + 0.05, 0.62), (x - 0.17, 0.62)]);
                i.poly(self.tone(h(0x9a6230), 0.22), &[(x, 0.4), (x + 0.17, 0.62), (x + 0.05, 0.62)]);
            }
            for (d, a) in [(0.0, 0.17), (0.14, 0.12)] {
                for k in 0..12 {
                    let (a0, b0) = (k as f32 / 12.0, (k + 1) as f32 / 12.0);
                    let at = |x: f32, y: f32| c.p + vec2(x, y) * s;
                    pen.polygon(&[at(a0, y(a0, d)), at(b0 + 0.002, y(b0, d)), at(b0 + 0.002, y(b0, d) + 0.13), at(a0, y(a0, d) + 0.13)], self.tone(sand, a));
                }
            }
            for n in 0..2 {
                let v: Vec<Pos2> = (0..=8).map(|m| 0.1 + 0.4 * n as f32 + 0.3 * m as f32 / 8.0).map(|t| c.p + vec2(t, y(t, 0.05 + 0.02 * n as f32)) * s).collect();
                pen.polyline(&v, s * 0.005, self.tone(h(0xb07a34), 0.26), false);
            }
            if c.seed.f(3) < 0.16 {
                for n in 0..3 {
                    let t = 0.2 + 0.17 * n as f32;
                    camel_body(&mut Ink { pen, c: c.p + vec2(t, y(t, 0.0) - 0.034) * s, r: s * 0.05 }, self.tone(h(0x9a6230), 0.28));
                }
            } else if c.seed.f(3) > 0.84 {
                Ink { pen, c: q, r: s }.palm(self.tone(h(0x8a5a34), 0.32), self.tone(h(0x4f8f45), 0.32), 0.0, 0.0, 0.2);
            }
        }
    }

    /// Glückswolken und Mäander.
    pub(super) fn bg_clouds(&self, pen: &mut dyn Pen, area: Rect) {
        let (s, cells) = self.cells(area.expand(40.0 * self.z), 170.0, 260.0);
        let (gold, red) = (self.tone(h(0xc9973a), 0.32), self.tone(h(0xcf2a27), 0.15));
        for c in &cells {
            let q = self.spot_at(c, s);
            let col = if c.seed.f(3) < 0.6 { gold } else { red };
            match (c.seed.f(0) * 6.0) as u32 {
                0..=2 => {
                    // Wolke aus Spiralen
                    let mut i = Ink { pen, c: q, r: s * 0.09 };
                    for (x, y, k, m) in [(-0.7, 0.0, 0.5, 1.0f32), (0.1, -0.34, 0.66, 1.0), (0.94, 0.04, 0.44, -1.0)] {
                        let v: Vec<(f32, f32)> = (0..=36).map(|n| n as f32 / 36.0).map(|t| (dir((0.5 + 2.6 * t) * PI) * k * (1.0 - 0.72 * t), m)).map(|(d, m)| (x + d.x * m, y + d.y)).collect();
                        i.line(col, 0.1, &v);
                    }
                    i.line(col, 0.1, &[(-0.7, 0.5), (0.94, 0.48)]);
                    i.curve(col, 0.1, [(0.94, 0.48), (1.4, 0.5), (1.6, 0.6), (2.0, 0.44)]);
                    i.curve(col, 0.1, [(-0.7, 0.5), (-1.1, 0.5), (-1.3, 0.6), (-1.6, 0.5)]);
                }
                3 => {
                    // eckige Spirale
                    let v: Vec<Pos2> = [(-0.07, 0.07), (-0.07, -0.07), (0.07, -0.07), (0.07, 0.05), (-0.03, 0.05), (-0.03, -0.03), (0.03, -0.03), (0.03, 0.012)].iter().map(|(x, y)| q + vec2(*x, *y) * s).collect();
                    pen.polyline(&v, s * 0.012, red, false);
                }
                _ => {}
            }
        }
    }

    /// Wellenmuster in den Reihen, darüber Blütenblätter, Fudschi und Torii.
    pub(super) fn bg_seigaiha(&self, pen: &mut dyn Pen, area: Rect) {
        let (s, cells) = self.cells(area.expand(60.0 * self.z), 54.0, 1500.0);
        let blue = self.tone(h(0x4f7fb0), 0.17);
        for c in &cells {
            // nur in Bändern, dazwischen bleibt Papier
            let band = c.iy.rem_euclid(9);
            if band > 1 {
                continue;
            }
            let q = c.p + vec2(if band == 0 { 0.5 } else { 0.0 }, 1.0) * s;
            for k in [0.5, 0.36, 0.22] {
                let v: Vec<Pos2> = (0..=16).map(|n| PI * (1.0 + n as f32 / 16.0)).map(|t| q + dir(t) * s * k).collect();
                pen.polyline(&v, s * 0.03, blue, false);
            }
        }
        let (s, cells) = self.cells(area.expand(40.0 * self.z), 190.0, 220.0);
        for c in &cells {
            for k in 0..3u32 {
                let q = c.p + vec2(c.seed.f(k + 10), c.seed.f(k + 14)) * s;
                let d = dir(c.seed.f(k + 18) * TAU);
                smooth_leaf(pen, q, q + d * s * 0.04, s * 0.012, self.tone(h(0xf28fb0), 0.42));
            }
            let q = self.spot_at(c, s);
            let mut i = Ink { pen, c: q, r: s };
            match (c.seed.f(0) * 9.0) as u32 {
                0 => fuji(&mut i, 0.0, -0.1, 0.2, 0.18, self.tone(h(0x4f7fb0), 0.26)),
                1 if c.seed.f(4) < 0.6 => torii(&mut i, 0.0, 0.1, 0.18, self.tone(h(0xcf3a34), 0.2), self.tone(h(0x33262c), 0.2)),
                2 | 3 => cherry(&mut i, 0.0, 0.0, 0.06, c.seed.f(3) * TAU, self.tone(h(0xf7a9c2), 0.5)),
                _ => {}
            }
        }
    }
}
