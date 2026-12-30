//! Hintergründe der Jahreszeiten: Blütenregen und Schmetterlinge, Strand, Laub im Wind, Schneenacht.

use super::*;

/// Eine Zeile Boden in kurzen Vierecken: `y(t)` ist die Oberkante über der Zelle, `h` die Dicke.
fn ground(pen: &mut dyn Pen, x: f32, s: f32, y: &dyn Fn(f32) -> f32, h: f32, col: Color32) {
    for k in 0..12 {
        let (a, b) = (k as f32 / 12.0, (k + 1) as f32 / 12.0);
        pen.polygon(&[pos2(x + a * s, y(a)), pos2(x + b * s + 0.4, y(b)), pos2(x + b * s + 0.4, y(b) + h), pos2(x + a * s, y(a) + h)], col);
    }
}

impl Scene<'_> {
    pub(in super::super) fn season_backdrop(&self, pen: &mut dyn Pen, o: Season, area: Rect) {
        match o {
            Season::Spring => self.bg_blossoms(pen, area),
            Season::Summer => self.bg_beach(pen, area),
            Season::Autumn => self.bg_leaves(pen, area),
            Season::Winter => self.bg_snow(pen, area),
        }
    }

    /// Blütenblätter im Wind, Schmetterlinge, Blumen im Gras.
    fn bg_blossoms(&self, pen: &mut dyn Pen, area: Rect) {
        let (s, cells) = self.cells(area.expand(60.0 * self.z), 130.0, 320.0);
        for c in &cells {
            let q = c.p + vec2(0.25 + 0.5 * c.seed.f(1), 0.25 + 0.5 * c.seed.f(2)) * s;
            let turn = c.seed.f(3) * TAU;
            for k in 0..2u32 {
                let o = c.p + vec2(c.seed.f(k + 10), c.seed.f(k + 14)) * s;
                petal(pen, o, dir(c.seed.f(k + 18) * TAU), s * 0.075, self.tone(PETAL, 0.42));
            }
            match (c.seed.f(0) * 8.0) as u32 {
                0 => {
                    // Schmetterling
                    let col = self.hue(1 + (c.seed.f(4) * 5.0) as usize);
                    let up = dir((c.seed.f(5) - 0.5) * 1.2 - PI / 2.0);
                    for side in [-1.0, 1.0] {
                        let n = normal(up) * side;
                        smooth_leaf(pen, q, q + (up * 0.75 + n) * s * 0.13, s * 0.045, self.tone(col, 0.62));
                        smooth_leaf(pen, q, q + (-up * 0.7 + n * 0.8) * s * 0.095, s * 0.034, self.tone(col, 0.45));
                        pen.polyline(&[q + up * s * 0.04, q + (up * 0.09 + n * 0.03) * s], s * 0.006, self.tone(TWIG, 0.5), false);
                    }
                    pen.polyline(&[q - up * s * 0.045, q + up * s * 0.045], s * 0.018, self.tone(TWIG, 0.55), false);
                }
                1 | 2 => blossom(pen, q, s * 0.11, turn, self.tone(PETAL, 0.42)),
                3 | 4 => {
                    // Gras mit einer Blume
                    for x in [-0.5, 0.0, 0.5] {
                        leaf(pen, q + vec2(x * 0.03 * s, 0.0), q + vec2(x * 0.12, -0.12 + 0.05 * x.abs()) * s, s * 0.012, self.tone(GREEN, 0.4));
                    }
                    let col = self.hue(1 + (c.seed.f(6) * 5.0) as usize);
                    pen.polyline(&[q, q + vec2(0.02, -0.17) * s], s * 0.01, self.tone(GREEN, 0.4), false);
                    for i in 0..5 {
                        pen.circle(q + vec2(0.02, -0.18) * s + dir(i as f32 / 5.0 * TAU) * s * 0.022, s * 0.016, self.tone(col, 0.7), None);
                    }
                }
                _ => {}
            }
        }
    }

    /// Sandstrand, an den Wellen auslaufen, mit Muscheln, Seesternen und Fußspuren.
    fn bg_beach(&self, pen: &mut dyn Pen, area: Rect) {
        let (s, cells) = self.cells(area.expand(60.0 * self.z), 300.0, 150.0);
        let sand = Color32::from_rgb(0xd8, 0xa8, 0x5c);
        for c in &cells {
            let swell = |t: f32, up: f32, k: f32| c.p.y + s * (up - 0.022 * (t * TAU * 2.0 + k).sin() - 0.012 * (t * TAU).cos());
            ground(pen, c.p.x, s, &|t| swell(t, 0.665, 0.0), s * 0.06, self.tone(sand, 0.12));
            ground(pen, c.p.x, s, &|t| swell(t, 0.7, 0.0), s * 0.15, self.tone(SEA, 0.24));
            ground(pen, c.p.x, s, &|t| swell(t, 0.78, 1.9), s * 0.07, self.tone(SEA, 0.36));
            for (up, k, w) in [(0.7, 0.0, 0.014), (0.78, 1.9, 0.008), (0.85, 0.0, 0.01)] {
                let crest: Vec<Pos2> = (0..=24).map(|i| i as f32 / 24.0).map(|t| pos2(c.p.x + t * s, swell(t, up, k))).collect();
                pen.polyline(&crest, s * w, self.tone(Color32::WHITE, 0.85), false);
            }
        }
        for c in &cells {
            for k in 0..16u32 {
                let o = c.p + vec2(c.seed.f(k + 10), c.seed.f(k + 30) * 0.62) * s;
                pen.circle(o, s * 0.004, self.tone(sand, 0.45), None);
            }
            let q = c.p + vec2(0.2 + 0.6 * c.seed.f(1), 0.14 + 0.36 * c.seed.f(2)) * s;
            match (c.seed.f(0) * 5.0) as u32 {
                0 => starfish(pen, q, s * 0.05, c.seed.f(3) * TAU, self.tone(Color32::from_rgb(0xee, 0x8a, 0x4a), 0.4)),
                1 => little_shell(pen, q, s * 0.04, self.tone(Color32::from_rgb(0xee, 0x8f, 0xa4), 0.45)),
                2 | 3 => {
                    // Fußspuren
                    let d = dir((c.seed.f(3) - 0.5) * 1.4);
                    for i in 0..4 {
                        let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                        let o = q + (d * (i as f32 - 1.5) * 0.085 + normal(d) * side * 0.024) * s;
                        let col = self.tone(sand, 0.3);
                        pen.polygon(&ellipse(o, d, s * 0.02, s * 0.0105), col);
                        pen.circle(o - d * s * 0.02, s * 0.008, col, None);
                        for j in 0..4 {
                            pen.circle(o + (d * (0.026 - 0.003 * j as f32) + normal(d) * side * (0.007 * j as f32 - 0.009)) * s, s * 0.0035, col, None);
                        }
                    }
                }
                _ => {}
            }
        }
    }

    /// Fallendes Laub, Eicheln und Wind.
    fn bg_leaves(&self, pen: &mut dyn Pen, area: Rect) {
        let (s, cells) = self.cells(area.expand(60.0 * self.z), 140.0, 320.0);
        for c in &cells {
            let q = c.p + vec2(0.25 + 0.5 * c.seed.f(1), 0.25 + 0.5 * c.seed.f(2)) * s;
            let d = dir(c.seed.f(3) * TAU);
            let col = LEAVES[(c.seed.f(4) * 4.0) as usize % 4];
            match (c.seed.f(0) * 9.0) as u32 {
                0..=2 => maple(pen, q, d, s * (0.12 + 0.06 * c.seed.f(5)), self.tone(col, 0.26)),
                3 | 4 => {
                    let l = s * (0.13 + 0.05 * c.seed.f(5));
                    smooth_leaf(pen, q - d * l, q + d * l, l * 0.34, self.tone(col, 0.26));
                    pen.polyline(&[q - d * l * 1.3, q + d * l * 0.8], s * 0.01, self.tone(col, 0.45), false);
                    for t in [-0.4, 0.0, 0.4] {
                        for n in [-1.0, 1.0] {
                            let o = q + d * l * t;
                            pen.polyline(&[o, o + (d * 0.3 + normal(d) * n * 0.3) * l], s * 0.006, self.tone(col, 0.42), false);
                        }
                    }
                }
                5 => acorn(pen, q, d, s * 0.085, self.tone(Color32::from_rgb(0xc9, 0x8a, 0x3c), 0.4), self.tone(TWIG, 0.42)),
                6 | 7 => {
                    // Windböe, die sich einrollt
                    let v: Vec<Pos2> = (0..=36).map(|i| i as f32 / 36.0).map(|t| if t < 0.5 { vec2(t * 1.1 - 0.4, 0.02 * (t * 12.0).sin()) } else { let a = (t - 0.5) * 9.0; let g = 0.085 * (1.2 - t); vec2(0.15 + g * 1.4 * a.sin(), -0.06 + 0.075 * a.cos() * (1.5 - t)) }).map(|o| q + o * s).collect();
                    pen.polyline(&v, s * 0.012, self.tone(TWIG, 0.16), false);
                }
                _ => {}
            }
        }
    }

    /// Winternacht: Hügel mit Tannen, Schneefall.
    fn bg_snow(&self, pen: &mut dyn Pen, area: Rect) {
        let (s, cells) = self.cells(area.expand(120.0 * self.z), 300.0, 150.0);
        let pine = Color32::from_rgb(0x12, 0x2c, 0x44);
        for c in &cells {
            let y = |t: f32| c.p.y + s * (0.72 - 0.04 * (t * TAU).sin());
            for k in 0..4u32 {
                let t = (k as f32 + 0.15 + 0.7 * c.seed.f(k + 1)) / 4.0;
                if c.seed.f(k + 5) < 0.6 {
                    fir(pen, pos2(c.p.x + t * s, y(t) + s * 0.01), s * (0.12 + 0.1 * c.seed.f(k + 9)), self.tone(pine, 0.6), false);
                }
            }
            for (d, f) in [(0.0, 0.17), (0.055, 0.1), (0.11, 0.05)] {
                ground(pen, c.p.x, s, &|t| y(t) + d * s, s * 0.056, self.tone(SNOW, f));
            }
        }
        let (s, cells) = self.cells(area.expand(30.0 * self.z), 90.0, 600.0);
        for c in &cells {
            for k in 0..3u32 {
                let q = c.p + vec2(c.seed.f(k + 1), c.seed.f(k + 5)) * s;
                pen.circle(q, s * (0.01 + 0.016 * c.seed.f(k + 9)), self.tone(SNOW, 0.2 + 0.25 * c.seed.f(k + 13)), None);
            }
            if c.seed.f(0) < 0.16 {
                snowflake(pen, c.p + vec2(0.5, 0.5) * s, s * (0.1 + 0.08 * c.seed.f(20)), self.tone(SNOW, 0.3), c.seed.f(21));
            }
        }
    }
}
