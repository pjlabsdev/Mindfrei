//! Kleine Zeichnungen: Besteck, Obst, Gemüse, Kreidestriche.

use super::*;
use std::f32::consts::TAU;

/// Punkte aus eigenen Maßen (x längs `d`, y quer dazu, Einheit `s`) um `c`.
fn put(c: Pos2, d: egui::Vec2, s: f32, pts: &[(f32, f32)]) -> Vec<Pos2> {
    let d = d.normalized();
    pts.iter().map(|(x, y)| c + (d * *x + normal(d) * *y) * s).collect()
}

fn ellipse(c: Pos2, d: egui::Vec2, a: f32, b: f32) -> Vec<Pos2> {
    let (d, n) = (d.normalized() * a, normal(d.normalized()) * b);
    (0..20).map(|k| k as f32 / 20.0 * TAU).map(|t| c + d * t.cos() + n * t.sin()).collect()
}

/// Gabel mit Mitte `c`, Länge `l`; die Zinken zeigen nach `d`.
pub(super) fn fork(pen: &mut dyn Pen, c: Pos2, d: egui::Vec2, l: f32, col: Color32) {
    pen.polyline(&put(c, d, l, &[(-0.46, 0.0), (0.16, 0.0)]), l * 0.052, col, false);
    pen.polygon(&put(c, d, l, &[(0.04, -0.02), (0.1, -0.035), (0.15, -0.066), (0.19, -0.082), (0.25, -0.089), (0.28, -0.089), (0.28, 0.089), (0.25, 0.089), (0.19, 0.082), (0.15, 0.066), (0.1, 0.035), (0.04, 0.02)]), col);
    for y in [-0.075, -0.025, 0.025, 0.075] {
        pen.polyline(&put(c, d, l, &[(0.25, y), (0.49, y)]), l * 0.028, col, false);
    }
}

pub(super) fn knife(pen: &mut dyn Pen, c: Pos2, d: egui::Vec2, l: f32, col: Color32) {
    pen.polyline(&put(c, d, l, &[(-0.46, 0.0), (-0.04, 0.0)]), l * 0.06, col, false);
    pen.polygon(&put(c, d, l, &[(-0.06, -0.03), (0.49, -0.03), (0.5, -0.02), (0.47, 0.015), (0.42, 0.045), (0.35, 0.064), (0.27, 0.07), (0.0, 0.07), (-0.04, 0.06), (-0.06, 0.03)]), col);
}

pub(super) fn spoon(pen: &mut dyn Pen, c: Pos2, d: egui::Vec2, l: f32, col: Color32) {
    pen.polyline(&put(c, d, l, &[(-0.46, 0.0), (0.2, 0.0)]), l * 0.052, col, false);
    pen.polygon(&ellipse(c + d.normalized() * l * 0.34, d, l * 0.16, l * 0.1), col);
}

/// Tropfen, dessen runde Seite nach `d` zeigt.
pub(super) fn drop(pen: &mut dyn Pen, c: Pos2, d: egui::Vec2, r: f32, col: Color32) {
    pen.polygon(&put(c, d, r, &[(-1.9, 0.0), (-0.45, -0.87), (0.0, -0.95), (0.0, 0.95), (-0.45, 0.87)]), col);
    pen.circle(c, r, col, None);
    pen.circle(c + vec2(-0.25, -0.35) * r, r * 0.26, Color32::from_white_alpha(190), None);
}

/// Großes Blatt mit glatter Kante.
pub(super) fn smooth_leaf(pen: &mut dyn Pen, a: Pos2, b: Pos2, w: f32, col: Color32) {
    let n = normal((b - a).normalized()) * w * 1.35;
    let mut v = bezier_points([a, a.lerp(b, 0.2) + n, a.lerp(b, 0.62) + n, b], 18);
    v.extend(bezier_points([b, a.lerp(b, 0.62) - n, a.lerp(b, 0.2) - n, a], 18).into_iter().skip(1).take(17));
    pen.polygon(&v, col);
}

/// Zitrusscheibe mit `n` Spalten, Farbe des Fruchtfleischs `col`.
pub(super) fn slice(pen: &mut dyn Pen, c: Pos2, r: f32, col: Color32, n: usize, turn: f32) {
    let pith = mix(col, Color32::WHITE, 0.86);
    pen.circle(c, r, mix(col, Color32::BLACK, 0.12), None);
    pen.circle(c, r * 0.89, pith, None);
    for i in 0..n {
        let at = |t: f32, q: f32| {
            let a = turn + (i as f32 + t) / n as f32 * TAU;
            c + vec2(a.cos(), a.sin()) * r * q
        };
        pen.polygon(&[at(0.5, 0.12), at(0.1, 0.7), at(0.24, 0.8), at(0.5, 0.82), at(0.76, 0.8), at(0.9, 0.7)], mix(col, Color32::WHITE, 0.05));
    }
}

/// Sternförmiger Kelch einer Tomate.
pub(super) fn calyx(pen: &mut dyn Pen, c: Pos2, r: f32, col: Color32) {
    for k in 0..6 {
        let t = (k as f32 + 0.5) / 6.0 * TAU;
        leaf(pen, c, c + vec2(t.cos(), t.sin()) * r, r * 0.2, col);
    }
    pen.circle(c, r * 0.24, mix(col, Color32::BLACK, 0.15), None);
}

/// Tomate von vorn.
pub(super) fn tomato_ball(pen: &mut dyn Pen, c: Pos2, r: f32, col: Color32, green: Color32) {
    pen.polygon(&ellipse(c, vec2(1.0, 0.0), r * 1.08, r), col);
    pen.circle(c + vec2(-0.45, -0.3) * r, r * 0.15, mix(col, Color32::WHITE, 0.55), None);
    let top = c - vec2(0.0, r * 0.86);
    for a in [-1.0, -0.45, 0.45, 1.0f32] {
        leaf(pen, top, top + vec2(a, 0.42 - 0.12 * a.abs()) * r * 0.68, r * 0.12, green);
    }
    pen.polyline(&[top, top - vec2(-0.08 * r, 0.42 * r)], r * 0.14, green, false);
}

/// Gefiederter Zweig, etwa Möhrenkraut.
pub(super) fn frond(pen: &mut dyn Pen, a: Pos2, d: egui::Vec2, col: Color32) {
    let l = d.length();
    pen.polyline(&[a, a + d], l * 0.05, col, false);
    let u = d.normalized();
    for k in 0..5 {
        let q = a + d * (0.36 + 0.14 * k as f32);
        let s = l * (0.3 - 0.035 * k as f32);
        for side in [-1.0, 1.0] {
            leaf(pen, q, q + (u * 0.8 + normal(u) * side) * s, s * 0.2, col);
        }
    }
    leaf(pen, a + d * 0.9, a + d * 1.18, l * 0.06, col);
}

/// Kreidestrich: leicht zittrig, mit Staub und feinen Lücken.
pub(super) fn chalk(pen: &mut dyn Pen, pts: &[Pos2], w: f32, col: Color32, z: f32, seed: u32) {
    let h = Seed(seed);
    let at = along(pts, 3.2 * z);
    let n = at.len();
    let line: Vec<Pos2> = at.iter().enumerate().map(|(k, (p, d))| if k == 0 || k + 1 == n { *p } else { *p + normal(*d) * (h.f(k as u32) - 0.5) * 0.6 * z }).collect();
    pen.polyline(&line, w * 1.9, col.gamma_multiply(0.13), false);
    pen.polyline(&line, w, col.gamma_multiply(0.86), false);
    for (k, (p, d)) in at.iter().enumerate() {
        let g = |j: u32| h.f(k as u32 * 5 + j + 400);
        let side = if g(0) < 0.5 { 1.0 } else { -1.0 };
        // Krümel neben dem Strich, helle Körner darin
        if g(1) < 0.25 {
            pen.circle(*p + normal(*d) * side * w * (0.75 + 0.7 * g(2)), w * 0.14, col.gamma_multiply(0.55), None);
        }
        pen.circle(*p + normal(*d) * side * w * 0.3 * g(3), w * 0.2, mix(col, Color32::WHITE, 0.5), None);
    }
}

/// Zahl der Kreidezeichnungen in [`doodle`].
pub(super) const DOODLES: usize = 9;

/// Umrisszeichnung Nr. `k` in der Größe `s` um `c`: Linienzüge, wie mit einem Stück Kreide.
pub(super) fn doodle(pen: &mut dyn Pen, k: usize, c: Pos2, s: f32, w: f32, col: Color32) {
    let line = |pen: &mut dyn Pen, pts: &[(f32, f32)]| pen.polyline(&put(c, vec2(1.0, 0.0), s, pts), w, col, false);
    let arc = |x: f32, y: f32, a: f32, b: f32, from: f32, to: f32| -> Vec<(f32, f32)> {
        (0..=16).map(|i| (from + (to - from) * i as f32 / 16.0).to_radians()).map(|t| (x + a * t.cos(), y + b * t.sin())).collect()
    };
    match k % DOODLES {
        // Apfel
        0 => {
            let ring: Vec<(f32, f32)> = (0..=36)
                .map(|i| i as f32 / 36.0 * TAU)
                .map(|t| {
                    let near = |a: f32| (-(((t - a + TAU / 2.0).rem_euclid(TAU) - TAU / 2.0).powi(2)) / 0.12).exp();
                    (0.36 * t.sin() * (1.0 + 0.1 * t.cos()), 0.08 - 0.36 * t.cos() + 0.13 * near(0.0) - 0.05 * near(TAU / 2.0))
                })
                .collect();
            line(pen, &ring);
            line(pen, &[(0.0, -0.15), (0.02, -0.32), (0.08, -0.44)]);
            line(pen, &[(0.03, -0.33), (0.14, -0.45), (0.28, -0.44), (0.2, -0.33), (0.03, -0.33)]);
        }
        // Tasse
        1 => {
            line(pen, &[(-0.32, -0.1), (-0.27, 0.2), (-0.18, 0.3), (0.12, 0.3), (0.21, 0.2), (0.26, -0.1), (-0.32, -0.1)]);
            line(pen, &arc(0.26, 0.05, 0.13, 0.1, -80.0, 100.0));
            line(pen, &arc(-0.03, 0.3, 0.45, 0.1, 10.0, 170.0));
            for x in [-0.16, 0.0, 0.16] {
                line(pen, &[(x, -0.18), (x + 0.04, -0.25), (x - 0.03, -0.33), (x + 0.02, -0.42)]);
            }
        }
        // Fisch
        2 => {
            line(pen, &arc(-0.06, 0.12, 0.36, 0.32, 205.0, 335.0));
            line(pen, &arc(-0.06, -0.12, 0.36, 0.32, 25.0, 155.0));
            line(pen, &[(0.26, 0.0), (0.46, -0.16), (0.41, 0.0), (0.46, 0.16), (0.26, 0.0)]);
            line(pen, &arc(-0.3, 0.0, 0.12, 0.14, -60.0, 60.0));
            line(pen, &arc(-0.28, -0.05, 0.015, 0.015, 0.0, 360.0));
            for x in [-0.04, 0.08] {
                line(pen, &arc(x - 0.04, 0.0, 0.05, 0.07, -80.0, 80.0));
            }
        }
        // Käse
        3 => {
            line(pen, &[(-0.42, 0.02), (0.36, -0.28), (0.42, 0.02), (-0.42, 0.02), (-0.42, 0.28), (0.42, 0.28), (0.42, 0.02)]);
            line(pen, &arc(-0.18, 0.15, 0.06, 0.05, 0.0, 360.0));
            line(pen, &arc(0.16, 0.17, 0.08, 0.06, 0.0, 360.0));
            line(pen, &arc(0.18, -0.08, 0.05, 0.035, 0.0, 360.0));
        }
        // Ähre
        4 => {
            line(pen, &[(0.0, 0.46), (0.02, 0.1), (0.0, -0.3)]);
            for i in 0..5 {
                let y = 0.12 - 0.1 * i as f32;
                for s in [-1.0, 1.0] {
                    line(pen, &[(0.0, y), (0.1 * s, y - 0.03), (0.13 * s, y - 0.14), (0.03 * s, y - 0.1), (0.0, y)]);
                }
            }
            line(pen, &[(0.0, -0.3), (0.0, -0.46)]);
        }
        // Pilz
        5 => {
            line(pen, &arc(0.0, 0.0, 0.38, 0.36, 180.0, 360.0));
            line(pen, &arc(0.0, 0.0, 0.38, 0.08, 0.0, 180.0));
            line(pen, &[(-0.11, 0.08), (-0.13, 0.36), (0.0, 0.42), (0.13, 0.36), (0.11, 0.08)]);
            line(pen, &arc(-0.12, -0.18, 0.06, 0.04, 0.0, 360.0));
            line(pen, &arc(0.13, -0.14, 0.07, 0.05, 0.0, 360.0));
        }
        // Spiegelei
        6 => {
            let ring: Vec<(f32, f32)> = (0..=30).map(|i| i as f32 / 30.0 * TAU).map(|t| (t, 0.38 + 0.045 * (3.0 * t).sin() + 0.02 * (5.0 * t).cos())).map(|(t, r)| (r * t.cos(), r * 0.82 * t.sin())).collect();
            line(pen, &ring);
            line(pen, &arc(0.03, -0.02, 0.15, 0.14, 0.0, 360.0));
            line(pen, &arc(0.03, -0.02, 0.09, 0.08, 190.0, 260.0));
        }
        // Möhre
        7 => {
            line(pen, &[(-0.1, -0.14), (0.0, -0.18), (0.1, -0.14), (0.12, -0.04), (0.02, 0.44), (-0.02, 0.44), (-0.12, -0.04), (-0.1, -0.14)]);
            for (a, b, y) in [(-0.11, -0.03, 0.0), (0.02, 0.09, 0.09), (-0.07, 0.0, 0.18)] {
                line(pen, &[(a, y), (b, y + 0.01)]);
            }
            for x in [-0.16, 0.0, 0.16] {
                line(pen, &[(0.0, -0.18), (x * 0.4, -0.32), (x, -0.45)]);
            }
        }
        // Topf
        _ => {
            line(pen, &[(-0.32, -0.08), (-0.3, 0.24), (-0.22, 0.32), (0.22, 0.32), (0.3, 0.24), (0.32, -0.08), (-0.32, -0.08)]);
            line(pen, &arc(0.0, -0.1, 0.34, 0.17, 180.0, 360.0));
            line(pen, &arc(0.0, -0.31, 0.05, 0.05, 0.0, 360.0));
            line(pen, &[(-0.32, 0.02), (-0.44, 0.02), (-0.44, 0.1), (-0.31, 0.1)]);
            line(pen, &[(0.32, 0.02), (0.44, 0.02), (0.44, 0.1), (0.31, 0.1)]);
        }
    }
}
