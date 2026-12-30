//! Hintergründe der Gerichte: Pommes und Sesam, Holztisch mit Mehl, Schnittlauch und Pfeffer, Melonenstücke.

use super::*;

impl Scene<'_> {
    pub(in super::super) fn snack_backdrop(&self, pen: &mut dyn Pen, o: Snack, area: Rect) {
        match o {
            Snack::Burger => self.bg_fries(pen, area),
            Snack::Pizza => self.bg_table(pen, area),
            Snack::Egg => self.bg_breakfast(pen, area),
            Snack::Melon => self.bg_picnic(pen, area),
        }
    }

    /// Pommes, Gurkenscheiben und Sesam.
    fn bg_fries(&self, pen: &mut dyn Pen, area: Rect) {
        let (s, cells) = self.cells(area.expand(60.0 * self.z), 130.0, 320.0);
        for c in &cells {
            let q = c.p + vec2(0.25 + 0.5 * c.seed.f(1), 0.25 + 0.5 * c.seed.f(2)) * s;
            let turn = c.seed.f(3) * TAU;
            if c.seed.f(0) < 0.42 {
                for (k, (x, y)) in [(0.0, 0.0), (0.1, 0.13)].into_iter().enumerate() {
                    let d = dir(turn + k as f32 * 0.7);
                    let o = q + vec2(x, y) * s;
                    let col = Color32::from_rgb(0xf0, 0xae, 0x32);
                    pen.polygon(&put(o, d, s, &[(-0.24, -0.032), (0.24, -0.032), (0.24, 0.032), (-0.24, 0.032)]), self.tone(col, 0.36));
                    pen.polygon(&put(o, d, s, &[(-0.24, -0.032), (0.24, -0.032), (0.24, -0.008), (-0.24, -0.008)]), self.tone(col, 0.22));
                }
            } else if c.seed.f(0) < 0.56 {
                let green = Color32::from_rgb(0x86, 0xa8, 0x3a);
                pen.circle(q, s * 0.12, self.tone(green, 0.34), None);
                pen.circle(q, s * 0.098, self.tone(green, 0.14), None);
                for i in 0..7 {
                    pen.polygon(&ellipse(q + dir(turn + i as f32 / 7.0 * TAU) * s * 0.055, dir(turn + i as f32 / 7.0 * TAU), s * 0.016, s * 0.008), self.tone(green, 0.36));
                }
            }
            for k in 0..4u32 {
                let o = c.p + vec2(c.seed.f(k + 10), c.seed.f(k + 20)) * s;
                pen.polygon(&ellipse(o, dir(c.seed.f(k + 30) * TAU), s * 0.022, s * 0.012), self.tone(Color32::from_rgb(0xc9, 0x93, 0x4a), 0.34));
            }
        }
    }

    /// Holzbretter mit Mehlstaub, Basilikum, Tomaten und Oliven.
    fn bg_table(&self, pen: &mut dyn Pen, area: Rect) {
        let (s, cells) = self.cells(area, 110.0, 460.0);
        let (light, dark) = (Color32::from_rgb(0x9a, 0x6a, 0x48), Color32::from_rgb(0x1e, 0x12, 0x0c));
        for c in &cells {
            // jede Zeile ein Brett in eigenem Ton
            let row = Seed::at(3, c.iy);
            let plank = Rect::from_min_size(c.p, vec2(s + 0.6, s + 0.6));
            pen.rect(plank, 0.0, self.tone(if row.f(1) < 0.5 { light } else { dark }, 0.03 + 0.09 * row.f(2)), None);
            pen.polyline(&[c.p, c.p + vec2(s, 0.0)], s * 0.018, self.tone(dark, 0.55), false);
            pen.polyline(&[c.p + vec2(0.0, s * 0.02), c.p + vec2(s, s * 0.02)], s * 0.008, self.tone(light, 0.22), false);
            if (c.ix + (row.f(3) * 6.0) as i32).rem_euclid(6) == 0 {
                pen.polyline(&[c.p, c.p + vec2(0.0, s)], s * 0.018, self.tone(dark, 0.55), false);
            }
            for k in 0..3u32 {
                let y = s * (0.2 + 0.26 * k as f32 + 0.1 * c.seed.f(k + 3));
                let bow = s * 0.03 * (c.seed.f(k + 6) - 0.5);
                pen.polyline(&bezier_points([c.p + vec2(s * 0.05, y), c.p + vec2(s * 0.35, y + bow), c.p + vec2(s * 0.65, y - bow), c.p + vec2(s * 0.95, y)], 6), s * 0.008, self.tone(dark, 0.24), false);
            }
        }
        let (s, cells) = self.cells(area.expand(60.0 * self.z), 210.0, 160.0);
        for c in &cells {
            let q = c.p + vec2(0.25 + 0.5 * c.seed.f(1), 0.25 + 0.5 * c.seed.f(2)) * s;
            for k in 0..14u32 {
                let d = dir(c.seed.f(k + 40) * TAU) * c.seed.f(k + 60).sqrt() * s * 0.3;
                pen.circle(q + d, s * (0.003 + 0.006 * c.seed.f(k + 80)), self.tone(Color32::WHITE, 0.2), None);
            }
            let turn = c.seed.f(3) * TAU;
            match (c.seed.f(0) * 6.0) as u32 {
                0 | 1 => {
                    for a in [-0.7, 0.7, 2.6] {
                        let d = dir(turn + a);
                        smooth_leaf(pen, q, q + d * s * 0.13, s * 0.032, self.tone(BASIL, 0.5));
                        pen.polyline(&[q, q + d * s * 0.1], s * 0.006, self.tone(BASIL, 0.25), false);
                    }
                }
                2 => {
                    // halbe Kirschtomate
                    let red = Color32::from_rgb(0xd0, 0x40, 0x2c);
                    pen.circle(q, s * 0.075, self.tone(red, 0.55), None);
                    pen.circle(q, s * 0.06, self.tone(red, 0.4), None);
                    for a in [0.0, PI] {
                        pen.polygon(&ellipse(q + dir(turn + a) * s * 0.027, normal(dir(turn)), s * 0.034, s * 0.018), self.tone(red, 0.62));
                    }
                }
                3 => {
                    for (x, y) in [(0.0, 0.0), (0.09, 0.05)] {
                        pen.circle(q + vec2(x, y) * s, s * 0.025, Color32::TRANSPARENT, Some((s * 0.017, self.tone(dark, 0.75))));
                    }
                }
                _ => {}
            }
        }
    }

    /// Frühstückstuch mit Schnittlauch, Pfeffer und Eierschalen.
    fn bg_breakfast(&self, pen: &mut dyn Pen, area: Rect) {
        let (s, cells) = self.cells(area, 96.0, 520.0);
        for c in &cells {
            // helles Karo wie auf einem Küchentuch
            if (c.ix + c.iy).rem_euclid(2) == 0 {
                pen.rect(Rect::from_min_size(c.p, vec2(s, s)), 0.0, self.tone(Color32::WHITE, 0.22), None);
            }
        }
        let (s, cells) = self.cells(area.expand(60.0 * self.z), 150.0, 280.0);
        for c in &cells {
            let q = c.p + vec2(0.25 + 0.5 * c.seed.f(1), 0.25 + 0.5 * c.seed.f(2)) * s;
            let turn = c.seed.f(3) * TAU;
            if c.seed.f(0) < 0.2 {
                // halbe Eierschale mit gezacktem Rand
                let shell = Color32::from_rgb(0xe8, 0xb8, 0x8c);
                let lean = dir((c.seed.f(4) - 0.5) * 1.2);
                let mut v: Vec<(f32, f32)> = (0..=18).map(|i| i as f32 / 18.0 * PI).map(|t| (0.13 * t.cos(), 0.16 * t.sin())).collect();
                v.extend([(-0.13, -0.02), (-0.09, 0.02), (-0.05, -0.03), (0.0, 0.015), (0.045, -0.03), (0.09, 0.02), (0.13, -0.02)]);
                pen.fill_shape(&put(q, lean, s, &v), self.tone(shell, 0.55));
                pen.polyline(&put(q, lean, s, &[(-0.085, 0.07), (-0.05, 0.115)]), s * 0.014, self.tone(Color32::WHITE, 0.7), false);
            } else if c.seed.f(0) < 0.66 {
                let green = Color32::from_rgb(0x5c, 0x9c, 0x48);
                for k in 0..3u32 {
                    let o = q + vec2(c.seed.f(k + 5) - 0.5, c.seed.f(k + 9) - 0.5) * s * 0.36;
                    let d = dir(turn + k as f32 * 1.7) * s * 0.05;
                    pen.polyline(&[o - d, o + d], s * 0.028, self.tone(green, 0.42), false);
                    pen.polyline(&[o - d * 0.7, o + d * 0.7], s * 0.008, self.tone(green, 0.2), false);
                }
            }
            for k in 0..4u32 {
                pen.circle(c.p + vec2(c.seed.f(k + 14), c.seed.f(k + 24)) * s, s * (0.005 + 0.006 * c.seed.f(k + 34)), self.tone(Color32::from_rgb(0x4a, 0x40, 0x38), 0.35), None);
            }
        }
    }

    /// Melonenstücke, Kerne und Minze.
    fn bg_picnic(&self, pen: &mut dyn Pen, area: Rect) {
        let (s, cells) = self.cells(area.expand(60.0 * self.z), 140.0, 320.0);
        for c in &cells {
            let q = c.p + vec2(0.25 + 0.5 * c.seed.f(1), 0.25 + 0.5 * c.seed.f(2)) * s;
            let turn = (c.seed.f(3) - 0.5) * 1.6;
            if c.seed.f(0) < 0.4 {
                // Dreieck mit runder Schale
                let d = dir(turn);
                let wedge = |g: f32, down: f32| -> Vec<Pos2> {
                    let mut v = vec![(0.0, -0.2)];
                    v.extend((0..=10).map(|i| (-0.52 + 0.104 * i as f32, 0.0f32)).map(|(a, _)| (g * a.sin(), -0.2 + g * a.cos() + down)).rev());
                    put(q, d, s, &v)
                };
                pen.polygon(&wedge(0.4, 0.0), self.tone(RIND, 0.3));
                pen.polygon(&wedge(0.36, 0.0), self.tone(Color32::WHITE, 0.7));
                pen.polygon(&wedge(0.33, 0.0), self.tone(self.hue(0), 0.3));
                for (x, y) in [(-0.05, 0.03), (0.05, 0.03), (0.0, -0.05)] {
                    pen.polygon(&ellipse(put(q, d, s, &[(x, y)])[0], normal(d), s * 0.014, s * 0.008), self.tone(SEED, 0.4));
                }
            } else if c.seed.f(0) < 0.6 {
                let mint = Color32::from_rgb(0x4f, 0xa8, 0x6a);
                for a in [-0.8, 0.8] {
                    let e = dir(c.seed.f(4) * TAU + a);
                    smooth_leaf(pen, q, q + e * s * 0.17, s * 0.04, self.tone(mint, 0.3));
                    pen.polyline(&[q, q + e * s * 0.13], s * 0.007, self.tone(mint, 0.12), false);
                }
            } else {
                for k in 0..3u32 {
                    let o = q + vec2(c.seed.f(k + 5) - 0.5, c.seed.f(k + 9) - 0.5) * s * 0.4;
                    melon_seed(pen, o, dir(c.seed.f(k + 13) * TAU), s * 0.022, self.tone(SEED, 0.3));
                }
            }
        }
    }
}
