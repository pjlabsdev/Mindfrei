//! Bilder der Mitte für Singen, Tanzen, Computer, Film und Theater.

use super::*;

impl Scene<'_> {
    pub(super) fn stage(&self, pen: &mut dyn Pen, o: World, p: &Plate) {
        match o {
            World::Computer => return self.monitor(pen, p),
            World::Movie => return self.clapper(pen, p),
            World::Theater => return self.curtain(pen, p),
            _ => {}
        }
        let f = p.fill.unwrap_or(self.theme.background);
        let (c, r) = (p.r.center(), p.r.width().min(p.r.height()) / 2.0);
        let half = (self.root_half() / r).min(0.6);
        let i = &mut Ink { pen, c, r };
        if o == World::Singing {
            // Mikrofon von vorn: Gitter oben und unten, dazwischen das Band mit dem Text
            let (chrome, dark, gold) = (h(0xd5d3dc), h(0x54415a), h(0xe3a93f));
            i.bar(dark, (-0.09, 1.0), (0.09, 1.56), 0.02);
            i.bar(gold, (-0.17, 1.08), (0.17, 1.18), 0.03);
            i.soft(dark, 0.06, &[(-0.42, 1.52), (0.42, 1.52), (0.52, 1.66), (-0.52, 1.66)]);
            i.arc(dark, 0.07, 0.0, 0.0, 1.07, (-8.0, 188.0));
            i.dot(dark, 0.0, 0.0, 1.0);
            i.dot(chrome, 0.0, 0.0, 0.965);
            // Gitter aus schrägen Drähten
            for n in -8..=8 {
                let t = n as f32 * 0.115;
                let e = (0.92 - t * t).max(0.0).sqrt();
                for s in [-1.0, 1.0] {
                    let at = |a: f32, b: f32| ((a + b * s) * std::f32::consts::FRAC_1_SQRT_2, (a * s - b) * std::f32::consts::FRAC_1_SQRT_2);
                    i.line(h(0xa79fb2), 0.013, &[at(t, -e), at(t, e)]);
                }
            }
            let y = (half + 0.2).clamp(0.4, 0.7);
            let e = |y: f32| (1.0 - y * y).max(0.0).sqrt();
            let strip = |i: &mut Ink, col: Color32, y: f32| {
                let v: Vec<(f32, f32)> = (0..=20).map(|n| -y + 2.0 * y * n as f32 / 20.0).map(|t| (e(t), t)).chain((0..=20).rev().map(|n| -y + 2.0 * y * n as f32 / 20.0).map(|t| (-e(t), t))).collect();
                i.poly(col, &v);
            };
            strip(i, dark, y + 0.075);
            strip(i, gold, y + 0.055);
            strip(i, f, y);
            i.arc(Color32::from_white_alpha(200), 0.045, 0.0, 0.0, 0.86, (228.0, 252.0));
        } else {
            // Rock von oben: drei Lagen Rüschen, dazwischen Spitze
            for (k, n, col, turn) in [(1.26, 17, h(0x7f1220), 0.0), (1.21, 17, h(0xc62f3d), 0.06), (1.11, 15, h(0xf6c1b4), 0.12), (1.075, 15, h(0xa81a2a), 0.12), (0.99, 13, h(0xe0533f), 0.2)] {
                let v: Vec<(f32, f32)> = (0..n * 10).map(|m| m as f32 / (n * 10) as f32).map(|t| dir(t * TAU + turn) * (k - 0.09 * (1.0 - (t * n as f32 * PI).sin().abs()))).map(|d| (d.x, d.y)).collect();
                i.poly(col, &v);
                for m in 0..n {
                    let (a, b) = (dir(m as f32 / n as f32 * TAU + turn), dir(m as f32 / n as f32 * TAU + turn - 0.12));
                    i.curve(mix(col, Color32::BLACK, 0.2), 0.013, [(b.x * 0.9, b.y * 0.9), (b.x * (k - 0.2), b.y * (k - 0.2)), (a.x * (k - 0.2), a.y * (k - 0.2)), (a.x * (k - 0.1), a.y * (k - 0.1))]);
                }
            }
            i.dot(mix(f, Color32::BLACK, 0.22), 0.0, 0.0, 0.9);
            i.dot(f, 0.0, 0.0, 0.87);
            let y = (half + 0.26).max(0.5);
            if y < 0.66 {
                for s in [-1.0, 1.0] {
                    for (x, k) in [(0.0, 0.09), (-0.22, 0.055), (0.22, 0.055)] {
                        super::super::ideas::feast_things::rose_at(i, x, s * y - (x * x) * s, k, h(0xf7b7a8));
                    }
                }
            }
        }
        p.stroke(pen);
    }

    /// Bildschirm auf dem Schreibtisch; der Text steht im Fenster.
    fn monitor(&self, pen: &mut dyn Pen, p: &Plate) {
        let (z, r) = (self.z, p.r);
        let f = p.fill.unwrap_or(self.theme.background);
        let (case, dark) = (h(0xd3dbe4), h(0x3a4a5a));
        let m = r.center().x;
        // Fuß und Tastatur
        let foot = r.bottom() + 13.0 * z;
        pen.fill_shape(&[pos2(m - 15.0 * z, foot - 2.0 * z), pos2(m + 15.0 * z, foot - 2.0 * z), pos2(m + 21.0 * z, foot + 22.0 * z), pos2(m - 21.0 * z, foot + 22.0 * z)], h(0xaab7c4));
        pen.rect(Rect::from_min_max(pos2(m - 46.0 * z, foot + 19.0 * z), pos2(m + 46.0 * z, foot + 26.0 * z)), 3.0 * z, h(0x8d9cab), None);
        let w = (r.width() * 0.36).clamp(62.0 * z, 120.0 * z);
        let keys = Rect::from_min_max(pos2(m - w, foot + 32.0 * z), pos2(m + w, foot + 58.0 * z));
        pen.rect(keys, 4.0 * z, case, Some((1.2 * z, h(0x8d9cab))));
        let n = 13;
        let kw = (keys.width() - 8.0 * z) / n as f32;
        for row in 0..3 {
            for c in 0..n {
                let y = keys.top() + (3.6 + 6.6 * row as f32) * z;
                if row == 2 && (3..=9).contains(&c) {
                    continue;
                }
                let a = pos2(keys.left() + 4.0 * z + kw * c as f32 + 0.6 * z, y);
                pen.rect(Rect::from_min_size(a, vec2(kw - 1.2 * z, 5.2 * z)), 1.2 * z, if (row, c) == (0, 0) { h(0xf0785a) } else { Color32::WHITE }, None);
            }
        }
        let y = keys.top() + 16.8 * z;
        pen.rect(Rect::from_min_max(pos2(keys.left() + 4.0 * z + kw * 3.0, y), pos2(keys.left() + 4.0 * z + kw * 10.0 - 1.2 * z, y + 5.2 * z)), 1.2 * z, Color32::WHITE, None);
        // Gehäuse und Schirm
        pen.rect(r.expand(14.0 * z), 11.0 * z, dark, None);
        pen.rect(r.expand(12.4 * z), 10.0 * z, case, None);
        pen.rect(r.expand(5.0 * z), 5.0 * z, f, None);
        let bar = Rect::from_min_max(r.min - vec2(5.0, 5.0) * z, pos2(r.right() + 5.0 * z, r.top() + 6.0 * z));
        pen.rect(bar, 4.0 * z, mix(f, Color32::WHITE, 0.18), None);
        for (k, c) in [h(0xff6b5e), h(0xffc94a), h(0x5fd07a)].into_iter().enumerate() {
            pen.circle(pos2(bar.left() + (8.0 + 8.0 * k as f32) * z, bar.center().y), 2.4 * z, c, None);
        }
        // Eingabemarke unten links
        let q = r.left_bottom() + vec2(6.0, -4.0) * z;
        pen.polyline(&[q + vec2(0.0, -6.0) * z, q + vec2(4.0, -3.0) * z, q], 1.6 * z, h(0x5fd07a), false);
        pen.polyline(&[q + vec2(7.0, 0.5) * z, q + vec2(13.0, 0.5) * z], 1.6 * z, h(0x5fd07a), false);
        pen.circle(pos2(r.right() + 4.0 * z, r.bottom() + 9.0 * z), 1.5 * z, h(0x4fae78), None);
        p.stroke(pen);
    }

    /// Filmklappe: aufgeklappter Balken mit Streifen, Tafel mit Feldern.
    fn clapper(&self, pen: &mut dyn Pen, p: &Plate) {
        let (z, r) = (self.z, p.r);
        let f = p.fill.unwrap_or(self.theme.background);
        let q = r.expand(9.0 * z);
        let thick = 17.0 * z;
        let (black, white) = (h(0x17131a), h(0xfbf3e4));
        let bar = |pen: &mut dyn Pen, o: Pos2, d: egui::Vec2, lean: f32| {
            let n = normal(d) * thick;
            let len = q.width();
            pen.polygon(&[o - n, o + d * len - n, o + d * len, o], white);
            let count = (len / (34.0 * z)).round().max(3.0);
            let step = len / count;
            for k in 0..count as i32 {
                let a = step * k as f32;
                let at = |t: f32, up: f32| o + d * t.clamp(0.0, len) - n * up;
                let s = lean * thick * 0.8;
                pen.fill_shape(&[at(a + s.max(0.0), 1.0), at(a + step * 0.5 + s.max(0.0), 1.0), at(a + step * 0.5 - s.min(0.0), 0.0), at(a - s.min(0.0), 0.0)], black);
            }
        };
        // Winkel so, dass der Balken bei breiten Titeln nicht zu hoch ragt
        let rise = (26.0 * z / q.width()).atan().min(0.2);
        let hinge = q.left_top() - vec2(0.0, thick);
        bar(pen, hinge, dir(-rise), 1.0);
        bar(pen, q.left_top(), vec2(1.0, 0.0), -1.0);
        pen.rect(Rect::from_min_max(q.min - vec2(0.0, 1.0) * z, q.max), 5.0 * z, black, None);
        pen.rect(q.shrink(2.4 * z), 3.6 * z, f, None);
        pen.circle(q.left_top() + vec2(8.0 * z, -thick), 5.0 * z, h(0xd9a441), Some((1.4 * z, black)));
        // Felder über und unter dem Text
        let line = mix(f, Color32::WHITE, 0.3);
        for y in [r.top() - 1.0 * z, r.bottom() + 1.0 * z] {
            pen.polyline(&[pos2(q.left() + 6.0 * z, y), pos2(q.right() - 6.0 * z, y)], 1.0 * z, line, false);
        }
        p.stroke(pen);
    }

    /// Bühne: Samtvorhang an beiden Seiten, Schabracke mit Fransen, Bretter und Rampenlichter.
    fn curtain(&self, pen: &mut dyn Pen, p: &Plate) {
        let (z, r) = (self.z, p.r);
        let f = p.fill.unwrap_or(self.theme.background);
        let (gold, wood) = (h(0xe0b352), h(0x8a5230));
        let reds = [h(0xa81c2e), h(0xc8283c), h(0x8a1424)];
        let (side, top) = (42.0 * z, r.top() - 30.0 * z);
        let floor = r.bottom() + 8.0 * z;
        let frame = Rect::from_min_max(pos2(r.left() - side - 8.0 * z, top - 14.0 * z), pos2(r.right() + side + 8.0 * z, floor + 22.0 * z));
        pen.rect(frame, 7.0 * z, mix(gold, Color32::BLACK, 0.32), None);
        pen.rect(frame.shrink(2.0 * z), 6.0 * z, gold, None);
        pen.rect(frame.shrink(6.0 * z), 3.0 * z, mix(f, h(0xe0a050), 0.35), None);
        // Lichtkegel auf der Rückwand
        pen.rect(r.expand2(vec2(6.0, 4.0) * z), 14.0 * z, f, None);
        pen.fill_shape(&[pos2(frame.left() + 6.0 * z, floor + 16.0 * z), pos2(r.left() + 4.0 * z, floor - 2.0 * z), pos2(r.right() - 4.0 * z, floor - 2.0 * z), pos2(frame.right() - 6.0 * z, floor + 16.0 * z)], wood);
        for n in 0..9 {
            let t = n as f32 / 8.0;
            pen.polyline(&[pos2(r.left() + 4.0 * z + (r.width() - 8.0 * z) * t, floor - 2.0 * z), pos2(frame.left() + 6.0 * z + (frame.width() - 12.0 * z) * t, floor + 16.0 * z)], 1.0 * z, mix(wood, Color32::BLACK, 0.25), false);
        }
        // Falten, unten zur Seite gerafft
        for s in [-1.0f32, 1.0] {
            let edge = if s < 0.0 { frame.left() + 6.0 * z } else { frame.right() - 6.0 * z };
            let (y0, y1) = (top - 6.0 * z, floor + 14.0 * z);
            let tie = y0 + (y1 - y0) * 0.66;
            let wide = |y: f32| {
                let t = ((y - y0) / (tie - y0)).max(0.0);
                if y < tie { side * (1.12 - 0.62 * t * t) } else { side * (0.5 + 0.34 * (y - tie) / (y1 - tie)) }
            };
            let n = 6;
            for k in 0..n {
                let (a, b) = (k as f32 / n as f32, (k + 1) as f32 / n as f32);
                let at = |t: f32, y: f32| pos2(edge - s * wide(y) * t, y);
                let rows: Vec<f32> = (0..=16).map(|m| y0 + (y1 - y0) * m as f32 / 16.0).collect();
                let v: Vec<Pos2> = rows.iter().map(|y| at(a, *y)).chain(rows.iter().rev().map(|y| at(b, *y))).collect();
                pen.fill_shape(&v, reds[k % 3]);
            }
            let w = wide(tie);
            pen.polyline(&bezier_points([pos2(edge, tie - 3.0 * z), pos2(edge - s * w * 0.4, tie + 4.0 * z), pos2(edge - s * w * 0.8, tie + 3.0 * z), pos2(edge - s * w * 1.02, tie - 1.0 * z)], 10), 4.0 * z, gold, false);
        }
        // Schabracke in Bögen
        let (a, b) = (frame.left() + 6.0 * z, frame.right() - 6.0 * z);
        let n = ((b - a) / (44.0 * z)).round().max(3.0) as i32;
        let w = (b - a) / n as f32;
        for k in 0..n {
            let x = a + w * k as f32;
            let y = top - 8.0 * z;
            let bow = |d: f32| bezier_points([pos2(x, y + 9.0 * z), pos2(x + w * 0.2, y + (24.0 + d) * z), pos2(x + w * 0.8, y + (24.0 + d) * z), pos2(x + w, y + 9.0 * z)], 14);
            let mut v = bow(4.0);
            v.extend([pos2(x + w, y), pos2(x, y)]);
            pen.fill_shape(&v, gold);
            let mut v = bow(0.0);
            v.extend([pos2(x + w, y), pos2(x, y)]);
            pen.fill_shape(&v, if k % 2 == 0 { reds[1] } else { reds[0] });
        }
        // Rampenlichter
        let n = ((b - a) / (36.0 * z)).round().max(3.0) as i32;
        for k in 0..n {
            let q = pos2(a + (b - a) * (k as f32 + 0.5) / n as f32, floor + 17.0 * z);
            pen.circle(q, 6.0 * z, h(0xffe08a).gamma_multiply(0.3), None);
            pen.circle(q, 2.8 * z, h(0xfff3c4), None);
        }
        p.stroke(pen);
    }
}
