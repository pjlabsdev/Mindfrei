//! Hintergründe der Business-Designs: bewusst blass, damit der Text im Vordergrund steht.

use super::*;

impl Scene<'_> {
    pub(in super::super) fn office_backdrop(&self, pen: &mut dyn Pen, o: Office, area: Rect) {
        match o {
            Office::Report => self.bg_report(pen, area),
            Office::Dashboard => self.bg_dashboard(pen, area),
            Office::Ticker => self.bg_candles(pen, area),
            Office::OrgChart => self.bg_dots(pen, area),
            Office::Skyline => self.bg_city(pen, area),
            Office::Folders => self.bg_cabinet(pen, area),
            Office::Milestones => self.bg_quarters(pen, area),
            Office::Ledger => self.bg_ledger(pen, area),
            Office::Marble => self.bg_marble(pen, area),
            Office::Pinstripe => self.bg_pinstripe(pen, area),
            Office::Trade => self.bg_globes(pen, area),
            Office::Swiss => self.bg_poster(pen, area),
        }
    }

    /// Gestapeltes Flächendiagramm am unteren Rand.
    fn bg_report(&self, pen: &mut dyn Pen, area: Rect) {
        let n = 48;
        for (k, base) in [0.34, 0.25, 0.17, 0.09].into_iter().enumerate() {
            let y = |i: usize| {
                let t = i as f32 / n as f32;
                let h = base * (0.62 + 0.55 * t) + 0.028 * ((t * 7.0 + k as f32 * 1.9).sin() + 0.6 * (t * 15.0 + k as f32).sin());
                pos2(area.left() + area.width() * t, area.bottom() - area.height() * h.max(0.01))
            };
            let c = self.tone(self.hue(1 + k % 4), 0.1 + 0.025 * k as f32);
            for i in 0..n {
                let (a, b) = (y(i), y(i + 1));
                pen.polygon(&[a, b + vec2(0.6, 0.0), pos2(b.x + 0.6, area.bottom()), pos2(a.x, area.bottom())], c);
            }
        }
    }

    /// Kacheln mit Balken, Kurven und Ringen.
    fn bg_dashboard(&self, pen: &mut dyn Pen, area: Rect) {
        let (s, cells) = self.cells(area, 230.0, 260.0);
        let tile = self.tone(Color32::WHITE, 0.55);
        for c in &cells {
            let r = Rect::from_min_size(c.p + vec2(0.04, 0.04) * s, vec2(0.92, 0.92) * s);
            pen.rect(r, 0.05 * s, tile, None);
            let q = r.shrink(0.16 * s);
            let col = self.tone(self.hue(1 + (c.seed.f(1) * 6.0) as usize), 0.1);
            match (c.seed.f(0) * 4.0) as u32 {
                0 => {
                    for k in 0..6 {
                        let h = q.height() * (0.25 + 0.7 * c.seed.f(10 + k));
                        let x = q.left() + q.width() * k as f32 / 6.0;
                        pen.rect(Rect::from_min_max(pos2(x, q.bottom() - h), pos2(x + q.width() * 0.11, q.bottom())), 0.01 * s, col, None);
                    }
                }
                1 => {
                    let pts: Vec<Pos2> = (0..8).map(|k| pos2(q.left() + q.width() * k as f32 / 7.0, q.bottom() - q.height() * (0.08 * k as f32 + 0.4 * c.seed.f(10 + k)))).collect();
                    pen.polyline(&pts, 0.014 * s, col, false);
                    for p in &pts {
                        pen.circle(*p, 0.016 * s, col, None);
                    }
                }
                2 => {
                    let share = 0.35 + 0.5 * c.seed.f(9);
                    let arc = |from: f32, to: f32| -> Vec<Pos2> {
                        (0..=28).map(|k| (from + (to - from) * k as f32 / 28.0 - 0.25) * std::f32::consts::TAU).map(|t| q.center() + vec2(t.cos(), t.sin()) * 0.22 * s).collect()
                    };
                    pen.polyline(&arc(0.0, 1.0), 0.07 * s, self.tone(Color32::BLACK, 0.03), false);
                    pen.polyline(&arc(0.0, share), 0.07 * s, col, false);
                }
                _ => {}
            }
        }
    }

    /// Kerzen eines Kursverlaufs auf einem feinen Raster.
    fn bg_candles(&self, pen: &mut dyn Pen, area: Rect) {
        let (s, cells) = self.cells(area.expand2(vec2(0.0, 120.0 * self.z)), 280.0, 130.0);
        let grid = self.tone(Color32::WHITE, 0.055);
        for c in &cells {
            pen.polyline(&[c.p, c.p + vec2(s, 0.0)], 0.8, grid, false);
            pen.polyline(&[c.p + vec2(0.0, s / 2.0), c.p + vec2(s, s / 2.0)], 0.8, grid, false);
            pen.polyline(&[c.p, c.p + vec2(0.0, s)], 0.8, grid, false);
            // nur jede zweite Zeile trägt einen Kurs
            if c.iy.rem_euclid(2) != 0 {
                continue;
            }
            let n = 14;
            let price = |i: f32| 0.5 + 0.2 * (i * 0.13 + c.iy as f32).sin() + 0.12 * (i * 0.37 + 2.0 * c.iy as f32).sin() + 0.06 * (i * 1.1).sin();
            for k in 0..n {
                let i = (c.ix * n + k) as f32;
                let (o, e) = (price(i), price(i + 1.0));
                let col = self.tone(self.hue(if e > o { 1 } else { 2 }), 0.2);
                let x = c.p.x + (k as f32 + 0.5) * s / n as f32;
                let y = |v: f32| c.p.y + s * (1.0 - v);
                let (hi, lo) = (o.max(e) + 0.02, o.min(e) - 0.02);
                pen.polyline(&[pos2(x, y(hi + 0.06 * c.seed.f(k as u32))), pos2(x, y(lo - 0.06 * c.seed.f(k as u32 + 20)))], 0.005 * s, col, false);
                pen.rect(Rect::from_min_max(pos2(x - 0.02 * s, y(hi)), pos2(x + 0.02 * s, y(lo))), 0.0, col, None);
            }
        }
    }

    /// Feines Punktraster.
    fn bg_dots(&self, pen: &mut dyn Pen, area: Rect) {
        let (s, cells) = self.cells(area, 22.0, 4200.0);
        let c = self.tone(self.hue(0), 0.24);
        for p in &cells {
            pen.circle(p.p, s * 0.045, c, None);
        }
    }

    /// Häuserzeilen am unteren Rand, hinten blasser.
    fn bg_city(&self, pen: &mut dyn Pen, area: Rect) {
        self.sky(pen, area, self.theme.background, self.tone(Color32::from_rgb(0xff, 0xdf, 0xc2), 0.75));
        let ink = Color32::from_rgb(0x4c, 0x6f, 0x92);
        for (row, (step, high, f)) in [(46.0, 0.42, 0.13), (58.0, 0.3, 0.22), (74.0, 0.17, 0.34)].into_iter().enumerate() {
            let s = (step * self.z).max(area.width() / 90.0);
            let col = self.tone(ink, f);
            let lit = mix(col, Color32::from_rgb(0xff, 0xf1, 0xc9), 0.6);
            let first = ((area.left() - self.origin.x) / s).floor() as i32;
            for k in 0..=(area.width() / s) as i32 + 1 {
                let h = Seed::at(first + k, 31 + row as i32);
                let x = self.origin.x + (first + k) as f32 * s;
                let top = area.bottom() - area.height() * high * (0.35 + 0.65 * h.f(0));
                let w = s * (0.8 + 0.2 * h.f(1));
                let (x0, x1) = (x.max(area.left()), (x + w).min(area.right()));
                if x1 <= x0 {
                    continue;
                }
                pen.rect(Rect::from_min_max(pos2(x0, top), pos2(x1, area.bottom())), 0.0, col, None);
                if x0 > x || x1 < x + w {
                    continue;
                }
                match (h.f(2) * 4.0) as u32 {
                    // Antenne, Pultdach, Staffelgeschoss
                    0 => pen.polyline(&[pos2(x + w / 2.0, top), pos2(x + w / 2.0, top - s * 0.4)], s * 0.03, col, false),
                    1 => pen.polygon(&[pos2(x, top + 0.5), pos2(x + w, top - s * 0.25), pos2(x + w, top + 0.5)], col),
                    2 => pen.rect(Rect::from_min_max(pos2(x + w * 0.22, top - s * 0.18), pos2(x + w * 0.78, top + 0.5)), 0.0, col, None),
                    _ => {}
                }
                for i in 0..24u32 {
                    let y = top + s * (0.2 + 0.2 * (i / 3) as f32);
                    if h.f(20 + i) < 0.3 && y + s * 0.1 < area.bottom() {
                        pen.rect(Rect::from_min_size(pos2(x + w * (0.16 + 0.26 * (i % 3) as f32), y), vec2(w * 0.14, s * 0.09)), 0.0, lit, None);
                    }
                }
            }
        }
    }

    /// Hängeregister: gestaffelte Mappen mit Reitern.
    fn bg_cabinet(&self, pen: &mut dyn Pen, area: Rect) {
        let (s, cells) = self.cells(area.expand(60.0 * self.z), 170.0, 320.0);
        let edge = self.tone(Color32::from_rgb(0x7a, 0x62, 0x40), 0.2);
        for c in &cells {
            let f = self.tone(Color32::from_rgb(0xb8, 0x9a, 0x68), if c.iy.rem_euclid(2) == 0 { 0.07 } else { 0.12 });
            let x = c.p.x + s * (0.12 + 0.3 * c.iy.rem_euclid(3) as f32 / 2.0);
            let (y, h, w) = (c.p.y, 0.1 * s, 0.36 * s);
            let tab = [pos2(x, y + 1.0), pos2(x + 0.05 * s, y - h), pos2(x + w - 0.05 * s, y - h), pos2(x + w, y + 1.0)];
            pen.polygon(&tab, f);
            pen.rect(Rect::from_min_size(c.p, vec2(s + 0.6, s * 0.9)), 0.0, f, None);
            pen.polyline(&[c.p, pos2(x, y), tab[1], tab[2], pos2(x + w, y), c.p + vec2(s, 0.0)], 0.9, edge, false);
        }
    }

    /// Zeitachse: Spalten im Wechsel, Teilstriche und eine Zeile je Quartal.
    fn bg_quarters(&self, pen: &mut dyn Pen, area: Rect) {
        let (s, cells) = self.cells(area, 150.0, 400.0);
        let (Some(a), Some(b)) = (cells.first(), cells.last()) else { return };
        let ink = self.theme.text;
        let (band, line) = (self.tone(ink, 0.035), self.tone(ink, 0.13));
        for k in 0..=(b.ix - a.ix) {
            let x = a.p.x + k as f32 * s;
            if (a.ix + k).rem_euclid(2) == 0 {
                pen.rect(Rect::from_min_max(pos2(x, area.top()), pos2(x + s, area.bottom())).intersect(area), 0.0, band, None);
            }
        }
        for c in cells.iter().filter(|c| c.iy.rem_euclid(3) == 0) {
            pen.polyline(&[c.p, c.p + vec2(s, 0.0)], 1.0, line, false);
            for k in 0..12 {
                let h = if k == 0 { 0.09 } else if k % 4 == 0 { 0.055 } else { 0.03 };
                let q = c.p + vec2(k as f32 / 12.0 * s, 0.0);
                pen.polyline(&[q, q + vec2(0.0, h * s)], 1.0, line, false);
            }
            if c.seed.f(0) < 0.4 {
                diamond(pen, c.p + vec2(1.0 / 3.0, 0.0) * s, 0.04 * s, self.tone(self.hue(1 + (c.seed.f(1) * 6.0) as usize), 0.25));
            }
        }
    }

    /// Zeilen im Wechsel und rote Doppellinien der Spalten.
    fn bg_ledger(&self, pen: &mut dyn Pen, area: Rect) {
        let (s, cells) = self.cells(area, 96.0, 700.0);
        let (Some(a), Some(b)) = (cells.first(), cells.last()) else { return };
        let (band, rule) = (self.tone(Color32::from_rgb(0x8f, 0xb8, 0x8a), 0.12), self.tone(Color32::from_rgb(0x4f, 0x86, 0x6a), 0.25));
        for k in 0..=(b.iy - a.iy) * 4 + 4 {
            let y = a.p.y + k as f32 * s / 4.0;
            if k % 2 == 0 {
                let r = Rect::from_min_max(pos2(area.left(), y), pos2(area.right(), y + s / 4.0)).intersect(area);
                if r.is_positive() {
                    pen.rect(r, 0.0, band, None);
                }
            }
            pen.polyline(&[pos2(area.left(), y), pos2(area.right(), y)], 0.7, rule, false);
        }
        let red = self.tone(Color32::from_rgb(0xc0, 0x3a, 0x3a), 0.27);
        for k in 0..=(b.ix - a.ix) {
            let x = a.p.x + (k as f32 + 0.5) * s;
            match (a.ix + k).rem_euclid(5) {
                0 => {
                    for d in [0.0, 0.035 * s] {
                        pen.polyline(&[pos2(x + d, area.top()), pos2(x + d, area.bottom())], 0.9, red, false);
                    }
                }
                3 => pen.polyline(&[pos2(x, area.top()), pos2(x, area.bottom())], 0.7, rule, false),
                _ => {}
            }
        }
    }

    /// Schräge Adern, breit und weich hinterlegt.
    fn bg_marble(&self, pen: &mut dyn Pen, area: Rect) {
        let (s, _) = self.cells(area, 210.0, 200.0);
        let grey = Color32::from_rgb(0x6d, 0x70, 0x78);
        let lean = 0.7;
        let rows = ((area.height() / s * 9.0) as usize).clamp(8, 130);
        let reach = area.height() * lean;
        let o = self.s(0.0, 0.0);
        let slant = (area.top() - o.y) * lean;
        let first = ((area.left() - reach - slant - o.x) / s).floor() as i32 - 1;
        let last = ((area.right() - slant - o.x) / s).ceil() as i32 + 1;
        for k in first..=last {
            let h = Seed::at(k, 5);
            let at = |i: usize, extra: f32| {
                let y = area.top() + area.height() * i as f32 / rows as f32;
                let v = (y - o.y) / s;
                let wob = 0.3 * (v * 1.3 + 6.0 * h.f(0)).sin() + 0.13 * (v * 3.7 + 6.0 * h.f(1)).sin() + 0.05 * (v * 9.1 + 6.0 * h.f(2)).sin();
                pos2(o.x + (k as f32 + h.f(3) * 0.6 + wob + extra * (v * 0.9 + 6.0 * h.f(4)).sin()) * s + (y - o.y) * lean, y)
            };
            let main: Vec<Pos2> = (0..=rows).map(|i| at(i, 0.0)).collect();
            let side: Vec<Pos2> = (0..=rows).map(|i| at(i, 0.16)).collect();
            for (w, f) in [(0.3, 0.012), (0.17, 0.02), (0.07, 0.035)] {
                pen.polyline(&main, w * s, grey.gamma_multiply(f), false);
            }
            let vein = if k.rem_euclid(3) == 0 { mix(grey, self.hue(0), 0.75) } else { grey };
            pen.polyline(&main, (0.004 + 0.008 * h.f(5)) * s, vein.gamma_multiply(0.34), false);
            pen.polyline(&side, 0.0035 * s, grey.gamma_multiply(0.24), false);
        }
    }

    /// Anzugstoff: feine senkrechte Streifen.
    fn bg_pinstripe(&self, pen: &mut dyn Pen, area: Rect) {
        let (s, cells) = self.cells(area, 72.0, 900.0);
        let (Some(a), Some(b)) = (cells.first(), cells.last()) else { return };
        let (chalk, weave) = (self.tone(Color32::from_rgb(0xc9, 0xd3, 0xe6), 0.2), self.tone(Color32::BLACK, 0.16));
        for k in 0..=(b.ix - a.ix) * 4 + 4 {
            let x = a.p.x + k as f32 * s / 4.0;
            pen.polyline(&[pos2(x, area.top()), pos2(x, area.bottom())], 1.0, chalk, false);
            pen.polyline(&[pos2(x + s / 8.0, area.top()), pos2(x + s / 8.0, area.bottom())], s * 0.06, weave, false);
        }
    }

    /// Gradnetze und Schiffsrouten.
    fn bg_globes(&self, pen: &mut dyn Pen, area: Rect) {
        let (s, cells) = self.cells(area.expand(200.0 * self.z), 460.0, 90.0);
        let sea = Color32::from_rgb(0x2b, 0x7f, 0xa3);
        let (net, disc) = (self.tone(sea, 0.2), self.tone(Color32::WHITE, 0.5));
        let hub = |ix: i32, iy: i32, p: Pos2| {
            let h = Seed::at(ix, iy);
            p + vec2(0.3 + 0.4 * h.f(1), 0.3 + 0.4 * h.f(2)) * s
        };
        for c in &cells {
            let m = hub(c.ix, c.iy, c.p);
            for q in [hub(c.ix + 1, c.iy, c.p + vec2(s, 0.0)), hub(c.ix, c.iy + 1, c.p + vec2(0.0, s))] {
                let d = q - m;
                let bow = normal(d) * 0.22;
                dashed_polyline(pen, &bezier_points([m, m + d * 0.3 + bow, m + d * 0.7 + bow, q], 24), 1.2, self.tone(sea, 0.3), Some((0.018 * s, 0.014 * s)));
            }
        }
        for c in &cells {
            let m = hub(c.ix, c.iy, c.p);
            let r = s * (0.1 + 0.12 * c.seed.f(0));
            pen.circle(m, r, disc, Some((1.2, net)));
            for k in 1..4 {
                // Breitenkreise und Längenkreise der Kugel
                let y = r * (k as f32 - 2.0) * 0.5;
                let x = (r * r - y * y).sqrt();
                pen.polyline(&[m + vec2(-x, y), m + vec2(x, y)], 0.9, net, false);
            }
            for f in [0.0, 0.42, 0.8] {
                let pts: Vec<Pos2> = (0..=32).map(|k| k as f32 / 32.0 * std::f32::consts::TAU).map(|t| m + vec2(t.cos() * r * f, t.sin() * r)).collect();
                pen.polyline(&pts, 0.9, net, false);
            }
        }
    }

    /// Satzspiegel mit großen Grundformen.
    fn bg_poster(&self, pen: &mut dyn Pen, area: Rect) {
        let (s, cells) = self.cells(area, 180.0, 300.0);
        let (red, grey) = (self.tone(self.hue(0), 0.1), self.tone(Color32::BLACK, 0.045));
        for c in &cells {
            // ein Bild je 4 × 3 Felder
            match (c.ix.rem_euclid(4), c.iy.rem_euclid(3)) {
                (0, 0) => pen.circle(c.p + vec2(0.5, 0.5) * s, 0.5 * s, red, None),
                (3, 1) => pen.polygon(&[c.p, c.p + vec2(s, 0.0), c.p + vec2(0.0, s)], grey),
                (1, 2) => {
                    for k in 0..5 {
                        let y = c.p.y + s * 0.2 * k as f32;
                        pen.rect(Rect::from_min_size(pos2(c.p.x, y), vec2(s, s * 0.1)), 0.0, grey, None);
                    }
                }
                _ => {}
            }
        }
        let line = self.tone(Color32::BLACK, 0.09);
        for c in &cells {
            pen.polyline(&[c.p, c.p + vec2(s, 0.0)], 0.8, line, false);
            pen.polyline(&[c.p, c.p + vec2(0.0, s)], 0.8, line, false);
        }
    }
}
