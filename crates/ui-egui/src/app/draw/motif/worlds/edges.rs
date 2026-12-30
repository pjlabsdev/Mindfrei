//! Linien der Hauptäste.

use super::east_things::cherry;
use super::land_things::hydrangea;
use super::nature_things::oak_leaf;
use super::*;

impl Scene<'_> {
    pub(in super::super) fn world_edge(&self, pen: &mut dyn Pen, o: World, pts: &[Pos2], w: f32, col: Color32, small: bool) {
        let Some(&b) = pts.last() else { return };
        let z = self.z;
        if small {
            return self.world_twig(pen, o, pts, w, col, b);
        }
        let at = along(pts, 6.0 * z);
        // jedes `n`-te Stück, ohne die Enden
        let every = |n: usize, from: usize| at.iter().enumerate().filter(move |(k, _)| k % n == from).filter(|(k, _)| *k > 0 && k + 1 < at.len()).map(move |(k, v)| (k / n, v.0, v.1));
        match o {
            World::Skiing => {
                // Doppelspur im Schnee
                pen.polyline(pts, w * 3.0, Color32::WHITE, false);
                let v: Vec<_> = along(&wave(pts, 3.0 * z, 70.0 * z, 0.0), 6.0 * z);
                tracks(pen, &v, &[(-2.6 * z, w * 0.62, col), (2.6 * z, w * 0.62, col)]);
            }
            World::Bodybuilding => {
                // Kette
                for (n, (p, d)) in along(pts, 9.0 * z).iter().enumerate() {
                    if n % 2 == 0 {
                        closed(pen, &ellipse(*p, *d, 6.6 * z, 3.9 * z), w * 0.5, mix(col, Color32::WHITE, 0.25));
                    } else {
                        pen.polyline(&[*p - *d * 6.0 * z, *p + *d * 6.0 * z], w * 0.6, mix(col, Color32::BLACK, 0.12), false);
                    }
                }
            }
            World::Running => {
                pen.polyline(pts, w * 2.0, mix(col, Color32::BLACK, 0.12), false);
                pen.polyline(pts, w * 1.8, col, false);
                tracks(pen, &at, &[(-0.42 * w, 1.1 * z, h(0xfff1e8)), (0.42 * w, 1.1 * z, h(0xfff1e8))]);
            }
            World::Tennis => {
                // weiße Platzlinie, darauf fliegt der Ball mit Schweif
                pen.polyline(pts, w * 1.5, Color32::WHITE, false);
                dashed_polyline(pen, pts, w * 0.6, col, Some((8.0 * z, 6.0 * z)));
                if let Some((q, _)) = at.get(at.len() / 2) {
                    ball_things::tennis_ball(&mut Ink { pen, c: *q, r: 8.0 * z }, 0.0, 0.0, 1.0);
                }
            }
            World::Football => {
                // Kreidelinie auf dem Rasen, darauf rollt der Ball
                pen.polyline(pts, w * 1.2, h(0xffffff), false);
                if let Some((p, _)) = at.get(at.len() / 2) {
                    ball_things::football_at(&mut Ink { pen, c: *p, r: 8.4 * z }, 0.0, 0.0, 1.0);
                }
            }
            World::Triathlon => tracks(pen, &at, &[(-w * 0.82, w * 0.76, h(0x2c86b8)), (0.0, w * 0.76, h(0xef8a2c)), (w * 0.82, w * 0.76, h(0x4aa35a))]),
            World::Singing => {
                // Notenlinien, die sanft schwingen
                let v = along(&wave(pts, 3.4 * z, 90.0 * z, 0.0), 6.0 * z);
                let lines: Vec<_> = (-2..=2).map(|n| (n as f32 * 3.6 * z, w * 0.3, col)).collect();
                tracks(pen, &v, &lines);
                for (n, (p, d)) in v.iter().enumerate().filter(|(k, _)| k % 4 == 2) {
                    let q = *p + normal(*d) * [3.6, -1.8, 1.8, -3.6][n / 4 % 4] * z;
                    pen.polygon(&ellipse(q, dir(-0.35), 3.7 * z, 2.7 * z), h(0x4a1f38));
                    pen.polyline(&[q + vec2(3.2, -0.4) * z, q + vec2(3.2, -14.0) * z], 1.2 * z, h(0x4a1f38), false);
                }
            }
            World::Dancing => {
                // Gymnastikband, schwingt breit und schmal
                let v = wave(pts, 6.0 * z, 52.0 * z, 0.0);
                let u = along(&v, 3.0 * z);
                for (k, s) in u.windows(2).enumerate() {
                    let t = (k as f32 * 0.36).sin();
                    pen.polyline(&[s[0].0, s[1].0], w * (0.9 + 0.7 * t.abs()), if t > 0.0 { col } else { mix(col, h(0xffc0a0), 0.45) }, false);
                }
            }
            World::Computer => {
                // Datenleitung mit Einsen und Nullen
                pen.polyline(pts, w * 1.3, mix(col, Color32::BLACK, 0.2), false);
                pen.polyline(pts, w * 0.95, col, false);
                for (n, p, d) in every(2, 1) {
                    if n % 3 == 0 {
                        pen.circle(p, 4.4 * z, self.theme.background, Some((1.6 * z, col)));
                    } else {
                        pen.polyline(&[p - d * 2.4 * z, p + d * 2.4 * z], 1.4 * z, h(0x9ff0c0), false);
                    }
                }
            }
            World::Movie => {
                // Filmstreifen mit Löchern und Bildern
                pen.polyline(pts, w * 1.9, h(0x0f0c11), false);
                tracks(pen, &at, &[(0.0, w * 1.06, h(0xd9a441))]);
                for (p, d) in along(pts, 5.0 * z) {
                    for s in [-1.0, 1.0] {
                        pen.polygon(&put(p + normal(d) * s * w * 0.75, d, 1.3 * z, &[(-1.0, -0.8), (1.0, -0.8), (1.0, 0.8), (-1.0, 0.8)]), h(0xf7efe4));
                    }
                }
                for (p, d) in along(pts, 15.0 * z) {
                    pen.polyline(&[p - normal(d) * w * 0.55, p + normal(d) * w * 0.55], 2.0 * z, h(0x0f0c11), false);
                }
            }
            World::Theater => {
                // goldene Kordel
                pen.polyline(pts, w * 1.7, mix(col, Color32::BLACK, 0.4), false);
                pen.polyline(pts, w * 1.4, col, false);
                for (p, d) in along(pts, 5.0 * z) {
                    let n = normal(d) * w * 0.62;
                    pen.polyline(&[p + n - d * 2.2 * z, p - n + d * 2.2 * z], 1.3 * z, mix(col, h(0x7a3a14), 0.6), false);
                }
            }
            World::Forest => {
                // Ast mit Blättern und Nadeln
                ribbon(pen, &at, w * 1.5, w * 0.7, col);
                for (n, p, d) in every(3, 1) {
                    let s = if n % 2 == 0 { 1.0 } else { -1.0 };
                    let t = (d * 0.6 + normal(d) * s).normalized();
                    match n % 3 {
                        0 => {
                            for k in 0..6 {
                                let q = p + t * (3.0 + 2.2 * k as f32) * z;
                                for m in [-1.0, 1.0] {
                                    pen.polyline(&[q, q + (t * 0.8 + normal(t) * m) * 3.6 * z], 1.2 * z, h(0x3f7a56), false);
                                }
                            }
                            pen.polyline(&[p, p + t * 15.0 * z], 1.2 * z, h(0x5a4a30), false);
                        }
                        1 => smooth_leaf(pen, p, p + t * 14.0 * z, 3.8 * z, h(0x7fae4a)),
                        _ => oak_leaf(&mut Ink { pen, c: p + t * 9.0 * z, r: 7.0 * z }, h(0xd99a35)),
                    }
                }
            }
            World::Palms => {
                // Wedel
                for (k, (p, d)) in along(pts, 4.0 * z).iter().enumerate() {
                    for s in [-1.0, 1.0] {
                        leaf(pen, *p, *p + (*d * 0.8 + normal(*d) * s).normalized() * 12.0 * z, 1.7 * z, if k % 2 == 0 { col } else { mix(col, Color32::WHITE, 0.2) });
                    }
                }
                pen.polyline(pts, w * 0.8, mix(col, h(0x6b5a2a), 0.4), false);
            }
            World::Jungle => {
                // Lianen, die sich umeinander winden
                pen.polyline(&wave(pts, 4.2 * z, 44.0 * z, PI), w * 0.8, h(0x7a5a34), false);
                pen.polyline(&wave(pts, 4.2 * z, 44.0 * z, 0.0), w, col, false);
                for (n, p, d) in every(3, 2) {
                    let s = if n % 2 == 0 { 1.0 } else { -1.0 };
                    let q = p + normal(d) * s * 4.0 * z;
                    smooth_leaf(pen, q, q + (d * 0.5 + normal(d) * s).normalized() * 14.0 * z, 4.6 * z, [h(0x8fcf5a), h(0x4fa45a), h(0xb7dd6a)][n % 3]);
                }
            }
            World::Flowers => {
                ribbon(pen, &at, w * 1.1, w * 0.8, col);
                for (n, p, d) in every(3, 1) {
                    let s = if n % 2 == 0 { 1.0 } else { -1.0 };
                    let t = (d * 0.8 + normal(d) * s).normalized();
                    if n % 2 == 0 {
                        smooth_leaf(pen, p, p + t * 15.0 * z, 3.6 * z, mix(col, h(0xb7dd6a), 0.3));
                    } else {
                        let q = p + t * 11.0 * z;
                        pen.polyline(&[p, q], w * 0.45, col, false);
                        let c = [h(0xe0608e), h(0x5f86ea), h(0xf7b51f), h(0x9a7ae0)][n / 2 % 4];
                        wild_things::bloom(&mut Ink { pen, c: q, r: 6.6 * z }, (0.0, 0.0), 1.0, 7, 0.26, c, h(0xfff0b0));
                    }
                }
            }
            World::Azores => {
                // Hecke aus Hortensien
                pen.polyline(pts, w * 1.4, col, false);
                for (k, (p, d)) in along(pts, 7.0 * z).iter().enumerate() {
                    pen.circle(*p + normal(*d) * if k % 2 == 0 { 2.6 } else { -2.6 } * z, 4.6 * z, if k % 2 == 0 { col } else { mix(col, h(0x9acb6c), 0.4) }, None);
                }
                for (n, p, d) in every(3, 2) {
                    let q = p + normal(d) * if n % 2 == 0 { 3.4 } else { -3.4 } * z;
                    hydrangea(&mut Ink { pen, c: q, r: 6.4 * z }, 0.0, 0.0, 1.0, [h(0x5f7fd8), h(0x8a8fe8), h(0x74a8ea)][n % 3]);
                }
            }
            World::Pyramids => {
                // Quader, dazwischen blaue Zeichen
                pen.polyline(pts, w * 2.1, mix(col, h(0x7a4a18), 0.45), false);
                let v = along(pts, 14.0 * z);
                for (k, s) in v.windows(2).enumerate() {
                    pen.polyline(&[s[0].0.lerp(s[1].0, 0.18), s[0].0.lerp(s[1].0, 0.82)], w * 1.6, if k % 2 == 0 { h(0xf0cb80) } else { h(0xe3b562) }, false);
                    let (q, d) = (s[0].0.lerp(s[1].0, 0.5), s[0].1);
                    match k % 3 {
                        0 => pen.polygon(&[q - d * 2.6 * z + vec2(0.0, 1.8) * z, q + d * 2.6 * z + vec2(0.0, 1.8) * z, q - vec2(0.0, 2.4) * z], h(0x24589a)),
                        1 => pen.circle(q, 1.9 * z, h(0xb8303a), None),
                        _ => pen.polyline(&[q - d * 2.6 * z, q + d * 2.6 * z], 1.5 * z, h(0x2f8f8a), false),
                    }
                }
            }
            World::China => {
                // rote Kordel mit Glücksknoten
                tracks(pen, &at, &[(-1.6 * z, w * 0.55, h(0xcf2a27)), (1.6 * z, w * 0.55, h(0xcf2a27))]);
                for (n, p, d) in every(5, 2) {
                    let k = if n % 2 == 0 { 7.4 } else { 4.6 } * z;
                    let v = [p - d * k, p + normal(d) * k, p + d * k, p - normal(d) * k];
                    pen.polygon(&v, h(0xcf2a27));
                    closed(pen, &v, 1.2 * z, h(0xe3b04a));
                    pen.polygon(&v.map(|q| p + (q - p) * 0.36), h(0xe3b04a));
                }
            }
            World::Japan => {
                // Kirschzweig
                ribbon(pen, &at, w * 1.3, w * 0.7, col);
                for (n, p, d) in every(4, 2) {
                    let s = if n % 2 == 0 { 1.0 } else { -1.0 };
                    let q = p + (d * 0.4 + normal(d) * s).normalized() * 7.0 * z;
                    pen.polyline(&[p, q], w * 0.5, col, false);
                    cherry(&mut Ink { pen, c: q, r: [7.4, 5.8, 6.8][n % 3] * z }, 0.0, 0.0, 1.0, n as f32, if n % 2 == 0 { h(0xf7a9c2) } else { h(0xfbcbd8) });
                }
                for (n, p, d) in every(4, 0) {
                    pen.circle(p + normal(d) * if n % 2 == 0 { 3.6 } else { -3.6 } * z, 1.9 * z, h(0xe0708f), None);
                }
            }
        }
    }
}
