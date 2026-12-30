//! Zeichen der Hauptäste für China und Japan.

use super::*;

/// Lampion um (x, y) mit Höhe 2·`k`.
pub(super) fn lampion(i: &mut Ink, x: f32, y: f32, k: f32, red: Color32, gold: Color32) {
    let mut i = i.sub(x, y, k);
    i.line(gold, 0.07, &[(0.0, -1.1), (0.0, -0.7)]);
    i.line(gold, 0.09, &[(0.0, 0.7), (0.0, 1.2)]);
    i.oval(red, 0.0, 0.0, 0.92, 0.68);
    for a in [0.3, 0.64] {
        let r = i.r;
        closed(i.pen, &ellipse(i.c, vec2(1.0, 0.0), a * r, 0.67 * r), 0.045 * r, mix(red, gold, 0.6));
    }
    i.bar(gold, (-0.36, -0.8), (0.36, -0.62), 0.04);
    i.bar(gold, (-0.36, 0.62), (0.36, 0.8), 0.04);
}

/// Pagode mit `n` Stockwerken, Fuß bei (x, y), Höhe `k`.
pub(super) fn pagoda(i: &mut Ink, at: (f32, f32), k: f32, n: usize, wall: Color32, roof: Color32) {
    let mut i = i.sub(at.0, at.1, k);
    let step = 0.86 / n as f32;
    for m in 0..n {
        let t = m as f32 / n as f32;
        let (w, y) = (0.36 - 0.17 * t, -step * m as f32);
        i.bar(wall, (-w, y - step), (w, y), 0.0);
        i.bar(mix(wall, Color32::BLACK, 0.4), (-w * 0.24, y - step * 0.58), (w * 0.24, y), 0.0);
        let e = w + 0.15;
        let (a, b) = (y - step * 0.62, y - step * 1.06);
        i.blob(roof, (-e, a - 0.05), &[[(-e * 0.8, a + 0.02), (-w, a + 0.01), (0.0, a + 0.01)], [(w, a + 0.01), (e * 0.8, a + 0.02), (e, a - 0.05)], [(e * 0.8, a - 0.04), (w * 0.8, b + 0.04), (w * 0.6, b)], [(0.2 * w, b), (-0.2 * w, b), (-w * 0.6, b)], [(-w * 0.8, b + 0.04), (-e * 0.8, a - 0.04), (-e, a - 0.05)]]);
    }
    i.line(roof, 0.04, &[(0.0, -0.84), (0.0, -1.04)]);
}

pub(super) fn china(i: &mut Ink, k: usize) {
    let (red, gold) = (h(0xc62a26), h(0xe8b23a));
    match k {
        0 => pagoda(i, (0.0, 1.04), 2.1, 3, h(0xfbe3b8), red),
        // Panda
        1 => {
            let ink = h(0x26282c);
            for s in [-1.0, 1.0] {
                i.dot(ink, 0.66 * s, -0.66, 0.32);
            }
            i.oval(Color32::WHITE, 0.0, 0.06, 0.96, 0.86);
            for s in [-1.0, 1.0] {
                i.tilt(ink, 0.37 * s, -0.02, 0.29, 0.22, -52.0 * s);
                i.dot(Color32::WHITE, 0.34 * s, -0.06, 0.09);
            }
            i.oval(ink, 0.0, 0.32, 0.15, 0.1);
            i.curve(ink, 0.06, [(-0.22, 0.5), (-0.1, 0.62), (0.0, 0.58), (0.0, 0.38)]);
            i.curve(ink, 0.06, [(0.22, 0.5), (0.1, 0.62), (0.0, 0.58), (0.0, 0.38)]);
        }
        // Goldfisch
        2 => {
            let fish = h(0xe5502a);
            i.blob(mix(fish, gold, 0.5), (0.36, 0.0), &[[(0.8, -0.3), (1.0, -0.8), (1.16, -0.86)], [(1.1, -0.4), (0.96, -0.1), (1.0, 0.04)], [(1.1, 0.3), (1.1, 0.7), (1.02, 0.94)], [(0.8, 0.8), (0.6, 0.3), (0.36, 0.0)]]);
            i.leaf(mix(fish, gold, 0.5), (-0.1, -0.3), (0.42, -0.98), 0.2);
            i.leaf(mix(fish, gold, 0.5), (-0.1, 0.3), (0.3, 0.92), 0.16);
            i.oval(fish, -0.3, 0.0, 0.84, 0.54);
            for (x, y) in [(-0.2, -0.2), (0.04, 0.0), (-0.2, 0.2), (0.26, -0.2), (0.26, 0.2)] {
                i.arc(mix(fish, gold, 0.65), 0.05, x, y, 0.16, (-70.0, 70.0));
            }
            i.dot(Color32::WHITE, -0.72, -0.12, 0.16);
            i.dot(h(0x20160f), -0.74, -0.12, 0.08);
        }
        // Bambus
        3 => {
            let g = h(0x4f9a45);
            for (x, w, c) in [(-0.44, 0.24, mix(g, Color32::BLACK, 0.12)), (0.12, 0.3, g)] {
                i.line(c, w, &[(x, 1.08), (x + 0.1, -1.08)]);
                for n in 0..4 {
                    let t = 0.8 - 0.54 * n as f32;
                    let q = x + 0.05 - t * 0.046;
                    i.line(h(0xd3eda8), 0.06, &[(q - w * 0.5, t), (q + w * 0.5, t)]);
                }
            }
            for (a, b) in [((0.22, -0.3), (1.1, -0.72)), ((0.2, -0.28), (1.06, -0.12)), ((0.16, 0.3), (0.9, 0.66)), ((-0.4, 0.0), (-1.1, -0.34))] {
                i.leaf(h(0x6fb85a), a, b, 0.13);
            }
        }
        // Fächer
        4 => {
            for n in 0..11 {
                let t = (200.0 + 14.0 * n as f32).to_radians();
                let (a, b) = (dir(t - 0.125) * 1.42, dir(t + 0.125) * 1.42);
                i.poly(if n % 2 == 0 { h(0xd9385a) } else { h(0xee7f96) }, &[(0.0, 0.76), (a.x, 0.76 + a.y), (b.x, 0.76 + b.y)]);
            }
            let v = i.arc_points(0.0, 0.76, 1.3, 196.0, 344.0);
            i.pen.polyline(&v, 0.06 * i.r, gold, false);
            i.cap(h(0x7a3424), 0.0, 0.76, 0.5, (192.0, 348.0));
            for (x, y) in [(-0.44, -0.1), (0.0, -0.26), (0.44, -0.1)] {
                for n in 0..5 {
                    let d = dir(n as f32 / 5.0 * TAU) * 0.09;
                    i.dot(h(0xfff3d8), x + d.x, y + d.y, 0.07);
                }
                i.dot(gold, x, y, 0.05);
            }
        }
        // Teekanne mit blauem Muster
        _ => {
            let (white, blue) = (h(0xfbfdff), h(0x2f5fb8));
            i.arc(blue, 0.11, 0.0, -0.42, 0.58, (195.0, 345.0));
            i.curve(blue, 0.2, [(0.5, 0.36), (0.86, 0.3), (0.86, -0.1), (1.12, -0.24)]);
            i.oval(blue, 0.0, 0.3, 0.86, 0.7);
            i.oval(white, 0.0, 0.3, 0.78, 0.62);
            i.oval(blue, 0.0, -0.36, 0.38, 0.13);
            i.dot(blue, 0.0, -0.5, 0.1);
            bloom_blue(i, blue);
        }
    }
}

fn bloom_blue(i: &mut Ink, blue: Color32) {
    for n in 0..6 {
        let d = dir(n as f32 / 6.0 * TAU) * 0.34;
        i.leaf(blue, (0.0, 0.32), (d.x, 0.32 + d.y), 0.08);
    }
    i.dot(h(0xe8b23a), 0.0, 0.32, 0.08);
}

/// Fudschi mit Schneehaube; Spitze bei (x, y), halbe Breite `w`, Höhe `k`.
pub(super) fn fuji(i: &mut Ink, x: f32, y: f32, w: f32, k: f32, rock: Color32) {
    let edge = |t: f32| (0.13 + 0.87 * t.powf(1.35)) * w;
    let side = |a: f32, b: f32| -> Vec<(f32, f32)> {
        let v: Vec<f32> = (0..=14).map(|n| a + (b - a) * n as f32 / 14.0).collect();
        v.iter().map(|t| (x + edge(*t), y + k * t)).chain(v.iter().rev().map(|t| (x - edge(*t), y + k * t))).collect()
    };
    i.poly(rock, &side(0.0, 1.0));
    let mut snow: Vec<(f32, f32)> = side(0.0, 0.3).into_iter().take(15).collect();
    let e = edge(0.3);
    snow.extend([(0.66, 0.26), (0.4, 0.4), (0.12, 0.28), (-0.14, 0.44), (-0.42, 0.28), (-0.7, 0.38)].map(|(a, t)| (x + a * e, y + k * t)));
    snow.extend(side(0.0, 0.3).into_iter().skip(15));
    i.poly(Color32::WHITE, &snow);
}

/// Torii mit Fuß bei (x, y), Höhe `k`.
pub(super) fn torii(i: &mut Ink, x: f32, y: f32, k: f32, red: Color32, cap: Color32) {
    let mut i = i.sub(x, y, k);
    for s in [-1.0, 1.0] {
        i.line(red, 0.12, &[(0.44 * s, 0.0), (0.36 * s, -0.86)]);
        i.bar(cap, (0.44 * s - 0.09, -0.08), (0.44 * s + 0.09, 0.0), 0.0);
    }
    i.line(red, 0.09, &[(-0.52, -0.62), (0.52, -0.62)]);
    i.bar(red, (-0.05, -0.86), (0.05, -0.6), 0.0);
    i.blob(red, (-0.68, -0.96), &[[(-0.3, -0.88), (0.3, -0.88), (0.68, -0.96)], [(0.66, -0.88), (0.64, -0.84), (0.62, -0.8)], [(0.3, -0.76), (-0.3, -0.76), (-0.62, -0.8)], [(-0.64, -0.84), (-0.66, -0.88), (-0.68, -0.96)]]);
    i.curve(cap, 0.07, [(-0.72, -1.0), (-0.3, -0.92), (0.3, -0.92), (0.72, -1.0)]);
}

/// Kirschblüte mit gekerbten Blättern um (x, y).
pub(super) fn cherry(i: &mut Ink, x: f32, y: f32, k: f32, turn: f32, col: Color32) {
    let mut i = i.sub(x, y, k);
    for n in 0..5 {
        let d = dir(n as f32 / 5.0 * TAU + turn);
        let e = normal(d);
        let at = |a: f32, b: f32| (d.x * a + e.x * b, d.y * a + e.y * b);
        i.blob(col, (0.0, 0.0), &[[at(0.2, 0.36), at(0.7, 0.5), at(1.0, 0.16)], [at(0.94, 0.08), at(0.9, 0.04), at(0.86, 0.0)], [at(0.9, -0.04), at(0.94, -0.08), at(1.0, -0.16)], [at(0.7, -0.5), at(0.2, -0.36), (0.0, 0.0)]]);
    }
    let deep = mix(col, h(0xc2305a), 0.6);
    for n in 0..5 {
        let d = dir((n as f32 + 0.5) / 5.0 * TAU + turn) * 0.4;
        i.line(deep, 0.05, &[(0.0, 0.0), (d.x, d.y)]);
        i.dot(h(0xf2b13a), d.x, d.y, 0.07);
    }
    i.dot(deep, 0.0, 0.0, 0.12);
}

pub(super) fn japan(i: &mut Ink, k: usize) {
    let red = h(0xcf3a34);
    match k {
        0 => torii(i, 0.0, 1.04, 2.0, red, h(0x33262c)),
        1 => {
            i.dot(red, 0.46, -0.6, 0.36);
            fuji(i, 0.0, -0.66, 1.14, 1.4, h(0x3f679c));
            i.oval(Color32::from_white_alpha(230), -0.5, 0.44, 0.46, 0.1);
            i.oval(Color32::from_white_alpha(230), 0.5, 0.56, 0.44, 0.09);
        }
        2 => cherry(i, 0.0, 0.0, 1.08, -PI / 2.0, h(0xf28fb0)),
        // Sushi
        3 => {
            i.soft(h(0xfffdf8), 0.24, &[(-0.98, -0.06), (0.98, -0.06), (0.92, 0.72), (-0.92, 0.72)]);
            for (x, y) in [(-0.6, 0.4), (-0.3, 0.56), (0.34, 0.42), (0.64, 0.54)] {
                i.oval(h(0xe3ddd0), x, y, 0.1, 0.05);
            }
            i.blob(h(0xf27a4a), (-1.1, 0.14), &[[(-1.06, -0.5), (-0.4, -0.66), (0.1, -0.62)], [(0.7, -0.58), (1.12, -0.3), (1.12, 0.14)], [(0.6, 0.02), (-0.5, 0.02), (-1.1, 0.14)]]);
            for x in [-0.66, 0.3, 0.72] {
                i.curve(h(0xffd2b8), 0.07, [(x - 0.12, 0.04), (x - 0.06, -0.2), (x + 0.04, -0.36), (x + 0.14, -0.46)]);
            }
            i.bar(h(0x24382f), (-0.24, -0.64), (0.12, 0.74), 0.04);
        }
        // Matcha-Schale
        4 => {
            i.cap(h(0x4a3a34), 0.0, 0.0, 0.94, (0.0, 180.0));
            i.bar(h(0x33262c), (-0.36, 0.84), (0.36, 1.02), 0.04);
            i.oval(h(0x4a3a34), 0.0, 0.0, 0.98, 0.32);
            i.oval(h(0x86b03f), 0.0, 0.02, 0.84, 0.23);
            i.oval(h(0xaed069), -0.14, 0.0, 0.4, 0.1);
            for x in [-0.3, 0.14] {
                i.curve(h(0xfffdf8), 0.08, [(x, -0.4), (x + 0.2, -0.6), (x - 0.18, -0.8), (x + 0.04, -1.04)]);
            }
            i.curve(h(0xd9a35c), 0.07, [(-0.7, 0.4), (-0.3, 0.6), (0.2, 0.44), (0.66, 0.5)]);
        }
        // Winkekatze
        _ => {
            let ink = h(0x33262c);
            for s in [-1.0, 1.0] {
                i.poly(Color32::WHITE, &[(0.72 * s, -0.94), (0.76 * s, -0.16), (0.14 * s, -0.56)]);
                i.poly(red, &[(0.62 * s, -0.72), (0.64 * s, -0.36), (0.34 * s, -0.54)]);
            }
            i.oval(Color32::WHITE, 0.0, 0.0, 0.88, 0.72);
            for s in [-1.0, 1.0] {
                i.arc(ink, 0.08, 0.34 * s, -0.02, 0.16, (190.0, 350.0));
                for y in [0.2, 0.34] {
                    i.line(ink, 0.04, &[(0.46 * s, y), (0.86 * s, y - 0.04)]);
                }
            }
            i.poly(red, &[(-0.09, 0.12), (0.09, 0.12), (0.0, 0.22)]);
            i.curve(ink, 0.05, [(-0.2, 0.3), (-0.1, 0.4), (0.0, 0.36), (0.0, 0.2)]);
            i.curve(ink, 0.05, [(0.2, 0.3), (0.1, 0.4), (0.0, 0.36), (0.0, 0.2)]);
            i.curve(red, 0.18, [(-0.62, 0.62), (-0.3, 0.86), (0.3, 0.86), (0.62, 0.62)]);
            i.dot(h(0xf2b81f), 0.0, 0.92, 0.2);
        }
    }
}
