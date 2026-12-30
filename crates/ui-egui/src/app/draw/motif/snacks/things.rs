//! Zutaten und Beläge.

use super::*;

const RIGHT: egui::Vec2 = egui::Vec2::new(1.0, 0.0);

/// Dotter mit Glanzlicht, Halbachsen `a`.
pub(super) fn yolk_ball(pen: &mut dyn Pen, c: Pos2, a: egui::Vec2, col: Color32) {
    pen.polygon(&ellipse(c, RIGHT, a.x, a.y), mix(col, Color32::from_rgb(0xe0, 0x7a, 0x10), 0.35));
    pen.polygon(&ellipse(c - vec2(0.0, a.y * 0.035), RIGHT, a.x * 0.965, a.y * 0.95), col);
    let arc: Vec<Pos2> = (0..=14).map(|i| (200.0 + 4.0 * i as f32).to_radians()).map(|t| c + vec2(t.cos() * a.x, t.sin() * a.y) * 0.8).collect();
    pen.polyline(&arc, a.y.min(a.x) * 0.11, mix(col, Color32::WHITE, 0.7), false);
}

/// Kern, dessen Spitze nach innen (gegen `d`) zeigt.
pub(super) fn melon_seed(pen: &mut dyn Pen, c: Pos2, d: egui::Vec2, r: f32, col: Color32) {
    pen.polygon(&put(c, d, r, &[(-1.3, 0.0), (-0.5, -0.42), (0.1, -0.6), (0.6, -0.5), (0.9, -0.2), (0.9, 0.2), (0.6, 0.5), (0.1, 0.6), (-0.5, 0.42)]), col);
    pen.circle(c + d.normalized() * r * 0.35 - vec2(0.15, 0.2) * r, r * 0.16, Color32::from_white_alpha(150), None);
}

/// Halbe Scheibe Wassermelone, Schnittkante oben bei `c`.
pub(super) fn melon_wedge(pen: &mut dyn Pen, c: Pos2, r: f32, flesh: Color32) {
    let half = |k: f32, low: f32| -> Vec<Pos2> { (0..=24).map(|i| i as f32 / 24.0 * PI).map(|t| c + vec2(t.cos() * k, t.sin() * k + low) * r).collect() };
    pen.polygon(&half(1.0, 0.0), RIND);
    pen.polygon(&half(0.88, 0.0), Color32::from_rgb(0xf4, 0xf8, 0xdc));
    pen.polygon(&half(0.78, 0.0), flesh);
    for (x, y) in [(-0.42, 0.24), (0.0, 0.42), (0.42, 0.24), (0.0, 0.16)] {
        melon_seed(pen, c + vec2(x, y) * r, vec2(x * 0.6, 1.0), r * 0.1, SEED);
    }
}

pub(super) fn salami(pen: &mut dyn Pen, c: Pos2, r: f32) {
    let red = Color32::from_rgb(0xc2, 0x3f, 0x33);
    pen.circle(c, r, mix(red, Color32::BLACK, 0.2), None);
    pen.circle(c, r * 0.9, red, None);
    for (x, y, k) in [(-0.4, -0.3, 0.15), (0.3, -0.45, 0.11), (0.45, 0.2, 0.15), (-0.1, 0.1, 0.12), (-0.45, 0.4, 0.11), (0.1, 0.56, 0.12)] {
        pen.circle(c + vec2(x, y) * r, r * k, mix(red, Color32::WHITE, 0.5), None);
    }
}

pub(super) fn olive_ring(pen: &mut dyn Pen, c: Pos2, r: f32) {
    pen.circle(c, r, Color32::TRANSPARENT, Some((r * 0.72, OLIVE)));
    pen.polyline(&[c + vec2(-0.75, -0.7) * r, c + vec2(-0.35, -1.0) * r], r * 0.18, mix(OLIVE, Color32::WHITE, 0.45), false);
}

pub(super) fn basil(pen: &mut dyn Pen, c: Pos2, d: egui::Vec2, l: f32) {
    let (a, b) = (c - d * l * 0.6, c + d * l * 0.7);
    smooth_leaf(pen, a, b, l * 0.32, BASIL);
    pen.polyline(&[a, a.lerp(b, 0.85)], l * 0.05, mix(BASIL, Color32::WHITE, 0.4), false);
}

/// Pilz im Längsschnitt, Stiel nach `d`.
pub(super) fn mushroom(pen: &mut dyn Pen, c: Pos2, d: egui::Vec2, r: f32) {
    let (cream, brown) = (Color32::from_rgb(0xf7, 0xec, 0xd8), Color32::from_rgb(0xb0, 0x8a, 0x62));
    let cap: Vec<(f32, f32)> = (0..=16).map(|i| i as f32 / 16.0 * PI).map(|t| (0.05 - 0.75 * t.sin(), t.cos())).collect();
    pen.polygon(&put(c, d, r * 1.08, &cap), brown);
    pen.polygon(&put(c, d, r, &[(-0.1, -0.32), (0.75, -0.26), (0.85, 0.0), (0.75, 0.26), (-0.1, 0.32)]), brown);
    pen.polygon(&put(c, d, r * 0.92, &cap), cream);
    pen.polygon(&put(c, d, r * 0.9, &[(-0.1, -0.24), (0.7, -0.19), (0.78, 0.0), (0.7, 0.19), (-0.1, 0.24)]), cream);
}

/// Pizzastück: Spitze nach `d`, Belag Nr. `k`.
pub(super) fn pizza_slice(pen: &mut dyn Pen, k: usize, c: Pos2, d: egui::Vec2, r: f32) {
    let crust = Color32::from_rgb(0xdd, 0x9b, 0x4e);
    let cheese = Color32::from_rgb(0xff, 0xd9, 0x82);
    let at = |x: f32, y: f32| put(c, d, r, &[(x, y)])[0];
    let edge: Vec<Pos2> = bezier_points([at(-0.5, -0.78), at(-0.78, -0.36), at(-0.78, 0.36), at(-0.5, 0.78)], 14);
    let mut v = edge.clone();
    v.push(at(1.15, 0.0));
    let low: Vec<Pos2> = v.iter().map(|q| *q + vec2(0.0, r * 0.1)).collect();
    pen.polygon(&low, Color32::from_black_alpha(60));
    pen.polygon(&v, Color32::from_rgb(0xc4, 0x40, 0x26));
    pen.polygon(&put(c, d, r, &[(-0.55, -0.62), (1.0, 0.0), (-0.55, 0.62)]), cheese);
    pen.polyline(&edge, r * 0.27, crust, false);
    pen.polyline(&edge.iter().map(|q| *q - vec2(0.0, r * 0.05)).collect::<Vec<_>>(), r * 0.07, mix(crust, Color32::WHITE, 0.4), false);
    let spots = [(-0.24, -0.27), (-0.2, 0.27), (0.3, 0.0)];
    for (i, (x, y)) in spots.into_iter().enumerate() {
        let q = at(x, y);
        match k {
            0 => salami(pen, q, r * 0.2),
            1 => basil(pen, q, dir(i as f32 * 2.1 + 0.4), r * 0.42),
            2 => mushroom(pen, q, dir(1.3 + i as f32 * 0.5), r * 0.22),
            // Mais
            3 => {
                for (dx, dy) in [(-0.1, -0.06), (0.09, -0.09), (0.0, 0.1)] {
                    pen.circle(q + vec2(dx, dy) * r, r * 0.085, Color32::from_rgb(0xf0, 0xa8, 0x14), None);
                }
            }
            // rote Zwiebel
            4 => {
                for g in [0.2, 0.1] {
                    pen.circle(q, r * g, Color32::TRANSPARENT, Some((r * 0.05, Color32::from_rgb(0x9b, 0x3f, 0x80))));
                }
            }
            _ => olive_ring(pen, q, r * 0.12),
        }
    }
}

/// Zutat Nr. `k` eines Burgers.
pub(super) fn ingredient(pen: &mut dyn Pen, k: usize, c: Pos2, r: f32) {
    let at = |v: &[(f32, f32)]| around(c, r, v);
    pen.circle(c + vec2(0.0, 0.1) * r, r * 0.98, Color32::from_black_alpha(26), None);
    match k {
        // Tomatenscheibe
        0 => {
            pen.circle(c, r, Color32::from_rgb(0xc9, 0x33, 0x26), None);
            pen.circle(c, r * 0.86, Color32::from_rgb(0xf0, 0x6a, 0x52), None);
            for i in 0..5 {
                let d = dir((i as f32 / 5.0 - 0.25) * TAU);
                pen.polygon(&ellipse(c + d * r * 0.5, normal(d), r * 0.25, r * 0.2), Color32::from_rgb(0xd4, 0x3f, 0x2e));
                for s in [-0.09, 0.09] {
                    pen.circle(c + (d * 0.52 + normal(d) * s) * r, r * 0.05, Color32::from_rgb(0xff, 0xe0, 0x9c), None);
                }
            }
        }
        // Gurkenscheibe
        1 => {
            let ring: Vec<Pos2> = (0..60).map(|i| i as f32 / 60.0 * TAU).map(|t| c + dir(t) * r * (0.97 + 0.045 * (t * 12.0).sin())).collect();
            pen.fill_shape(&ring, Color32::from_rgb(0x5c, 0x8a, 0x2c));
            pen.circle(c, r * 0.82, Color32::from_rgb(0xd3, 0xe5, 0x8c), None);
            pen.circle(c, r * 0.5, Color32::from_rgb(0xe6, 0xf0, 0xb0), None);
            for i in 0..9 {
                let d = dir(i as f32 / 9.0 * TAU);
                pen.polygon(&ellipse(c + d * r * 0.4, d, r * 0.12, r * 0.05), Color32::from_rgb(0xa8, 0xc4, 0x56));
            }
        }
        // Käsescheibe
        2 => {
            let s = round_corners(&at(&[(0.0, -1.08), (1.08, 0.0), (0.0, 1.08), (-1.08, 0.0)]), r * 0.16);
            pen.fill_shape(&s, CHEDDAR);
            for (x, y, k) in [(-0.32, -0.12, 0.2), (0.25, -0.38, 0.13), (0.3, 0.22, 0.22), (-0.12, 0.48, 0.12)] {
                pen.circle(c + vec2(x, y) * r, r * k, Color32::from_rgb(0xe0, 0x98, 0x1a), None);
                pen.circle(c + vec2(x + 0.03, y + 0.05) * r, r * k * 0.82, Color32::from_rgb(0xee, 0xab, 0x22), None);
            }
        }
        // Zwiebelring
        3 => {
            let red = Color32::from_rgb(0x94, 0x3c, 0x7e);
            pen.circle(c, r, red, None);
            for (g, col) in [(0.88, 0.88), (0.7, 0.5), (0.62, 0.92), (0.44, 0.5), (0.36, 0.92), (0.18, 0.5)] {
                pen.circle(c, r * g, mix(red, Color32::WHITE, col), None);
            }
        }
        // Salatblatt
        4 => {
            let ring = |g: f32| -> Vec<Pos2> { (0..80).map(|i| i as f32 / 80.0 * TAU).map(|t| c + dir(t) * r * g * (0.97 + 0.09 * (t * 9.0).sin())).collect() };
            pen.fill_shape(&ring(1.0), SALAD);
            pen.fill_shape(&ring(0.74), mix(SALAD, Color32::from_rgb(0xd8, 0xf0, 0x90), 0.45));
            let rib = Color32::from_rgb(0xec, 0xf7, 0xc8);
            pen.polyline(&at(&[(0.0, 0.86), (0.0, -0.5)]), r * 0.13, rib, false);
            for (y, l) in [(0.36, 0.5), (0.0, 0.45), (-0.3, 0.3)] {
                pen.polyline(&at(&[(-l, y - 0.34), (0.0, y), (l, y - 0.34)]), r * 0.07, rib, false);
            }
        }
        // kleiner Burger
        _ => {
            let dome: Vec<Pos2> = (0..=20).map(|i| PI + i as f32 / 20.0 * PI).map(|t| c + vec2(t.cos() * 1.05, t.sin() * 0.95 - 0.02) * r).collect();
            pen.rect(Rect::from_two_pos(c + vec2(-0.96, 0.42) * r, c + vec2(0.96, 0.92) * r), r * 0.24, BUN, None);
            pen.polygon(&dome, BUN);
            for (x, y) in [(-0.45, -0.42), (0.0, -0.66), (0.45, -0.42), (0.02, -0.3)] {
                pen.polygon(&ellipse(c + vec2(x, y) * r, vec2(1.0, x), r * 0.1, r * 0.055), Color32::from_rgb(0xff, 0xf1, 0xd2));
            }
            pen.rect(Rect::from_two_pos(c + vec2(-1.02, 0.18) * r, c + vec2(1.02, 0.5) * r), r * 0.15, Color32::from_rgb(0x5e, 0x37, 0x25), None);
            pen.polyline(&wave(&at(&[(-1.05, 0.06), (1.05, 0.06)]), r * 0.07, r * 0.42, 0.0), r * 0.2, SALAD, false);
        }
    }
}
