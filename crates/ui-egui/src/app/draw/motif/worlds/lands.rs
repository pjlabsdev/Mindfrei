//! Bilder der Mitte für Natur und Länder.

use super::east_things::{cherry, fuji};
use super::land_things::{hydrangea, pyramid};
use super::nature_things::{hibiscus, toadstool};
use super::wild_things::{bloom, monstera};
use super::*;

/// Palmwedel von `a` nach `b`, der sich um `bow` durchbiegt.
pub(super) fn frond(pen: &mut dyn Pen, a: Pos2, b: Pos2, bow: f32, col: Color32) {
    let k = a.distance(b);
    let n = normal((b - a) / k.max(0.01)) * bow * k;
    let v = bezier_points([a, a.lerp(b, 0.35) + n, a.lerp(b, 0.7) + n, b], 20);
    let at = along(&v, k / 15.0);
    let m = at.len() as f32;
    for (j, (p, d)) in at.iter().enumerate().skip(1) {
        let t = j as f32 / m;
        let long = k * 0.3 * (t * PI).sin().max(0.12).powf(0.6);
        for s in [-1.0, 1.0] {
            leaf(pen, *p, *p + (*d * 0.75 + normal(*d) * s).normalized() * long, k * 0.02, if s > 0.0 { col } else { mix(col, Color32::WHITE, 0.12) });
        }
    }
    pen.polyline(&v, k * 0.018, mix(col, h(0x6b5a2a), 0.4), false);
}

/// Farnwedel; wie der Palmwedel, aber feiner.
pub(super) fn fern(pen: &mut dyn Pen, a: Pos2, b: Pos2, bow: f32, col: Color32) {
    let k = a.distance(b);
    let n = normal((b - a) / k.max(0.01)) * bow * k;
    let v = bezier_points([a, a.lerp(b, 0.35) + n, a.lerp(b, 0.7) + n, b], 16);
    let at = along(&v, k / 13.0);
    let m = at.len() as f32;
    for (j, (p, d)) in at.iter().enumerate().skip(1) {
        let long = k * 0.24 * (1.05 - j as f32 / m);
        for s in [-1.0, 1.0] {
            leaf(pen, *p, *p + (*d * 0.35 + normal(*d) * s).normalized() * long, k * 0.03, col);
        }
    }
    pen.polyline(&v, k * 0.02, mix(col, Color32::BLACK, 0.2), false);
}

impl Scene<'_> {
    pub(super) fn land(&self, pen: &mut dyn Pen, o: World, p: &Plate) {
        let f = p.fill.unwrap_or(self.theme.background);
        if o == World::Pyramids {
            return self.cartouche(pen, p);
        }
        let (c, r) = (p.r.center(), p.r.width().min(p.r.height()) / 2.0);
        let half = (self.root_half() / r).min(0.6);
        let i = &mut Ink { pen, c, r };
        match o {
            World::Forest => {
                i.oval(Color32::from_black_alpha(26), 0.0, 1.04, 1.1, 0.12);
                for (a, b, bow) in [((-0.7, 0.8), (-1.26, 0.2), 0.16), ((-0.6, 0.9), (-1.3, 0.72), 0.12), ((0.7, 0.8), (1.26, 0.2), -0.16), ((0.6, 0.9), (1.3, 0.72), -0.12)] {
                    let (a, b) = (i.at(a.0, a.1), i.at(b.0, b.1));
                    fern(i.pen, a, b, bow, h(0x5f9348));
                }
                // Rinde mit rauem Rand, Jahresringe nur außen
                let bark: Vec<(f32, f32)> = (0..90).map(|n| (n as f32 / 90.0 * TAU, Seed::at(n, 3).f(1))).map(|(t, s)| dir(t) * (1.02 + 0.05 * s)).map(|d| (d.x, d.y)).collect();
                i.poly(h(0x5a3f2a), &bark);
                for n in 0..46 {
                    let s = Seed::at(n, 12);
                    let d = dir(n as f32 / 46.0 * TAU + 0.05 * s.f(1));
                    i.line(if n % 2 == 0 { h(0x7a5a3f) } else { h(0x432c1c) }, 0.018, &[(d.x * 0.96, d.y * 0.96), (d.x * 1.03, d.y * 1.03)]);
                }
                i.dot(h(0xd9b27a), 0.0, 0.0, 0.94);
                i.dot(f, 0.0, 0.0, 0.9);
                for (k, a) in [(0.86, 0.5), (0.81, 0.36), (0.77, 0.42), (0.71, 0.26), (0.66, 0.18)] {
                    let v: Vec<Pos2> = (0..64).map(|n| n as f32 / 64.0 * TAU).map(|t| i.c + dir(t) * r * (k + 0.012 * (t * 3.0 + k * 20.0).sin() + 0.008 * (t * 5.0).cos())).collect();
                    closed(i.pen, &v, 0.014 * r, mix(f, h(0xa8713a), a));
                }
                // Moos oben links, Pilze und Blätter unten
                for n in 0..13 {
                    let s = Seed::at(n, 21);
                    let d = dir((196.0 + 6.0 * n as f32).to_radians()) * (1.0 + 0.03 * s.f(1));
                    i.dot([h(0x7fa648), h(0x94b95a), h(0x6a9440)][n as usize % 3], d.x, d.y, 0.07 + 0.03 * s.f(2));
                }
                toadstool(i, 0.6, 1.14, 0.34, h(0xcf3a2c), true);
                toadstool(i, 0.86, 1.14, 0.22, h(0xcf3a2c), true);
                toadstool(i, -0.66, 1.14, 0.28, h(0x9a6236), false);
                for (x, y, t, c) in [(-0.3, 1.06, 200.0f32, 0xe0a02f), (0.24, 1.08, -14.0, 0xc8642f), (0.02, 1.1, 170.0, 0x8fae4a)] {
                    let d = dir(t.to_radians()) * 0.2;
                    i.leaf(h(c), (x, y), (x + d.x, y + d.y), 0.055);
                }
            }
            World::Palms => {
                for (n, t) in [216.0f32, 234.0, 252.0, 270.0, 288.0, 306.0, 324.0].into_iter().enumerate() {
                    let (a, b) = (dir(t.to_radians()) * 0.6, dir(t.to_radians()) * 1.64);
                    let bow = 0.16 * (t - 270.0) / 72.0;
                    let (a, b) = (i.at(a.x, a.y), i.at(b.x, b.y + 0.12 * ((t - 270.0) / 72.0).abs()));
                    frond(i.pen, a, b, bow, if n % 2 == 0 { h(0x2f8f55) } else { h(0x46a868) });
                }
                i.oval(Color32::from_black_alpha(24), 0.0, 1.05, 0.9, 0.09);
                i.dot(h(0x5f3a20), 0.0, 0.0, 1.03);
                for n in 0..70 {
                    let s = Seed::at(n, 14);
                    let d = dir(n as f32 / 70.0 * TAU);
                    let e = d * (1.05 + 0.03 * s.f(1)) + normal(d) * 0.05 * (s.f(2) - 0.5);
                    i.line(if n % 2 == 0 { h(0x8a5f38) } else { h(0x5f3a20) }, 0.016, &[(d.x * 0.95, d.y * 0.95), (e.x, e.y)]);
                }
                i.dot(h(0x8a5f38), 0.0, 0.0, 0.97);
                i.dot(h(0x6b4226), 0.0, 0.0, 0.93);
                i.dot(f, 0.0, 0.0, 0.9);
                i.dot(mix(f, h(0xbfe0d6), 0.4), 0.0, 0.03, 0.73);
                i.dot(f, 0.0, 0.07, 0.71);
                hibiscus(i, -0.76, 0.76, 0.3, h(0xe8486f));
                hibiscus(i, -0.44, 0.98, 0.2, h(0xffb12e));
            }
            World::Jungle => {
                let greens = [h(0x2f7a3f), h(0x4a9a4c), h(0x226a45), h(0x6fb04a)];
                for n in 0..15 {
                    let t = n as f32 / 15.0 * TAU + 0.12;
                    let (a, b) = (dir(t) * 0.7, dir(t + 0.1) * (1.36 + 0.06 * (n % 2) as f32));
                    if n % 3 == 0 {
                        monstera(i, (a.x, a.y), (b.x, b.y), greens[n % 4], h(0x0f3328));
                    } else {
                        i.leaf(greens[n % 4], (a.x, a.y), (b.x, b.y), 0.12);
                        i.line(mix(greens[n % 4], Color32::WHITE, 0.25), 0.012, &[(a.x, a.y), (a.x + (b.x - a.x) * 0.86, a.y + (b.y - a.y) * 0.86)]);
                    }
                }
                for n in 0..18 {
                    let t = n as f32 / 18.0 * TAU;
                    let (a, b) = (dir(t) * 0.8, dir(t - 0.16) * 1.12);
                    i.leaf(greens[(n + 1) % 4], (a.x, a.y), (b.x, b.y), 0.085);
                }
                i.dot(mix(f, h(0x1f5a35), 0.55), 0.0, 0.0, 0.92);
                i.dot(f, 0.0, 0.0, 0.88);
                for (x, y, k, c) in [(-0.74, -0.62, 0.22, 0xf0527f), (0.8, 0.6, 0.24, 0xff8a2f), (0.62, 0.84, 0.16, 0xf0527f), (-0.86, -0.38, 0.14, 0xffc93f)] {
                    hibiscus(i, x, y, k, h(c));
                }
                super::wild_things::butterfly(&mut i.sub(0.86, -0.72, 0.2), h(0x4fb8f0), h(0x123a52));
            }
            World::Flowers => {
                // Sonnenblume: zwei Kränze spitzer Blätter um den dunklen Korb
                for (k, w, off, c) in [(1.34, 0.095, 0.0, h(0xe59a17)), (1.28, 0.095, 0.5, h(0xf7b822)), (1.18, 0.08, 0.25, h(0xffd04a))] {
                    for n in 0..22 {
                        let t = (n as f32 + off) / 22.0 * TAU;
                        let (a, b) = (dir(t) * 0.84, dir(t + 0.03 * (n as f32 * 1.7).sin()) * k);
                        i.leaf(c, (a.x, a.y), (b.x, b.y), w);
                    }
                }
                i.dot(h(0x7a4a1c), 0.0, 0.0, 0.99);
                // Kerne in Spiralen am Rand
                for ring in 0..3 {
                    let k = 0.93 - 0.075 * ring as f32;
                    for n in 0..44 {
                        let d = dir((n as f32 + 0.5 * ring as f32) / 44.0 * TAU) * k;
                        i.dot([h(0xd9982f), h(0x3f2410), h(0xa86c24)][ring], d.x, d.y, 0.026);
                    }
                }
                i.dot(f, 0.0, 0.0, 0.74);
            }
            World::Azores => {
                // Insel von oben: Brandung, grüne Hänge mit Hecken, Kratersee
                let wob = |t: f32, k: f32| k + 0.045 * (t * 3.0 + 0.6).sin() + 0.03 * (t * 7.0).cos() + 0.02 * (t * 11.0 + 2.0).sin();
                let shore = |k: f32| -> Vec<(f32, f32)> { (0..120).map(|n| n as f32 / 120.0 * TAU).map(|t| dir(t) * wob(t, k)).map(|d| (d.x, d.y)).collect() };
                i.poly(h(0x8fd0e0).gamma_multiply(0.55), &shore(1.32));
                i.poly(Color32::WHITE, &shore(1.25));
                i.poly(h(0x5a4d47), &shore(1.215));
                i.poly(h(0x6fae52), &shore(1.18));
                let tint = [h(0x86c060), h(0x5f9e48), h(0x9acb6c), h(0x70b058)];
                for n in 0..16 {
                    let (a, b) = (n as f32 / 16.0 * TAU, (n as f32 + 0.94) / 16.0 * TAU);
                    let (p, q, s, t) = (dir(a) * 0.98, dir(b) * 0.98, dir(b) * wob(b, 1.12), dir(a) * wob(a, 1.12));
                    i.poly(tint[n % 4], &[(p.x, p.y), (q.x, q.y), (s.x, s.y), (t.x, t.y)]);
                }
                i.dot(h(0x3f7a45), 0.0, 0.0, 1.0);
                i.dot(h(0x2f6a50), 0.0, 0.0, 0.95);
                i.dot(h(0x6fc3c8), 0.0, 0.0, 0.91);
                i.dot(f, 0.0, 0.0, 0.86);
                let y = (half + 0.24).max(0.44);
                if y < 0.7 {
                    for (x, s, w) in [(-0.1, -1.0, 0.2), (0.18, -1.1, 0.12), (0.1, 1.0, 0.22), (-0.2, 1.12, 0.12)] {
                        i.curve(Color32::WHITE, 0.018, [(x - w, s * y), (x - w * 0.4, s * y - 0.04), (x + w * 0.4, s * y + 0.04), (x + w, s * y)]);
                    }
                }
                for (deg, k) in [(24.0f32, 0.15), (38.0, 0.12), (142.0, 0.15), (156.0, 0.11), (128.0, 0.11), (-34.0, 0.12), (-48.0, 0.14), (-140.0, 0.13), (-126.0, 0.1), (52.0, 0.1)] {
                    let d = dir(deg.to_radians()) * 1.05;
                    hydrangea(i, d.x, d.y, k, if (deg as i32) % 4 == 0 { h(0x5f7fd8) } else { h(0x7f8fe8) });
                }
            }
            World::China => {
                let (gold, deep) = (h(0xe3b04a), mix(f, Color32::BLACK, 0.24));
                // Schnur, Kappen, Quaste
                i.line(gold, 0.03, &[(0.0, -1.4), (0.0, -1.1)]);
                i.ring(gold, 0.035, 0.0, -1.3, 0.07);
                i.line(gold, 0.035, &[(0.0, 1.1), (0.0, 1.3)]);
                i.dot(h(0x2f9a72), 0.0, 1.24, 0.07);
                for n in -4..=4 {
                    let x = n as f32 * 0.026;
                    i.line(if n % 2 == 0 { f } else { mix(f, gold, 0.4) }, 0.022, &[(x * 0.6, 1.36), (x * 1.5, 1.8)]);
                }
                i.bar(gold, (-0.1, 1.29), (0.1, 1.38), 0.02);
                i.dot(f.gamma_multiply(0.16), 0.0, 0.0, 1.1);
                i.dot(deep, 0.0, 0.0, 1.0);
                i.dot(f, 0.0, 0.0, 0.985);
                // Rippen laufen außen am Text vorbei
                for a in [0.9, 0.74] {
                    let v: Vec<(f32, f32)> = (0..=40).map(|n| (n as f32 / 40.0 - 0.5) * PI).map(|t| (a * t.cos(), 0.98 * t.sin())).collect();
                    let m: Vec<(f32, f32)> = v.iter().map(|(x, y)| (-x, *y)).collect();
                    // im Streifen des Textes unterbrochen
                    for side in [v, m] {
                        for part in [side.iter().filter(|q| q.1 < -half - 0.16).copied().collect::<Vec<_>>(), side.iter().filter(|q| q.1 > half + 0.16).copied().collect()] {
                            i.line(mix(f, gold, 0.55), 0.016, &part);
                        }
                    }
                }
                for s in [-1.0, 1.0] {
                    i.bar(mix(gold, Color32::BLACK, 0.25), (-0.4, s * 0.9), (0.4, s * 1.13), 0.03);
                    i.bar(gold, (-0.4, s * 0.92), (0.4, s * 1.08), 0.03);
                    for n in 0..5 {
                        let x = -0.28 + 0.14 * n as f32;
                        i.line(mix(gold, Color32::BLACK, 0.35), 0.014, &[(x - 0.03, s * 0.96), (x + 0.03, s * 0.96), (x + 0.03, s * 1.04), (x - 0.03, s * 1.04), (x - 0.03, s * 0.96)]);
                    }
                    let y = (half + 0.24).max(0.46);
                    if y < 0.66 {
                        // Glücksknoten aus Rauten
                        let y = s * (y + 0.06);
                        for (x, k) in [(0.0, 0.1), (-0.17, 0.06), (0.17, 0.06)] {
                            i.line(gold, 0.024, &[(x - k, y), (x, y - k), (x + k, y), (x, y + k), (x - k, y), (x, y - k)]);
                            i.dot(gold, x, y, 0.025);
                        }
                        for m in [-1.0, 1.0] {
                            i.line(gold, 0.02, &[(0.23 * m, y), (0.42 * m, y)]);
                        }
                    }
                }
                i.arc(Color32::from_white_alpha(90), 0.045, 0.0, 0.0, 0.87, (200.0, 228.0));
            }
            World::Japan => {
                i.dot(mix(f, self.theme.background, 0.82), 0.0, 0.0, 1.09);
                i.dot(f, 0.0, 0.0, 1.0);
                // Fudschi und Wellen unter dem Text
                let y = (half + 0.18).clamp(0.34, 0.54);
                fuji(i, 0.0, y - 0.02, 0.46, 0.34, h(0x2f4f80));
                for (row, c) in [(0, h(0x3f6aa0)), (1, h(0x2f4f80)), (2, h(0x233f6b))] {
                    let top = y + 0.24 + 0.13 * row as f32;
                    if top > 0.92 {
                        continue;
                    }
                    let e = (1.0 - top * top).sqrt();
                    let n = (e / 0.13).floor().max(1.0) as i32;
                    for k in -n..=n {
                        let x = k as f32 * 0.16 + if row % 2 == 0 { 0.0 } else { 0.08 };
                        let low = (1.0 - x * x).max(0.0).sqrt();
                        if low < top + 0.05 {
                            continue;
                        }
                        i.cap(h(0xfdf8f0), x, top + 0.09, 0.1, (180.0, 360.0));
                        i.cap(c, x, top + 0.09, 0.082, (180.0, 360.0));
                        i.arc(h(0xfdf8f0), 0.012, x, top + 0.09, 0.05, (180.0, 360.0));
                    }
                    below(i, c, 1.0, (top + 0.085).min(0.97), 0.0, 1.0);
                }
                // Kirschzweig über dem Rand
                let wood = h(0x5a4038);
                i.curve(wood, 0.05, [(1.24, -0.5), (0.9, -0.84), (0.5, -0.9), (0.1, -1.02)]);
                i.curve(wood, 0.03, [(0.8, -0.83), (0.66, -0.98), (0.6, -1.08), (0.44, -1.16)]);
                i.curve(wood, 0.028, [(0.96, -0.74), (0.94, -0.5), (0.84, -0.4), (0.86, -0.24)]);
                for (x, y, k) in [(0.12, -1.02, 0.13), (0.42, -0.92, 0.16), (0.44, -1.15, 0.1), (0.74, -0.86, 0.17), (1.02, -0.72, 0.15), (0.9, -0.44, 0.12), (1.2, -0.52, 0.11), (0.26, -0.9, 0.08), (0.86, -0.22, 0.08)] {
                    cherry(i, x, y, k, x * 5.0, if (k * 100.0) as i32 % 2 == 0 { h(0xf7b3c8) } else { h(0xfbd3de) });
                }
                for (x, y, t) in [(-0.98, -0.62, 20.0f32), (-1.08, 0.3, 80.0), (1.12, 0.36, 130.0)] {
                    let d = dir(t.to_radians()) * 0.1;
                    i.leaf(h(0xf7b3c8), (x, y), (x + d.x, y + d.y), 0.03);
                }
            }
            _ => {}
        }
        if o == World::Azores {
            bloom(i, (1.08, 0.02), 0.09, 6, 0.3, h(0xfdf3b8), h(0xf2a52c));
        }
        p.stroke(pen);
    }

    /// Königsring mit Seil, darüber die Pyramiden vor der Sonne.
    fn cartouche(&self, pen: &mut dyn Pen, p: &Plate) {
        let (z, r) = (self.z, p.r);
        let f = p.fill.unwrap_or(self.theme.background);
        let (gold, blue) = (h(0xd9a035), h(0x24589a));
        let m = r.center().x;
        let k = (r.width() * 0.42).clamp(50.0 * z, 110.0 * z);
        let i = &mut Ink { pen, c: pos2(m, r.top() + 6.0 * z), r: 78.0 * z };
        let wide = k / (78.0 * z);
        i.dot(h(0xffc861).gamma_multiply(0.35), 0.42 * wide, -0.62, 0.4);
        i.dot(h(0xf59a3a), 0.42 * wide, -0.62, 0.3);
        pyramid(i, 0.72 * wide, -0.5, 0.42 * wide.max(0.8), 0.52, h(0xe3b05c));
        pyramid(i, -0.62 * wide, -0.66, 0.56 * wide.max(0.8), 0.68, h(0xe6b562));
        pyramid(i, 0.06 * wide, -1.02, 0.8 * wide.max(0.8), 1.04, h(0xf0c673));
        for (x, k) in [(-1.08, 0.5), (1.06, 0.44)] {
            i.palm(h(0x8a5a34), h(0x4f8f45), x * wide, 0.02, k);
        }
        let rope = r.expand(11.0 * z);
        let ring = |pen: &mut dyn Pen, g: f32, c: Color32| {
            let q = r.expand(g);
            pen.rect(q, q.height() / 2.0, c, None);
        };
        ring(pen, 15.0 * z, mix(gold, Color32::BLACK, 0.4));
        ring(pen, 14.0 * z, gold);
        // Seil: schräge Striche rundum
        let rad = rope.height() / 2.0;
        let mut path = vec![pos2(rope.left() + rad, rope.top()), pos2(rope.right() - rad, rope.top())];
        path.extend((1..=24).map(|n| (-0.5 + n as f32 / 24.0) * PI).map(|t| pos2(rope.right() - rad, rope.center().y) + dir(t) * rad));
        path.push(pos2(rope.left() + rad, rope.bottom()));
        path.extend((1..=24).map(|n| (0.5 + n as f32 / 24.0) * PI).map(|t| pos2(rope.left() + rad, rope.center().y) + dir(t) * rad));
        for (q, d) in along(&path, 7.0 * z) {
            let t = (d * 0.7 + normal(d)).normalized() * 4.2 * z;
            pen.polyline(&[q - t, q + t], 1.5 * z, mix(gold, h(0x7a4a18), 0.7), false);
        }
        ring(pen, 6.0 * z, blue);
        ring(pen, 3.0 * z, h(0xfff3cf));
        ring(pen, 1.0 * z, f);
        // Knoten des Königsrings an der rechten Seite
        let x = r.right() + 15.0 * z;
        pen.rect(Rect::from_min_max(pos2(x, r.top() + r.height() * 0.2), pos2(x + 5.0 * z, r.bottom() - r.height() * 0.2)), 2.0 * z, blue, None);
        p.stroke(pen);
    }
}
