//! Blumen, Strandsachen und Fundstücke aus dem Wald.

use super::*;

const RIGHT: egui::Vec2 = egui::Vec2::new(1.0, 0.0);

/// Blütenblatt der Länge `l` von `c` nach `d`, an der Spitze gekerbt.
pub(super) fn petal(pen: &mut dyn Pen, c: Pos2, d: egui::Vec2, l: f32, col: Color32) {
    let at = |x: f32, y: f32| c + (d * x + normal(d) * y) * l;
    let half = |s: f32| -> Vec<Pos2> {
        let mut v = bezier_points([at(0.0, 0.0), at(0.2, s * 0.3), at(0.38, s * 0.5), at(0.66, s * 0.5)], 12);
        v.extend(bezier_points([at(0.66, s * 0.5), at(0.96, s * 0.5), at(1.1, s * 0.18), at(0.92, 0.0)], 14).into_iter().skip(1));
        v
    };
    let mut v = half(-1.0);
    v.extend(half(1.0).into_iter().rev().skip(1));
    v.pop();
    pen.fill_shape(&v, col);
}

/// Kleine Kirschblüte.
pub(super) fn blossom(pen: &mut dyn Pen, c: Pos2, r: f32, turn: f32, col: Color32) {
    for i in 0..5 {
        petal(pen, c, dir(turn + i as f32 / 5.0 * TAU), r, col);
    }
    pen.circle(c, r * 0.3, mix(col, Color32::from_rgb(0xd8, 0x4c, 0x86), 0.6), None);
    pen.circle(c, r * 0.14, Color32::from_rgb(0xff, 0xdf, 0x7a), None);
}

/// Kelch aus drei Blättern mit Stiel (Tulpe, Krokus).
fn cup(pen: &mut dyn Pen, c: Pos2, r: f32, col: Color32, slim: f32) {
    let q = |x: f32, y: f32| c + vec2(x, y) * r;
    pen.polyline(&[q(0.0, 0.2), q(0.0, 1.05)], r * 0.13, GREEN, false);
    smooth_leaf(pen, q(0.0, 1.05), q(0.62, 0.05), r * 0.13, GREEN);
    smooth_leaf(pen, q(0.0, 1.05), q(-0.58, 0.2), r * 0.12, mix(GREEN, Color32::BLACK, 0.12));
    for s in [-1.0, 1.0] {
        smooth_leaf(pen, q(0.0, 0.5), q(0.56 * slim * s, -1.0), r * 0.36 * slim, mix(col, Color32::BLACK, 0.1));
    }
    smooth_leaf(pen, q(0.0, 0.52), q(0.0, -1.02), r * 0.4 * slim, col);
    pen.polyline(&[q(-0.12, -0.35), q(-0.1, 0.05)], r * 0.08, mix(col, Color32::WHITE, 0.5), false);
}

/// Frühlingsblume Nr. `k`.
pub(super) fn spring_flower(pen: &mut dyn Pen, k: usize, c: Pos2, r: f32) {
    let round = |pen: &mut dyn Pen, n: usize, l: f32, w: f32, col: Color32| {
        for i in 0..n {
            let d = dir((i as f32 / n as f32 - 0.25) * TAU);
            pen.polygon(&ellipse(c + d * r * l * 0.55, d, r * l * 0.46, r * w), if i % 2 == 0 { col } else { mix(col, Color32::BLACK, 0.05) });
        }
    };
    match k {
        0 => cup(pen, c, r * 1.08, Color32::from_rgb(0xe2, 0x4b, 0x55), 1.0),
        // Narzisse
        1 => {
            round(pen, 6, 1.12, 0.32, Color32::from_rgb(0xff, 0xd2, 0x2e));
            pen.circle(c, r * 0.42, Color32::from_rgb(0xf0, 0x8a, 0x1c), None);
            pen.circle(c, r * 0.28, Color32::from_rgb(0xc9, 0x5f, 0x10), None);
            for i in 0..3 {
                pen.circle(c + dir(i as f32 / 3.0 * TAU) * r * 0.1, r * 0.06, Color32::from_rgb(0xff, 0xe3, 0x7a), None);
            }
        }
        2 => cup(pen, c, r * 1.08, Color32::from_rgb(0x8b, 0x62, 0xc9), 0.8),
        // Gänseblümchen
        3 => {
            pen.circle(c, r * 0.9, Color32::from_rgb(0x9f, 0xc4, 0x82), None);
            round(pen, 14, 1.1, 0.15, Color32::WHITE);
            pen.circle(c, r * 0.36, Color32::from_rgb(0xf4, 0xbc, 0x24), None);
            pen.circle(c + vec2(-0.08, -0.1) * r, r * 0.16, Color32::from_rgb(0xff, 0xdc, 0x6a), None);
        }
        // Vergissmeinnicht
        4 => {
            for i in 0..5 {
                let d = dir((i as f32 / 5.0 - 0.25) * TAU);
                pen.circle(c + d * r * 0.58, r * 0.44, Color32::from_rgb(0x5a, 0x9f, 0xe0), None);
            }
            for i in 0..5 {
                let d = dir((i as f32 / 5.0 - 0.25) * TAU);
                pen.polyline(&[c, c + d * r * 0.5], r * 0.09, SNOW, false);
            }
            pen.circle(c, r * 0.24, Color32::from_rgb(0xf7, 0xc6, 0x30), None);
            pen.circle(c, r * 0.1, Color32::from_rgb(0xb8, 0x74, 0x14), None);
        }
        _ => {
            blossom(pen, c, r * 1.1, -0.25 * TAU, Color32::from_rgb(0xf4, 0x8c, 0xb4));
            for i in 0..10 {
                let q = c + dir(i as f32 / 10.0 * TAU) * r * 0.46;
                pen.polyline(&[c + (q - c) * 0.5, q], r * 0.05, Color32::from_rgb(0xc8, 0x3e, 0x78), false);
                pen.circle(q, r * 0.07, Color32::from_rgb(0xff, 0xdf, 0x7a), None);
            }
        }
    }
}

/// Fächermuschel.
pub(super) fn little_shell(pen: &mut dyn Pen, c: Pos2, r: f32, col: Color32) {
    let foot = c + vec2(0.0, 0.78) * r;
    let fan: Vec<Pos2> = (0..=36).map(|i| i as f32 / 36.0).map(|t| (PI * (1.08 + 0.84 * t), t)).map(|(a, t)| foot + dir(a) * r * (1.62 + 0.07 * (t * 5.0 * TAU).cos()) * vec2(0.68, 1.0)).chain([foot]).collect();
    pen.polygon(&around(foot, r, &[(-0.38, -0.16), (0.38, -0.16), (0.26, 0.16), (-0.26, 0.16)]), mix(col, Color32::BLACK, 0.12));
    pen.fill_shape(&fan, col);
    for i in 1..5 {
        let a = PI * (1.08 + 0.84 * i as f32 / 5.0);
        pen.polyline(&[foot, foot + dir(a) * r * 1.45 * vec2(0.68, 1.0)], r * 0.09, mix(col, Color32::WHITE, 0.5), false);
    }
}

/// Seestern mit runden Armen.
pub(super) fn starfish(pen: &mut dyn Pen, c: Pos2, r: f32, turn: f32, col: Color32) {
    let ring: Vec<Pos2> = (0..10).map(|i| (i as f32 / 10.0 - 0.25) * TAU + turn).enumerate().map(|(i, t)| c + dir(t) * r * if i % 2 == 0 { 1.18 } else { 0.5 }).collect();
    pen.fill_shape(&round_corners(&ring, r * 0.24), col);
    for i in 0..5 {
        let d = dir((i as f32 / 5.0 - 0.25) * TAU + turn);
        for m in [0.2, 0.45, 0.68] {
            pen.circle(c + d * r * m, r * 0.07, mix(col, Color32::WHITE, 0.6), None);
        }
    }
}

/// Strandsache Nr. `k`.
pub(super) fn beach_thing(pen: &mut dyn Pen, k: usize, c: Pos2, r: f32) {
    let at = |v: &[(f32, f32)]| around(c, r, v);
    let (red, white) = (Color32::from_rgb(0xe8, 0x4f, 0x45), Color32::from_rgb(0xff, 0xfd, 0xf6));
    match k {
        // Wasserball
        0 => {
            pen.circle(c, r, white, None);
            let hub = c + vec2(-0.22, -0.28) * r;
            for (i, col) in [red, Color32::from_rgb(0x2f, 0xa3, 0xc8), Color32::from_rgb(0xff, 0xc4, 0x2e)].into_iter().enumerate() {
                let t = i as f32 / 3.0 * TAU + 0.3;
                let mut v = vec![hub];
                v.extend((0..=12).map(|j| t + 1.05 * j as f32 / 12.0).map(|a| c + dir(a) * r));
                pen.fill_shape(&v, col);
            }
            pen.circle(hub, r * 0.2, white, None);
            pen.circle(c, r, Color32::TRANSPARENT, Some((r * 0.06, Color32::from_black_alpha(40))));
        }
        // Eis am Stiel
        1 => {
            pen.rect(Rect::from_two_pos(c + vec2(-0.13, 0.5) * r, c + vec2(0.13, 1.24) * r), r * 0.12, Color32::from_rgb(0xe0, 0xb4, 0x78), None);
            let body = |y0: f32, y1: f32| Rect::from_two_pos(c + vec2(-0.6, y0) * r, c + vec2(0.6, y1) * r);
            pen.rect(body(-1.12, 0.72), r * 0.56, Color32::from_rgb(0xf2, 0x5f, 0x86), None);
            pen.rect(body(-0.32, 0.72), r * 0.16, Color32::from_rgb(0xff, 0xb3, 0x3e), None);
            pen.rect(body(0.22, 0.72), r * 0.16, Color32::from_rgb(0x8f, 0xcf, 0x5a), None);
            pen.rect(body(-0.32, -0.1), 0.0, Color32::from_rgb(0xff, 0xb3, 0x3e), None);
            pen.rect(body(0.22, 0.4), 0.0, Color32::from_rgb(0x8f, 0xcf, 0x5a), None);
            for x in [-0.24, 0.2] {
                pen.polyline(&at(&[(x, -0.62), (x, 0.42)]), r * 0.12, Color32::from_white_alpha(90), false);
            }
        }
        // Eistüte
        2 => {
            pen.polygon(&at(&[(-0.62, 0.0), (0.62, 0.0), (0.06, 1.24), (-0.06, 1.24)]), Color32::from_rgb(0xe2, 0xa4, 0x56));
            for (a, b) in [((-0.4, 0.06), (0.22, 0.82)), ((0.02, 0.06), (0.36, 0.5)), ((0.4, 0.06), (-0.22, 0.82)), ((-0.02, 0.06), (-0.36, 0.5))] {
                pen.polyline(&at(&[a, b]), r * 0.06, Color32::from_rgb(0xb8, 0x78, 0x30), false);
            }
            for (x, y, col) in [(-0.36, -0.3, Color32::from_rgb(0xf7, 0x9c, 0xb6)), (0.36, -0.3, Color32::from_rgb(0x9b, 0xd8, 0xb0)), (0.0, -0.78, Color32::from_rgb(0xff, 0xf0, 0xc8))] {
                pen.circle(c + vec2(x, y) * r, r * 0.46, col, None);
                pen.circle(c + vec2(x - 0.15, y - 0.16) * r, r * 0.1, Color32::from_white_alpha(190), None);
            }
            pen.circle(c + vec2(0.05, -1.24) * r, r * 0.15, red, None);
        }
        3 => starfish(pen, c, r, 0.12, Color32::from_rgb(0xee, 0x7a, 0x32)),
        // Sonnenschirm
        4 => {
            let green = Color32::from_rgb(0x2f, 0xa0, 0x78);
            pen.polyline(&at(&[(0.0, -0.9), (0.0, 1.1)]), r * 0.12, Color32::from_rgb(0xa8, 0x7a, 0x4c), false);
            let rim = |x: f32| (x, 0.12 - 0.08 * (x.abs() * 1.2));
            let top: Vec<Pos2> = (0..=20).map(|i| PI + i as f32 / 20.0 * PI).map(|t| c + vec2(t.cos() * 1.12, t.sin() * 1.05 + 0.08) * r).collect();
            pen.polygon(&top, green);
            for (a, b) in [(-0.68, -0.23), (0.23, 0.68)] {
                let mut v = at(&[(0.0, -0.97)]);
                v.extend(bezier_points([c + vec2(0.0, -0.97) * r, c + vec2(b * 0.7, -0.9) * r, c + vec2(b, -0.4) * r, c + vec2(b, 0.08) * r], 10));
                v.extend(bezier_points([c + vec2(a, 0.08) * r, c + vec2(a, -0.4) * r, c + vec2(a * 0.7, -0.9) * r, c + vec2(0.0, -0.97) * r], 10));
                pen.fill_shape(&v, white);
            }
            for i in 0..5 {
                let (x, y) = rim(-0.9 + 0.45 * i as f32);
                pen.polygon(&ellipse(c + vec2(x, y - 0.04) * r, RIGHT, r * 0.225, r * 0.12), if i % 2 == 0 { green } else { white });
            }
            pen.circle(c + vec2(0.0, -1.02) * r, r * 0.1, Color32::from_rgb(0xa8, 0x7a, 0x4c), None);
        }
        _ => little_shell(pen, c, r * 0.98, Color32::from_rgb(0xee, 0x83, 0x9c)),
    }
}

/// Ahornblatt, Stiel gegen `d`.
pub(super) fn maple(pen: &mut dyn Pen, c: Pos2, d: egui::Vec2, r: f32, col: Color32) {
    let half = [(1.15, 0.0), (0.82, 0.14), (0.78, 0.3), (0.5, 0.2), (0.62, 0.62), (0.74, 0.86), (0.46, 0.8), (0.34, 0.96), (0.08, 0.6), (-0.06, 0.78), (-0.14, 0.6), (-0.42, 0.7), (-0.34, 0.36), (-0.5, 0.1)];
    let mut v = half.to_vec();
    v.extend(half.iter().rev().take(half.len() - 1).map(|(x, y)| (*x, -*y)));
    pen.polyline(&put(c, d, r, &[(-0.4, 0.0), (-1.1, 0.1)]), r * 0.1, mix(col, TWIG, 0.6), false);
    pen.fill_shape(&put(c, d, r, &v), col);
    let vein = mix(col, Color32::WHITE, 0.35);
    for q in [(0.85, 0.0), (0.46, 0.6), (0.46, -0.6), (-0.14, 0.5), (-0.14, -0.5)] {
        pen.polyline(&put(c, d, r, &[(-0.4, 0.0), q]), r * 0.055, vein, false);
    }
}

/// Eichel, Spitze nach `d`.
pub(super) fn acorn(pen: &mut dyn Pen, c: Pos2, d: egui::Vec2, r: f32, nut: Color32, cap: Color32) {
    let q = |x: f32, y: f32| put(c, d, r, &[(x, y)])[0];
    pen.polyline(&[q(-0.7, 0.0), q(-1.12, 0.12)], r * 0.16, cap, false);
    pen.polygon(&put(c, d, r, &[(-0.3, -0.56), (0.2, -0.56), (0.62, -0.38), (0.84, -0.1), (1.04, 0.0), (0.84, 0.1), (0.62, 0.38), (0.2, 0.56), (-0.3, 0.56)]), nut);
    pen.polyline(&[q(0.0, -0.28), q(0.5, -0.22)], r * 0.12, mix(nut, Color32::WHITE, 0.45), false);
    pen.polygon(&ellipse(q(-0.4, 0.0), normal(d), r * 0.72, r * 0.38), cap);
    for (x, y) in [(-0.5, -0.36), (-0.5, 0.0), (-0.5, 0.36), (-0.3, -0.18), (-0.3, 0.18)] {
        pen.circle(q(x, y), r * 0.07, mix(cap, Color32::WHITE, 0.25), None);
    }
}

/// Fundstück Nr. `k` aus dem Herbstwald.
pub(super) fn forest_find(pen: &mut dyn Pen, k: usize, c: Pos2, r: f32) {
    let at = |v: &[(f32, f32)]| around(c, r, v);
    match k {
        0 => maple(pen, c + vec2(0.0, 0.12) * r, dir(-PI / 2.0 + 0.15), r * 1.12, LEAVES[0]),
        1 => acorn(pen, c, dir(PI / 2.0 - 0.3), r * 1.02, Color32::from_rgb(0xbd, 0x7f, 0x34), Color32::from_rgb(0x7a, 0x52, 0x2c)),
        // Fliegenpilz
        2 => {
            pen.fill_shape(&round_corners(&at(&[(-0.24, -0.1), (0.24, -0.1), (0.36, 1.0), (-0.36, 1.0)]), r * 0.16), Color32::from_rgb(0xfb, 0xf0, 0xdc));
            pen.polygon(&ellipse(c + vec2(0.0, 0.28) * r, RIGHT, r * 0.38, r * 0.1), Color32::from_rgb(0xe6, 0xd4, 0xb4));
            let hat: Vec<Pos2> = (0..=24).map(|i| PI + i as f32 / 24.0 * PI).map(|t| c + vec2(t.cos() * 1.08, t.sin() * 1.05 + 0.06) * r).collect();
            pen.polygon(&ellipse(c + vec2(0.0, 0.06) * r, RIGHT, r * 1.08, r * 0.16), Color32::from_rgb(0xb0, 0x2c, 0x24));
            pen.polygon(&hat, Color32::from_rgb(0xd6, 0x3a, 0x2c));
            for (x, y, s) in [(-0.6, -0.3, 0.13), (-0.12, -0.62, 0.16), (0.42, -0.44, 0.13), (0.12, -0.18, 0.12), (0.8, -0.12, 0.08), (-0.3, -0.1, 0.07)] {
                pen.circle(c + vec2(x, y) * r, r * s, Color32::from_rgb(0xff, 0xf6, 0xe8), None);
            }
        }
        // Kastanie in der offenen Schale
        3 => {
            let green = Color32::from_rgb(0x8f, 0xa8, 0x3f);
            for i in 0..18 {
                let d = dir(i as f32 / 18.0 * TAU);
                pen.polygon(&[c + (d * 0.86 + normal(d) * 0.1) * r, c + d * r * 1.18, c + (d * 0.86 - normal(d) * 0.1) * r], green);
            }
            pen.circle(c, r * 0.96, green, None);
            pen.circle(c, r * 0.8, Color32::from_rgb(0xf4, 0xec, 0xcf), None);
            let nut = Color32::from_rgb(0x7c, 0x3b, 0x1e);
            pen.polygon(&ellipse(c + vec2(0.0, 0.03) * r, RIGHT, r * 0.68, r * 0.6), nut);
            pen.polygon(&ellipse(c + vec2(0.0, 0.42) * r, RIGHT, r * 0.36, r * 0.17), Color32::from_rgb(0xd8, 0xb4, 0x84));
            pen.polyline(&bezier_points([c + vec2(-0.42, -0.08) * r, c + vec2(-0.36, -0.3) * r, c + vec2(-0.2, -0.38) * r, c + vec2(-0.02, -0.4) * r], 8), r * 0.12, mix(nut, Color32::WHITE, 0.5), false);
        }
        // Apfel
        4 => {
            let red = Color32::from_rgb(0xc8, 0x3a, 0x30);
            for x in [-0.36, 0.36] {
                pen.polygon(&ellipse(c + vec2(x, 0.14) * r, vec2(x * 0.3, 1.0), r * 0.86, r * 0.64), red);
            }
            pen.polygon(&ellipse(c + vec2(-0.5, -0.12) * r, vec2(0.5, -1.0), r * 0.26, r * 0.11), mix(red, Color32::WHITE, 0.5));
            pen.polyline(&bezier_points([c + vec2(0.0, -0.48) * r, c + vec2(0.0, -0.8) * r, c + vec2(0.08, -0.98) * r, c + vec2(0.18, -1.12) * r], 8), r * 0.13, TWIG, false);
            smooth_leaf(pen, c + vec2(0.04, -0.72) * r, c + vec2(0.86, -1.02) * r, r * 0.17, GREEN);
        }
        // Igel
        _ => {
            let (spine, face) = (Color32::from_rgb(0x74, 0x50, 0x38), Color32::from_rgb(0xee, 0xcf, 0xa4));
            let back: Vec<Pos2> = (0..=44).map(|i| (i, 0.86 * PI + i as f32 / 44.0 * 1.16 * PI)).map(|(i, t)| c + (dir(t) * if i % 2 == 0 { 1.16 } else { 0.92 } + vec2(0.0, 0.2)) * r).collect();
            pen.fill_shape(&back, spine);
            pen.polygon(&ellipse(c + vec2(0.0, 0.42) * r, RIGHT, r * 0.86, r * 0.4), face);
            for (x, y) in [(-0.4, -0.2), (0.0, -0.42), (0.4, -0.2), (-0.62, 0.1), (-0.14, -0.06), (0.2, 0.0), (0.62, 0.1)] {
                pen.polyline(&at(&[(x, y), (x * 1.25, y - 0.24)]), r * 0.07, mix(spine, Color32::WHITE, 0.4), false);
            }
            for x in [-0.3, 0.3] {
                pen.circle(c + vec2(x, 0.34) * r, r * 0.1, Color32::from_rgb(0x2b, 0x1d, 0x14), None);
                pen.circle(c + vec2(x * 1.8, 0.52) * r, r * 0.1, Color32::from_rgb(0xec, 0xa0, 0x88), None);
            }
            pen.polygon(&ellipse(c + vec2(0.0, 0.52) * r, RIGHT, r * 0.13, r * 0.1), Color32::from_rgb(0x2b, 0x1d, 0x14));
        }
    }
}
