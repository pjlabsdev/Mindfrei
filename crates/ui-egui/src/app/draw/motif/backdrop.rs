//! Hintergründe der eigenen Designs (technische und gedruckte Motive); Landschaften in `scenery`.

use super::*;

impl Scene<'_> {
    pub(in super::super) fn motif_backdrop(&self, pen: &mut dyn Pen, m: Motif, area: Rect) {
        match m {
            Motif::Metro => self.bg_metro(pen, area),
            Motif::Stars => self.bg_stars(pen, area),
            Motif::Drafting => self.bg_drafting(pen, area),
            Motif::Circuit => self.bg_circuit(pen, area),
            Motif::Herbarium => self.bg_herbarium(pen, area),
            Motif::Riso => self.bg_riso(pen, area),
            Motif::Kintsugi => self.bg_kintsugi(pen, area),
            Motif::Folded => self.bg_folded(pen, area),
            Motif::Neon => self.bg_bricks(pen, area),
            Motif::Contours => self.bg_contours(pen, area),
            Motif::Stitched => self.bg_fabric(pen, area),
            Motif::Glass => self.bg_glass(pen, area),
            Motif::DeepSea => self.bg_sea(pen, area),
            Motif::Pinboard => self.bg_cork(pen, area),
            Motif::Pixel => self.bg_pixel(pen, area),
            Motif::Office(o) => self.office_backdrop(pen, o, area),
            Motif::Plan(o) => self.plan_backdrop(pen, o, area),
            Motif::Food(o) => self.food_backdrop(pen, o, area),
            Motif::Animals(o) => self.animal_backdrop(pen, o, area),
            Motif::Snack(o) => self.snack_backdrop(pen, o, area),
            Motif::Season(o) => self.season_backdrop(pen, o, area),
            Motif::Idea(o) => self.idea_backdrop(pen, o, area),
            Motif::World(o) => self.world_backdrop(pen, o, area),
            Motif::School(o) => self.school_backdrop(pen, o, area),
        }
    }

    /// Hintergrundfarbe, um `f` zu einer Farbe hin verschoben.
    pub(super) fn tone(&self, c: Color32, f: f32) -> Color32 {
        mix(self.theme.background, c, f)
    }

    /// Akzent Nr. `k` des Farbschemas.
    pub(super) fn accent(&self, k: usize) -> Color32 {
        self.theme.branches[k % self.theme.branches.len().max(1)]
    }

    /// Senkrechter Verlauf über die Fläche.
    pub(super) fn sky(&self, pen: &mut dyn Pen, area: Rect, top: Color32, bottom: Color32) {
        let n = 40;
        for k in 0..n {
            let y = area.top() + area.height() * k as f32 / n as f32;
            let band = Rect::from_min_max(pos2(area.left(), y), pos2(area.right(), (y + area.height() / n as f32 + 1.0).min(area.bottom())));
            pen.rect(band, 0.0, mix(top, bottom, k as f32 / (n - 1) as f32), None);
        }
    }

    /// Fluss, Parks und ein feines Planquadrat.
    fn bg_metro(&self, pen: &mut dyn Pen, area: Rect) {
        let z = self.z;
        let (s, cells) = self.cells(area, 420.0, 200.0);
        for c in &cells {
            let q = c.p + vec2(c.seed.f(1), c.seed.f(2)) * s * 0.4;
            let (w, h, k) = (s * (0.24 + 0.2 * c.seed.f(3)), s * (0.16 + 0.14 * c.seed.f(4)), s * 0.05);
            if c.seed.f(0) < 0.55 {
                let pts = [q + vec2(k, 0.0), q + vec2(w - k, 0.0), q + vec2(w, k), q + vec2(w, h - k), q + vec2(w - k, h), q + vec2(k, h), q + vec2(0.0, h - k), q + vec2(0.0, k)];
                pen.polygon(&pts, self.tone(Color32::from_rgb(0x7f, 0xc4, 0x7a), 0.2));
            }
        }
        // Fluss im Zickzack mit 45°, alle 900 Einheiten wiederholt
        let river = self.tone(Color32::from_rgb(0x4a, 0xa3, 0xdf), 0.26);
        let period = 900.0 * z * (s / (420.0 * z));
        let o = self.s(0.0, 0.0);
        let mut y = o.y + 250.0 * z + ((area.top() - o.y) / period).floor() * period;
        while y < area.bottom() + period * 0.3 {
            let mut x = o.x + ((area.left() - o.x) / period).floor() * period - period;
            let mut pts = Vec::new();
            while x < area.right() + period {
                pts.extend([(0.0, 0.0), (0.3, 0.0), (0.42, -0.12), (0.72, -0.12), (0.84, 0.0)].map(|(a, b)| pos2(x + a * period, y + b * period)));
                x += period;
            }
            pen.polyline(&round_corners(&pts, 60.0 * z), 0.045 * period, river, false);
            y += period;
        }
    }

    /// Millimeterpapier und Passmarken.
    fn bg_drafting(&self, pen: &mut dyn Pen, area: Rect) {
        let (fine, strong) = (self.tone(Color32::WHITE, 0.07), self.tone(Color32::WHITE, 0.17));
        let (s, cells) = self.cells(area, 100.0, 900.0);
        let (Some(a), Some(b)) = (cells.first(), cells.last()) else { return };
        for k in 0..=(b.ix - a.ix + 1) * 5 {
            let x = a.p.x + k as f32 * s / 5.0;
            pen.polyline(&[pos2(x, area.top()), pos2(x, area.bottom())], 0.8, if k % 5 == 0 { strong } else { fine }, false);
        }
        for k in 0..=(b.iy - a.iy + 1) * 5 {
            let y = a.p.y + k as f32 * s / 5.0;
            pen.polyline(&[pos2(area.left(), y), pos2(area.right(), y)], 0.8, if k % 5 == 0 { strong } else { fine }, false);
        }
        let mark = self.tone(Color32::WHITE, 0.32);
        for c in cells.iter().filter(|c| c.ix.rem_euclid(4) == 0 && c.iy.rem_euclid(3) == 0) {
            let r = s * 0.07;
            pen.circle(c.p, r, Color32::TRANSPARENT, Some((0.9, mark)));
            pen.polyline(&[c.p - vec2(r * 1.8, 0.0), c.p + vec2(r * 1.8, 0.0)], 0.9, mark, false);
            pen.polyline(&[c.p - vec2(0.0, r * 1.8), c.p + vec2(0.0, r * 1.8)], 0.9, mark, false);
        }
    }

    /// Leiterbahnen im Lötstopplack.
    fn bg_circuit(&self, pen: &mut dyn Pen, area: Rect) {
        let (trace, pad) = (self.tone(Color32::from_rgb(0x4f, 0xb0, 0x86), 0.2), self.tone(Color32::from_rgb(0xe0, 0xc0, 0x70), 0.24));
        let (s, cells) = self.cells(area, 110.0, 420.0);
        let w = s * 0.018;
        for c in &cells {
            let n = 1 + (c.seed.f(0) * 3.0) as usize;
            let len = 0.35 + 0.5 * c.seed.f(1);
            let up = if c.seed.f(2) < 0.5 { -1.0 } else { 1.0 };
            for k in 0..n {
                let a = c.p + vec2(0.1, 0.3 + 0.13 * k as f32) * s;
                let b = a + vec2(len, 0.0) * s;
                let e = b + vec2(0.18, 0.18 * up) * s;
                pen.polyline(&[a, b, e], w, trace, false);
                pen.circle(a, w * 1.9, self.theme.background, Some((w, pad)));
                pen.circle(e, w * 1.9, self.theme.background, Some((w, pad)));
            }
        }
    }

    /// Rasterpunkte, deren Größe in weiten Wellen wechselt.
    fn bg_riso(&self, pen: &mut dyn Pen, area: Rect) {
        let z = self.z;
        let (s, cells) = self.cells(area, 15.0, 5200.0);
        let (a, b) = (self.tone(self.accent(1), 0.42), self.tone(self.accent(0), 0.34));
        for c in &cells {
            let q = c.p + vec2(if c.iy % 2 == 0 { 0.0 } else { s / 2.0 }, 0.0);
            let (x, y) = ((q.x - self.origin.x) / z, (q.y - self.origin.y) / z);
            let f = (x * 0.0052 + (y * 0.006).sin() * 1.3).sin() * (y * 0.0068 - x * 0.0018).cos();
            let r = (f.abs() - 0.45) * s * 0.72;
            if r > 0.25 {
                pen.circle(q, r, if f > 0.0 { a } else { b }, None);
            }
        }
    }

    /// Goldadern in dunkler Glasur.
    fn bg_kintsugi(&self, pen: &mut dyn Pen, area: Rect) {
        let (s, cells) = self.cells(area, 300.0, 160.0);
        let (gold, glaze) = (self.tone(self.accent(0), 0.34), self.tone(Color32::WHITE, 0.035));
        // Sprünge laufen von Zellenecke zu Zellenecke und treffen sich deshalb
        let knot = |ix: i32, iy: i32, p: Pos2| {
            let h = Seed::at(ix, iy);
            p + vec2(h.f(5) - 0.5, h.f(6) - 0.5) * s * 0.7
        };
        for c in &cells {
            let a = knot(c.ix, c.iy, c.p);
            let right = knot(c.ix + 1, c.iy, c.p + vec2(s, 0.0));
            let down = knot(c.ix, c.iy + 1, c.p + vec2(0.0, s));
            pen.polygon(&[a, right, down], if c.seed.f(9) < 0.5 { glaze } else { self.theme.background });
            for (k, b) in [(0u32, right), (1, down)] {
                if c.seed.f(k) < 0.52 {
                    pen.polyline(&crack(a, b, c.seed.0 ^ k, 0.07), 1.3 * self.z.sqrt(), gold, false);
                }
            }
        }
    }

    /// Gefaltete Facetten in zarten Tönen.
    fn bg_folded(&self, pen: &mut dyn Pen, area: Rect) {
        let (s, cells) = self.cells(area, 130.0, 500.0);
        for c in &cells {
            let (a, b, d, e) = (c.p, c.p + vec2(s, 0.0), c.p + vec2(0.0, s), c.p + vec2(s, s));
            let m = c.p + vec2(0.3 + 0.4 * c.seed.f(7), 0.3 + 0.4 * c.seed.f(8)) * s;
            for (k, t) in [[a, b, m], [b, e, m], [e, d, m], [d, a, m]].iter().enumerate() {
                // Licht von links oben
                let light = [0.55, 0.16, 0.0, 0.32][k] + 0.12 * c.seed.f(k as u32);
                pen.polygon(t, mix(self.tone(Color32::BLACK, 0.055), self.tone(Color32::WHITE, 0.75), light));
            }
        }
    }

    /// Ziegelwand im Halbdunkel.
    fn bg_bricks(&self, pen: &mut dyn Pen, area: Rect) {
        let (s, cells) = self.cells(area, 64.0, 1500.0);
        let h = s / 2.0;
        for c in &cells {
            for row in 0..2 {
                let k = row as u32;
                let off = if row == 0 { 0.0 } else { -s / 2.0 };
                let g = s * 0.035;
                let r = Rect::from_min_size(c.p + vec2(off + g, row as f32 * h + g), vec2(s - 2.0 * g, h - 2.0 * g));
                pen.rect(r, 1.5 * self.z, self.tone(Color32::from_rgb(0xa8, 0x5c, 0x86), 0.07 + 0.09 * c.seed.f(k)), None);
            }
        }
    }

    /// Leinen mit gestickten Blümchen.
    fn bg_fabric(&self, pen: &mut dyn Pen, area: Rect) {
        let (s, cells) = self.cells(area, 60.0, 1000.0);
        let (Some(a), Some(b)) = (cells.first(), cells.last()) else { return };
        let (warp, weft) = (self.tone(Color32::from_rgb(0x8a, 0x6d, 0x4a), 0.13), self.tone(Color32::WHITE, 0.45));
        let n = 10;
        for k in 0..=(b.ix - a.ix + 1) * n {
            let x = a.p.x + k as f32 * s / n as f32;
            pen.polyline(&[pos2(x, area.top()), pos2(x, area.bottom())], 1.0, warp, false);
        }
        for k in 0..=(b.iy - a.iy + 1) * n {
            let y = a.p.y + k as f32 * s / n as f32;
            pen.polyline(&[pos2(area.left(), y), pos2(area.right(), y)], 1.0, weft, false);
        }
        for c in cells.iter().filter(|c| c.seed.f(0) < 0.09) {
            let m = c.p + vec2(0.5, 0.5) * s;
            let col = self.tone(self.accent((c.seed.f(1) * 6.0) as usize), 0.5);
            for k in 0..6 {
                let t = k as f32 / 6.0 * std::f32::consts::TAU + c.seed.f(2);
                let d = vec2(t.cos(), t.sin());
                leaf(pen, m + d * s * 0.05, m + d * s * 0.24, s * 0.06, col);
            }
            pen.circle(m, s * 0.04, self.tone(Color32::from_rgb(0xd9, 0xa4, 0x2b), 0.8), None);
        }
    }

    /// Blasse Glasscheiben mit Bleistegen.
    fn bg_glass(&self, pen: &mut dyn Pen, area: Rect) {
        let (s, cells) = self.cells(area.expand(90.0 * self.z), 170.0, 320.0);
        let knot = |ix: i32, iy: i32, p: Pos2| {
            let h = Seed::at(ix, iy);
            p + vec2(h.f(5) - 0.5, h.f(6) - 0.5) * s * 0.55
        };
        let lead = self.tone(Color32::from_rgb(0x3a, 0x40, 0x4a), 0.26);
        for c in &cells {
            let a = knot(c.ix, c.iy, c.p);
            let b = knot(c.ix + 1, c.iy, c.p + vec2(s, 0.0));
            let d = knot(c.ix, c.iy + 1, c.p + vec2(0.0, s));
            let e = knot(c.ix + 1, c.iy + 1, c.p + vec2(s, s));
            let col = |k: u32| self.tone(self.accent((c.seed.f(k) * 7.0) as usize), 0.07 + 0.09 * c.seed.f(k + 3));
            // Diagonale abwechselnd: Dreiecke sind immer konvex
            let tris = if c.seed.f(0) < 0.5 { [[a, b, e], [a, e, d]] } else { [[a, b, d], [b, e, d]] };
            for (k, t) in tris.iter().enumerate() {
                pen.polygon(t, col(1 + k as u32));
            }
            let diag = if c.seed.f(0) < 0.5 { [a, e] } else { [b, d] };
            for l in [[a, b], [a, d], diag] {
                pen.polyline(&l, 2.2 * self.z.sqrt(), lead, false);
            }
        }
    }
}

/// Zackiger Sprung von `a` nach `b`.
pub(super) fn crack(a: Pos2, b: Pos2, seed: u32, amp: f32) -> Vec<Pos2> {
    let len = a.distance(b);
    let n = normal(b - a) * amp;
    let h = Seed(seed);
    let k = ((len / 22.0) as usize).clamp(4, 14);
    (0..=k)
        .map(|i| {
            let t = i as f32 / k as f32;
            let off = if i == 0 || i == k { 0.0 } else { (h.f(i as u32) - 0.5) * 2.0 };
            a.lerp(b, t) + n * off
        })
        .collect()
}
