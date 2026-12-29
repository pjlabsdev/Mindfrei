//! Hintergründe der Tier-Designs: Hühnerhof, Kleewiese, Berge, Hügel mit Zäunen.

use super::*;

impl Scene<'_> {
    pub(in super::super) fn animal_backdrop(&self, pen: &mut dyn Pen, o: Animals, area: Rect) {
        match o {
            Animals::Henhouse => self.bg_henhouse(pen, area),
            Animals::Pigs => self.bg_clover(pen, area),
            Animals::Cows => self.bg_alps(pen, area),
            Animals::Farm => self.bg_hills(pen, area),
        }
    }

    /// Streu, Körner, Federn und Küken.
    fn bg_henhouse(&self, pen: &mut dyn Pen, area: Rect) {
        let (s, cells) = self.cells(area.expand(40.0 * self.z), 70.0, 700.0);
        let straw = self.tone(STRAW, 0.3);
        for c in &cells {
            for k in 0..3u32 {
                let q = c.p + vec2(c.seed.f(k), c.seed.f(k + 4)) * s;
                let t = c.seed.f(k + 8) * PI;
                if k == 0 {
                    pen.polygon(&ellipse(q, vec2(t.cos(), t.sin()), s * 0.035, s * 0.02), self.tone(BEAK, 0.32));
                } else if c.seed.f(k + 12) < 0.6 {
                    pen.polyline(&[q, q + vec2(t.cos(), t.sin()) * s * 0.2], s * 0.018, straw, false);
                }
            }
        }
        let (s, cells) = self.cells(area.expand(60.0 * self.z), 190.0, 200.0);
        for c in &cells {
            let q = c.p + vec2(0.3 + 0.4 * c.seed.f(1), 0.3 + 0.4 * c.seed.f(2)) * s;
            let side = if c.seed.f(3) < 0.5 { -1.0 } else { 1.0 };
            if c.seed.f(0) < 0.34 {
                // Küken von der Seite
                let u = s * 0.12;
                let v = |x: f32, y: f32| q + vec2(x * side, y) * u;
                let (yellow, orange) = (self.tone(Color32::from_rgb(0xff, 0xcf, 0x3a), 0.42), self.tone(BEAK, 0.5));
                for x in [-0.15, 0.25] {
                    pen.polyline(&[v(x, 0.6), v(x, 1.05), v(x + 0.22, 1.05)], u * 0.09, orange, false);
                }
                pen.polygon(&[v(1.0, -0.72), v(1.42, -0.55), v(0.98, -0.36)], orange);
                pen.polygon(&ellipse(v(-0.05, 0.1), vec2(1.0, -0.15 * side), u * 0.85, u * 0.64), yellow);
                pen.circle(v(0.6, -0.55), u * 0.5, yellow, None);
                pen.polygon(&[v(-0.7, 0.0), v(-1.15, -0.4), v(-0.5, -0.38)], yellow);
                pen.circle(v(0.75, -0.62), u * 0.075, self.tone(HIDE, 0.6), None);
                pen.polyline(&bezier_points([v(-0.4, 0.05), v(-0.3, 0.45), v(0.15, 0.45), v(0.3, 0.05)], 8), u * 0.07, orange, false);
            } else if c.seed.f(0) < 0.62 {
                // Feder
                let t = c.seed.f(4) * TAU;
                let d = vec2(t.cos(), t.sin()) * s * 0.22;
                let col = self.tone(Color32::from_rgb(0xc9, 0x96, 0x62), 0.26);
                smooth_leaf(pen, q, q + d, s * 0.035, col);
                pen.polyline(&[q - d * 0.2, q + d * 0.85], s * 0.007, self.tone(Color32::from_rgb(0xc9, 0x96, 0x62), 0.5), false);
            }
        }
    }

    /// Kleewiese mit Pfützen.
    fn bg_clover(&self, pen: &mut dyn Pen, area: Rect) {
        let (s, cells) = self.cells(area.expand(60.0 * self.z), 120.0, 340.0);
        let green = Color32::from_rgb(0x74, 0xae, 0x46);
        for c in &cells {
            let q = c.p + vec2(0.25 + 0.5 * c.seed.f(1), 0.25 + 0.5 * c.seed.f(2)) * s;
            if c.seed.f(0) < 0.3 {
                clover(pen, q, s * (0.1 + 0.09 * c.seed.f(3)), c.seed.f(4) * TAU, self.tone(green, 0.2 + 0.1 * c.seed.f(5)));
            } else if c.seed.f(0) < 0.42 {
                let mud = Color32::from_rgb(0xa8, 0x7c, 0x5a);
                pen.polygon(&ellipse(q, RIGHT, s * 0.36, s * 0.11), self.tone(mud, 0.16));
                pen.polygon(&ellipse(q + vec2(0.05, -0.012) * s, RIGHT, s * 0.25, s * 0.065), self.tone(mud, 0.24));
                pen.polygon(&ellipse(q + vec2(0.42, 0.07) * s, RIGHT, s * 0.05, s * 0.02), self.tone(mud, 0.18));
            } else {
                self.tuft(pen, q, s * 0.1, self.tone(green, 0.26));
            }
        }
    }

    /// Drei Grashalme.
    fn tuft(&self, pen: &mut dyn Pen, q: Pos2, h: f32, col: Color32) {
        for x in [-0.55, 0.0, 0.55] {
            leaf(pen, q + vec2(x * 0.25 * h, 0.0), q + vec2(x * h, -h * (1.1 - x.abs() * 0.5)), h * 0.1, col);
        }
    }

    /// Bergketten mit Schnee, davor Almwiesen mit Blumen.
    fn bg_alps(&self, pen: &mut dyn Pen, area: Rect) {
        let (s, cells) = self.cells(area.expand(230.0 * self.z), 330.0, 120.0);
        let rock = Color32::from_rgb(0x7f, 0x9d, 0xb8);
        for c in &cells {
            // jede zweite Zeile um eine halbe Zelle versetzt
            let o = c.p + vec2(if c.iy.rem_euclid(2) == 0 { 0.0 } else { -0.5 * s }, 0.0);
            let base = o.y + s * 0.66;
            for (k, (x, half, tall)) in [(0.68, 0.36, 0.26), (0.3, 0.34, 0.36)].into_iter().enumerate() {
                let h = tall * (0.8 + 0.35 * c.seed.f(k as u32 + 1)) * s;
                let top = pos2(o.x + x * s, base - h);
                let foot = |t: f32| pos2(top.x + t * half * s, base);
                let lit = self.tone(rock, 0.13 + 0.05 * k as f32);
                pen.polygon(&[top, foot(1.0), foot(-1.0)], lit);
                pen.polygon(&[top, foot(1.0), foot(0.18)], self.tone(rock, 0.23 + 0.05 * k as f32));
                let at = |t: f32, q: f32| pos2(top.x + t * half * s * q, top.y + h * q);
                pen.fill_shape(&[top, at(1.0, 0.27), at(0.5, 0.24), at(0.2, 0.36), at(-0.2, 0.25), at(-0.55, 0.34), at(-1.0, 0.27)], self.tone(Color32::WHITE, 0.9));
            }
        }
        for c in &cells {
            let o = c.p + vec2(if c.iy.rem_euclid(2) == 0 { 0.0 } else { -0.5 * s }, 0.0);
            // sanfte Wiese, an den Zellgrenzen nahtlos
            let y = |t: f32| o.y + s * (0.655 - 0.03 * (t * TAU).sin());
            for k in 0..12 {
                let (a, b) = (k as f32 / 12.0, (k + 1) as f32 / 12.0);
                let x = |t: f32| o.x + t * s;
                for (d, f) in [(0.0, 0.26), (0.06, 0.17), (0.12, 0.09)] {
                    let col = self.tone(Color32::from_rgb(0x86, 0xb8, 0x57), f);
                    pen.polygon(&[pos2(x(a), y(a) + d * s), pos2(x(b) + 0.4, y(b) + d * s), pos2(x(b) + 0.4, y(b) + (d + 0.062) * s), pos2(x(a), y(a) + (d + 0.062) * s)], col);
                }
            }
            for k in 0..5u32 {
                let t = (k as f32 + c.seed.f(k + 10)) / 5.0;
                let q = pos2(o.x + t * s, y(t) + s * (0.04 + 0.1 * c.seed.f(k + 20)));
                if c.seed.f(k + 30) < 0.5 {
                    let col = self.tone(self.hue(1 + (c.seed.f(k + 40) * 5.0) as usize), 0.42);
                    flower(pen, q, s * 0.02, 5, col, self.tone(STRAW, 0.8));
                } else {
                    self.tuft(pen, q, s * 0.03, self.tone(Color32::from_rgb(0x5f, 0x98, 0x3a), 0.4));
                }
            }
        }
    }

    /// Hügel mit Zaun, Bäumen, Strohballen und Wolken.
    fn bg_hills(&self, pen: &mut dyn Pen, area: Rect) {
        let (s, cells) = self.cells(area.expand(60.0 * self.z), 250.0, 180.0);
        let field = Color32::from_rgb(0x8f, 0xbc, 0x5c);
        let wood = self.tone(Color32::from_rgb(0xa8, 0x7a, 0x4c), 0.34);
        for c in &cells {
            let y = |t: f32| c.p.y + s * (0.7 - 0.035 * (t * TAU).sin());
            let v = |t: f32, up: f32| pos2(c.p.x + t * s, y(t) - up * s);
            for k in 0..10 {
                let (a, b) = (k as f32 / 10.0, (k + 1) as f32 / 10.0);
                for (d, f) in [(0.0, 0.24), (0.07, 0.14)] {
                    let w = vec2(0.4, 0.0);
                    pen.polygon(&[v(a, -d), v(b, -d) + w, v(b, -d - 0.072) + w, v(a, -d - 0.072)], self.tone(field, f));
                }
            }
            match (c.seed.f(0) * 5.0) as u32 {
                0 | 1 => {
                    for up in [0.045, 0.09] {
                        pen.polyline(&[v(0.08, up), v(0.29, up), v(0.5, up), v(0.71, up), v(0.92, up)], s * 0.012, wood, false);
                    }
                    for t in [0.12, 0.31, 0.5, 0.69, 0.88] {
                        pen.polyline(&[v(t, -0.01), v(t, 0.125)], s * 0.02, wood, false);
                    }
                }
                2 => {
                    // Apfelbaum
                    pen.polyline(&[v(0.5, 0.0), v(0.5, 0.14)], s * 0.025, wood, false);
                    for (x, up, r) in [(-0.06, 0.17, 0.07), (0.06, 0.17, 0.07), (0.0, 0.23, 0.08)] {
                        pen.circle(v(0.5, up) + vec2(x * s, 0.0), r * s, self.tone(field, 0.5), None);
                    }
                    for (x, up) in [(-0.05, 0.19), (0.05, 0.16), (0.02, 0.25)] {
                        pen.circle(v(0.5, up) + vec2(x * s, 0.0), 0.012 * s, self.tone(COMB, 0.5), None);
                    }
                }
                3 => {
                    // Strohballen
                    for (t, r) in [(0.4, 0.075), (0.62, 0.06)] {
                        let q = v(t, r * 0.9);
                        pen.circle(q, r * s, self.tone(STRAW, 0.42), None);
                        for k in [0.68, 0.36] {
                            pen.circle(q, r * s * k, Color32::TRANSPARENT, Some((s * 0.006, self.tone(Color32::from_rgb(0xb0, 0x7e, 0x30), 0.42))));
                        }
                    }
                }
                _ => {
                    for t in [0.2, 0.45, 0.75] {
                        self.tuft(pen, v(t, 0.0), s * 0.05, self.tone(field, 0.55));
                    }
                }
            }
            if c.seed.f(5) < 0.45 {
                let q = c.p + vec2(0.2 + 0.5 * c.seed.f(6), 0.12 + 0.12 * c.seed.f(7)) * s;
                let sky = self.tone(Color32::from_rgb(0x9c, 0xcb, 0xe6), 0.3);
                for (x, dy, r) in [(-0.08, 0.0, 0.035), (0.0, -0.022, 0.052), (0.08, 0.0, 0.038)] {
                    pen.circle(q + vec2(x, dy) * s, r * s, sky, None);
                }
                pen.rect(Rect::from_min_max(q + vec2(-0.08, 0.0) * s, q + vec2(0.08, 0.036) * s), 0.0, sky, None);
            }
        }
    }
}

const RIGHT: egui::Vec2 = egui::Vec2::new(1.0, 0.0);
