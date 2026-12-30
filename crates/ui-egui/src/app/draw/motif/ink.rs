//! Zeichenhilfe: kleine Bilder aus eigenen Maßen (Einheit `r` um `c`, y nach unten).

use super::*;

pub(super) struct Ink<'a> {
    pub pen: &'a mut dyn Pen,
    pub c: Pos2,
    pub r: f32,
}

/// Farbe aus 0xRRGGBB
pub(super) const fn h(rgb: u32) -> Color32 {
    Color32::from_rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

type P2 = (f32, f32);

impl Ink<'_> {
    pub fn at(&self, x: f32, y: f32) -> Pos2 {
        self.c + vec2(x, y) * self.r
    }

    /// Dasselbe Blatt mit neuer Mitte und Größe.
    pub fn sub(&mut self, x: f32, y: f32, k: f32) -> Ink<'_> {
        let c = self.at(x, y);
        Ink { c, r: self.r * k, pen: self.pen }
    }

    pub fn poly(&mut self, col: Color32, v: &[P2]) {
        self.pen.fill_shape(&around(self.c, self.r, v), col);
    }

    /// Vieleck mit runden Ecken (Radius `k`).
    pub fn soft(&mut self, col: Color32, k: f32, v: &[P2]) {
        self.pen.fill_shape(&round_corners(&around(self.c, self.r, v), k * self.r), col);
    }

    pub fn line(&mut self, col: Color32, w: f32, v: &[P2]) {
        self.pen.polyline(&around(self.c, self.r, v), w * self.r, col, false);
    }

    pub fn curve(&mut self, col: Color32, w: f32, v: [P2; 4]) {
        let v = v.map(|(x, y)| self.at(x, y));
        self.pen.polyline(&bezier_points(v, 14), w * self.r, col, false);
    }

    /// Geschlossene Fläche aus Bögen; jeder Bogen beginnt, wo der vorige endet.
    pub fn blob(&mut self, col: Color32, from: P2, v: &[[P2; 3]]) {
        let mut a = from;
        let mut out = vec![self.at(a.0, a.1)];
        for [p, q, b] in v {
            let s = [a, *p, *q, *b].map(|(x, y)| self.at(x, y));
            out.extend(bezier_points(s, 12).into_iter().skip(1));
            a = *b;
        }
        if out.len() > 3 && out[0].distance(out[out.len() - 1]) < 0.01 * self.r {
            out.pop();
        }
        self.pen.fill_shape(&out, col);
    }

    pub fn dot(&mut self, col: Color32, x: f32, y: f32, k: f32) {
        self.pen.circle(self.at(x, y), k * self.r, col, None);
    }

    pub fn ring(&mut self, col: Color32, w: f32, x: f32, y: f32, k: f32) {
        self.pen.circle(self.at(x, y), k * self.r, Color32::TRANSPARENT, Some((w * self.r, col)));
    }

    pub fn oval(&mut self, col: Color32, x: f32, y: f32, a: f32, b: f32) {
        self.tilt(col, x, y, a, b, 0.0);
    }

    /// Ellipse, um `t` Grad gedreht.
    pub fn tilt(&mut self, col: Color32, x: f32, y: f32, a: f32, b: f32, t: f32) {
        self.pen.polygon(&ellipse(self.at(x, y), dir(t.to_radians()), a * self.r, b * self.r), col);
    }

    /// Rechteck mit runden Ecken.
    pub fn bar(&mut self, col: Color32, a: P2, b: P2, k: f32) {
        self.pen.rect(Rect::from_two_pos(self.at(a.0, a.1), self.at(b.0, b.1)), k * self.r, col, None);
    }

    pub fn arc_points(&self, x: f32, y: f32, k: f32, from: f32, to: f32) -> Vec<Pos2> {
        let c = self.at(x, y);
        (0..=20).map(|i| (from + (to - from) * i as f32 / 20.0).to_radians()).map(|t| c + dir(t) * k * self.r).collect()
    }

    /// Kreisbogen von `span.0` bis `span.1` Grad.
    pub fn arc(&mut self, col: Color32, w: f32, x: f32, y: f32, k: f32, span: P2) {
        let v = self.arc_points(x, y, k, span.0, span.1);
        self.pen.polyline(&v, w * self.r, col, false);
    }

    /// Ringstück zwischen den Radien `k.0` und `k.1`, mit geraden Enden.
    pub fn sector(&mut self, col: Color32, k: P2, span: P2) {
        let mut v = self.arc_points(0.0, 0.0, k.1, span.0, span.1);
        v.extend(self.arc_points(0.0, 0.0, k.0, span.1, span.0));
        self.pen.fill_shape(&v, col);
    }

    /// Kreisabschnitt, an den Enden gerade geschlossen.
    pub fn cap(&mut self, col: Color32, x: f32, y: f32, k: f32, span: P2) {
        let v = self.arc_points(x, y, k, span.0, span.1);
        self.pen.fill_shape(&v, col);
    }

    pub fn leaf(&mut self, col: Color32, a: P2, b: P2, w: f32) {
        let (a, b) = (self.at(a.0, a.1), self.at(b.0, b.1));
        smooth_leaf(self.pen, a, b, w * self.r, col);
    }

    /// Stern mit `n` Zacken; `inner` ist der innere Radius im Verhältnis zum äußeren.
    pub fn star(&mut self, col: Color32, x: f32, y: f32, k: f32, n: usize, inner: f32) {
        let c = self.at(x, y);
        let v: Vec<Pos2> = (0..2 * n).map(|i| c + dir((i as f32 / (2 * n) as f32 - 0.25) * TAU) * k * self.r * if i % 2 == 0 { 1.0 } else { inner }).collect();
        self.pen.fill_shape(&v, col);
    }

    pub fn heart(&mut self, col: Color32, x: f32, y: f32, k: f32) {
        self.sub(x, y, k).blob(col, (0.0, 0.9), &[[(-0.5, 0.5), (-1.0, 0.1), (-1.0, -0.35)], [(-1.0, -0.95), (-0.25, -0.95), (0.0, -0.4)], [(0.25, -0.95), (1.0, -0.95), (1.0, -0.35)], [(1.0, 0.1), (0.5, 0.5), (0.0, 0.9)]]);
    }

    /// Lichtsichel mit Hörnern nach rechts.
    pub fn crescent(&mut self, col: Color32, x: f32, y: f32, k: f32) {
        let mut v = self.arc_points(x, y, k, 40.0, 320.0);
        let mut i = self.arc_points(x + 0.32 * k, y, k * 0.77, 56.0, 304.0);
        i.reverse();
        v.extend(i);
        self.pen.fill_shape(&v, col);
    }

    pub fn bird(&mut self, col: Color32, w: f32, x: f32, y: f32, k: f32) {
        let mut i = self.sub(x, y, k);
        i.curve(col, w, [(-1.0, -0.1), (-0.6, -0.55), (-0.2, -0.45), (0.0, 0.05)]);
        i.curve(col, w, [(0.0, 0.05), (0.2, -0.45), (0.6, -0.55), (1.0, -0.1)]);
    }

    pub fn cloud(&mut self, col: Color32, x: f32, y: f32, k: f32) {
        let mut i = self.sub(x, y, k);
        i.bar(col, (-1.0, 0.0), (1.0, 0.5), 0.25);
        for (x, y, r) in [(-0.45, 0.02, 0.38), (0.1, -0.16, 0.5), (0.56, 0.08, 0.32)] {
            i.dot(col, x, y, r);
        }
    }

    /// Palme mit Fuß bei (x, y) und Höhe `k`.
    pub fn palm(&mut self, wood: Color32, green: Color32, x: f32, y: f32, k: f32) {
        let mut i = self.sub(x, y, k);
        i.curve(wood, 0.1, [(0.0, 0.0), (0.02, -0.3), (0.06, -0.6), (0.16, -0.9)]);
        for (x, y) in [(-0.42, -0.6), (-0.46, -0.98), (-0.12, -1.26), (0.42, -1.26), (0.78, -1.0), (0.7, -0.6)] {
            i.leaf(green, (0.16, -0.92), (x, y), 0.075);
        }
        i.dot(mix(wood, Color32::BLACK, 0.2), 0.12, -0.84, 0.06);
        i.dot(mix(wood, Color32::BLACK, 0.2), 0.22, -0.84, 0.06);
    }

    /// Laubbaum mit Fuß bei (x, y) und Höhe `k`.
    pub fn tree(&mut self, wood: Color32, green: Color32, x: f32, y: f32, k: f32) {
        let mut i = self.sub(x, y, k);
        i.line(wood, 0.12, &[(0.0, 0.0), (0.0, -0.5)]);
        for (x, y, r) in [(-0.2, -0.52, 0.24), (0.2, -0.52, 0.24), (0.0, -0.74, 0.28)] {
            i.dot(green, x, y, r);
        }
    }

    pub fn boat(&mut self, hull: Color32, sail: Color32, x: f32, y: f32, k: f32) {
        let mut i = self.sub(x, y, k);
        i.line(mix(hull, Color32::BLACK, 0.3), 0.08, &[(0.0, 0.4), (0.0, -1.0)]);
        i.poly(sail, &[(0.08, -0.95), (0.8, 0.24), (0.08, 0.24)]);
        i.poly(mix(sail, hull, 0.25), &[(-0.08, -0.7), (-0.62, 0.24), (-0.08, 0.24)]);
        i.soft(hull, 0.08, &[(-0.95, 0.38), (0.95, 0.38), (0.6, 0.84), (-0.62, 0.84)]);
    }

    pub fn gift(&mut self, paper: Color32, band: Color32) {
        self.bar(paper, (-0.8, -0.2), (0.8, 0.95), 0.08);
        self.bar(mix(paper, Color32::BLACK, 0.12), (-0.92, -0.5), (0.92, -0.12), 0.08);
        self.bar(band, (-0.16, -0.5), (0.16, 0.95), 0.0);
        self.leaf(band, (0.0, -0.5), (-0.62, -1.05), 0.2);
        self.leaf(band, (0.0, -0.5), (0.62, -1.05), 0.2);
        self.dot(mix(band, Color32::BLACK, 0.12), 0.0, -0.54, 0.15);
    }

    pub fn dove(&mut self, col: Color32, edge: Color32) {
        self.leaf(edge, (0.1, 0.1), (0.2, -1.12), 0.36);
        self.blob(col, (-0.95, -0.18), &[[(-0.8, -0.62), (-0.35, -0.55), (-0.2, -0.2)], [(0.1, 0.0), (0.6, 0.05), (1.15, -0.28)], [(1.05, 0.25), (0.6, 0.75), (0.0, 0.7)], [(-0.55, 0.66), (-0.72, 0.3), (-0.7, 0.0)], [(-0.75, -0.08), (-0.85, -0.14), (-0.95, -0.18)]]);
        self.leaf(col, (0.05, 0.25), (0.55, -1.0), 0.3);
        self.dot(h(0x2b2b36), -0.5, -0.24, 0.07);
        self.curve(h(0x6f9a58), 0.07, [(-0.95, -0.14), (-1.05, 0.05), (-1.05, 0.2), (-0.95, 0.42)]);
        self.leaf(h(0x7fae62), (-1.03, 0.1), (-1.28, 0.24), 0.07);
        self.leaf(h(0x7fae62), (-1.0, 0.22), (-0.78, 0.44), 0.07);
    }

    /// Brennende Kerze.
    pub fn candle(&mut self, wax: Color32) {
        self.dot(Color32::from_rgba_unmultiplied(0xff, 0xd8, 0x6a, 90), 0.0, -0.66, 0.5);
        self.blob(h(0xf79a2a), (0.0, -1.2), &[[(0.34, -0.85), (0.3, -0.45), (0.0, -0.42)], [(-0.3, -0.45), (-0.34, -0.85), (0.0, -1.2)]]);
        self.oval(h(0xffe58a), 0.0, -0.6, 0.1, 0.17);
        self.line(h(0x4a3a30), 0.06, &[(0.0, -0.46), (0.0, -0.26)]);
        self.bar(wax, (-0.34, -0.3), (0.34, 0.8), 0.1);
        self.bar(mix(wax, Color32::BLACK, 0.1), (0.14, -0.2), (0.34, 0.8), 0.06);
        self.bar(mix(wax, Color32::WHITE, 0.5), (-0.34, -0.3), (-0.12, 0.16), 0.1);
        self.soft(h(0xc99a3f), 0.08, &[(-0.8, 0.72), (0.8, 0.72), (0.56, 1.02), (-0.56, 1.02)]);
    }

    /// Aufgeschlagenes oder geschlossenes Buch mit Zeichen auf dem Deckel.
    pub fn book(&mut self, cover: Color32) {
        self.soft(mix(cover, Color32::BLACK, 0.25), 0.1, &[(-0.7, -0.94), (0.78, -0.94), (0.78, 1.0), (-0.7, 1.0)]);
        self.bar(h(0xfff8e6), (-0.6, 0.66), (0.72, 0.9), 0.03);
        self.soft(cover, 0.1, &[(-0.78, -1.0), (0.72, -1.0), (0.72, 0.74), (-0.78, 0.74)]);
        self.line(mix(cover, Color32::BLACK, 0.25), 0.08, &[(-0.58, -0.98), (-0.58, 0.72)]);
    }

    pub fn balloon(&mut self, col: Color32, x: f32, y: f32, k: f32) {
        let mut i = self.sub(x, y, k);
        i.poly(mix(col, Color32::BLACK, 0.15), &[(-0.16, 1.16), (0.0, 0.92), (0.16, 1.16)]);
        i.oval(col, 0.0, 0.0, 0.84, 1.0);
        i.arc(mix(col, Color32::WHITE, 0.65), 0.12, 0.0, 0.0, 0.62, (195.0, 250.0));
    }

    pub fn cup(&mut self, col: Color32, drink: Color32) {
        for x in [-0.28, 0.16] {
            self.curve(mix(drink, Color32::WHITE, 0.55), 0.08, [(x, -0.6), (x + 0.2, -0.8), (x - 0.18, -0.95), (x + 0.04, -1.16)]);
        }
        self.ring(col, 0.15, 0.74, 0.14, 0.27);
        self.soft(col, 0.24, &[(-0.84, -0.42), (0.74, -0.42), (0.6, 0.8), (-0.7, 0.8)]);
        self.oval(drink, -0.05, -0.4, 0.76, 0.17);
        self.bar(mix(col, Color32::BLACK, 0.15), (-0.95, 0.8), (0.85, 0.96), 0.08);
    }

    pub fn wheel(&mut self, tire: Color32, hub: Color32, x: f32, y: f32, k: f32) {
        self.dot(tire, x, y, k);
        self.dot(hub, x, y, k * 0.48);
    }
}

/// Fläche des Kreises unterhalb von `y`; die Oberkante wellt sich um `amp`.
pub(super) fn below(i: &mut Ink, col: Color32, k: f32, y: f32, amp: f32, turns: f32) {
    let from = (y / k).clamp(-0.98, 0.98).asin();
    let edge = (k * k - y * y).max(0.0).sqrt();
    let mut v: Vec<(f32, f32)> = (0..=40).map(|n| from + (PI - 2.0 * from) * n as f32 / 40.0).map(|t| (k * t.cos(), k * t.sin())).collect();
    v.extend((1..36).map(|n| n as f32 / 36.0).map(|t| (-edge + 2.0 * edge * t, y - amp * (t * turns * TAU).sin() * (t * PI).sin())));
    i.poly(col, &v);
}
