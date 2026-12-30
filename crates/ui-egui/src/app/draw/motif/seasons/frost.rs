//! Winterliches: Schneeflocken, Tannen, Schneehauben, Sachen für kalte Tage.

use super::*;

/// Schneeflocke mit sechs Armen.
pub(super) fn snowflake(pen: &mut dyn Pen, c: Pos2, r: f32, col: Color32, turn: f32) {
    for i in 0..6 {
        let d = dir(turn + (i as f32 / 6.0 + 0.0833) * TAU);
        pen.polyline(&[c, c + d * r], r * 0.13, col, false);
        for s in [-1.0, 1.0] {
            let q = c + d * r * 0.55;
            pen.polyline(&[q, q + (d * 0.6 + normal(d) * s * 0.75) * r * 0.36], r * 0.11, col, false);
        }
    }
}

/// Tanne mit Fuß bei `c`, Höhe `h`.
pub(super) fn fir(pen: &mut dyn Pen, c: Pos2, h: f32, col: Color32, snow: bool) {
    pen.polyline(&[c, c - vec2(0.0, h * 0.2)], h * 0.1, mix(col, TWIG, 0.7), false);
    for (y, w) in [(0.12, 0.34), (0.38, 0.27), (0.62, 0.19)] {
        let at = |x: f32, up: f32| c + vec2(x * h, -(y + up) * h);
        pen.polygon(&[at(-w, 0.0), at(w, 0.0), at(0.0, 0.4)], col);
        if snow {
            pen.polygon(&[at(-w * 0.42, 0.232), at(0.0, 0.16), at(w * 0.42, 0.232), at(0.0, 0.4)], SNOW);
        }
    }
}

/// Schnee, der oben auf einem Schild liegt und an der Unterkante in Bögen ausläuft.
pub(super) fn snow_cap(pen: &mut dyn Pen, p: &Plate, z: f32) {
    let r = p.r;
    let k = (r.height() * 0.42).min(18.0 * z);
    let (a, b) = (r.left() + k * 0.8, r.right() - k * 0.8);
    if b - a < 6.0 * z {
        return;
    }
    let y = r.top();
    let mut v = bezier_points([pos2(a - k * 0.3, y + k * 0.24), pos2(a, y - 4.5 * z), pos2(a + (b - a) * 0.3, y - 5.0 * z), pos2(a + (b - a) * 0.5, y - 4.2 * z)], 12);
    v.extend(bezier_points([pos2(a + (b - a) * 0.5, y - 4.2 * z), pos2(a + (b - a) * 0.7, y - 3.4 * z), pos2(b, y - 4.5 * z), pos2(b + k * 0.3, y + k * 0.24)], 12).into_iter().skip(1));
    let n = ((b - a) / (15.0 * z)).round().clamp(2.0, 40.0) as usize;
    let len = b - a + k * 0.6;
    v.extend((1..n * 8).rev().map(|i| i as f32 / (n * 8) as f32).map(|t| pos2(a - k * 0.3 + len * t, y + k * 0.16 + (1.7 + 1.5 * (t * n as f32 * TAU).sin() + 0.8 * (t * 9.0).cos()) * z)));
    pen.fill_shape(&v, SNOW);
}

/// Zeichen Nr. `k` für einen Winter-Hauptast.
pub(super) fn winter_thing(pen: &mut dyn Pen, k: usize, c: Pos2, r: f32) {
    let at = |v: &[(f32, f32)]| around(c, r, v);
    let red = Color32::from_rgb(0xcf, 0x43, 0x4c);
    let line = Color32::from_rgb(0x9f, 0xc0, 0xda);
    let coal = Color32::from_rgb(0x26, 0x30, 0x3c);
    match k {
        // Schneemann mit Hut
        0 => {
            pen.circle(c + vec2(0.0, 0.16) * r, r * 0.9, SNOW, Some((r * 0.07, line)));
            pen.polygon(&at(&[(-0.56, -1.2), (0.56, -1.2), (0.62, -0.52), (-0.62, -0.52)]), coal);
            pen.polyline(&at(&[(-0.86, -0.5), (0.86, -0.5)]), r * 0.17, coal, false);
            pen.polyline(&at(&[(-0.6, -0.7), (0.6, -0.7)]), r * 0.18, red, false);
            for x in [-0.32, 0.32] {
                pen.circle(c + vec2(x, 0.0) * r, r * 0.11, coal, None);
            }
            pen.polygon(&at(&[(-0.08, 0.14), (0.7, 0.3), (-0.08, 0.36)]), Color32::from_rgb(0xf0, 0x8a, 0x2c));
            for (x, y) in [(-0.36, 0.56), (-0.14, 0.68), (0.12, 0.68), (0.34, 0.56)] {
                pen.circle(c + vec2(x, y) * r, r * 0.065, coal, None);
            }
        }
        // Fäustling
        1 => {
            pen.polygon(&ellipse(c + vec2(-0.62, 0.1) * r, vec2(0.62, 0.8), r * 0.44, r * 0.25), mix(red, Color32::BLACK, 0.08));
            pen.fill_shape(&round_corners(&at(&[(-0.5, 0.6), (-0.52, -0.5), (-0.2, -1.05), (0.44, -1.05), (0.72, -0.5), (0.66, 0.6)]), r * 0.4), red);
            pen.rect(Rect::from_two_pos(c + vec2(-0.62, 0.42) * r, c + vec2(0.78, 0.98) * r), r * 0.18, SNOW, Some((r * 0.05, line)));
            snowflake(pen, c + vec2(0.1, -0.3) * r, r * 0.42, SNOW, 0.0);
        }
        // Tanne
        2 => {
            pen.circle(c, r, mix(SNOW, line, 0.25), Some((r * 0.07, line)));
            fir(pen, c + vec2(0.0, 0.76) * r, r * 1.56, Color32::from_rgb(0x2f, 0x7d, 0x5c), true);
        }
        // Schneeflocke
        3 => {
            pen.circle(c, r, Color32::from_rgb(0x4d, 0x7f, 0xb8), Some((r * 0.07, SNOW)));
            snowflake(pen, c, r * 0.76, SNOW, 0.0);
        }
        // Tasse Kakao
        4 => {
            for x in [-0.3, 0.12] {
                pen.polyline(&bezier_points([c + vec2(x, -0.62) * r, c + vec2(x + 0.24, -0.82) * r, c + vec2(x - 0.2, -1.0) * r, c + vec2(x + 0.06, -1.24) * r], 10), r * 0.1, Color32::from_white_alpha(200), false);
            }
            let cup = Color32::from_rgb(0xd9, 0x5f, 0x4a);
            pen.circle(c + vec2(0.78, 0.2) * r, r * 0.3, Color32::TRANSPARENT, Some((r * 0.16, cup)));
            pen.fill_shape(&round_corners(&at(&[(-0.86, -0.44), (0.76, -0.44), (0.66, 0.92), (-0.76, 0.92)]), r * 0.24), cup);
            pen.polygon(&ellipse(c + vec2(-0.05, -0.44) * r, vec2(1.0, 0.0), r * 0.81, r * 0.2), Color32::from_rgb(0x6a, 0x3c, 0x26));
            for (x, y) in [(-0.3, -0.5), (0.1, -0.44), (0.36, -0.52)] {
                pen.rect(Rect::from_center_size(c + vec2(x, y) * r, vec2(0.26, 0.2) * r), r * 0.06, SNOW, None);
            }
            pen.polyline(&at(&[(-0.8, 0.3), (-0.42, 0.06), (-0.05, 0.3), (0.32, 0.06), (0.7, 0.3)]), r * 0.12, SNOW, false);
        }
        // Bommelmütze
        _ => {
            pen.circle(c + vec2(0.0, -0.98) * r, r * 0.3, SNOW, Some((r * 0.05, line)));
            let dome: Vec<Pos2> = (0..=20).map(|i| PI + i as f32 / 20.0 * PI).map(|t| c + vec2(t.cos() * 0.88, t.sin() * 1.1 + 0.34) * r).collect();
            pen.polygon(&dome, Color32::from_rgb(0x3f, 0x7f, 0xa8));
            pen.polyline(&at(&[(-0.76, -0.12), (-0.5, -0.36), (-0.25, -0.12), (0.0, -0.36), (0.25, -0.12), (0.5, -0.36), (0.76, -0.12)]), r * 0.13, SNOW, false);
            pen.rect(Rect::from_two_pos(c + vec2(-1.0, 0.26) * r, c + vec2(1.0, 0.8) * r), r * 0.22, red, None);
            for i in 0..7 {
                let x = -0.75 + 0.25 * i as f32;
                pen.polyline(&at(&[(x, 0.36), (x, 0.7)]), r * 0.06, mix(red, Color32::BLACK, 0.2), false);
            }
        }
    }
}
