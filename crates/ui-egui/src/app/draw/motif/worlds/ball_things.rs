//! Zeichen der Hauptäste für Tennis, Fußball und Dreikampf.

use super::sport_things::*;
use super::*;

/// Tennisball um (x, y) mit Radius `k`.
pub(super) fn tennis_ball(i: &mut Ink, x: f32, y: f32, k: f32) {
    let mut i = i.sub(x, y, k);
    i.dot(h(0xb9cc2e), 0.0, 0.0, 1.0);
    i.dot(h(0xdcee54), -0.04, -0.05, 0.92);
    i.curve(Color32::WHITE, 0.12, [(-0.62, -0.74), (-0.1, -0.36), (-0.1, 0.36), (-0.62, 0.74)]);
    i.curve(Color32::WHITE, 0.12, [(0.62, -0.74), (0.1, -0.36), (0.1, 0.36), (0.62, 0.74)]);
}

/// Fußball um (x, y) mit Radius `k`.
pub(super) fn football_at(i: &mut Ink, x: f32, y: f32, k: f32) {
    let mut i = i.sub(x, y, k);
    let (ink, five) = (h(0x20262b), |x: f32, y: f32, k: f32, t: f32| -> Vec<(f32, f32)> { (0..5).map(|n| dir(n as f32 / 5.0 * TAU + t)).map(|d| (x + d.x * k, y + d.y * k)).collect() });
    i.dot(ink, 0.0, 0.0, 1.0);
    i.dot(Color32::WHITE, 0.0, 0.0, 0.93);
    i.poly(ink, &five(0.0, 0.0, 0.34, -PI / 2.0));
    for n in 0..5 {
        let t = n as f32 / 5.0 * TAU - PI / 2.0;
        let (d, e) = (dir(t), dir(t + PI / 5.0));
        i.line(ink, 0.07, &[(d.x * 0.3, d.y * 0.3), (d.x * 0.64, d.y * 0.64)]);
        i.line(ink, 0.07, &[(d.x * 0.64, d.y * 0.64), (e.x * 0.72, e.y * 0.72)]);
        let e2 = dir(t - PI / 5.0);
        i.line(ink, 0.07, &[(d.x * 0.64, d.y * 0.64), (e2.x * 0.72, e2.y * 0.72)]);
        let (a, b) = (dir(t + PI / 5.0 - 0.3) * 0.95, dir(t + PI / 5.0 + 0.3) * 0.95);
        i.poly(ink, &[(e.x * 0.66, e.y * 0.66), (a.x, a.y), (e.x * 0.98, e.y * 0.98), (b.x, b.y)]);
    }
}

/// Schläger, Kopf nach oben rechts.
fn racket(i: &mut Ink, frame: Color32) {
    let d = dir((-52.0f32).to_radians());
    let c = i.at(0.26, -0.34);
    let r = i.r;
    i.line(h(0x3b2a22), 0.22, &[(-0.46, 0.58), (-0.8, 1.02)]);
    i.line(frame, 0.12, &[(-0.5, 0.62), (-0.08, 0.36)]);
    i.line(frame, 0.12, &[(-0.5, 0.62), (-0.36, 0.1)]);
    i.pen.polygon(&ellipse(c, d, 0.8 * r, 0.6 * r), h(0xfffaf0));
    for n in -3..=3 {
        let t = n as f32 / 4.0;
        let e = (1.0 - t * t).sqrt();
        i.pen.polyline(&[c + d * t * 0.8 * r - normal(d) * e * 0.6 * r, c + d * t * 0.8 * r + normal(d) * e * 0.6 * r], 0.03 * r, h(0xb9a48a), false);
        i.pen.polyline(&[c + normal(d) * t * 0.6 * r - d * e * 0.8 * r, c + normal(d) * t * 0.6 * r + d * e * 0.8 * r], 0.03 * r, h(0xb9a48a), false);
    }
    closed(i.pen, &ellipse(c, d, 0.8 * r, 0.6 * r), 0.15 * r, frame);
}

pub(super) fn tennis(i: &mut Ink, k: usize) {
    match k {
        0 => tennis_ball(i, 0.0, 0.0, 1.0),
        1 => {
            racket(i, h(0xc8482c));
            tennis_ball(i, 0.72, 0.68, 0.34);
        }
        // Netz auf dem Platz
        2 => {
            i.bar(h(0x3d86bd), (-1.1, -0.9), (1.1, 1.0), 0.14);
            i.line(Color32::WHITE, 0.07, &[(-0.8, 1.0), (-0.56, -0.9)]);
            i.line(Color32::WHITE, 0.07, &[(0.8, 1.0), (0.56, -0.9)]);
            for n in 0..9 {
                let x = -1.0 + 0.25 * n as f32;
                i.line(h(0x1f3f58), 0.035, &[(x, -0.3), (x, 0.4)]);
            }
            for y in [-0.1, 0.1, 0.3] {
                i.line(h(0x1f3f58), 0.035, &[(-1.0, y), (1.0, y)]);
            }
            i.line(Color32::WHITE, 0.15, &[(-1.04, -0.3), (1.04, -0.3)]);
            for s in [-1.05, 1.05] {
                i.line(h(0x1f3f58), 0.12, &[(s, -0.4), (s, 0.5)]);
            }
        }
        3 => trophy(i),
        // Schirmmütze
        4 => {
            i.blob(h(0x3f9a5c), (-0.94, 0.3), &[[(-0.96, -0.6), (-0.4, -0.9), (0.0, -0.88)], [(0.5, -0.86), (0.78, -0.4), (0.76, 0.3)], [(0.2, 0.14), (-0.4, 0.14), (-0.94, 0.3)]]);
            i.blob(h(0x2f7a47), (0.0, 0.2), &[[(0.5, 0.12), (1.1, 0.24), (1.24, 0.6)], [(0.8, 0.5), (0.3, 0.5), (-0.1, 0.52)], [(-0.1, 0.4), (-0.06, 0.3), (0.0, 0.2)]]);
            i.curve(h(0x2f7a47), 0.06, [(-0.1, -0.86), (-0.4, -0.5), (-0.44, -0.1), (-0.4, 0.2)]);
            i.dot(h(0x2f7a47), -0.08, -0.9, 0.1);
            tennis_ball(i, 0.14, -0.26, 0.27);
        }
        _ => shoe(i, h(0xfdfcf8), h(0x7a5cc0), h(0x7a5cc0)),
    }
}

pub(super) fn football(i: &mut Ink, k: usize) {
    match k {
        // Trikot
        0 => {
            let (gold, dark) = (h(0xf2b81f), h(0x2a2f36));
            i.soft(gold, 0.08, &[(-0.42, -0.94), (0.42, -0.94), (1.08, -0.5), (0.8, 0.04), (0.56, -0.1), (0.56, 0.98), (-0.56, 0.98), (-0.56, -0.1), (-0.8, 0.04), (-1.08, -0.5)]);
            i.cap(dark, 0.0, -0.96, 0.28, (0.0, 180.0));
            i.line(dark, 0.17, &[(-0.1, -0.24), (0.12, -0.4), (0.12, 0.5)]);
            for s in [-1.0, 1.0] {
                i.line(dark, 0.1, &[(1.0 * s, -0.4), (0.74 * s, 0.08)]);
            }
        }
        1 => football_at(i, 0.0, 0.0, 1.02),
        // Karten
        2 => {
            i.pen.fill_shape(&round_corners(&put(i.at(-0.26, -0.06), dir(-0.24), i.r, &[(-0.5, -0.78), (0.5, -0.78), (0.5, 0.78), (-0.5, 0.78)]), 0.12 * i.r), h(0xffd22e));
            i.pen.fill_shape(&round_corners(&put(i.at(0.34, 0.1), dir(0.2), i.r, &[(-0.5, -0.78), (0.5, -0.78), (0.5, 0.78), (-0.5, 0.78)]), 0.12 * i.r), h(0xdf3a2c));
        }
        // Tor
        3 => {
            for n in 0..8 {
                let x = -0.84 + 0.24 * n as f32;
                i.line(h(0xc6e2f7), 0.04, &[(x, -0.66), (x, 0.84)]);
            }
            for n in 0..6 {
                let y = -0.5 + 0.25 * n as f32;
                i.line(h(0xc6e2f7), 0.04, &[(-0.94, y), (0.94, y)]);
            }
            i.line(Color32::WHITE, 0.17, &[(-0.98, 0.9), (-0.98, -0.72), (0.98, -0.72), (0.98, 0.9)]);
            i.line(h(0x2f7a3c), 0.14, &[(-1.12, 0.94), (1.12, 0.94)]);
            football_at(i, 0.3, 0.56, 0.34);
        }
        // Fußballschuh mit Stollen
        4 => {
            for x in [-0.8, -0.44, 0.24, 0.62, 0.94] {
                i.bar(h(0x33302e), (x - 0.09, 0.7), (x + 0.09, 1.0), 0.03);
            }
            shoe(i, h(0xe2572b), h(0xffe27a), h(0x33302e));
        }
        // Pfeife
        _ => {
            let c = h(0x7a55c8);
            i.curve(h(0xe0503f), 0.1, [(-0.6, -0.36), (-1.1, -0.9), (-0.4, -1.3), (0.1, -0.94)]);
            i.dot(c, -0.26, 0.26, 0.72);
            i.soft(c, 0.08, &[(-0.3, -0.46), (1.1, -0.46), (1.1, 0.06), (0.4, 0.14), (-0.1, 0.3)]);
            i.bar(h(0x3b2670), (0.12, -0.46), (0.44, -0.24), 0.02);
            i.dot(h(0x3b2670), -0.26, 0.26, 0.36);
            i.dot(h(0xffd34f), -0.2, 0.34, 0.17);
        }
    }
}

/// Fahrrad; Räder auf der Höhe `y` = 0,3.
pub(super) fn bicycle(i: &mut Ink, frame: Color32, tire: Color32) {
    for x in [-0.66, 0.66] {
        i.ring(tire, 0.1, x, 0.34, 0.46);
        i.dot(tire, x, 0.34, 0.08);
    }
    i.line(frame, 0.11, &[(-0.66, 0.34), (-0.26, -0.34), (0.42, -0.34), (-0.04, 0.34), (-0.66, 0.34)]);
    i.line(frame, 0.11, &[(-0.04, 0.34), (-0.34, -0.52)]);
    i.line(frame, 0.11, &[(0.66, 0.34), (0.38, -0.56)]);
    i.line(tire, 0.13, &[(-0.54, -0.55), (-0.18, -0.55)]);
    i.curve(tire, 0.1, [(0.34, -0.58), (0.7, -0.66), (0.84, -0.5), (0.66, -0.34)]);
}

pub(super) fn triathlon(i: &mut Ink, k: usize) {
    let navy = h(0x17405a);
    match k {
        // Schwimmbrille
        0 => {
            i.curve(navy, 0.14, [(-0.9, 0.0), (-1.3, -0.5), (-0.9, -0.72), (0.0, -0.72)]);
            i.curve(navy, 0.14, [(0.9, 0.0), (1.3, -0.5), (0.9, -0.72), (0.0, -0.72)]);
            i.line(navy, 0.14, &[(-0.24, 0.04), (0.24, 0.04)]);
            for s in [-1.0, 1.0] {
                i.oval(navy, 0.56 * s, 0.1, 0.52, 0.42);
                i.oval(h(0x4fb4e6), 0.56 * s, 0.1, 0.38, 0.28);
                i.line(Color32::from_white_alpha(210), 0.08, &[(0.56 * s - 0.18, 0.14), (0.56 * s - 0.04, -0.04)]);
            }
            i.curve(h(0x2c86b8), 0.12, [(-1.0, 0.86), (-0.5, 0.5), (0.4, 1.2), (1.0, 0.8)]);
        }
        1 => bicycle(i, h(0xe07a1f), h(0x33302e)),
        2 => shoe(i, h(0x3f9a4a), Color32::WHITE, h(0x24402a)),
        // Radhelm
        3 => {
            i.curve(navy, 0.08, [(-0.5, 0.4), (-0.3, 0.8), (0.0, 0.96), (0.2, 0.9)]);
            i.curve(navy, 0.08, [(0.5, 0.4), (0.4, 0.7), (0.3, 0.84), (0.2, 0.9)]);
            i.blob(h(0xdc4433), (-1.08, 0.42), &[[(-1.1, -0.5), (-0.5, -0.92), (0.1, -0.86)], [(0.74, -0.8), (1.12, -0.2), (1.1, 0.24)], [(0.6, 0.36), (-0.5, 0.36), (-1.08, 0.42)]]);
            for (a, b) in [(-0.7, -0.36), (-0.16, -0.58), (0.4, -0.52)] {
                i.leaf(h(0x7a1f18), (a, 0.14), (a + 0.3, b), 0.1);
            }
        }
        4 => stopwatch(i, h(0x8a6a14), h(0xdc4433)),
        _ => medal(i, h(0x7a5cc0)),
    }
}
