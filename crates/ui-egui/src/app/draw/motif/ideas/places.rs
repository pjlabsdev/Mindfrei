//! Bilder der Mitte für Orte.

use super::*;
use super::place_things::*;

impl Scene<'_> {
    pub(super) fn place(&self, pen: &mut dyn Pen, o: Idea, p: &Plate) {
        let f = p.fill.unwrap_or(self.theme.background);
        let (c, r) = (p.r.center(), p.r.width().min(p.r.height()) / 2.0);
        let half = (self.root_half() / r).min(0.6);
        match o {
            Idea::City => return self.skyline(pen, p),
            Idea::River => return self.pond(pen, p),
            _ => {}
        }
        let i = &mut Ink { pen, c, r };
        match o {
            Idea::Church => {
                let (stone, lead, gold) = (h(0xd8cbb4), h(0x4b4256), h(0xd9a83c));
                // Giebel mit Kreuz
                i.line(gold, 0.045, &[(0.0, -1.58), (0.0, -1.24)]);
                i.line(gold, 0.045, &[(-0.1, -1.47), (0.1, -1.47)]);
                i.poly(mix(stone, lead, 0.18), &[(0.0, -1.32), (0.64, -0.86), (-0.64, -0.86)]);
                i.dot(mix(stone, lead, 0.18), 0.0, 0.0, 1.15);
                i.dot(stone, 0.0, 0.0, 1.12);
                i.dot(lead, 0.0, 0.0, 1.05);
                let glass = [h(0x4f7fc4), h(0xd9534f), h(0xf0bd48), h(0x5aa873), h(0x8a67c4)];
                for n in 0..20 {
                    let (a, b) = (n as f32 / 20.0 * TAU, (n as f32 + 0.86) / 20.0 * TAU);
                    let (s, m, e) = (dir(a), dir((a + b) / 2.0), dir(b));
                    i.poly(glass[n % 5], &[(s.x * 0.84, s.y * 0.84), (s.x * 0.95, s.y * 0.95), (m.x * 1.03, m.y * 1.03), (e.x * 0.95, e.y * 0.95), (e.x * 0.84, e.y * 0.84)]);
                    i.dot(mix(glass[n % 5], Color32::WHITE, 0.55), m.x * 0.93, m.y * 0.93, 0.035);
                }
                i.dot(lead, 0.0, 0.0, 0.83);
                i.dot(f, 0.0, 0.0, 0.8);
                // feines Maßwerk über und unter dem Text
                let y = (half + 0.26).max(0.5);
                for s in [-1.0, 1.0].into_iter().filter(|_| y < 0.66) {
                    for (x, c) in [(-0.13, 0), (0.13, 1), (0.0, 2)] {
                        let dy = if c == 2 { 0.1 } else { 0.0 };
                        i.dot(lead, x, s * (y + dy) - 0.02, 0.085);
                        i.dot(glass[c], x, s * (y + dy) - 0.02, 0.06);
                    }
                }
            }
            Idea::Mosque => {
                let (teal, gold, ivory) = (h(0x1f8a8c), h(0xc99a35), h(0xf0dfb6));
                for s in [-0.66, 0.66] {
                    minaret(i, s, -0.5, 1.12, ivory, teal, gold);
                }
                i.bar(h(0xe3cf9f), (-0.46, -1.06), (0.46, -0.6), 0.0);
                dome(i, 0.0, -1.02, 0.42, teal, gold);
                star8(i, 0.0, 0.0, 1.22, gold);
                star8(i, 0.0, 0.0, 1.18, teal);
                for n in 0..8 {
                    let d = dir((n as f32 + 0.5) / 8.0 * TAU) * 0.97;
                    star8(i, d.x, d.y, 0.075, h(0xf3d482));
                    let d = dir(n as f32 / 8.0 * TAU) * 1.06;
                    i.dot(h(0xf3d482), d.x, d.y, 0.035);
                }
                i.dot(gold, 0.0, 0.0, 0.89);
                i.dot(f, 0.0, 0.0, 0.865);
                i.ring(mix(f, teal, 0.45), 0.01, 0.0, 0.0, 0.81);
                let y = (half + 0.26).max(0.5);
                for s in [-1.0, 1.0].into_iter().filter(|_| y < 0.66) {
                    star8(i, 0.0, s * y, 0.1, mix(f, teal, 0.75));
                    i.dot(f, 0.0, s * y, 0.04);
                    for x in [-1.0, 1.0] {
                        i.line(mix(f, gold, 0.8), 0.014, &[(x * 0.15, s * y), (x * 0.36, s * y)]);
                        i.dot(mix(f, gold, 0.8), x * 0.38, s * y, 0.022);
                    }
                }
            }
            Idea::Countryside => {
                let straw = h(0xd9a63c);
                i.oval(Color32::from_black_alpha(26), 0.0, 1.0, 1.0, 0.12);
                for n in 0..46 {
                    let s = Seed::at(n, 9);
                    let d = dir(n as f32 / 46.0 * TAU + s.f(1) * 0.1);
                    let e = d * (1.03 + 0.07 * s.f(2)) + normal(d) * 0.1 * (s.f(3) - 0.5);
                    i.line(if n % 2 == 0 { straw } else { h(0xc48f2c) }, 0.018, &[(d.x * 0.95, d.y * 0.95), (e.x, e.y)]);
                }
                i.dot(h(0xc48f2c), 0.0, 0.0, 1.0);
                i.dot(h(0xecc463), 0.0, 0.0, 0.965);
                i.dot(f, 0.0, 0.0, 0.8);
                // aufgerollte Lagen
                for m in 0..5 {
                    let k = 0.93 - 0.042 * m as f32;
                    for n in 0..9 {
                        let t = 40.0 * n as f32 + 17.0 * m as f32;
                        i.arc(if (n + m) % 2 == 0 { straw } else { h(0xc48f2c) }, 0.014, 0.0, 0.0, k, (t, t + 30.0));
                    }
                }
                for n in 0..17 {
                    let t = n as f32 / 8.0 - 1.0;
                    i.leaf(if n % 2 == 0 { h(0x7fae4c) } else { h(0x5f9340) }, (t * 0.92, 1.12), (t * 1.02 + 0.04 * (n as f32 * 1.9).sin(), 0.86 + 0.1 * t * t), 0.035);
                }
                for (x, y, col) in [(-0.62, 0.9, 0xe0503f), (0.5, 0.94, 0xe0503f), (0.72, 0.88, 0x5f86d0), (-0.36, 0.98, 0x5f86d0)] {
                    for n in 0..5 {
                        let d = dir(n as f32 / 5.0 * TAU) * 0.04;
                        i.dot(h(col), x + d.x, y + d.y, 0.034);
                    }
                    i.dot(h(0x33260f), x, y, 0.024);
                }
            }
            _ => {}
        }
        p.stroke(pen);
    }

    /// Häuserzeile mit hellen Fenstern über dem Schild, davor die Straße.
    fn skyline(&self, pen: &mut dyn Pen, p: &Plate) {
        let (z, r) = (self.z, p.r);
        let f = p.fill.unwrap_or(self.theme.background);
        let n = (r.width() / (25.0 * z)).round().clamp(4.0, 40.0) as i32;
        let w = (r.width() - 8.0 * z) / n as f32;
        for back in [true, false] {
            for k in 0..n {
                let s = Seed::at(k, if back { 3 } else { 8 });
                // zur Mitte hin höher
                let mid = 1.0 - ((k as f32 + 0.5) / n as f32 * 2.0 - 1.0).abs();
                let up = (if back { 26.0 } else { 10.0 } + 26.0 * s.f(1) + 12.0 * mid) * z;
                let x = r.left() + 4.0 * z + w * (k as f32 + if back { 0.3 } else { 0.0 });
                let q = Rect::from_min_max(pos2(x, r.top() - up), pos2((x + w * if back { 0.7 } else { 0.92 }).min(r.right() - 4.0 * z), r.top() + 8.0 * z));
                let c = if back { mix(f, h(0xb9cde4), 0.55) } else { mix(f, h(0x7fa6d4), 0.12 + 0.22 * s.f(2)) };
                pen.rect(q, 1.0 * z, c, None);
                if back {
                    continue;
                }
                match (s.f(3) * 4.0) as u32 {
                    0 => pen.polyline(&[q.center_top(), q.center_top() - vec2(0.0, 9.0 * z)], 1.4 * z, c, false),
                    1 => pen.polygon(&[q.left_top(), q.right_top(), pos2(q.center().x, q.top() - 8.0 * z)], c),
                    _ => {}
                }
                let rows = ((up - 5.0 * z) / (7.0 * z)).max(0.0) as i32;
                for row in 0..rows {
                    for col in 0..3 {
                        if Seed::at(k * 7 + col, row).f(5) < 0.3 {
                            continue;
                        }
                        let o = q.left_top() + vec2(q.width() * (0.2 + 0.3 * col as f32), (4.0 + 7.0 * row as f32) * z);
                        pen.rect(Rect::from_center_size(o + vec2(0.0, 1.6 * z), vec2(q.width() * 0.16, 3.4 * z)), 0.0, h(0xffe08a), None);
                    }
                }
            }
        }
        let road = Rect::from_min_max(pos2(r.left() - 6.0 * z, r.bottom() - 2.0 * z), pos2(r.right() + 6.0 * z, r.bottom() + 9.0 * z));
        pen.rect(road, 3.0 * z, h(0x5c6672), None);
        pen.rect(r, 7.0 * z, f, None);
        dashed_polyline(pen, &[pos2(road.left() + 5.0 * z, r.bottom() + 4.4 * z), pos2(road.right() - 4.0 * z, r.bottom() + 4.4 * z)], 1.4 * z, Color32::WHITE, Some((8.0 * z, 6.0 * z)));
        p.stroke(pen);
    }

    /// Teich mit Ufer, Steinen, Seerosen und Schilf; der Text liegt auf dem Wasser.
    fn pond(&self, pen: &mut dyn Pen, p: &Plate) {
        let (z, r) = (self.z, p.r);
        let f = p.fill.unwrap_or(self.theme.background);
        let (c, a, b) = (r.center(), r.width() / 2.0, r.height() / 2.0);
        let shore = |g: f32, wob: f32| -> Vec<Pos2> { (0..60).map(|k| k as f32 / 60.0 * TAU).map(|t| c + vec2(t.cos() * (a + g), t.sin() * (b + g)) * (1.0 + wob * (t * 5.0 + 0.6).sin())).collect() };
        // Schilf am hinteren Ufer
        let i = &mut Ink { pen, c: c + vec2(a * 0.62, -b * 0.66), r: 21.0 * z };
        river(&mut i.sub(0.0, -0.62, 1.1), 4);
        river(&mut Ink { pen, c: c + vec2(-a * 0.7, -b * 0.6) - vec2(0.0, 10.0 * z), r: 17.0 * z }, 4);
        pen.fill_shape(&shore(9.0 * z, 0.012), h(0xa9cf86));
        pen.fill_shape(&shore(5.0 * z, 0.01), h(0xe3d2a4));
        pen.fill_shape(&shore(1.0 * z, 0.008), mix(f, h(0x2f8fb8), 0.42));
        pen.fill_shape(&shore(-4.0 * z, 0.006), f);
        // Wellen
        for (x, y, w) in [(-0.3, -0.74, 0.16), (0.2, -0.66, 0.12), (-0.46, 0.66, 0.12), (0.02, 0.78, 0.18)] {
            let q = c + vec2(x * a, y * b);
            pen.polyline(&bezier_points([q - vec2(w * a, 0.0), q - vec2(w * a * 0.4, -3.0 * z), q + vec2(w * a * 0.4, -3.0 * z), q + vec2(w * a, 0.0)], 12), 1.6 * z, Color32::WHITE, false);
        }
        // Steine am Ufer
        for k in 0..17 {
            let s = Seed::at(k, 41);
            let t = (k as f32 + 0.6 * s.f(1)) / 17.0 * TAU;
            if t.cos().abs() > 0.93 {
                continue;
            }
            let q = c + vec2(t.cos() * (a + 5.0 * z), t.sin() * (b + 5.0 * z));
            let k = (3.4 + 3.4 * s.f(2)) * z;
            pen.polygon(&ellipse(q, vec2(1.0, 0.1), k * 1.3, k * 0.86), h(0x97a3a4));
            pen.polygon(&ellipse(q - vec2(0.2, 0.26) * k, vec2(1.0, 0.1), k * 0.9, k * 0.5), h(0xb9c3c2));
        }
        // Seerosen
        let i = &mut Ink { pen, c: c + vec2(a * 0.5, b * 0.68), r: 11.0 * z };
        for (x, y, k) in [(0.0, 0.0, 1.0), (1.5, -0.5, 0.7), (-1.5, 0.35, 0.6)] {
            i.oval(h(0x5fa354), x, y, k, k * 0.5);
            i.poly(f, &[(x, y), (x + k * 1.05, y - k * 0.3), (x + k * 1.05, y + 0.02)]);
        }
        for n in 0..7 {
            let d = dir(PI + n as f32 / 6.0 * PI);
            i.leaf(if n % 2 == 0 { h(0xf7a9c4) } else { h(0xfcd6e2) }, (-0.1, -0.05), (-0.1 + d.x * 0.66, -0.05 + d.y * 0.72), 0.15);
        }
        i.dot(h(0xffd25a), -0.1, -0.12, 0.13);
        p.stroke(pen);
    }
}
