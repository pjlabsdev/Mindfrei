//! Landschaften im Hintergrund: Wald, Berge, Reiserouten, Meer, Himmel, Stadtplan, Felder, Bäche.

use super::*;

/// Waagerechtes Band durch eine Zelle: Oberkante `y(t)`, Dicke `d`, in kurzen Vierecken.
fn band(pen: &mut dyn Pen, x: f32, s: f32, y: &dyn Fn(f32) -> f32, d: f32, col: Color32) {
    for k in 0..12 {
        let (a, b) = (k as f32 / 12.0, (k + 1) as f32 / 12.0);
        pen.polygon(&[pos2(x + a * s, y(a)), pos2(x + b * s + 0.4, y(b)), pos2(x + b * s + 0.4, y(b) + d), pos2(x + a * s, y(a) + d)], col);
    }
}

impl Scene<'_> {
    pub(super) fn bg_woods(&self, pen: &mut dyn Pen, area: Rect) {
        let (s, cells) = self.cells(area.expand(60.0 * self.z), 150.0, 280.0);
        for c in &cells {
            // Pfade laufen über die Zellen weiter
            if c.iy.rem_euclid(3) == 1 {
                let v: Vec<Pos2> = (0..=16).map(|n| n as f32 / 16.0).map(|t| c.p + vec2(t, 0.5 + 0.13 * (t * TAU).sin()) * s).collect();
                dashed_polyline(pen, &v, s * 0.022, self.tone(h(0xa98455), 0.3), Some((s * 0.05, s * 0.05)));
            }
            let q = self.spot(c, s);
            let green = h(0x5f8f4c);
            match (c.seed.f(0) * 8.0) as u32 {
                0..=2 => {
                    for (x, k) in [(-0.09, 0.17), (0.08, 0.2), (0.0, 0.25)] {
                        outing_things::pine(pen, q + vec2(x, 0.1 + 0.02 * k) * s, s * k * (0.8 + 0.4 * c.seed.f(4)), self.tone(green, 0.24 + 0.3 * k));
                    }
                }
                3 => {
                    let mut i = Ink { pen, c: q, r: s * 0.06 };
                    i.bar(self.tone(h(0xe9d9b8), 0.9), (-0.24, -0.6), (0.24, 0.6), 0.14);
                    i.cap(self.tone(h(0xc2412d), 0.38), 0.0, -0.4, 0.9, (180.0, 360.0));
                    i.dot(self.tone(Color32::WHITE, 0.7), -0.3, -0.7, 0.13);
                    i.dot(self.tone(Color32::WHITE, 0.7), 0.3, -0.8, 0.13);
                }
                4 => {
                    for (x, k) in [(0.0, 0.05), (0.07, 0.034)] {
                        pen.polygon(&ellipse(q + vec2(x, 0.0) * s, vec2(1.0, 0.0), s * k, s * k * 0.66), self.tone(h(0x8a8f86), 0.26));
                    }
                }
                5 => {
                    for n in -2..=2 {
                        let x = n as f32;
                        leaf(pen, q + vec2(x * 0.012, 0.0) * s, q + vec2(x * 0.038, -0.09) * s, s * 0.008, self.tone(green, 0.4));
                    }
                }
                _ => {}
            }
        }
    }

    /// Bergketten hintereinander, unten im Dunst.
    pub(super) fn bg_ranges(&self, pen: &mut dyn Pen, area: Rect) {
        let (s, cells) = self.cells(area.expand(300.0 * self.z), 300.0, 150.0);
        let rock = h(0x5f86a3);
        for (up, f, tall) in [(0.62, 0.12, 0.4), (0.8, 0.2, 0.3)] {
            for c in &cells {
                for k in 0..2u32 {
                    let j = k + (up * 10.0) as u32;
                    let x = (k as f32 + 0.3 + 0.4 * c.seed.f(j)) * 0.5;
                    let t = tall * (0.7 + 0.5 * c.seed.f(j + 3));
                    let top = c.p + vec2(x, up - t) * s;
                    let w = t * 0.95;
                    pen.polygon(&[top, top + vec2(w, t) * s, top + vec2(-w, t) * s], self.tone(rock, f));
                    pen.fill_shape(&[top, top + vec2(w * 0.28, t * 0.28) * s, top + vec2(w * 0.1, t * 0.22) * s, top + vec2(0.0, t * 0.32) * s, top + vec2(-w * 0.12, t * 0.22) * s, top + vec2(-w * 0.28, t * 0.28) * s], self.tone(Color32::WHITE, 0.75));
                }
            }
            // Dunst deckt den Fuß der Kette
            for c in &cells {
                let y = |t: f32| c.p.y + s * (up - 0.05 + 0.014 * (t * TAU).sin());
                band(pen, c.p.x, s, &y, s * 0.075, self.theme.background);
                band(pen, c.p.x, s, &|t| y(t) - s * 0.03, s * 0.031, self.tone(rock, f * 0.45));
            }
        }
        for c in cells.iter().filter(|c| c.seed.f(0) < 0.4) {
            Ink { pen, c: c.p + vec2(0.3 + 0.4 * c.seed.f(1), 0.08) * s, r: s * 0.07 }.cloud(self.tone(Color32::WHITE, 0.8), 0.0, 0.0, 1.0);
        }
    }

    /// Alte Karte: gestrichelte Routen, Kompass, Nadeln.
    pub(super) fn bg_routes(&self, pen: &mut dyn Pen, area: Rect) {
        let (s, cells) = self.cells(area.expand(40.0 * self.z), 210.0, 180.0);
        let sepia = h(0x9c7a48);
        for c in &cells {
            pen.polyline(&[c.p, c.p + vec2(s, 0.0)], s * 0.004, self.tone(sepia, 0.14), false);
            pen.polyline(&[c.p, c.p + vec2(0.0, s)], s * 0.004, self.tone(sepia, 0.14), false);
            let q = self.spot(c, s);
            match (c.seed.f(0) * 7.0) as u32 {
                0 | 1 => {
                    let d = dir((c.seed.f(3) - 0.5) * 1.6);
                    let (a, b) = (q - d * s * 0.32, q + d * s * 0.32);
                    let lift = vec2(0.0, -0.2 * s);
                    let v = bezier_points([a, a.lerp(b, 0.3) + lift, a.lerp(b, 0.7) + lift, b], 20);
                    dashed_polyline(pen, &v, s * 0.009, self.tone(h(0xd2603a), 0.4), Some((s * 0.03, s * 0.024)));
                    pen.circle(a, s * 0.014, self.tone(h(0xd2603a), 0.5), None);
                    outing_things::plane(&mut Ink { pen, c: b, r: s * 0.05 }, 0.0, 0.0, 1.0, (d.y + 0.62).atan2(d.x).to_degrees(), self.tone(h(0x2f86ab), 0.42));
                }
                2 => {
                    // Kompassrose
                    let k = s * 0.13;
                    pen.circle(q, k * 0.78, Color32::TRANSPARENT, Some((k * 0.04, self.tone(sepia, 0.32))));
                    for (n, f) in [(0.5, 0.24), (0.0, 0.42)] {
                        for m in 0..4 {
                            let d = dir((m as f32 + n) / 4.0 * TAU);
                            let k = if n > 0.0 { k * 0.66 } else { k };
                            pen.polygon(&[q + d * k, q + normal(d) * k * 0.15, q - normal(d) * k * 0.15], self.tone(sepia, f));
                        }
                    }
                }
                3 => {
                    let mut i = Ink { pen, c: q, r: s * 0.04 };
                    let col = self.tone(h(0xd2603a), 0.4);
                    i.poly(col, &[(-0.62, -0.5), (0.62, -0.5), (0.0, 1.0)]);
                    i.dot(col, 0.0, -0.7, 0.72);
                    i.dot(self.theme.background, 0.0, -0.7, 0.28);
                }
                4 => {
                    // Insel
                    let v: Vec<Pos2> = (0..24).map(|n| n as f32 / 24.0 * TAU).map(|t| q + dir(t) * s * (0.12 + 0.03 * (t * 3.0 + 6.0 * c.seed.f(4)).sin() + 0.016 * (t * 5.0).cos()) * vec2(1.3, 0.8)).collect();
                    pen.fill_shape(&v, self.tone(h(0x9ccb86), 0.26));
                    closed(pen, &v, s * 0.005, self.tone(sepia, 0.3));
                }
                _ => {}
            }
        }
    }

    pub(super) fn bg_waves(&self, pen: &mut dyn Pen, area: Rect) {
        let sea = h(0x3a9cc4);
        let (s, cells) = self.cells(area.expand(20.0 * self.z), 64.0, 1100.0);
        for c in &cells {
            // kurze Wellenbögen, Reihe für Reihe versetzt
            let q = c.p + vec2(if c.iy.rem_euclid(2) == 0 { 0.5 } else { 0.0 }, 0.5) * s;
            if c.seed.f(0) < 0.62 {
                let v = bezier_points([q - vec2(0.3, 0.0) * s, q + vec2(-0.16, -0.14) * s, q + vec2(-0.06, -0.14) * s, q], 8);
                let mut v2 = bezier_points([q, q + vec2(0.06, -0.14) * s, q + vec2(0.16, -0.14) * s, q + vec2(0.3, 0.0) * s], 8);
                let mut v = v;
                v.append(&mut v2);
                pen.polyline(&v, s * 0.036, self.tone(sea, 0.15 + 0.1 * c.seed.f(1)), false);
            }
        }
        let (s, cells) = self.cells(area.expand(50.0 * self.z), 230.0, 160.0);
        for c in &cells {
            let q = self.spot(c, s);
            match (c.seed.f(0) * 6.0) as u32 {
                0 => Ink { pen, c: q, r: s * 0.08 }.boat(self.tone(h(0xe0503f), 0.36), self.tone(Color32::WHITE, 0.95), 0.0, 0.0, 1.0),
                1 => {
                    for (x, y, k) in [(0.0, 0.0, 0.05), (0.11, -0.05, 0.036), (0.16, 0.03, 0.03)] {
                        Ink { pen, c: q, r: s }.bird(self.tone(h(0x2f6f8a), 0.42), 0.16, x, y, k);
                    }
                }
                2 => {
                    let mut i = Ink { pen, c: q, r: s * 0.05 };
                    let col = self.tone(h(0xf59a55), 0.38);
                    i.oval(col, 0.0, 0.0, 0.9, 0.5);
                    i.poly(col, &[(0.7, 0.0), (1.4, -0.5), (1.4, 0.5)]);
                    i.dot(self.theme.background, -0.5, -0.1, 0.12);
                }
                3 => {
                    let mut i = Ink { pen, c: q, r: s * 0.13 };
                    i.oval(self.tone(h(0xf0d59a), 0.6), 0.0, 0.32, 0.9, 0.22);
                    i.palm(self.tone(h(0x9b6a3a), 0.36), self.tone(h(0x3f9a55), 0.36), 0.0, 0.3, 1.1);
                }
                _ => {}
            }
        }
    }

    pub(super) fn bg_dawn(&self, pen: &mut dyn Pen, area: Rect) {
        self.sky(pen, area, h(0xf9e3ee), h(0xffeed0));
        let (s, cells) = self.cells(area.expand(60.0 * self.z), 220.0, 170.0);
        for c in &cells {
            let q = self.spot(c, s);
            match (c.seed.f(0) * 5.0) as u32 {
                0 | 1 => {
                    let mut i = Ink { pen, c: q, r: s * (0.11 + 0.07 * c.seed.f(3)) };
                    i.cloud(h(0xf6bfc2).gamma_multiply(0.4), 0.05, 0.1, 1.0);
                    i.cloud(Color32::from_white_alpha(170), 0.0, 0.0, 1.0);
                }
                2 => {
                    // lange Schleierwolken
                    for (y, w) in [(0.0f32, 0.3), (0.05, 0.2), (0.1, 0.12)] {
                        let o = q + vec2(0.1 * (y * 30.0).sin(), y) * s;
                        pen.polyline(&[o - vec2(w * 0.5 * s, 0.0), o + vec2(w * 0.5 * s, 0.0)], s * 0.018, h(0xf9b48f).gamma_multiply(0.32), false);
                    }
                }
                3 => {
                    for (x, y, k) in [(0.0, 0.0, 0.05), (0.12, 0.04, 0.04), (-0.1, 0.07, 0.034)] {
                        Ink { pen, c: q, r: s }.bird(h(0xb5705c).gamma_multiply(0.5), 0.15, x, y, k);
                    }
                }
                _ => {}
            }
        }
    }

    pub(super) fn bg_dusk(&self, pen: &mut dyn Pen, area: Rect) {
        self.sky(pen, area, h(0x35184f), h(0x7a2c52));
        let (s, cells) = self.cells(area.expand(60.0 * self.z), 220.0, 170.0);
        for c in &cells {
            for k in 0..3u32 {
                let q = c.p + vec2(c.seed.f(k + 10), c.seed.f(k + 14)) * s;
                pen.circle(q, s * 0.005, h(0xffe3c4).gamma_multiply(0.35), None);
            }
            let q = self.spot(c, s);
            match (c.seed.f(0) * 5.0) as u32 {
                0 | 1 => {
                    for (y, w, col) in [(0.0, 0.34, 0xff8a5c), (0.045, 0.24, 0xf2556f), (0.09, 0.3, 0xc4487f), (0.135, 0.14, 0xff8a5c)] {
                        let o = q + vec2(0.09 * (y * 60.0 + c.ix as f32).sin(), y) * s;
                        pen.polyline(&[o - vec2(w * 0.5 * s, 0.0), o + vec2(w * 0.5 * s, 0.0)], s * 0.018, h(col).gamma_multiply(0.2), false);
                    }
                }
                2 => {
                    for (x, y, k) in [(0.0, 0.0, 0.05), (0.12, 0.05, 0.04)] {
                        Ink { pen, c: q, r: s }.bird(h(0x1f0a2a).gamma_multiply(0.6), 0.16, x, y, k);
                    }
                }
                3 => {
                    let col = h(0x1f0a2a).gamma_multiply(0.4);
                    Ink { pen, c: q, r: s }.palm(col, col, 0.0, 0.14, 0.24);
                }
                _ => {}
            }
        }
    }

    /// Stadtplan: Häuserblocks, Straßen, Parks.
    pub(super) fn bg_blocks(&self, pen: &mut dyn Pen, area: Rect) {
        let (s, cells) = self.cells(area.expand(20.0 * self.z), 210.0, 180.0);
        let (block, park) = (self.tone(h(0x7f92a8), 0.13), self.tone(h(0x7fc07a), 0.26));
        for c in &cells {
            let box_at = |a: (f32, f32), b: (f32, f32)| Rect::from_min_max(c.p + vec2(a.0, a.1) * s, c.p + vec2(b.0, b.1) * s);
            // Straßen liegen auf den Zellkanten
            for (a, b) in [(c.p, c.p + vec2(s, 0.0)), (c.p, c.p + vec2(0.0, s))] {
                dashed_polyline(pen, &[a, b], s * 0.007, self.tone(h(0x7f92a8), 0.3), Some((s * 0.045, s * 0.04)));
            }
            let split = 0.38 + 0.24 * c.seed.f(1);
            let upright = c.seed.f(2) < 0.5;
            let (a, b) = if upright { (((0.07, 0.07), (split - 0.03, 0.93)), ((split + 0.03, 0.07), (0.93, 0.93))) } else { (((0.07, 0.07), (0.93, split - 0.03)), ((0.07, split + 0.03), (0.93, 0.93))) };
            for (n, (p, q)) in [a, b].into_iter().enumerate() {
                let r = box_at(p, q);
                let green = c.seed.f(3 + n as u32) < 0.2;
                pen.rect(r, s * 0.03, if green { park } else { block }, None);
                for k in 0..6u32 {
                    let (x, y) = (c.seed.f(k + 10 + 20 * n as u32), c.seed.f(k + 16 + 20 * n as u32));
                    let o = r.left_top() + vec2(0.12 + 0.76 * x, 0.12 + 0.76 * y) * r.size();
                    if green {
                        pen.circle(o, s * (0.02 + 0.014 * y), self.tone(h(0x5fa05c), 0.36), None);
                    } else if k < 4 {
                        let size = vec2(r.width() * 0.3, r.height() * 0.24);
                        let o = r.left_top() + vec2(0.09 + 0.46 * (k % 2) as f32, 0.12 + 0.44 * (k / 2) as f32) * r.size();
                        pen.rect(Rect::from_min_size(o, size * (0.8 + 0.4 * x)), s * 0.008, self.tone(h(0x7f92a8), 0.2 + 0.1 * y), None);
                    }
                }
            }
        }
    }

    /// Felder von oben mit Furchen und Hecken.
    pub(super) fn bg_fields(&self, pen: &mut dyn Pen, area: Rect) {
        let (s, cells) = self.cells(area.expand(60.0 * self.z), 230.0, 150.0);
        let crops = [h(0xb8cf6a), h(0xf0cf62), h(0x9cc46a), h(0xe0b070), h(0xcfd98a)];
        for c in &cells {
            // gemeinsame, leicht verschobene Ecken: keine Lücken zwischen den Feldern
            let corner = |x: i32, y: i32| {
                let j = Seed::at(c.ix + x, c.iy + y);
                c.p + vec2(x as f32 + 0.24 * (j.f(1) - 0.5), y as f32 + 0.24 * (j.f(2) - 0.5)) * s
            };
            let (a, b, d, e) = (corner(0, 0), corner(1, 0), corner(1, 1), corner(0, 1));
            let col = crops[(c.seed.f(3) * 5.0) as usize % 5];
            pen.polygon(&[a, b, d, e], self.tone(col, 0.2));
            let lines = 9;
            for n in 1..lines {
                let t = n as f32 / lines as f32;
                let (p, q) = if c.seed.f(4) < 0.5 { (a.lerp(b, t), e.lerp(d, t)) } else { (a.lerp(e, t), b.lerp(d, t)) };
                pen.polyline(&[p, q], s * 0.008, self.tone(mix(col, h(0x7a6a2a), 0.25), 0.3), false);
            }
        }
        for c in &cells {
            let a = Seed::at(c.ix, c.iy);
            let at = |x: i32, y: i32| {
                let j = Seed::at(c.ix + x, c.iy + y);
                c.p + vec2(x as f32 + 0.24 * (j.f(1) - 0.5), y as f32 + 0.24 * (j.f(2) - 0.5)) * s
            };
            let (o, b, e) = (at(0, 0), at(1, 0), at(0, 1));
            pen.polyline(&[o, b], s * 0.022, self.theme.background, false);
            pen.polyline(&[o, e], s * 0.022, self.theme.background, false);
            // Hecke an einer Seite
            if a.f(5) < 0.55 {
                for n in 0..9 {
                    let q = o.lerp(if a.f(6) < 0.5 { b } else { e }, 0.08 + 0.1 * n as f32);
                    pen.circle(q, s * (0.018 + 0.012 * c.seed.f(n + 20)), self.tone(h(0x6f9f4c), 0.36), None);
                }
            }
        }
    }

    /// Wiese mit Bachläufen, Steinen und Gras.
    pub(super) fn bg_creeks(&self, pen: &mut dyn Pen, area: Rect) {
        let (s, cells) = self.cells(area.expand(60.0 * self.z), 280.0, 150.0);
        let water = h(0x55b0d3);
        for c in &cells {
            let y = |t: f32, d: f32| c.p.y + s * (0.6 + 0.06 * (t * TAU).sin() + 0.03 * (t * TAU * 2.0 + 0.8).sin() + d);
            band(pen, c.p.x, s, &|t| y(t, -0.012), s * 0.134, self.tone(h(0x8fbf6a), 0.3));
            band(pen, c.p.x, s, &|t| y(t, 0.0), s * 0.11, self.tone(water, 0.28));
            for (d, from) in [(0.035, 0.1), (0.07, 0.5)] {
                let v: Vec<Pos2> = (0..=10).map(|n| from + 0.36 * n as f32 / 10.0).map(|t| pos2(c.p.x + t * s, y(t, d))).collect();
                pen.polyline(&v, s * 0.008, self.tone(Color32::WHITE, 0.75), false);
            }
            for k in 0..3u32 {
                let t = c.seed.f(k + 1);
                let q = pos2(c.p.x + t * s, y(t, if k % 2 == 0 { -0.006 } else { 0.112 }));
                pen.polygon(&ellipse(q, vec2(1.0, 0.0), s * (0.016 + 0.014 * c.seed.f(k + 5)), s * 0.012), self.tone(h(0x8d9a9a), 0.42));
            }
            for k in 0..3u32 {
                let q = c.p + vec2(0.1 + 0.8 * c.seed.f(k + 10), 0.08 + 0.36 * c.seed.f(k + 14)) * s;
                match (c.seed.f(k + 18) * 4.0) as u32 {
                    0 | 1 => {
                        for n in -2..=2 {
                            let x = n as f32;
                            leaf(pen, q + vec2(x * 0.006, 0.0) * s, q + vec2(x * 0.018, -0.046) * s, s * 0.004, self.tone(h(0x6f9f4c), 0.42));
                        }
                    }
                    2 => {
                        for n in 0..5 {
                            pen.circle(q + dir(n as f32 / 5.0 * TAU) * s * 0.011, s * 0.008, self.tone([h(0xf7a9c4), h(0xffd25a), h(0xb9a5e8)][k as usize], 0.6), None);
                        }
                        pen.circle(q, s * 0.006, self.tone(h(0xf2a413), 0.7), None);
                    }
                    _ => {}
                }
            }
        }
    }
}
