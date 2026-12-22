//! Hintergründe der eigenen Designs: Himmel, Meer, Landkarte, Pflanzen, Kork, Pixelwolken.

use super::*;

impl Scene<'_> {
    /// Nachthimmel mit Sternen und blassen Sternbildern.
    pub(super) fn bg_stars(&self, pen: &mut dyn Pen, area: Rect) {
        self.sky(pen, area, self.theme.background, self.tone(Color32::from_rgb(0x6a, 0x3f, 0x9e), 0.42));
        let (s, cells) = self.cells(area, 58.0, 1100.0);
        for c in &cells {
            let q = c.p + vec2(c.seed.f(1), c.seed.f(2)) * s;
            let bright = c.seed.f(3);
            let col = mix(Color32::WHITE, self.accent((c.seed.f(4) * 6.0) as usize), 0.45).gamma_multiply(0.25 + 0.55 * bright);
            if bright > 0.94 {
                sparkle(pen, q, s * 0.13, col);
            } else {
                pen.circle(q, s * (0.008 + 0.018 * bright), col, None);
            }
        }
        let (s, cells) = self.cells(area, 420.0, 90.0);
        let faint = Color32::from_white_alpha(46);
        for c in cells.iter().filter(|c| c.seed.f(0) < 0.6) {
            let pts: Vec<Pos2> = (0..5).map(|k| c.p + vec2(0.12 + 0.17 * k as f32, 0.15 + 0.6 * c.seed.f(10 + k)) * s).collect();
            pen.polyline(&pts, 0.9, faint, false);
            for p in &pts {
                pen.circle(*p, s * 0.006, Color32::from_white_alpha(120), None);
            }
        }
    }

    /// Unterwasser: Licht von oben, Luftblasen und kleine Fische.
    pub(super) fn bg_sea(&self, pen: &mut dyn Pen, area: Rect) {
        self.sky(pen, area, self.theme.background, self.tone(Color32::from_rgb(0x02, 0x12, 0x2e), 0.86));
        // Lichtstrahlen, nach unten auslaufend
        let (w, h) = (area.width(), area.height());
        let slices = 12;
        for (x, half, a) in [(0.16, 0.05, 17.0f32), (0.38, 0.08, 13.0), (0.63, 0.045, 17.0), (0.84, 0.07, 12.0)] {
            let edge = |t: f32, side: f32| pos2(area.left() + w * (x + 0.09 * t + side * half * (0.4 + 0.6 * t)), area.top() + h * 0.9 * t);
            for k in 0..slices {
                let (t0, t1) = (k as f32 / slices as f32, (k + 1) as f32 / slices as f32);
                pen.polygon(&[edge(t0, -1.0), edge(t0, 1.0), edge(t1, 1.0), edge(t1, -1.0)], Color32::from_white_alpha((a * (1.0 - t0)) as u8));
            }
        }
        let (s, cells) = self.cells(area, 120.0, 420.0);
        let rim = Color32::from_white_alpha(70);
        for c in &cells {
            let q = c.p + vec2(c.seed.f(1), c.seed.f(2)) * s;
            for k in 0..(c.seed.f(0) * 4.0) as u32 {
                let r = s * (0.02 + 0.045 * c.seed.f(4 + k));
                let p = q + vec2((c.seed.f(8 + k) - 0.5) * 0.25, -0.17 * k as f32) * s;
                pen.circle(p, r, Color32::from_white_alpha(14), Some((0.9, rim)));
                pen.circle(p - vec2(r, r) * 0.35, r * 0.2, Color32::from_white_alpha(130), None);
            }
        }
        let (s, cells) = self.cells(area, 330.0, 120.0);
        for c in cells.iter().filter(|c| c.seed.f(0) < 0.5) {
            let col = self.accent((c.seed.f(3) * 5.0) as usize).gamma_multiply(0.34);
            let dir = if c.seed.f(4) < 0.5 { -1.0 } else { 1.0 };
            for k in 0..3 {
                let q = c.p + vec2(0.3 + 0.16 * k as f32 * dir, 0.4 + 0.12 * ((k * 2) % 3) as f32) * s;
                let l = s * 0.045;
                leaf(pen, q + vec2(l * dir, 0.0), q - vec2(l * dir, 0.0), l * 0.62, col);
                pen.polygon(&[q - vec2(l * 0.8 * dir, 0.0), q + vec2(-l * 1.5 * dir, -l * 0.5), q + vec2(-l * 1.5 * dir, l * 0.5)], col);
            }
        }
    }

    /// Höhenlinien einer sanften Hügellandschaft (Schnitt je Zelle in zwei Dreiecken).
    pub(super) fn bg_contours(&self, pen: &mut dyn Pen, area: Rect) {
        let (s, cells) = self.cells(area, 26.0, 2600.0);
        let o = self.s(0.0, 0.0);
        let k = s / self.z;
        let height = |ix: i32, iy: i32| {
            let (x, y) = (ix as f32 * k, iy as f32 * k);
            let a = (x * 0.0061 + (y * 0.0043).sin() * 1.4).sin() + (y * 0.0083 - (x * 0.0037).cos() * 1.1).cos();
            (a + 0.45 * (x * 0.013 + y * 0.009).sin()) * 3.2
        };
        let ink = Color32::from_rgb(0x9a, 0x6b, 0x36);
        let (thin, bold) = (self.tone(ink, 0.24), self.tone(ink, 0.42));
        let wood = self.tone(Color32::from_rgb(0x7f, 0xb0, 0x68), 0.24);
        let at = |ix: i32, iy: i32| o + vec2(ix as f32, iy as f32) * s;
        // Wald in den Senken: ganze Zellen je Zeile am Stück, am Rand der Höhenlinie nach geschnitten
        let tree = -3.0;
        let mut run: Option<Rect> = None;
        for c in &cells {
            let v = [(c.ix, c.iy), (c.ix + 1, c.iy), (c.ix + 1, c.iy + 1), (c.ix, c.iy + 1)].map(|(x, y)| (at(x, y), height(x, y)));
            let cell = Rect::from_min_max(v[0].0, v[2].0).expand(0.4);
            if v.iter().all(|q| q.1 < tree) {
                run = match run {
                    Some(r) if (r.top() - cell.top()).abs() < 0.5 && r.right() >= cell.left() => Some(r.union(cell)),
                    r => {
                        if let Some(r) = r {
                            pen.rect(r, 0.0, wood, None);
                        }
                        Some(cell)
                    }
                };
                continue;
            }
            for t in [[v[0], v[1], v[2]], [v[0], v[2], v[3]]] {
                let mut part = Vec::with_capacity(4);
                for i in 0..3 {
                    let (a, b) = (t[i], t[(i + 1) % 3]);
                    if a.1 < tree {
                        part.push(a.0);
                    }
                    if (a.1 < tree) != (b.1 < tree) {
                        part.push(a.0.lerp(b.0, (tree - a.1) / (b.1 - a.1)));
                    }
                }
                if part.len() > 2 {
                    pen.polygon(&part, wood);
                }
            }
        }
        if let Some(r) = run {
            pen.rect(r, 0.0, wood, None);
        }
        for c in &cells {
            let v = [(c.ix, c.iy), (c.ix + 1, c.iy), (c.ix + 1, c.iy + 1), (c.ix, c.iy + 1)].map(|(x, y)| (at(x, y), height(x, y)));
            for t in [[v[0], v[1], v[2]], [v[0], v[2], v[3]]] {
                let (lo, hi) = t.iter().fold((f32::INFINITY, f32::NEG_INFINITY), |(a, b), q| (a.min(q.1), b.max(q.1)));
                for level in lo.ceil() as i32..=hi.floor() as i32 {
                    let h = level as f32;
                    let cut: Vec<Pos2> = (0..3)
                        .filter_map(|i| {
                            let (a, b) = (t[i], t[(i + 1) % 3]);
                            ((a.1 < h) != (b.1 < h)).then(|| a.0.lerp(b.0, (h - a.1) / (b.1 - a.1)))
                        })
                        .collect();
                    if cut.len() == 2 {
                        let major = level % 4 == 0;
                        pen.polyline(&cut, if major { 1.5 } else { 0.9 }, if major { bold } else { thin }, false);
                    }
                }
            }
        }
    }

    /// Altes Papier mit gepressten Zweigen und Farnen.
    pub(super) fn bg_herbarium(&self, pen: &mut dyn Pen, area: Rect) {
        let (s, cells) = self.cells(area, 40.0, 1200.0);
        let speck = self.tone(Color32::from_rgb(0x8a, 0x6a, 0x3a), 0.2);
        for c in &cells {
            pen.circle(c.p + vec2(c.seed.f(1), c.seed.f(2)) * s, s * (0.008 + 0.018 * c.seed.f(3)), speck, None);
        }
        let (s, cells) = self.cells(area, 260.0, 160.0);
        for c in cells.iter().filter(|c| c.seed.f(0) < 0.72) {
            let col = self.tone(mix(Color32::from_rgb(0x6f, 0x8a, 0x4f), self.accent((c.seed.f(1) * 5.0) as usize), 0.35), 0.24);
            let root = c.p + vec2(0.25 + 0.5 * c.seed.f(2), 0.3 + 0.55 * c.seed.f(3)) * s;
            let lean = (c.seed.f(4) - 0.5) * 1.6;
            let tip = root + vec2(lean.sin(), -lean.cos()) * s * (0.32 + 0.2 * c.seed.f(5));
            let bow = normal(tip - root) * 0.18 * if c.seed.f(6) < 0.5 { 1.0 } else { -1.0 };
            let stem = bezier_points([root, root.lerp(tip, 0.35) + bow, root.lerp(tip, 0.7) + bow, tip], 16);
            pen.polyline(&stem, s * 0.007, col, false);
            let fern = c.seed.f(7) < 0.5;
            let at = along(&stem, s * if fern { 0.026 } else { 0.05 });
            let n = at.len() as f32;
            for (k, (p, d)) in at.iter().enumerate().skip(2) {
                let size = s * if fern { 0.11 * (1.0 - k as f32 / n) + 0.012 } else { 0.07 };
                for side in [1.0, -1.0] {
                    if fern || k % 2 == usize::from(side > 0.0) {
                        leaf(pen, *p, *p + (*d * 0.55 + normal(*d) * side) * size, size * if fern { 0.13 } else { 0.24 }, col);
                    }
                }
            }
            if !fern {
                leaf(pen, tip, tip + (tip - root).normalized() * s * 0.08, s * 0.018, col);
            }
        }
    }

    /// Korkkrümel.
    pub(super) fn bg_cork(&self, pen: &mut dyn Pen, area: Rect) {
        let (s, cells) = self.cells(area, 26.0, 2200.0);
        let tones = [self.tone(Color32::from_rgb(0x7a, 0x4a, 0x22), 0.3), self.tone(Color32::from_rgb(0xff, 0xf0, 0xd0), 0.4), self.tone(Color32::from_rgb(0x9a, 0x62, 0x30), 0.22)];
        for c in &cells {
            for k in 0..3u32 {
                let q = c.p + vec2(c.seed.f(k), c.seed.f(k + 5)) * s;
                let (a, r) = (c.seed.f(k + 10) * std::f32::consts::TAU, s * (0.03 + 0.07 * c.seed.f(k + 15)));
                let d = vec2(a.cos(), a.sin()) * r;
                pen.polygon(&[q + d, q + normal(d) * 0.6, q - d * 0.8, q - normal(d) * 0.5], tones[k as usize]);
            }
        }
    }

    /// Himmel mit Pixelwolken und Münzen.
    pub(super) fn bg_pixel(&self, pen: &mut dyn Pen, area: Rect) {
        const CLOUD: [&str; 6] = ["....####....", "..########..", ".##########.", "############", "############", ".##########."];
        const COIN: [&str; 6] = [".####.", "##..##", "#.##.#", "#.##.#", "##..##", ".####."];
        let (s, cells) = self.cells(area, 270.0, 160.0);
        let px = s / 34.0;
        let mut sprite = |rows: &[&str], at: Pos2, px: f32, c: Color32| {
            for (y, row) in rows.iter().enumerate() {
                // zusammenhängende Pixel einer Zeile als ein Rechteck
                let b = row.as_bytes();
                let mut x = 0;
                while x < b.len() {
                    let n = b[x..].iter().take_while(|v| **v == b'#').count();
                    if n > 0 {
                        pen.rect(Rect::from_min_size(at + vec2(x as f32, y as f32) * px, vec2(n as f32 * px, px + 0.4)), 0.0, c, None);
                    }
                    x += n.max(1);
                }
            }
        };
        let gold = self.tone(Color32::from_rgb(0xf0, 0xa8, 0x10), 0.55);
        for c in &cells {
            let q = c.p + vec2(c.seed.f(1) * 0.55, c.seed.f(2) * 0.7) * s;
            let q = c.p + ((q - c.p) / px).round() * px;
            if c.seed.f(0) < 0.62 {
                sprite(&CLOUD, q + vec2(0.0, px), px, self.tone(Color32::from_rgb(0x5a, 0xa8, 0xd8), 0.4));
                sprite(&CLOUD, q, px, self.tone(Color32::WHITE, 0.82));
            } else if c.seed.f(0) > 0.78 {
                sprite(&COIN, q, px * 0.8, gold);
            }
        }
    }
}
