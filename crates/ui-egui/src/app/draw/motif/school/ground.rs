//! Hintergründe der Schul-Designs: blasse Muster aus Papier, Kreide und Schulsachen.

use super::edges::pencil;
use super::*;

/// Buchstaben als Striche in einem Feld von −1 bis 1.
const LETTERS: [&[&[(f32, f32)]]; 6] = [
    &[&[(-0.7, 1.0), (0.0, -1.0), (0.7, 1.0)], &[(-0.42, 0.3), (0.42, 0.3)]],
    &[&[(-0.6, 1.0), (-0.6, -1.0), (0.2, -1.0), (0.55, -0.75), (0.55, -0.3), (0.2, -0.05), (-0.6, -0.05)], &[(0.2, -0.05), (0.65, 0.25), (0.65, 0.7), (0.25, 1.0), (-0.6, 1.0)]],
    &[&[(0.65, -0.65), (0.2, -1.0), (-0.3, -0.95), (-0.65, -0.45), (-0.65, 0.45), (-0.3, 0.95), (0.2, 1.0), (0.65, 0.65)]],
    &[&[(-0.4, -0.55), (0.1, -1.0), (0.1, 1.0)]],
    &[&[(-0.6, -0.6), (-0.2, -1.0), (0.3, -1.0), (0.6, -0.6), (0.5, -0.1), (-0.65, 1.0), (0.65, 1.0)]],
    &[&[(-0.55, -0.8), (0.0, -1.0), (0.5, -0.7), (0.4, -0.2), (-0.1, 0.0), (0.5, 0.25), (0.55, 0.75), (0.0, 1.0), (-0.6, 0.8)]],
];

fn letter(i: &mut Ink, k: usize, w: f32, col: Color32) {
    for l in LETTERS[k % LETTERS.len()] {
        i.line(col, w, l);
    }
}

impl Scene<'_> {
    pub(in super::super) fn school_backdrop(&self, pen: &mut dyn Pen, o: School, area: Rect) {
        match o {
            School::Planner => self.bg_week(pen, area),
            School::Register => self.bg_rows(pen, area),
            School::Marking => self.bg_marks(pen, area),
            School::Blackboard => self.bg_chalk(pen, area),
            School::StaffRoom => self.bg_parquet(pen, area),
            School::Subjects => self.bg_things(pen, area),
            School::Learning => self.bg_ideas(pen, area),
            School::Notebook => self.bg_squares(pen, area),
            School::Maths => self.bg_graphs(pen, area),
            School::Science => self.bg_molecules(pen, area),
            School::FirstDay => self.bg_letters(pen, area),
        }
    }

    /// Mitte einer Zelle, etwas verschoben.
    fn mid(&self, c: &Cell, s: f32) -> Pos2 {
        c.p + vec2(0.26 + 0.48 * c.seed.f(1), 0.26 + 0.48 * c.seed.f(2)) * s
    }

    /// Stundenplan: Spalten je Tag, hier und da eine belegte Stunde.
    fn bg_week(&self, pen: &mut dyn Pen, area: Rect) {
        let (s, cells) = self.cells(area.expand(4.0 * self.z), 86.0, 900.0);
        let line = self.tone(h(0x7d9ab0), 0.2);
        for c in &cells {
            for k in 0..3u32 {
                let y = c.p.y + s * k as f32 / 3.0;
                pen.polyline(&[pos2(c.p.x, y), pos2(c.p.x + s, y)], s * 0.009, line, false);
                if c.seed.f(k) < 0.2 {
                    let q = Rect::from_min_size(pos2(c.p.x, y), vec2(s, s / 3.0)).shrink(s * 0.035);
                    let col = self.hue(1 + (c.seed.f(k + 7) * 8.0) as usize);
                    pen.rect(q, s * 0.03, self.tone(col, 0.32), None);
                    pen.rect(Rect::from_min_max(q.min, pos2(q.left() + s * 0.03, q.bottom())), 0.0, self.tone(col, 0.8), None);
                }
            }
            pen.polyline(&[c.p, c.p + vec2(0.0, s)], s * if c.ix.rem_euclid(5) == 0 { 0.022 } else { 0.009 }, line, false);
        }
    }

    /// Zeilen eines Klassenbuchs mit Spalte für die Namen und Häkchen.
    fn bg_rows(&self, pen: &mut dyn Pen, area: Rect) {
        let (s, cells) = self.cells(area.expand(4.0 * self.z), 60.0, 1400.0);
        let (line, ink) = (self.tone(h(0xb48a3c), 0.26), self.tone(h(0x7a5a4a), 0.24));
        for c in &cells {
            for t in [0.0, 0.5] {
                pen.polyline(&[c.p + vec2(0.0, t) * s, c.p + vec2(1.0, t) * s], s * 0.012, line, false);
                let g = c.seed.f((t * 2.0) as u32);
                let col = c.ix.rem_euclid(6);
                if col >= 3 && g < 0.42 {
                    let i = &mut Ink { pen, c: c.p + vec2(0.5, t + 0.25) * s, r: s * 0.1 };
                    if g < 0.34 {
                        i.line(ink, 0.24, &[(-0.7, 0.0), (-0.15, 0.6), (0.8, -0.7)]);
                    } else {
                        i.line(self.tone(self.hue(0), 0.34), 0.24, &[(-0.7, 0.0), (0.7, 0.0)]);
                    }
                }
                if col == 0 && g < 0.6 {
                    // Namen als Schriftzug
                    let n = 20 + (g * 60.0) as i32;
                    let v: Vec<Pos2> = (0..=n).map(|k| k as f32 / 20.0).map(|x| c.p + vec2(0.16 + x * 0.9, t + 0.27 + 0.07 * (x * 23.0).sin() * (1.0 + 0.6 * (x * 9.0).cos()) * 0.6) * s).collect();
                    pen.polyline(&v, s * 0.014, ink, false);
                }
            }
            if c.ix.rem_euclid(6) >= 3 {
                pen.polyline(&[c.p, c.p + vec2(0.0, s)], s * 0.012, line, false);
            }
        }
    }

    /// Haken, Kringel und Wellenlinien in Rot auf liniertem Papier.
    fn bg_marks(&self, pen: &mut dyn Pen, area: Rect) {
        let (s, cells) = self.cells(area.expand(20.0 * self.z), 128.0, 420.0);
        let red = self.hue(0);
        let line = self.tone(h(0x8fb0e0), 0.26);
        for c in &cells {
            for k in 0..4 {
                let y = c.p.y + s * k as f32 / 4.0;
                pen.polyline(&[pos2(c.p.x, y), pos2(c.p.x + s, y)], s * 0.006, line, false);
            }
            let q = self.mid(c, s);
            let col = self.tone(red, 0.24);
            let i = &mut Ink { pen, c: q, r: s * 0.12 };
            match (c.seed.f(0) * 7.0) as u32 {
                0 | 1 => i.line(col, 0.17, &[(-0.7, 0.0), (-0.15, 0.7), (1.0, -1.0)]),
                2 => {
                    let v: Vec<Pos2> = (0..=36).map(|n| n as f32 / 36.0).map(|t| i.at(-1.8 + 3.6 * t, 0.16 * (t * TAU * 5.0).sin())).collect();
                    i.pen.polyline(&v, s * 0.017, col, false);
                }
                3 => {
                    let v: Vec<Pos2> = (0..=36).map(|n| n as f32 / 36.0).map(|t| i.c + dir(t * 7.2) * i.r * vec2(1.5, 0.8) * (0.9 + 0.14 * t)).collect();
                    i.pen.polyline(&v, s * 0.017, col, false);
                }
                4 => {
                    i.line(col, 0.17, &[(0.0, -0.9), (0.0, 0.3)]);
                    i.dot(col, 0.0, 0.75, 0.13);
                }
                _ => {}
            }
        }
    }

    /// Kreidezeichnungen und verwischter Staub.
    fn bg_chalk(&self, pen: &mut dyn Pen, area: Rect) {
        let (s, cells) = self.cells(area.expand(30.0 * self.z), 170.0, 260.0);
        for c in &cells {
            let q = self.mid(c, s);
            let d = dir(-0.25 + 0.3 * c.seed.f(6)) * s * 0.36;
            pen.polyline(&[q - d, q + d], s * 0.16, self.tone(Color32::WHITE, 0.022), false);
            let col = self.tone([h(0xffffff), h(0xf9de7a), h(0xa9dcf0)][(c.seed.f(4) * 3.0) as usize % 3], 0.24);
            let i = &mut Ink { pen, c: q, r: s * 0.13 };
            match (c.seed.f(0) * 9.0) as u32 {
                0 => {
                    i.line(col, 0.09, &[(-1.0, 0.8), (1.0, 0.8), (-1.0, -0.8), (-1.0, 0.8)]);
                    i.line(col, 0.07, &[(-0.7, 0.8), (-0.7, 0.5), (-1.0, 0.5)]);
                }
                1 => {
                    i.ring(col, 0.09, 0.0, 0.0, 0.85);
                    i.line(col, 0.08, &[(0.0, 0.0), (0.74, -0.42)]);
                    i.dot(col, 0.0, 0.0, 0.08);
                }
                2 => {
                    i.line(col, 0.08, &[(-1.1, 0.8), (1.1, 0.8)]);
                    i.line(col, 0.08, &[(-0.9, 1.0), (-0.9, -1.0)]);
                    i.curve(col, 0.09, [(-0.8, 0.6), (-0.3, -1.9), (0.3, 1.9), (0.9, -0.9)]);
                }
                n @ 3..=5 => letter(i, n as usize - 3, 0.12, col),
                6 => {
                    i.star(col, 0.0, 0.0, 0.8, 5, 0.45);
                    i.star(self.theme.background, 0.0, 0.0, 0.58, 5, 0.45);
                }
                _ => {}
            }
        }
    }

    /// Fischgrätparkett.
    fn bg_parquet(&self, pen: &mut dyn Pen, area: Rect) {
        let (s, cells) = self.cells(area.expand(30.0 * self.z), 46.0, 2400.0);
        for c in &cells {
            for (k, y) in [0.0f32, 0.5].into_iter().enumerate() {
                let lean = if c.ix.rem_euclid(2) == 0 { 0.5 } else { -0.5 };
                let (a, b) = if lean > 0.0 { (0.0, 0.5) } else { (0.5, 0.0) };
                let v = [c.p + vec2(0.0, y + a) * s, c.p + vec2(1.0, y + b) * s, c.p + vec2(1.0, y + b + 0.5) * s, c.p + vec2(0.0, y + a + 0.5) * s];
                pen.polygon(&v, self.tone(h(0xb98a5a), 0.06 + 0.1 * c.seed.f(k as u32)));
                pen.polyline(&[v[0], v[1]], s * 0.016, self.tone(h(0x8d6f52), 0.2), false);
            }
        }
    }

    /// Bleistifte, Sterne, Lineale und Klecksel in den Farben der Fächer.
    fn bg_things(&self, pen: &mut dyn Pen, area: Rect) {
        let (s, cells) = self.cells(area.expand(30.0 * self.z), 118.0, 420.0);
        for c in &cells {
            let q = self.mid(c, s);
            let col = self.tone(self.hue((c.seed.f(3) * 9.0) as usize), 0.36);
            let d = dir(c.seed.f(5) * TAU);
            match (c.seed.f(0) * 7.0) as u32 {
                0 => {
                    let part = |a: f32, b: f32, w: f32| put(q, d, s * 0.012, &[(a, -w), (b, -w), (b, w), (a, w)]);
                    pen.polygon(&part(-14.0, 7.0, 4.0), col);
                    pen.polygon(&put(q, d, s * 0.012, &[(8.0, -4.0), (15.0, 0.0), (8.0, 4.0)]), col);
                }
                1 => Ink { pen, c: q, r: s }.star(col, 0.0, 0.0, 0.1, 5, 0.48),
                2 => {
                    pen.polygon(&put(q, d, s * 0.012, &[(-16.0, -4.0), (16.0, -4.0), (16.0, 4.0), (-16.0, 4.0)]), col);
                    for k in -4..=4 {
                        pen.polyline(&put(q, d, s * 0.012, &[(k as f32 * 3.4, -4.0), (k as f32 * 3.4, if k % 2 == 0 { 0.4 } else { -1.6 })]), s * 0.008, self.theme.background, false);
                    }
                }
                3 => {
                    let v: Vec<Pos2> = (0..=30).map(|n| n as f32 / 30.0).map(|t| q + (d * (t - 0.5) * 0.4 + normal(d) * 0.035 * (t * TAU * 3.0).sin()) * s).collect();
                    pen.polyline(&v, s * 0.022, col, false);
                }
                4 => pen.circle(q, s * 0.05, Color32::TRANSPARENT, Some((s * 0.02, col))),
                _ => {}
            }
        }
    }

    /// Gepunktetes Papier mit Fragezeichen, Funken und kleinen Birnen.
    fn bg_ideas(&self, pen: &mut dyn Pen, area: Rect) {
        let (s, cells) = self.cells(area.expand(20.0 * self.z), 112.0, 420.0);
        let dot = self.tone(h(0x8a6fd6), 0.22);
        for c in &cells {
            for k in 0..16 {
                pen.circle(c.p + vec2((k % 4) as f32, (k / 4) as f32) * s / 4.0, s * 0.009, dot, None);
            }
            let q = self.mid(c, s);
            let col = self.tone(self.hue((c.seed.f(3) * 8.0) as usize), 0.38);
            match (c.seed.f(0) * 8.0) as u32 {
                0 => {
                    let i = &mut Ink { pen, c: q, r: s * 0.12 };
                    i.arc(col, 0.2, 0.0, -0.4, 0.42, (190.0, 410.0));
                    i.line(col, 0.2, &[(0.28, -0.1), (0.0, 0.2), (0.0, 0.45)]);
                    i.dot(col, 0.0, 0.8, 0.14);
                }
                1 => sparkle(pen, q, s * 0.1, self.tone(h(0xffc21f), 0.6)),
                2 => {
                    let i = &mut Ink { pen, c: q, r: s * 0.1 };
                    i.dot(self.tone(h(0xffd34a), 0.5), 0.0, -0.2, 0.7);
                    i.bar(self.tone(h(0x8a93a3), 0.45), (-0.26, 0.45), (0.26, 0.95), 0.08);
                }
                3 => {
                    // Gedankenblase
                    let i = &mut Ink { pen, c: q, r: s * 0.13 };
                    i.cloud(col, 0.0, 0.0, 0.9);
                    i.dot(col, -0.62, 0.72, 0.13);
                    i.dot(col, -0.84, 0.98, 0.08);
                }
                _ => {}
            }
        }
    }

    /// Kariertes Papier mit rotem Rand.
    fn bg_squares(&self, pen: &mut dyn Pen, area: Rect) {
        let (s, cells) = self.cells(area.expand(4.0 * self.z), 96.0, 700.0);
        let line = self.tone(h(0x7fa3dc), 0.32);
        for c in &cells {
            for k in 0..6 {
                let t = k as f32 / 6.0;
                pen.polyline(&[c.p + vec2(0.0, t) * s, c.p + vec2(1.0, t) * s], s * 0.007, line, false);
                pen.polyline(&[c.p + vec2(t, 0.0) * s, c.p + vec2(t, 1.0) * s], s * 0.007, line, false);
            }
            if c.ix.rem_euclid(9) == 5 {
                pen.polyline(&[c.p, c.p + vec2(0.0, s)], s * 0.014, self.tone(h(0xe0584f), 0.45), false);
            }
            // Randkritzeleien
            let col = self.tone(self.hue(0), 0.26);
            let i = &mut Ink { pen, c: self.mid(c, s), r: s * 0.12 };
            match (c.seed.f(0) * 14.0) as u32 {
                0 => {
                    i.star(col, 0.0, 0.0, 0.9, 5, 0.45);
                    i.star(self.theme.background, 0.0, 0.0, 0.68, 5, 0.45);
                }
                1 => {
                    let v: Vec<Pos2> = (0..=60).map(|n| n as f32 / 60.0).map(|t| i.c + dir(t * TAU * 3.0) * i.r * t).collect();
                    i.pen.polyline(&v, s * 0.012, col, false);
                }
                2 => i.heart(col, 0.0, 0.0, 0.6),
                _ => {}
            }
        }
    }

    /// Millimeterpapier mit Achsenkreuzen, Kurven, Kreisen und Dreiecken.
    fn bg_graphs(&self, pen: &mut dyn Pen, area: Rect) {
        let (s, cells) = self.cells(area.expand(20.0 * self.z), 150.0, 320.0);
        let line = self.tone(h(0x5fa896), 0.2);
        for c in &cells {
            for k in 0..8 {
                let t = k as f32 / 8.0;
                let w = s * if k == 0 { 0.008 } else { 0.004 };
                pen.polyline(&[c.p + vec2(0.0, t) * s, c.p + vec2(1.0, t) * s], w, line, false);
                pen.polyline(&[c.p + vec2(t, 0.0) * s, c.p + vec2(t, 1.0) * s], w, line, false);
            }
            let ink = self.tone(h(0x2f8a78), 0.42);
            let col = self.tone(self.hue(1 + (c.seed.f(3) * 8.0) as usize), 0.6);
            let i = &mut Ink { pen, c: c.p + vec2(0.5, 0.5) * s, r: s * 0.25 };
            match (c.seed.f(0) * 6.0) as u32 {
                n @ 0..=1 => {
                    i.line(ink, 0.04, &[(-1.2, 0.5), (1.2, 0.5)]);
                    i.line(ink, 0.04, &[(-0.5, 1.2), (-0.5, -1.2)]);
                    i.poly(ink, &[(1.2, 0.4), (1.4, 0.5), (1.2, 0.6)]);
                    i.poly(ink, &[(-0.6, -1.2), (-0.5, -1.4), (-0.4, -1.2)]);
                    if n == 0 {
                        let v: Vec<Pos2> = (0..=24).map(|k| -0.95 + 1.9 * k as f32 / 24.0).map(|x| i.at(x, x * x * 1.7 - 0.6)).collect();
                        i.pen.polyline(&v, s * 0.014, col, false);
                    } else {
                        let v: Vec<Pos2> = (0..=36).map(|k| -1.1 + 2.2 * k as f32 / 36.0).map(|x| i.at(x, 0.5 - 0.6 * (x * 4.4).sin())).collect();
                        i.pen.polyline(&v, s * 0.014, col, false);
                    }
                }
                2 => {
                    i.ring(col, 0.055, 0.0, 0.0, 0.8);
                    i.line(ink, 0.04, &[(0.0, 0.0), (0.8, 0.0)]);
                    i.dot(ink, 0.0, 0.0, 0.05);
                }
                3 => {
                    i.line(col, 0.055, &[(-1.0, 0.7), (0.8, 0.7), (0.8, -0.8), (-1.0, 0.7)]);
                    i.line(ink, 0.04, &[(0.56, 0.7), (0.56, 0.46), (0.8, 0.46)]);
                }
                _ => {}
            }
        }
    }

    /// Molekülketten aus Sechsecken und Kugeln.
    fn bg_molecules(&self, pen: &mut dyn Pen, area: Rect) {
        let (s, cells) = self.cells(area.expand(40.0 * self.z), 150.0, 300.0);
        let bond = self.tone(h(0x4a9aa0), 0.26);
        for c in &cells {
            let q = self.mid(c, s);
            let kind = (c.seed.f(0) * 6.0) as u32;
            let turn = c.seed.f(5) * 0.6;
            let atom = |k: usize| self.tone(self.hue(k), 0.42);
            match kind {
                0 | 1 => {
                    let r = s * 0.12;
                    let v: Vec<Pos2> = (0..6).map(|k| q + dir(turn + k as f32 / 6.0 * TAU) * r).collect();
                    closed(pen, &v, s * 0.014, bond);
                    for k in [0, 2, 4] {
                        let (a, b) = (v[k], v[k + 1]);
                        pen.polyline(&[a.lerp(q, 0.2), b.lerp(q, 0.2)], s * 0.01, bond, false);
                    }
                    for k in 0..if kind == 0 { 2 } else { 3 } {
                        let e = q + (v[k * 2] - q) * 1.7;
                        pen.polyline(&[v[k * 2], e], s * 0.014, bond, false);
                        pen.circle(e, s * 0.034, atom(k + 2 + kind as usize), None);
                    }
                }
                2 => {
                    // Wasser
                    for a in [turn + 0.6, turn + 2.4] {
                        let e = q + dir(a) * s * 0.1;
                        pen.polyline(&[q, e], s * 0.016, bond, false);
                        pen.circle(e, s * 0.034, atom(4), None);
                    }
                    pen.circle(q, s * 0.052, atom(5), None);
                }
                3 => {
                    for (k, r) in [0.03, 0.018, 0.024].into_iter().enumerate() {
                        pen.circle(q + vec2(0.05 * k as f32, -0.075 * k as f32) * s, r * s, Color32::TRANSPARENT, Some((s * 0.009, bond)));
                    }
                }
                _ => {}
            }
        }
    }

    /// Große Buchstaben, Zahlen und Kritzel mit Wachsmalstift.
    fn bg_letters(&self, pen: &mut dyn Pen, area: Rect) {
        let (s, cells) = self.cells(area.expand(30.0 * self.z), 130.0, 380.0);
        for c in &cells {
            let q = self.mid(c, s);
            let col = self.tone(self.hue((c.seed.f(3) * 9.0) as usize), 0.4);
            let kind = (c.seed.f(0) * 10.0) as usize;
            let i = &mut Ink { pen, c: q, r: s * 0.13 };
            match kind {
                0..=5 => letter(i, kind, 0.2, col),
                6 => {
                    let v: Vec<(f32, f32)> = (0..=9).map(|n| (-1.0 + n as f32 * 0.22, if n % 2 == 0 { 0.5 } else { -0.5 })).collect();
                    i.line(col, 0.16, &v);
                }
                7 => {
                    i.dot(col, 0.0, 0.0, 0.42);
                    for n in 0..8 {
                        let d = dir(n as f32 / 8.0 * TAU);
                        i.line(col, 0.12, &[(d.x * 0.6, d.y * 0.6), (d.x * 0.92, d.y * 0.92)]);
                    }
                }
                8 => pencil(i.pen, q, dir(c.seed.f(5) * TAU), s * 0.008, self.tone(self.hue(2), 0.55)),
                _ => {}
            }
        }
    }
}
