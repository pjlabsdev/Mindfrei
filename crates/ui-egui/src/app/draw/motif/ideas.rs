//! Designs für Feste, Ausflüge und Orte: Verteilung und Linien. Bilder der Mitte in `ideas/feasts`,
//! `ideas/outings` und `ideas/places`, Zeichen der Hauptäste in `ideas/*_things`, Hintergründe in
//! `ideas/backdrop` und `ideas/ground`.

use super::*;
use mindfrei_core::edraw::own::Idea;
use std::f32::consts::{PI, TAU};

mod backdrop;
mod feast_things;
mod feasts;
mod ground;
mod ink;
mod outing_things;
mod outings;
mod place_things;
mod places;
mod show_things;
use ink::Ink;

/// Farbe aus 0xRRGGBB
const fn h(rgb: u32) -> Color32 {
    Color32::from_rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

/// Platz für das Zeichen am Linienende vor einem Text.
pub(super) fn mark(o: Idea, z: f32) -> f32 {
    z * match o {
        Idea::Easter | Idea::Travel | Idea::River | Idea::Countryside => 5.0,
        Idea::Party | Idea::City => 3.6,
        _ => 4.6,
    }
}

/// Was das Bild der Mitte über den Punkt hinaus braucht: links, oben, rechts, unten.
pub(super) fn reach(o: Idea, w: f32, h: f32, z: f32) -> (f32, f32, f32, f32) {
    let k = w.min(h) / 2.0;
    let (l, u, r, d) = match o {
        Idea::Easter => (0.12, 0.3, 0.12, 0.2),
        Idea::Christmas => (0.0, 0.5, 0.0, 0.04),
        Idea::Wedding => (0.1, 0.1, 0.1, 0.24),
        Idea::Party => (0.2, 0.32, 0.2, 0.42),
        Idea::Concert => (0.14, 0.24, 0.3, 0.14),
        Idea::Festival => (0.1, 0.92, 0.1, 0.16),
        Idea::Mountains => (0.04, 0.3, 0.04, 0.04),
        Idea::Travel => (0.24, 0.3, 0.3, 0.2),
        Idea::Seaside => (0.2, 0.2, 0.2, 0.2),
        Idea::Sunrise => (0.4, 0.44, 0.4, 0.04),
        Idea::Sunset => (0.14, 0.14, 0.14, 0.24),
        Idea::Church => (0.16, 0.6, 0.16, 0.16),
        Idea::Mosque => (0.22, 0.95, 0.22, 0.22),
        Idea::Countryside => (0.16, 0.08, 0.16, 0.14),
        Idea::Hiking => return (h * 0.36, 44.0 * z, h * 0.36, 34.0 * z),
        Idea::City => return (8.0 * z, 74.0 * z, 8.0 * z, 12.0 * z),
        Idea::River => return (12.0 * z, 40.0 * z, 12.0 * z, 14.0 * z),
    };
    (l * k, u * k, r * k, d * k)
}

/// Linienzug, um `d` quer zur Richtung versetzt.
fn beside(at: &[(Pos2, egui::Vec2)], d: f32) -> Vec<Pos2> {
    at.iter().map(|(p, t)| *p + normal(*t) * d).collect()
}

impl Scene<'_> {
    pub(super) fn idea_edge(&self, pen: &mut dyn Pen, o: Idea, pts: &[Pos2], w: f32, col: Color32, small: bool) {
        let Some(&b) = pts.last() else { return };
        let z = self.z;
        if small {
            return self.idea_twig(pen, o, pts, w, col, b);
        }
        let at = along(pts, 6.0 * z);
        // jedes `n`-te Stück, ohne die Enden
        let every = |n: usize, from: usize| at.iter().enumerate().filter(move |(k, _)| k % n == from).filter(|(k, _)| *k > 0 && k + 1 < at.len()).map(move |(k, v)| (k / n, v.0, v.1));
        match o {
            Idea::Easter => {
                ribbon(pen, &at, w * 1.2, w * 0.8, col);
                for (n, p, d) in every(3, 1) {
                    let s = if n % 2 == 0 { 1.0 } else { -1.0 };
                    leaf(pen, p, p + (d * 0.8 + normal(d) * s).normalized() * 12.0 * z, 2.6 * z, mix(col, Color32::WHITE, 0.15));
                }
                for (n, p, d) in every(6, 4) {
                    let s = if n % 2 == 0 { 1.0 } else { -1.0 };
                    let c = [h(0xf08fae), h(0xffc93f), h(0x7fb2ea), h(0xf59a55)][n % 4];
                    feast_things::egg(&mut Ink { pen, c: p + normal(d) * s * 5.5 * z, r: 6.2 * z }, 0.0, 0.0, 1.0, [c, Color32::WHITE, mix(c, Color32::WHITE, 0.6)]);
                }
            }
            Idea::Christmas => {
                // Tannengirlande mit Lichtern
                pen.polyline(pts, w * 0.9, mix(col, Color32::BLACK, 0.25), false);
                for (k, (p, d)) in along(pts, 2.6 * z).iter().enumerate() {
                    for s in [-1.0, 1.0] {
                        let t = *p + (*d * 0.9 + normal(*d) * s).normalized() * (5.6 + 1.6 * (k % 3) as f32) * z;
                        pen.polyline(&[*p, t], 1.3 * z, if k % 2 == 0 { col } else { mix(col, Color32::BLACK, 0.18) }, false);
                    }
                }
                for (n, p, d) in every(4, 2) {
                    let c = [h(0xffd257), h(0xf0524f), h(0xfff4dc), h(0x7cc7f2)][n % 4];
                    let q = p + normal(d) * if n % 2 == 0 { 3.0 } else { -3.0 } * z;
                    pen.circle(q, 4.6 * z, c.gamma_multiply(0.25), None);
                    pen.circle(q, 2.5 * z, c, None);
                }
            }
            Idea::Wedding => {
                // zwei Bänder, die sich umeinander legen, mit Herzen in den Schlaufen
                pen.polyline(&wave(pts, 4.4 * z, 46.0 * z, 0.0), w * 0.8, mix(col, Color32::WHITE, 0.45), false);
                pen.polyline(&wave(pts, 4.4 * z, 46.0 * z, PI), w * 0.8, col, false);
                for (n, p, _) in every(4, 2) {
                    let c = if n % 2 == 0 { h(0xe58fa2) } else { h(0xf3b9c4) };
                    Ink { pen, c: p, r: z }.heart(c, 0.0, 0.0, 4.4);
                }
            }
            Idea::Party => {
                for (c, f, len) in [(h(0xffc62e), 0.0, 40.0), (h(0x2fb6da), PI * 0.66, 40.0), (h(0xf0438a), PI * 1.33, 40.0)] {
                    pen.polyline(&wave(pts, 5.4 * z, len * z, f), w * 0.72, c, false);
                }
                for (n, p, d) in every(3, 1) {
                    let q = p + normal(d) * if n % 2 == 0 { 10.0 } else { -10.0 } * z;
                    pen.circle(q, 1.8 * z, [h(0x7a5cf0), h(0x37b36b), h(0xff8a55)][n % 3], None);
                }
            }
            Idea::Concert => {
                // Pegelbalken
                pen.polyline(pts, w * 0.45, mix(col, self.theme.background, 0.35), false);
                for (k, (p, d)) in along(pts, 4.6 * z).iter().enumerate() {
                    let t = k as f32;
                    let up = (2.0 + 7.0 * ((t * 0.55).sin() * (t * 0.23 + 1.0).cos()).abs()) * z;
                    let c = mix(h(0xff5fb8), h(0x5fd0ff), 0.5 + 0.5 * (t * 0.16).sin());
                    pen.polyline(&[*p - normal(*d) * up, *p + normal(*d) * up], 2.5 * z, c, false);
                }
            }
            Idea::Festival => {
                for (c, f) in [(h(0xff6fc0), 0.0), (h(0x6fe3f5), PI * 0.66), (h(0xffd560), PI * 1.33)] {
                    let v = wave(pts, 4.2 * z, 56.0 * z, f);
                    pen.polyline(&v, w * 2.0, c.gamma_multiply(0.2), false);
                    pen.polyline(&v, w * 0.7, c, false);
                }
                for (n, p, d) in every(5, 2) {
                    sparkle(pen, p + normal(d) * if n % 2 == 0 { 7.0 } else { -7.0 } * z, 5.4 * z, h(0xfff3c4));
                }
            }
            Idea::Hiking => {
                // Weg mit Fußspuren
                pen.polyline(pts, w * 2.1, mix(col, self.theme.background, 0.45), false);
                for (k, (p, d)) in along(pts, 9.0 * z).iter().enumerate() {
                    let q = *p + normal(*d) * if k % 2 == 0 { 2.5 } else { -2.5 } * z;
                    let c = mix(col, Color32::BLACK, 0.35);
                    pen.polygon(&ellipse(q + *d * 1.4 * z, *d, 2.7 * z, 1.6 * z), c);
                    pen.circle(q - *d * 2.6 * z, 1.3 * z, c, None);
                }
            }
            Idea::Mountains => {
                pen.polyline(pts, w * 0.9, col, false);
                for (n, p, d) in every(3, 1) {
                    let up = if normal(d).y > 0.0 { -normal(d) } else { normal(d) };
                    let k = [11.0, 7.5, 9.5][n % 3] * z;
                    pen.polygon(&[p - d * k * 0.75, p + d * k * 0.75, p + up * k], col);
                    pen.polygon(&[p + up * k * 0.58 - d * k * 0.31, p + up * k * 0.58 + d * k * 0.31, p + up * k], Color32::WHITE);
                }
            }
            Idea::Travel => {
                dashed_polyline(pen, pts, w * 0.9, col, Some((8.0 * z, 6.0 * z)));
                if let Some((p, d)) = at.get(at.len() / 2) {
                    pen.circle(*p, 11.0 * z, self.theme.background, None);
                    outing_things::plane(&mut Ink { pen, c: *p, r: 10.0 * z }, 0.0, 0.0, 1.0, d.y.atan2(d.x).to_degrees(), col);
                }
            }
            Idea::Seaside => {
                // gedrehtes Tau
                pen.polyline(pts, w * 1.7, mix(col, Color32::BLACK, 0.25), false);
                pen.polyline(pts, w * 1.35, col, false);
                for (p, d) in along(pts, 5.0 * z) {
                    let n = normal(d) * w * 0.62;
                    pen.polyline(&[p + n - d * 2.4 * z, p - n + d * 2.4 * z], 1.2 * z, mix(col, Color32::BLACK, 0.32), false);
                }
            }
            Idea::Sunrise => {
                let n = at.len().max(2) as f32;
                for (k, v) in at.windows(2).enumerate() {
                    let t = k as f32 / n;
                    for (d, c) in [(-0.8, mix(h(0xffc63f), h(0xf28aa0), t)), (0.0, mix(h(0xff9d3f), h(0xe57fb0), t)), (0.8, mix(h(0xf2774f), h(0xb58ad8), t))] {
                        pen.polyline(&[v[0].0 + normal(v[0].1) * d * w, v[1].0 + normal(v[1].1) * d * w], w * 0.86, c, false);
                    }
                }
            }
            Idea::Sunset => {
                for (k, a) in [(5.0, 0.12), (3.0, 0.22)] {
                    pen.polyline(pts, w * k, h(0xff7a4f).gamma_multiply(a), false);
                }
                pen.polyline(pts, w * 1.1, col, false);
                pen.polyline(pts, w * 0.35, h(0xfff0c0), false);
            }
            Idea::Church => {
                // Glasstücke, in Blei gefasst
                pen.polyline(pts, w * 2.0, h(0x4b4256), false);
                let v = along(pts, 13.0 * z);
                for (k, s) in v.windows(2).enumerate() {
                    let c = [h(0x4f7fc4), h(0xf0bd48), h(0xd9534f), h(0x5aa873), h(0x8a67c4)][k % 5];
                    pen.polyline(&[s[0].0.lerp(s[1].0, 0.1), s[0].0.lerp(s[1].0, 0.9)], w * 1.25, c, false);
                }
            }
            Idea::Mosque => {
                pen.polyline(&beside(&at, 1.6 * z), w * 0.45, col, false);
                pen.polyline(&beside(&at, -1.6 * z), w * 0.45, col, false);
                for (n, p, d) in every(3, 1) {
                    let k = if n % 2 == 0 { 6.4 } else { 4.4 } * z;
                    let c = if n % 2 == 0 { h(0x1f8a8c) } else { col };
                    pen.polygon(&[p - d * k, p + normal(d) * k * 0.8, p + d * k, p - normal(d) * k * 0.8], c);
                    pen.polygon(&[p - d * k * 0.45, p + normal(d) * k * 0.36, p + d * k * 0.45, p - normal(d) * k * 0.36], self.theme.background);
                }
            }
            Idea::City => {
                pen.polyline(pts, w * 1.9, mix(col, Color32::WHITE, 0.55), false);
                pen.polyline(pts, w * 1.55, col, false);
                dashed_polyline(pen, pts, w * 0.24, Color32::WHITE, Some((8.0 * z, 6.0 * z)));
            }
            Idea::Countryside => {
                // Ähre
                pen.polyline(pts, w * 0.9, mix(col, Color32::BLACK, 0.12), false);
                for (n, p, d) in every(2, 1) {
                    for s in [-1.0, 1.0] {
                        leaf(pen, p, p + (d * 1.2 + normal(d) * s).normalized() * 11.0 * z, 2.7 * z, if n % 2 == 0 { col } else { h(0xe8b64a) });
                    }
                }
            }
            Idea::River => {
                ribbon(pen, &at, w * 2.6, w * 1.2, mix(col, h(0x2f7f5a), 0.25));
                ribbon(pen, &at, w * 2.1, w * 0.85, col);
                let v = wave(pts, 2.6 * z, 44.0 * z, 0.0);
                dashed_polyline(pen, &v, 1.4 * z, mix(col, Color32::WHITE, 0.7), Some((14.0 * z, 9.0 * z)));
            }
        }
    }

    /// Dünne Linie zu einem Text, am Ende ein kleines Zeichen.
    fn idea_twig(&self, pen: &mut dyn Pen, o: Idea, pts: &[Pos2], w: f32, col: Color32, b: Pos2) {
        let z = self.z;
        match o {
            Idea::Hiking | Idea::Travel => dashed_polyline(pen, pts, w * 0.9, col, Some((5.0 * z, 3.6 * z))),
            Idea::Party => pen.polyline(&wave(pts, 1.8 * z, 17.0 * z, 0.0), w * 0.9, col, false),
            Idea::River => pen.polyline(&wave(pts, 1.4 * z, 26.0 * z, 0.0), w, col, false),
            _ => pen.polyline(pts, w * 0.9, col, false),
        }
        // Farbe wechselt mit der Höhe, damit eine Reihe nicht eintönig wird
        let n = (b.y / z * 0.05).rem_euclid(4.0) as usize % 4;
        let mut i = Ink { pen, c: b, r: z };
        match o {
            Idea::Easter => {
                let c = [h(0xf08fae), h(0xffc93f), h(0x7fb2ea), h(0xf59a55)][n];
                feast_things::egg(&mut i, 0.0, 0.0, 4.8, [c, Color32::WHITE, c]);
            }
            Idea::Christmas => {
                i.dot([h(0xf0524f), h(0xffd257), h(0xf0524f), h(0xfff4dc)][n], 0.0, 0.0, 4.0);
                i.dot(Color32::from_white_alpha(180), -1.2, -1.3, 1.0);
            }
            Idea::Wedding => i.heart(h(0xe58fa2), 0.0, 0.0, 4.6),
            Idea::Party => i.dot([h(0xf0438a), h(0xffb81f), h(0x2fb6da), h(0x7a5cf0)][n], 0.0, 0.0, 3.4),
            Idea::Concert => {
                i.tilt(col, -0.6, 0.6, 3.4, 2.5, -20.0);
                i.line(col, 1.1, &[(2.2, 0.2), (2.2, -7.6), (4.6, -5.6)]);
            }
            Idea::Festival => sparkle(i.pen, b, 6.4 * z, h(0xffe08a)),
            Idea::Hiking => {
                // Wegzeichen
                i.bar(Color32::WHITE, (-3.8, -3.8), (3.8, 3.8), 1.0);
                i.bar(h(0xc2412d), (-3.8, -1.3), (3.8, 1.3), 0.0);
                i.pen.rect(Rect::from_center_size(b, vec2(7.6, 7.6) * z), z, Color32::TRANSPARENT, Some((0.7 * z, h(0x8f7a5c))));
            }
            Idea::Mountains => {
                i.poly(col, &[(-4.6, 3.4), (0.0, -4.4), (4.6, 3.4)]);
                i.poly(Color32::WHITE, &[(-1.6, -1.6), (0.0, -4.4), (1.6, -1.6)]);
            }
            Idea::Travel => {
                i.poly(col, &[(-3.0, -1.6), (3.0, -1.6), (0.0, 4.4)]);
                i.dot(col, 0.0, -2.4, 3.4);
                i.dot(Color32::WHITE, 0.0, -2.4, 1.3);
            }
            Idea::Seaside => {
                i.dot(Color32::WHITE, 0.0, 0.0, 4.6);
                for t in [-35.0, 55.0, 145.0, 235.0] {
                    i.arc(h(0xe0503f), 2.4, 0.0, 0.0, 3.5, (t, t + 48.0));
                }
                i.dot(self.theme.background, 0.0, 0.0, 1.8);
            }
            Idea::Sunrise => outing_things::half_sun(&mut i, 0.0, 2.0, 5.4, h(0xffb52e), h(0xf07f4a)),
            Idea::Sunset => {
                i.dot(h(0xff7a4f).gamma_multiply(0.35), 0.0, 0.0, 5.2);
                i.dot(h(0xffd98a), 0.0, 0.0, 3.0);
            }
            Idea::Church => {
                let c = [h(0x4f7fc4), h(0xd9534f), h(0xe0a62e), h(0x5aa873)][n];
                for (x, y) in [(-2.0, 0.0), (2.0, 0.0), (0.0, -2.0), (0.0, 2.0)] {
                    i.dot(h(0x4b4256), x, y, 2.5);
                }
                for (x, y) in [(-2.0, 0.0), (2.0, 0.0), (0.0, -2.0), (0.0, 2.0)] {
                    i.dot(c, x, y, 1.7);
                }
            }
            Idea::Mosque => {
                place_things::star8(&mut i, 0.0, 0.0, 5.0, h(0x1f8a8c));
                i.dot(self.theme.background, 0.0, 0.0, 1.7);
            }
            Idea::City => {
                i.bar(h(0x3a5f94), (-3.4, -4.0), (3.4, 4.0), 0.8);
                for (x, y) in [(-1.4, -1.9), (1.4, -1.9), (-1.4, 1.3), (1.4, 1.3)] {
                    i.bar(h(0xffe39a), (x - 0.7, y - 0.9), (x + 0.7, y + 0.9), 0.0);
                }
            }
            Idea::Countryside => {
                for (x, y) in [(4.8, -3.2), (4.8, 3.2), (6.0, 0.0)] {
                    i.leaf(h(0xdfa52f), (-3.4, 0.0), (x, y), 1.5);
                }
            }
            Idea::River => {
                i.blob(col, (0.0, -5.4), &[[(1.4, -2.4), (3.6, -0.6), (3.4, 1.4)], [(3.0, 4.8), (-3.0, 4.8), (-3.4, 1.4)], [(-3.6, -0.6), (-1.4, -2.4), (0.0, -5.4)]]);
                i.arc(Color32::WHITE, 0.8, 0.0, 1.2, 1.9, (100.0, 170.0));
            }
        }
    }

    pub(super) fn idea_node(&self, pen: &mut dyn Pen, o: Idea, p: &Plate) {
        if p.depth == 0 {
            return match o {
                Idea::Easter | Idea::Christmas | Idea::Wedding | Idea::Party | Idea::Concert | Idea::Festival => self.feast(pen, o, p),
                Idea::Hiking | Idea::Mountains | Idea::Travel | Idea::Seaside | Idea::Sunrise | Idea::Sunset => self.outing(pen, o, p),
                Idea::Church | Idea::Mosque | Idea::City | Idea::Countryside | Idea::River => self.place(pen, o, p),
            };
        }
        self.pill(pen, p);
        let r = p.r.height().min(46.0 * self.z) * 0.62;
        let kind = self.nearest(p.fill, 6);
        let i = &mut Ink { pen, c: p.stem(-r * 0.4), r };
        match o {
            Idea::Easter => feast_things::easter(i, kind),
            Idea::Christmas => feast_things::christmas(i, kind),
            Idea::Wedding => feast_things::wedding(i, kind),
            Idea::Party => feast_things::party(i, kind),
            Idea::Concert => show_things::concert(i, kind),
            Idea::Festival => show_things::festival(i, kind),
            Idea::Hiking => outing_things::hiking(i, kind),
            Idea::Mountains => outing_things::mountains(i, kind),
            Idea::Travel => outing_things::travel(i, kind),
            Idea::Seaside => outing_things::seaside(i, kind),
            Idea::Sunrise => outing_things::sunrise(i, kind),
            Idea::Sunset => outing_things::sunset(i, kind),
            Idea::Church => place_things::church(i, kind),
            Idea::Mosque => place_things::mosque(i, kind),
            Idea::City => place_things::city(i, kind),
            Idea::Countryside => place_things::countryside(i, kind),
            Idea::River => place_things::river(i, kind),
        }
    }

    /// Halbe Höhe des Inhalts der Mitte auf dem Bildschirm; Bilder lassen diesen Streifen frei.
    pub(super) fn root_half(&self) -> f32 {
        let id = self.map.root;
        let (_, high) = super::super::with_node_font(self.map, id, || super::super::node_size::content_size(self.map, id, 0, &(self.lines)(id), self.text_w, self.images));
        high * self.z / 2.0
    }
}

/// Fläche des Kreises unterhalb von `y`; die Oberkante wellt sich um `amp`.
fn below(i: &mut Ink, col: Color32, k: f32, y: f32, amp: f32, turns: f32) {
    let from = (y / k).clamp(-0.98, 0.98).asin();
    let edge = (k * k - y * y).max(0.0).sqrt();
    let mut v: Vec<(f32, f32)> = (0..=40).map(|n| from + (PI - 2.0 * from) * n as f32 / 40.0).map(|t| (k * t.cos(), k * t.sin())).collect();
    v.extend((1..36).map(|n| n as f32 / 36.0).map(|t| (-edge + 2.0 * edge * t, y - amp * (t * turns * TAU).sin() * (t * PI).sin())));
    i.poly(col, &v);
}
