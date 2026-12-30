//! Hintergründe für Feste sowie Kirche und Moschee; Landschaften in `ground`.

use super::*;

impl Scene<'_> {
    pub(in super::super) fn idea_backdrop(&self, pen: &mut dyn Pen, o: Idea, area: Rect) {
        match o {
            Idea::Easter => self.bg_easter(pen, area),
            Idea::Christmas => self.bg_christmas(pen, area),
            Idea::Wedding => self.bg_wedding(pen, area),
            Idea::Party => self.bg_confetti(pen, area),
            Idea::Concert => self.bg_stage(pen, area),
            Idea::Festival => self.bg_fireworks(pen, area),
            Idea::Hiking => self.bg_woods(pen, area),
            Idea::Mountains => self.bg_ranges(pen, area),
            Idea::Travel => self.bg_routes(pen, area),
            Idea::Seaside => self.bg_waves(pen, area),
            Idea::Sunrise => self.bg_dawn(pen, area),
            Idea::Sunset => self.bg_dusk(pen, area),
            Idea::Church => self.bg_tracery(pen, area),
            Idea::Mosque => self.bg_girih(pen, area),
            Idea::City => self.bg_blocks(pen, area),
            Idea::Countryside => self.bg_fields(pen, area),
            Idea::River => self.bg_creeks(pen, area),
        }
    }

    /// Zelle als Zeichenblatt: zufällige Mitte, Größe `k` der Zelle.
    pub(super) fn spot(&self, c: &Cell, s: f32) -> Pos2 {
        c.p + vec2(0.24 + 0.52 * c.seed.f(1), 0.24 + 0.52 * c.seed.f(2)) * s
    }

    fn bg_easter(&self, pen: &mut dyn Pen, area: Rect) {
        let (s, cells) = self.cells(area.expand(40.0 * self.z), 120.0, 360.0);
        for c in &cells {
            let q = self.spot(c, s);
            let green = self.tone(h(0x7fae4c), 0.38);
            match (c.seed.f(0) * 7.0) as u32 {
                0 => {
                    let k = [0xf39db8, 0xffc93f, 0x7fb2ea, 0xb79be0][(c.seed.f(3) * 4.0) as usize % 4];
                    let col = self.tone(h(k), 0.3);
                    feast_things::egg(&mut Ink { pen, c: q, r: s * 0.09 }, 0.0, 0.0, 1.0, [col, self.tone(Color32::WHITE, 0.9), self.tone(Color32::WHITE, 0.9)]);
                    for n in -2..=2 {
                        let x = n as f32;
                        leaf(pen, q + vec2(x * 0.03, 0.12) * s, q + vec2(x * 0.055, 0.03 + 0.01 * x.abs()) * s, s * 0.011, green);
                    }
                }
                1 | 2 => {
                    let col = self.tone([h(0xf39db8), h(0xffc93f), h(0xb79be0)][(c.seed.f(4) * 3.0) as usize % 3], 0.4);
                    pen.polyline(&[q, q + vec2(0.01, 0.13) * s], s * 0.01, green, false);
                    for n in 0..6 {
                        pen.circle(q + dir(n as f32 / 6.0 * TAU) * s * 0.032, s * 0.02, col, None);
                    }
                    pen.circle(q, s * 0.017, self.tone(h(0xf2a413), 0.6), None);
                    leaf(pen, q + vec2(0.01, 0.12) * s, q + vec2(0.06, 0.06) * s, s * 0.012, green);
                }
                3 | 4 => {
                    for n in -2..=2 {
                        let x = n as f32;
                        leaf(pen, q + vec2(x * 0.014, 0.0) * s, q + vec2(x * 0.042, -0.1 + 0.016 * x.abs()) * s, s * 0.009, green);
                    }
                }
                _ => {}
            }
        }
    }

    fn bg_christmas(&self, pen: &mut dyn Pen, area: Rect) {
        let snow = h(0xf3f7ee);
        let (s, cells) = self.cells(area.expand(40.0 * self.z), 110.0, 420.0);
        for c in &cells {
            for k in 0..3u32 {
                let q = c.p + vec2(c.seed.f(k + 10), c.seed.f(k + 14)) * s;
                pen.circle(q, s * (0.008 + 0.012 * c.seed.f(k + 18)), self.tone(snow, 0.16 + 0.16 * c.seed.f(k + 22)), None);
            }
            let q = self.spot(c, s);
            match (c.seed.f(0) * 9.0) as u32 {
                0 => {
                    let col = self.tone(snow, 0.24);
                    let k = s * (0.09 + 0.05 * c.seed.f(3));
                    for n in 0..6 {
                        let d = dir(n as f32 / 6.0 * TAU + c.seed.f(4));
                        pen.polyline(&[q, q + d * k], k * 0.1, col, false);
                        for m in [-1.0, 1.0] {
                            pen.polyline(&[q + d * k * 0.55, q + d * k * 0.55 + (d * 0.7 + normal(d) * m * 0.7) * k * 0.34], k * 0.09, col, false);
                        }
                    }
                }
                1 => sparkle(pen, q, s * 0.09, self.tone(h(0xf0cf7a), 0.42)),
                2 => {
                    // Stechpalme
                    let green = self.tone(h(0x6fb07a), 0.34);
                    for m in [-1.0, 1.0] {
                        let d = vec2(m, -0.35).normalized();
                        let v: Vec<Pos2> = [(0.0, 0.0), (0.24, 0.2), (0.4, 0.12), (0.58, 0.26), (0.74, 0.12), (1.0, 0.0), (0.74, -0.12), (0.58, -0.26), (0.4, -0.12), (0.24, -0.2)].iter().map(|(x, y)| q + (d * *x + normal(d) * *y) * s * 0.14).collect();
                        pen.fill_shape(&v, green);
                    }
                    for (x, y) in [(-0.02, 0.0), (0.02, 0.0), (0.0, 0.032)] {
                        pen.circle(q + vec2(x, y) * s, s * 0.018, self.tone(h(0xe2474a), 0.62), None);
                    }
                }
                _ => {}
            }
        }
    }

    fn bg_wedding(&self, pen: &mut dyn Pen, area: Rect) {
        let (s, cells) = self.cells(area.expand(40.0 * self.z), 130.0, 320.0);
        for c in &cells {
            let q = self.spot(c, s);
            let turn = c.seed.f(3) * TAU;
            for k in 0..2u32 {
                let q = c.p + vec2(c.seed.f(k + 10), c.seed.f(k + 14)) * s;
                let d = dir(c.seed.f(k + 18) * TAU);
                smooth_leaf(pen, q, q + d * s * 0.055, s * 0.016, self.tone(h(0xf0a9b6), 0.26));
            }
            match (c.seed.f(0) * 7.0) as u32 {
                0 => {
                    // Zweig
                    let d = dir(turn);
                    let green = self.tone(h(0x8fae7c), 0.34);
                    pen.polyline(&[q - d * s * 0.15, q + d * s * 0.15], s * 0.006, green, false);
                    for n in 0..6 {
                        let o = q + d * s * (-0.12 + 0.048 * n as f32);
                        let m = if n % 2 == 0 { 1.0 } else { -1.0 };
                        smooth_leaf(pen, o, o + (d * 0.6 + normal(d) * m) * s * 0.06, s * 0.014, green);
                    }
                }
                1 => Ink { pen, c: q, r: s }.heart(self.tone(h(0xf0a9b6), 0.36), 0.0, 0.0, 0.045 + 0.02 * c.seed.f(5)),
                3 => pen.circle(q, s * 0.012, self.tone(h(0xc9a35c), 0.4), None),
                _ => {}
            }
        }
    }

    fn bg_confetti(&self, pen: &mut dyn Pen, area: Rect) {
        let (s, cells) = self.cells(area.expand(30.0 * self.z), 90.0, 520.0);
        let hues = [h(0xf0438a), h(0xffc62e), h(0x2fb6da), h(0x7a5cf0), h(0x37b36b)];
        for c in &cells {
            for k in 0..4u32 {
                let q = c.p + vec2(c.seed.f(k + 1), c.seed.f(k + 6)) * s;
                let d = dir(c.seed.f(k + 11) * TAU);
                let col = self.tone(hues[(c.seed.f(k + 16) * 5.0) as usize % 5], 0.36);
                match (c.seed.f(k + 21) * 4.0) as u32 {
                    0 => pen.circle(q, s * 0.022, col, None),
                    1 => pen.polygon(&put(q, d, s * 0.03, &[(-1.0, -0.55), (1.0, -0.55), (1.0, 0.55), (-1.0, 0.55)]), col),
                    2 => pen.polygon(&put(q, d, s * 0.036, &[(-0.8, -0.7), (0.9, 0.0), (-0.8, 0.7)]), col),
                    _ if k == 0 => {
                        // Luftschlange
                        let v: Vec<Pos2> = (0..=28).map(|n| n as f32 / 28.0).map(|t| q + (d * (t - 0.5) * 0.44 + normal(d) * (t * TAU * 2.5).sin() * 0.045) * s).collect();
                        pen.polyline(&v, s * 0.016, col, false);
                    }
                    _ => {}
                }
            }
        }
    }

    /// Lichtkegel, Noten und Funkeln über dem Publikum.
    fn bg_stage(&self, pen: &mut dyn Pen, area: Rect) {
        let (s, cells) = self.cells(area.expand(300.0 * self.z), 420.0, 90.0);
        let lights = [h(0xe85dc8), h(0x5f8cff), h(0x8a5cf0), h(0x3fc9d8)];
        for c in &cells {
            for k in 0..2u32 {
                let col = lights[(c.seed.f(k + 1) * 4.0) as usize % 4];
                let top = c.p + vec2(0.2 + 0.5 * k as f32, 0.0) * s;
                let lean = (c.seed.f(k + 5) - 0.5) * 0.7;
                // nach unten hin schwächer
                for n in 0..12 {
                    let (a, b) = (n as f32 / 12.0, (n + 1) as f32 / 12.0);
                    let at = |t: f32, side: f32| top + vec2((lean + side) * t, 0.92 * t) * s;
                    pen.polygon(&[at(a, 0.12), at(b, 0.12), at(b, -0.12), at(a, -0.12)], self.tone(col, 0.15 * (1.0 - a).powf(1.3)));
                }
                pen.circle(top, s * 0.014, self.tone(col, 0.5), None);
            }
        }
        let (s, cells) = self.cells(area.expand(40.0 * self.z), 120.0, 360.0);
        for c in &cells {
            let q = self.spot(c, s);
            let col = self.tone(lights[(c.seed.f(3) * 4.0) as usize % 4], 0.36);
            match (c.seed.f(0) * 6.0) as u32 {
                0 => {
                    let mut i = Ink { pen, c: q, r: s * 0.1 };
                    i.tilt(col, -0.3, 0.6, 0.36, 0.26, -20.0);
                    i.line(col, 0.12, &[(0.02, 0.5), (0.02, -0.8), (0.5, -0.4)]);
                }
                1 => {
                    let mut i = Ink { pen, c: q, r: s * 0.09 };
                    i.tilt(col, -0.6, 0.7, 0.34, 0.24, -20.0);
                    i.tilt(col, 0.5, 0.5, 0.34, 0.24, -20.0);
                    i.line(col, 0.12, &[(-0.3, 0.62), (-0.3, -0.7), (0.8, -0.9), (0.8, 0.42)]);
                }
                2 | 3 => pen.circle(q, s * (0.012 + 0.03 * c.seed.f(4)), self.tone(lights[(c.seed.f(3) * 4.0) as usize % 4], 0.22), None),
                _ => {}
            }
        }
    }

    /// Nachthimmel mit Feuerwerk und fliegenden Laternen.
    fn bg_fireworks(&self, pen: &mut dyn Pen, area: Rect) {
        self.sky(pen, area, h(0x190f3d), h(0x34195c));
        let (s, cells) = self.cells(area.expand(60.0 * self.z), 170.0, 260.0);
        let hues = [h(0xff6fc0), h(0x6fe3f5), h(0xffd560), h(0xb58bff)];
        for c in &cells {
            for k in 0..5u32 {
                let q = c.p + vec2(c.seed.f(k + 10), c.seed.f(k + 16)) * s;
                pen.circle(q, s * (0.003 + 0.005 * c.seed.f(k + 22)), self.tone(h(0xfff3d8), 0.55), None);
            }
            let q = self.spot(c, s);
            let col = hues[(c.seed.f(3) * 4.0) as usize % 4];
            match (c.seed.f(0) * 6.0) as u32 {
                0 | 1 => {
                    let k = s * (0.14 + 0.1 * c.seed.f(4));
                    for n in 0..16 {
                        let d = dir(n as f32 / 16.0 * TAU);
                        let far = if n % 2 == 0 { 1.0 } else { 0.7 };
                        pen.polyline(&[q + d * k * 0.3, q + d * k * far], k * 0.03, self.tone(col, 0.32), false);
                        pen.circle(q + d * k * far, k * 0.05, self.tone(col, 0.55), None);
                    }
                }
                2 => {
                    // Himmelslaterne
                    let mut i = Ink { pen, c: q, r: s * 0.07 };
                    i.dot(h(0xffa84f).gamma_multiply(0.14), 0.0, 0.1, 1.7);
                    i.soft(self.tone(h(0xffb45c), 0.6), 0.3, &[(-0.7, -0.9), (0.7, -0.9), (0.86, 0.0), (0.5, 0.9), (-0.5, 0.9), (-0.86, 0.0)]);
                    i.oval(self.tone(h(0xffe9a8), 0.8), 0.0, 0.5, 0.3, 0.32);
                }
                3 => sparkle(pen, q, s * 0.06, self.tone(col, 0.6)),
                _ => {}
            }
        }
    }

    /// Gotisches Maßwerk als feine Linien.
    fn bg_tracery(&self, pen: &mut dyn Pen, area: Rect) {
        let (s, cells) = self.cells(area.expand(20.0 * self.z), 150.0, 260.0);
        let line = self.tone(h(0x6b6272), 0.13);
        let glass = [h(0x4f7fc4), h(0xd9534f), h(0xf0bd48), h(0x5aa873), h(0x8a67c4)];
        for c in &cells {
            // versetzte Reihen
            let c0 = c.p + vec2(if c.iy.rem_euclid(2) == 0 { 0.5 } else { 0.0 } * s, 0.0);
            let arch = |x: f32, y: f32, w: f32, up: f32| -> Vec<Pos2> {
                let q = |a: f32, b: f32| c0 + vec2(x + a * w, y - b * up) * s;
                let mut v = vec![q(-1.0, -1.0), q(-1.0, 0.0)];
                v.extend(bezier_points([q(-1.0, 0.0), q(-0.94, 0.52), q(-0.5, 0.86), q(0.0, 1.1)], 10).into_iter().skip(1));
                v.extend(bezier_points([q(0.0, 1.1), q(0.5, 0.86), q(0.94, 0.52), q(1.0, 0.0)], 10).into_iter().skip(1));
                v.push(q(1.0, -1.0));
                v
            };
            pen.polyline(&arch(0.0, 0.62, 0.46, 0.38), s * 0.018, line, false);
            for x in [-0.22, 0.22] {
                pen.polyline(&arch(x, 0.78, 0.18, 0.22), s * 0.012, line, false);
            }
            let q = c0 + vec2(0.0, 0.43) * s;
            if c.seed.f(0) < 0.3 {
                pen.circle(q, s * 0.12, self.tone(glass[(c.seed.f(1) * 5.0) as usize % 5], 0.16), None);
            }
            pen.circle(q, s * 0.12, Color32::TRANSPARENT, Some((s * 0.012, line)));
            for n in 0..4 {
                pen.circle(q + dir(n as f32 / 4.0 * TAU) * s * 0.052, s * 0.048, Color32::TRANSPARENT, Some((s * 0.007, line)));
            }
        }
    }

    /// Sternmuster wie auf Fliesen.
    fn bg_girih(&self, pen: &mut dyn Pen, area: Rect) {
        let (s, cells) = self.cells(area.expand(20.0 * self.z), 120.0, 380.0);
        let (teal, gold) = (h(0x1f8a8c), h(0xc99a35));
        for c in &cells {
            let q = c.p + vec2(0.5, 0.5) * s;
            let ring: Vec<Pos2> = (0..16).map(|n| q + dir(n as f32 / 16.0 * TAU) * s * if n % 2 == 0 { 0.36 } else { 0.275 }).collect();
            if (c.ix + c.iy).rem_euclid(2) == 0 {
                pen.fill_shape(&ring, self.tone(teal, 0.05));
            }
            closed(pen, &ring, s * 0.012, self.tone(teal, 0.17));
            let inner: Vec<Pos2> = (0..16).map(|n| q + dir(n as f32 / 16.0 * TAU) * s * if n % 2 == 0 { 0.17 } else { 0.1 }).collect();
            closed(pen, &inner, s * 0.008, self.tone(gold, 0.3));
            for n in 0..4 {
                let d = dir(n as f32 / 4.0 * TAU);
                pen.polyline(&[q + d * s * 0.36, q + d * s * 0.5], s * 0.012, self.tone(teal, 0.17), false);
                // Raute zwischen vier Sternen
                let e = dir((n as f32 + 0.5) / 4.0 * TAU);
                pen.polyline(&[q + e * s * 0.36, q + e * s * 0.56], s * 0.012, self.tone(teal, 0.17), false);
            }
            let o = c.p;
            closed(pen, &[o + vec2(0.15, 0.0) * s, o + vec2(0.0, 0.15) * s, o - vec2(0.15, 0.0) * s, o - vec2(0.0, 0.15) * s], s * 0.01, self.tone(gold, 0.26));
        }
    }
}
