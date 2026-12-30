//! Köpfe der Tiere von vorn, dazu Glocke und Kleeblatt.

use super::*;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Head {
    /// Küken, das aus dem Ei schlüpft
    Chick,
    Hen,
    Pig,
    Cow,
    Sheep,
    Duck,
    Horse,
}

impl Head {
    /// Reihenfolge der Hauptäste im Design „Bauernhof“.
    pub(super) const ALL: [Head; 6] = [Head::Hen, Head::Pig, Head::Cow, Head::Sheep, Head::Duck, Head::Horse];
}

const INK: Color32 = Color32::from_rgb(0x2b, 0x1d, 0x18);
const RIGHT: egui::Vec2 = egui::Vec2::new(1.0, 0.0);
const DOWN: egui::Vec2 = egui::Vec2::new(0.0, 1.0);

/// Zwei Augen mit Glanzpunkt, `x` seitlich der Mitte.
pub(in super::super) fn eyes(pen: &mut dyn Pen, c: Pos2, x: f32, r: f32) {
    for s in [-1.0, 1.0] {
        let q = c + vec2(x * s, 0.0);
        pen.circle(q, r * 1.25, Color32::from_white_alpha(210), None);
        pen.circle(q, r, INK, None);
        pen.circle(q - vec2(r, r) * 0.32, r * 0.3, Color32::WHITE, None);
    }
}

/// Glocke mit Mitte `c`.
pub(super) fn bell(pen: &mut dyn Pen, c: Pos2, r: f32) {
    let (gold, dark) = (Color32::from_rgb(0xe2, 0xa9, 0x36), Color32::from_rgb(0xa8, 0x72, 0x18));
    let at = |v: &[(f32, f32)]| -> Vec<Pos2> { v.iter().map(|(x, y)| c + vec2(*x, *y) * r).collect() };
    pen.circle(c + vec2(0.0, 0.92) * r, r * 0.2, dark, None);
    pen.circle(c - vec2(0.0, 0.78) * r, r * 0.2, Color32::TRANSPARENT, Some((r * 0.13, dark)));
    let body = [(-0.42, -0.66), (0.42, -0.66), (0.6, -0.5), (0.74, 0.2), (0.92, 0.74), (0.88, 0.84), (-0.88, 0.84), (-0.92, 0.74), (-0.74, 0.2), (-0.6, -0.5)];
    pen.fill_shape(&at(&body), gold);
    let mut ring = at(&body);
    ring.extend(ring.first().copied());
    pen.polyline(&ring, r * 0.09, dark, false);
    pen.polyline(&at(&[(-0.78, 0.5), (0.78, 0.5)]), r * 0.1, dark, false);
    pen.polyline(&at(&[(-0.4, -0.38), (-0.5, 0.22)]), r * 0.13, mix(gold, Color32::WHITE, 0.6), false);
}

/// Vierblättriges Kleeblatt, um `turn` gedreht.
pub(super) fn clover(pen: &mut dyn Pen, c: Pos2, r: f32, turn: f32, col: Color32) {
    let stem = vec2((turn + 0.8).cos(), (turn + 0.8).sin());
    pen.polyline(&bezier_points([c, c + stem * r * 0.5, c + stem * r + normal(stem) * r * 0.1, c + stem * r * 1.35 + normal(stem) * r * 0.35], 8), r * 0.11, col, false);
    for k in 0..4 {
        let t = turn + k as f32 / 4.0 * TAU;
        let d = vec2(t.cos(), t.sin());
        // Herz aus zwei Kreisen und einer Spitze
        for s in [-1.0, 1.0] {
            pen.circle(c + (d * 0.68 + normal(d) * s * 0.23) * r, r * 0.3, col, None);
        }
        pen.polygon(&[c, c + (d * 0.55 + normal(d) * 0.47) * r, c + (d * 0.8) * r, c + (d * 0.55 - normal(d) * 0.47) * r], col);
        pen.polyline(&[c + d * r * 0.12, c + d * r * 0.7], r * 0.04, mix(col, Color32::WHITE, 0.4), false);
    }
}

/// Tierkopf mit Mitte `c` und Halbmesser `r`; Schweine und Eierschalen nehmen
/// die Farbe `tint` des Asts an.
pub(super) fn head(pen: &mut dyn Pen, kind: Head, c: Pos2, r: f32, tint: Color32) {
    let v = |x: f32, y: f32| c + vec2(x, y) * r;
    let both = [-1.0f32, 1.0];
    let edge = |k: Color32| mix(k, INK, 0.45);
    let lw = r * 0.07;
    match kind {
        Head::Chick => {
            let yellow = Color32::from_rgb(0xff, 0xd2, 0x3f);
            for x in [-0.2, 0.02, 0.24] {
                pen.polyline(&[v(0.02, -0.62), v(x, -1.02)], r * 0.09, edge(yellow), false);
            }
            pen.circle(v(0.0, -0.14), r * 0.66, yellow, Some((lw, edge(yellow))));
            // Schale: unten rund, oben gezackt
            let shell = mix(tint, Color32::WHITE, 0.3);
            let mut ring: Vec<Pos2> = (0..=24).map(|k| k as f32 / 24.0 * PI).map(|t| v(0.84 * t.cos(), 0.16 + 0.88 * t.sin())).collect();
            ring.extend([(-0.62, 0.4), (-0.4, 0.14), (-0.2, 0.42), (0.02, 0.18), (0.22, 0.42), (0.44, 0.14), (0.64, 0.38), (0.84, 0.16)].map(|(x, y)| v(x, y)));
            pen.fill_shape(&ring, shell);
            pen.polyline(&ring, lw * 1.1, mix(tint, HIDE, 0.5), false);
            for (x, y) in [(-0.4, 0.62), (0.1, 0.8), (0.46, 0.58)] {
                pen.circle(v(x, y), r * 0.05, mix(tint, HIDE, 0.35), None);
            }
            pen.polygon(&[v(-0.16, -0.08), v(0.0, -0.19), v(0.16, -0.08), v(0.0, 0.1)], BEAK);
            eyes(pen, v(0.0, -0.26), r * 0.3, r * 0.1);
        }
        Head::Hen => {
            for (x, y, s) in [(-0.34, -0.88, 0.25), (0.0, -1.05, 0.3), (0.34, -0.88, 0.25)] {
                pen.circle(v(x, y), r * s, COMB, None);
            }
            let white = Color32::from_rgb(0xff, 0xfb, 0xf2);
            pen.circle(c, r * 0.88, white, Some((lw, edge(STRAW))));
            for s in both {
                pen.polygon(&ellipse(v(0.14 * s, 0.56), DOWN, r * 0.27, r * 0.14), COMB);
            }
            pen.polygon(&[v(-0.28, 0.12), v(0.0, -0.1), v(0.28, 0.12), v(0.0, 0.46)], BEAK);
            pen.polyline(&[v(-0.24, 0.13), v(0.24, 0.13)], r * 0.05, edge(BEAK), false);
            eyes(pen, v(0.0, -0.2), r * 0.42, r * 0.12);
        }
        Head::Pig => {
            let skin = mix(tint, Color32::from_rgb(0xf7, 0x9f, 0xb0), 0.55);
            let dark = mix(skin, Color32::from_rgb(0xc0, 0x48, 0x66), 0.5);
            for s in both {
                pen.polygon(&[v(0.3 * s, -0.72), v(0.82 * s, -1.08), v(0.86 * s, -0.36)], dark);
                pen.polygon(&[v(0.46 * s, -0.7), v(0.74 * s, -0.9), v(0.78 * s, -0.46)], mix(skin, dark, 0.4));
            }
            pen.circle(c, r * 0.9, skin, Some((lw, dark)));
            pen.polygon(&ellipse(v(0.0, 0.26), RIGHT, r * 0.42, r * 0.3), dark);
            pen.polygon(&ellipse(v(0.0, 0.24), RIGHT, r * 0.36, r * 0.24), mix(skin, dark, 0.35));
            for s in both {
                pen.polygon(&ellipse(v(0.14 * s, 0.24), DOWN, r * 0.11, r * 0.065), edge(dark));
            }
            eyes(pen, v(0.0, -0.24), r * 0.42, r * 0.12);
        }
        Head::Cow => {
            let white = Color32::from_rgb(0xff, 0xfd, 0xf8);
            for s in both {
                leaf(pen, v(0.5 * s, -0.42), v(1.18 * s, -0.5), r * 0.2, HIDE);
                pen.polygon(&[v(0.22 * s, -0.82), v(0.5 * s, -1.22), v(0.56 * s, -0.7)], Color32::from_rgb(0xe0, 0xc8, 0x92));
            }
            pen.polygon(&ellipse(c, DOWN, r * 0.98, r * 0.82), HIDE);
            pen.polygon(&ellipse(c, DOWN, r * 0.91, r * 0.75), white);
            // Fleck um das rechte Auge
            pen.polygon(&ellipse(v(0.36, -0.3), vec2(0.5, 1.0), r * 0.42, r * 0.3), HIDE);
            let pink = Color32::from_rgb(0xf2, 0xbd, 0xb0);
            pen.polygon(&ellipse(v(0.0, 0.5), RIGHT, r * 0.62, r * 0.4), pink);
            for s in both {
                pen.circle(v(0.26 * s, 0.45), r * 0.09, edge(pink), None);
            }
            eyes(pen, v(0.0, -0.22), r * 0.36, r * 0.12);
        }
        Head::Sheep => {
            let wool = Color32::from_rgb(0xfb, 0xf6, 0xea);
            let puffs = || (0..9).map(|k| k as f32 / 9.0 * TAU).map(|t| v(t.cos() * 0.68, t.sin() * 0.66 - 0.1));
            for q in puffs() {
                pen.circle(q, r * 0.4, mix(wool, HIDE, 0.42), None);
            }
            for q in puffs() {
                pen.circle(q, r * 0.34, wool, None);
            }
            pen.circle(v(0.0, -0.1), r * 0.62, wool, None);
            let face = Color32::from_rgb(0x5a, 0x46, 0x3e);
            for s in both {
                leaf(pen, v(0.34 * s, -0.12), v(0.92 * s, 0.12), r * 0.17, face);
            }
            pen.polygon(&ellipse(v(0.0, 0.2), DOWN, r * 0.62, r * 0.45), face);
            for (x, y) in [(-0.24, -0.38), (0.0, -0.46), (0.24, -0.38)] {
                pen.circle(v(x, y), r * 0.22, wool, None);
            }
            pen.polyline(&[v(-0.12, 0.5), v(0.0, 0.58), v(0.12, 0.5)], r * 0.06, mix(face, Color32::WHITE, 0.55), false);
            eyes(pen, v(0.0, 0.08), r * 0.2, r * 0.1);
        }
        Head::Duck => {
            let green = Color32::from_rgb(0x2f, 0x7d, 0x5c);
            pen.polyline(&[v(0.0, -0.8), v(0.08, -1.08), v(0.3, -1.1)], r * 0.13, green, false);
            pen.circle(c, r * 0.88, green, Some((lw, edge(green))));
            let gloss: Vec<Pos2> = (0..=8).map(|j| (205.0 + 8.0 * j as f32).to_radians()).map(|t| v(t.cos() * 0.66, t.sin() * 0.66)).collect();
            pen.polyline(&gloss, r * 0.09, mix(green, Color32::WHITE, 0.4), false);
            pen.polygon(&ellipse(v(0.0, 0.32), RIGHT, r * 0.56, r * 0.25), edge(BEAK));
            pen.polygon(&ellipse(v(0.0, 0.28), RIGHT, r * 0.52, r * 0.22), Color32::from_rgb(0xf7, 0xb5, 0x2e));
            for s in both {
                pen.circle(v(0.13 * s, 0.2), r * 0.045, edge(BEAK), None);
            }
            eyes(pen, v(0.0, -0.22), r * 0.4, r * 0.13);
        }
        Head::Horse => {
            let coat = Color32::from_rgb(0xa8, 0x68, 0x3c);
            let mane = Color32::from_rgb(0x4e, 0x2f, 0x20);
            for s in both {
                leaf(pen, v(0.34 * s, -0.6), v(0.56 * s, -1.2), r * 0.2, edge(coat));
                leaf(pen, v(0.37 * s, -0.66), v(0.53 * s, -1.08), r * 0.11, Color32::from_rgb(0xe0, 0xae, 0x8e));
            }
            pen.polygon(&ellipse(v(0.0, -0.12), DOWN, r * 0.92, r * 0.72), edge(coat));
            pen.polygon(&ellipse(v(0.0, -0.12), DOWN, r * 0.86, r * 0.66), coat);
            pen.polygon(&[v(-0.1, -0.55), v(0.1, -0.55), v(0.17, 0.4), v(-0.17, 0.4)], Color32::from_rgb(0xfb, 0xf4, 0xe8));
            pen.polygon(&ellipse(v(0.0, 0.56), RIGHT, r * 0.54, r * 0.38), edge(coat));
            pen.polygon(&ellipse(v(0.0, 0.55), RIGHT, r * 0.49, r * 0.33), Color32::from_rgb(0xe3, 0xb9, 0x98));
            for s in both {
                pen.polygon(&ellipse(v(0.22 * s, 0.5), DOWN, r * 0.1, r * 0.065), edge(coat));
            }
            for x in [-0.26, -0.06, 0.16] {
                leaf(pen, v(x * 0.5, -1.08), v(x, -0.38), r * 0.12, mane);
            }
            eyes(pen, v(0.0, -0.12), r * 0.42, r * 0.12);
        }
    }
}
