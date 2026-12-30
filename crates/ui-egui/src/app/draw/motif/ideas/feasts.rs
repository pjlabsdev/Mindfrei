//! Bilder der Mitte für Feste.

use super::*;
use super::feast_things::*;
use super::show_things::castle;

impl Scene<'_> {
    pub(super) fn feast(&self, pen: &mut dyn Pen, o: Idea, p: &Plate) {
        let f = p.fill.unwrap_or(self.theme.background);
        let (c, r) = (p.r.center(), p.r.width().min(p.r.height()) / 2.0);
        // Höhe des Textes in Einheiten des Bildes
        let half = (self.root_half() / r).min(0.6);
        let i = &mut Ink { pen, c, r };
        match o {
            Idea::Easter => {
                // Ei im Nest: oben spitzer, der Text steht auf dem hellen Streifen
                let side = |y: f32| if y > 0.0 { (1.0 - y * y).max(0.0).sqrt() } else { (1.0 - (y / 1.26).powi(2)).max(0.0).sqrt() };
                let strip = |i: &mut Ink, col: Color32, a: f32, b: f32| {
                    let mut v: Vec<(f32, f32)> = (0..=24).map(|n| a + (b - a) * n as f32 / 24.0).map(|y| (side(y), y)).collect();
                    v.extend((0..=24).rev().map(|n| a + (b - a) * n as f32 / 24.0).map(|y| (-side(y), y)));
                    i.poly(col, &v);
                };
                for n in 0..11 {
                    let t = n as f32 / 10.0 * 2.0 - 1.0;
                    i.leaf(h(0x86b552), (t * 0.62, 1.1), (t * 1.1, 0.62 + 0.18 * (1.0 - t.abs())), 0.06);
                }
                strip(i, f, -1.26, 1.0);
                let (a, b) = ((half + 0.24).max(0.56), (half + 0.2).max(0.52));
                strip(i, h(0xf39db8), -1.26, -a - 0.34);
                strip(i, h(0xa9cdf2), -a - 0.26, -a);
                strip(i, h(0xffd669), b, b + 0.16);
                strip(i, h(0xa6d07a), b + 0.24, 1.0);
                let zig = |i: &mut Ink, y: f32, amp: f32, col: Color32, n: usize| {
                    let w = side(y) * 0.96;
                    let v: Vec<(f32, f32)> = (0..=2 * n).map(|k| (-w + w * k as f32 / n as f32, y + if k % 2 == 0 { amp } else { -amp })).collect();
                    i.line(col, 0.035, &v);
                };
                zig(i, -a - 0.13, 0.055, Color32::WHITE, 8);
                zig(i, b + 0.08, 0.04, h(0xf07f9f), 8);
                for n in 0..5 {
                    let x = (n as f32 - 2.0) * 0.15;
                    i.dot(Color32::WHITE, x, -a - 0.45 + x.abs() * 0.12, 0.035);
                }
                i.arc(Color32::from_white_alpha(150), 0.05, 0.0, 0.0, 0.88, (196.0, 226.0));
                for (x, col) in [(-0.78, h(0x7fb2ea)), (0.8, h(0xf59a55))] {
                    egg(i, x, 0.9, 0.2, [col, Color32::WHITE, h(0xfff4cf)]);
                }
                // Nest vor dem Ei
                for n in 0..15 {
                    let t = n as f32 / 14.0 * 2.0 - 1.0;
                    let g = [h(0x79a946), h(0x94c25c), h(0x6a9a3c)][n % 3];
                    i.leaf(g, (t * 0.7, 1.16), (t * 1.02 + 0.06 * (n as f32 * 1.7).sin(), 0.86 + 0.08 * (n as f32 * 2.3).cos()), 0.045);
                }
            }
            Idea::Christmas => {
                let gold = h(0xe8b84c);
                for s in [-1.0, 1.0] {
                    for (n, (x, y)) in [(0.86, -1.0), (0.66, -1.3)].into_iter().enumerate() {
                        let (a, b) = (i.at(0.06 * s, -1.12), i.at(x * s, y));
                        let col = if n == 0 { h(0x3f8a55) } else { h(0x2f7446) };
                        i.pen.polyline(&[a, b], 0.03 * r, h(0x6b4526), false);
                        for (q, d) in along(&[a, b], 0.045 * r) {
                            for m in [-1.0, 1.0] {
                                i.pen.polyline(&[q, q + (d * 0.9 + normal(d) * m) * 0.13 * r], 0.022 * r, col, false);
                            }
                        }
                    }
                }
                i.ring(gold, 0.035, 0.0, -1.2, 0.09);
                i.dot(mix(f, Color32::BLACK, 0.22), 0.0, 0.0, 1.0);
                i.dot(f, -0.02, -0.02, 0.965);
                i.bar(gold, (-0.17, -1.12), (0.17, -0.95), 0.03);
                for n in 0..4 {
                    i.line(mix(gold, Color32::BLACK, 0.3), 0.014, &[(-0.12 + 0.08 * n as f32, -1.1), (-0.12 + 0.08 * n as f32, -0.97)]);
                }
                let y = (half + 0.16).max(0.42);
                for s in [-1.0, 1.0] {
                    for (d, w) in [(0.0, 0.03), (0.27, 0.02)] {
                        let q = y + d;
                        let e = (0.93f32 - q * q).max(0.0).sqrt();
                        i.line(gold, w, &[(-e, s * q), (e, s * q)]);
                    }
                    let m = y + 0.135;
                    let e = (0.9f32 - m * m).max(0.0).sqrt();
                    let n = ((e / 0.13) as i32).max(1);
                    for k in -n..=n {
                        let x = k as f32 * 0.24;
                        if x.abs() > e - 0.06 {
                            continue;
                        }
                        if k % 2 == 0 {
                            for t in 0..3 {
                                let d = dir(t as f32 / 3.0 * PI + PI / 2.0) * 0.085;
                                i.line(h(0xfff6e6), 0.02, &[(x - d.x, s * m - d.y), (x + d.x, s * m + d.y)]);
                            }
                        } else {
                            i.dot(gold, x, s * m, 0.035);
                        }
                    }
                }
                i.arc(Color32::from_white_alpha(120), 0.05, 0.0, 0.0, 0.86, (198.0, 232.0));
            }
            Idea::Wedding => {
                i.dot(f, 0.0, 0.0, 0.94);
                i.ring(h(0xd9b878), 0.012, 0.0, 0.0, 0.84);
                for n in 0..44 {
                    let t = n as f32 / 44.0 * TAU;
                    let d = dir(t);
                    let s = if n % 2 == 0 { 1.0 } else { -1.0 };
                    let e = d * 0.95 + (normal(d) * 0.13 + d * s * 0.1);
                    i.leaf([h(0x9dbb8a), h(0x86a877), h(0xb8cfa6)][n % 3], (d.x * 0.95, d.y * 0.95), (e.x, e.y), 0.035);
                }
                for (deg, k, col) in [(128.0, 0.15, 0xffffff), (52.0, 0.15, 0xffffff), (143.0, 0.11, 0xf0a9b6), (37.0, 0.11, 0xf0a9b6), (113.0, 0.12, 0xf0a9b6), (67.0, 0.12, 0xf0a9b6), (-52.0, 0.12, 0xffffff), (-128.0, 0.12, 0xffffff), (-40.0, 0.09, 0xf0a9b6), (-140.0, 0.09, 0xf0a9b6), (-64.0, 0.08, 0xf6cdd3), (-116.0, 0.08, 0xf6cdd3)] {
                    let d = dir(f32::to_radians(deg)) * 0.95;
                    rose_at(i, d.x, d.y, k, h(col));
                }
                rings(i, 0.0, 0.98, 0.2);
            }
            Idea::Party => {
                for (x, y, k, col) in [(-0.74, -0.76, 0.4, 0xffc62e), (0.76, -0.74, 0.4, 0x2fb6da), (-0.98, 0.72, 0.2, 0x7a5cf0), (0.98, 0.72, 0.2, 0x37b36b)] {
                    i.balloon(h(col), x, y, k);
                }
                i.curve(h(0x9a8fb5), 0.02, [(0.0, 1.05), (0.14, 1.2), (-0.12, 1.28), (0.03, 1.42)]);
                i.poly(mix(f, Color32::BLACK, 0.18), &[(-0.09, 1.12), (0.0, 0.94), (0.09, 1.12)]);
                i.dot(mix(f, Color32::BLACK, 0.1), 0.0, 0.0, 1.0);
                i.dot(f, -0.02, -0.02, 0.97);
                // Wimpel über, Konfetti unter dem Text
                if half < 0.42 {
                    let y = -(half + 0.36).max(0.46);
                    let hang = |t: f32| y + 0.16 * (t * PI).sin();
                    let e = (0.92 - y * y).max(0.05).sqrt();
                    let v: Vec<(f32, f32)> = (0..=20).map(|n| n as f32 / 20.0).map(|t| (-e + 2.0 * e * t, hang(t))).collect();
                    i.line(Color32::WHITE, 0.014, &v);
                    for n in 0..7 {
                        let t = (n as f32 + 0.5) / 7.0;
                        let x = -e + 2.0 * e * t;
                        i.poly([h(0xffd84f), h(0x7fdcf0), h(0xffffff), h(0xb79cff)][n % 4], &[(x - 0.075, hang(t - 0.05)), (x + 0.075, hang(t + 0.05)), (x, hang(t) + 0.15)]);
                    }
                }
                for n in 0..26 {
                    let s = Seed::at(n, 77);
                    let (t, m) = (PI * (0.18 + 0.64 * s.f(1)), 0.62 + 0.3 * s.f(2));
                    let d = dir(t) * m;
                    if d.y < half + 0.3 {
                        continue;
                    }
                    let q = i.at(d.x, d.y);
                    i.pen.polygon(&put(q, dir(s.f(3) * TAU), r * 0.03, &[(-1.0, -0.6), (1.0, -0.6), (1.0, 0.6), (-1.0, 0.6)]), [h(0xffd84f), h(0x7fdcf0), h(0xffffff), h(0xb79cff)][n as usize % 4]);
                }
                i.arc(Color32::from_white_alpha(150), 0.05, 0.0, 0.0, 0.88, (196.0, 224.0));
            }
            Idea::Concert => {
                i.dot(h(0xe85dc8).gamma_multiply(0.22), 0.0, 0.0, 1.13);
                i.dot(h(0x0b0815), 0.0, 0.0, 1.08);
                for k in [0.85, 0.89, 0.93, 0.97, 1.01, 1.045] {
                    i.ring(h(0x3a3252), 0.008, 0.0, 0.0, k);
                }
                for t in [-60.0, 120.0] {
                    for (d, a) in [(16.0, 26), (9.0, 40)] {
                        i.sector(Color32::from_white_alpha(a), (0.82, 1.07), (t - d, t + d));
                    }
                }
                i.dot(f, 0.0, 0.0, 0.81);
                i.ring(mix(f, Color32::BLACK, 0.2), 0.012, 0.0, 0.0, 0.75);
                // Pegel nur, wenn neben dem Text Platz ist
                for s in [-1.0, 1.0].into_iter().filter(|_| half < 0.42) {
                    let y = s * (half + 0.22).max(0.42);
                    for n in -2..=2 {
                        let u = [0.06, 0.1, 0.05][i32::unsigned_abs(n) as usize % 3] * 0.8;
                        i.line(h(0xd6417f), 0.025, &[(n as f32 * 0.06, y - u), (n as f32 * 0.06, y + u)]);
                    }
                }
                // Tonarm
                i.dot(h(0x57507a), 1.12, -1.04, 0.13);
                i.line(h(0xd9d6e8), 0.045, &[(1.12, -1.04), (1.06, -0.62), (0.86, -0.4)]);
                i.line(h(0xe85dc8), 0.09, &[(0.9, -0.44), (0.8, -0.32)]);
                i.dot(h(0xd9d6e8), 1.12, -1.04, 0.06);
            }
            Idea::Festival => {
                for (n, t) in [-150.0f32, -128.0, -108.0, -72.0, -52.0, -30.0].into_iter().enumerate() {
                    let (a, b) = (dir((t - 4.0).to_radians()) * 1.75, dir((t + 4.0).to_radians()) * 1.75);
                    let c = [h(0xff6fc0), h(0x6fe3f5), h(0xffd560)][n % 3];
                    i.poly(c.gamma_multiply(0.2), &[(0.0, -0.4), (a.x, a.y), (b.x, b.y)]);
                }
                castle(i, 0.0, -0.66, 0.54, [h(0x8d6fd6), h(0xe8579f), h(0xffd560), h(0x33206b)]);
                i.dot(h(0xf4c95d), 0.0, 0.0, 1.0);
                i.dot(mix(f, Color32::BLACK, 0.25), 0.0, 0.0, 0.965);
                i.dot(f, 0.0, 0.0, 0.86);
                for n in 0..32 {
                    let d = dir(n as f32 / 32.0 * TAU) * 0.913;
                    let c = [h(0xfff0b8), h(0xff8fd0), h(0x8fe9f5)][n % 3];
                    i.dot(c.gamma_multiply(0.35), d.x, d.y, 0.05);
                    i.dot(c, d.x, d.y, 0.026);
                }
                // Zauberblumen am Fuß
                for (x, y, k, a, b) in [(-0.62, 0.86, 0.22, 0xff7ac0, 0xffe39a), (0.62, 0.86, 0.22, 0x6fe3f5, 0xffe39a), (-0.36, 1.0, 0.16, 0xffb04f, 0xfff3c4), (0.36, 1.0, 0.16, 0xb58bff, 0xfff3c4), (0.0, 1.02, 0.18, 0xff7ac0, 0xffe39a)] {
                    for n in 0..8 {
                        let d = dir(n as f32 / 8.0 * TAU) * k;
                        i.leaf(if n % 2 == 0 { h(a) } else { mix(h(a), Color32::WHITE, 0.3) }, (x, y), (x + d.x, y + d.y), k * 0.2);
                    }
                    i.dot(h(b), x, y, k * 0.28);
                }
            }
            _ => {}
        }
        p.stroke(pen);
    }
}
