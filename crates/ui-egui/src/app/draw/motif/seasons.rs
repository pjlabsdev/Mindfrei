//! Designs der vier Jahreszeiten: Punkte und Linien. Blumen, Strandsachen und Fundstücke in
//! `seasons/things`, Winterliches in `seasons/frost`, Hintergründe in `seasons/backdrop`.

use super::*;
use std::f32::consts::{PI, TAU};

mod backdrop;
mod frost;
mod things;
use frost::*;
use things::*;

const PETAL: Color32 = Color32::from_rgb(0xf7, 0xa9, 0xc6);
const GREEN: Color32 = Color32::from_rgb(0x6d, 0xa8, 0x4a);
const TWIG: Color32 = Color32::from_rgb(0x7a, 0x52, 0x34);
const SNOW: Color32 = Color32::from_rgb(0xfb, 0xfd, 0xff);
const SEA: Color32 = Color32::from_rgb(0x3f, 0xb3, 0xc6);
/// Laubfarben für Zweige und Hintergrund
const LEAVES: [Color32; 4] = [Color32::from_rgb(0xd9, 0x5a, 0x2b), Color32::from_rgb(0xe9, 0x9a, 0x2c), Color32::from_rgb(0xb5, 0x3a, 0x2e), Color32::from_rgb(0xc9, 0xa2, 0x2f)];

/// Platz für das Zeichen am Linienende vor einem Text.
pub(super) fn mark(o: Season, z: f32) -> f32 {
    match o {
        Season::Spring | Season::Summer => 4.0 * z,
        Season::Autumn | Season::Winter => 5.0 * z,
    }
}

/// Zeichen Nr. `k` einer Jahreszeit.
pub(super) fn season_thing(i: &mut Ink, o: Season, k: usize) {
    match o {
        Season::Spring => spring_flower(i.pen, k, i.c, i.r),
        Season::Summer => beach_thing(i.pen, k, i.c, i.r),
        Season::Autumn => forest_find(i.pen, k, i.c, i.r),
        Season::Winter => winter_thing(i.pen, k, i.c, i.r),
    }
}

impl Scene<'_> {
    pub(super) fn season_edge(&self, pen: &mut dyn Pen, o: Season, pts: &[Pos2], w: f32, col: Color32, small: bool) {
        let Some(&b) = pts.last() else { return };
        let z = self.z;
        let end = {
            let back = pts.iter().rev().find(|p| p.distance(b) > 1.0).copied().unwrap_or(b - vec2(1.0, 0.0));
            (b - back).normalized()
        };
        match o {
            Season::Spring => {
                // blühender Zweig
                let at = along(pts, 6.0 * z);
                ribbon(pen, &at, w * if small { 1.0 } else { 1.35 }, w * 0.7, col);
                if small {
                    pen.polygon(&ellipse(b, end, 4.2 * z, 2.9 * z), PETAL);
                    leaf(pen, b - end * 4.5 * z, b + (normal(end) * 0.7 + end * 0.2) * 4.6 * z, 1.4 * z, GREEN);
                    leaf(pen, b - end * 4.5 * z, b + (-normal(end) * 0.7 + end * 0.2) * 4.6 * z, 1.4 * z, GREEN);
                    return;
                }
                for (k, (p, d)) in at.iter().enumerate().filter(|(k, _)| k % 3 == 2 && k + 2 < at.len()) {
                    let side = if (k / 3) % 2 == 0 { 1.0 } else { -1.0 };
                    let out = (*d * 0.7 + normal(*d) * side).normalized();
                    if (k / 3) % 3 == 1 {
                        blossom(pen, *p + normal(*d) * side * 3.0 * z, 7.4 * z, k as f32, PETAL);
                    } else {
                        leaf(pen, *p, *p + out * 12.0 * z, 3.2 * z, mix(GREEN, Color32::WHITE, 0.12));
                    }
                }
            }
            Season::Summer => {
                // Wellen mit Schaumkrone
                let v = if small { wave(pts, 1.8 * z, 15.0 * z, 0.0) } else { wave(pts, 4.6 * z, 32.0 * z, 0.0) };
                if small {
                    pen.polyline(&v, w, col, false);
                    little_shell(pen, b, 4.6 * z, Color32::from_rgb(0xf2, 0x9a, 0x7e));
                    return;
                }
                pen.polyline(&v.iter().map(|p| *p + vec2(0.0, w * 0.75)).collect::<Vec<_>>(), w * 1.1, mix(col, Color32::WHITE, 0.55), false);
                pen.polyline(&v, w * 1.2, col, false);
                dashed_polyline(pen, &v.iter().map(|p| *p - vec2(0.0, w * 0.3)).collect::<Vec<_>>(), w * 0.34, SNOW, Some((9.0 * z, 5.0 * z)));
            }
            Season::Autumn => {
                let at = along(pts, 6.0 * z);
                ribbon(pen, &at, w * if small { 1.0 } else { 1.5 }, w * 0.75, col);
                if small {
                    let c = LEAVES[(b.y / z * 0.05).rem_euclid(4.0) as usize % 4];
                    leaf(pen, b - end * 5.0 * z, b + end * 5.4 * z, 2.9 * z, c);
                    pen.polyline(&[b - end * 5.0 * z, b + end * 3.0 * z], 0.6 * z, mix(c, Color32::BLACK, 0.2), false);
                    return;
                }
                pen.polyline(&pts.iter().map(|p| *p - vec2(0.0, w * 0.26)).collect::<Vec<_>>(), w * 0.22, mix(col, Color32::WHITE, 0.35), false);
                for (k, (p, d)) in at.iter().enumerate().filter(|(k, _)| k % 3 == 2 && k + 2 < at.len()) {
                    let n = k / 3;
                    let side = if n % 2 == 0 { 1.0 } else { -1.0 };
                    let tip = *p + (*d * 0.75 + normal(*d) * side).normalized() * 14.0 * z;
                    let c = LEAVES[n % 4];
                    leaf(pen, *p, tip, 4.2 * z, c);
                    pen.polyline(&[*p, p.lerp(tip, 0.8)], 0.8 * z, mix(c, Color32::BLACK, 0.2), false);
                }
            }
            Season::Winter => {
                if small {
                    pen.polyline(pts, w * 0.8, mix(self.theme.background, SNOW, 0.75), false);
                    snowflake(pen, b, 5.6 * z, SNOW, 0.0);
                    return;
                }
                // Strickschal: Maschen in zwei Farben
                pen.polyline(&pts.iter().map(|p| *p + vec2(0.0, 1.8) * z).collect::<Vec<_>>(), w * 1.8, Color32::from_black_alpha(60), false);
                pen.polyline(pts, w * 1.8, col, false);
                for (k, (p, d)) in along(pts, 4.2 * z).iter().enumerate() {
                    let n = normal(*d) * w * 0.72;
                    let c = if (k / 3) % 2 == 0 { mix(col, Color32::BLACK, 0.16) } else { SNOW };
                    pen.polyline(&[*p + n - *d * 1.6 * z, *p + *d * 1.2 * z, *p - n - *d * 1.6 * z], w * 0.4, c, false);
                }
            }
        }
    }

    pub(super) fn season_node(&self, pen: &mut dyn Pen, o: Season, p: &Plate) {
        let z = self.z;
        if p.depth == 0 {
            return match o {
                Season::Spring => self.cherry(pen, p),
                Season::Summer => self.sun(pen, p),
                Season::Autumn => self.pumpkin(pen, p),
                Season::Winter => self.snow_globe(pen, p),
            };
        }
        self.pill(pen, p);
        let h = p.r.height().min(46.0 * z);
        if o == Season::Winter {
            snow_cap(pen, p, z);
        }
        self.badge(pen, Motif::Season(o), p, h * 0.62, 0.4);
    }

    /// Große Kirschblüte, der Text steht im hellen Herz.
    fn cherry(&self, pen: &mut dyn Pen, p: &Plate) {
        let (z, r) = (self.z, p.r);
        let (c, k) = (r.center(), r.width().min(r.height()) / 2.0 * 0.76);
        for i in 0..5 {
            let d = dir((i as f32 / 5.0 + 0.05) * TAU + 0.31);
            smooth_leaf(pen, c + d * k * 0.8, c + d * k * 1.5, k * 0.13, GREEN);
            pen.polyline(&[c + d * k * 0.9, c + d * k * 1.4], k * 0.012, mix(GREEN, Color32::WHITE, 0.45), false);
        }
        for (low, col) in [(4.0, Color32::from_black_alpha(20)), (0.0, PETAL)] {
            for i in 0..5 {
                petal(pen, c + vec2(0.0, low) * z, dir((i as f32 / 5.0 - 0.25) * TAU), k * 1.42, col);
            }
        }
        for i in 0..5 {
            let t = (i as f32 / 5.0 - 0.25) * TAU;
            for a in [-0.24, -0.08, 0.08, 0.24f32] {
                pen.polyline(&[c + dir(t + a * 0.8) * k * 0.95, c + dir(t + a) * k * (1.24 - a.abs() * 0.3)], k * 0.012, mix(PETAL, Color32::from_rgb(0xd8, 0x4c, 0x86), 0.45), false);
            }
        }
        // Staubfäden rund um das Herz
        pen.circle(c, k * 0.98, mix(PETAL, Color32::from_rgb(0xe0, 0x5c, 0x92), 0.4), None);
        pen.circle(c, k * 0.93, p.fill.unwrap_or(self.theme.background), None);
        for i in 0..30 {
            let t = i as f32 / 30.0 * TAU;
            let m = if i % 2 == 0 { 1.1 } else { 1.04 };
            pen.polyline(&[c + dir(t) * k * 0.9, c + dir(t) * k * m], k * 0.01, Color32::from_rgb(0xd8, 0x5c, 0x90), false);
            pen.circle(c + dir(t) * k * m, k * 0.026, Color32::from_rgb(0xf6, 0xb8, 0x2e), None);
        }
        p.stroke(pen);
    }

    /// Sonne mit langen und kurzen Strahlen.
    fn sun(&self, pen: &mut dyn Pen, p: &Plate) {
        let r = p.r;
        let f = p.fill.unwrap_or(self.theme.background);
        let (c, k) = (r.center(), r.width().min(r.height()) / 2.0 * 0.82);
        let hot = Color32::from_rgb(0xff, 0x9f, 0x2b);
        for i in 0..32 {
            let t = i as f32 / 32.0 * TAU;
            let (far, wide, col) = if i % 2 == 0 { (1.42, 0.085, mix(f, hot, 0.6)) } else { (1.25, 0.07, f) };
            pen.polygon(&round_corners(&[c + dir(t - wide) * k * 1.08, c + dir(t) * k * far, c + dir(t + wide) * k * 1.08], k * 0.03), col);
        }
        pen.circle(c, k * 1.05, self.theme.background, None);
        pen.circle(c, k, mix(f, hot, 0.5), None);
        pen.circle(c, k * 0.955, f, None);
        pen.circle(c - vec2(0.0, k * 0.03), k * 0.86, mix(f, Color32::WHITE, 0.16), None);
        let arc: Vec<Pos2> = (0..=14).map(|i| (205.0 + 3.4 * i as f32).to_radians()).map(|t| c + dir(t) * k * 0.86).collect();
        pen.polyline(&arc, k * 0.035, mix(f, Color32::WHITE, 0.7), false);
        p.stroke(pen);
    }

    /// Kürbis mit Rippen, Stiel, Blatt und Ranke.
    fn pumpkin(&self, pen: &mut dyn Pen, p: &Plate) {
        let (z, r) = (self.z, p.r);
        let f = p.fill.unwrap_or(self.theme.background);
        let c = r.center();
        let (a, b) = (r.width() / 2.0, (r.height() / 2.0 * 1.12).max(r.width() * 0.29));
        let right = vec2(1.0, 0.0);
        let green = Color32::from_rgb(0x5f, 0x7f, 0x36);
        pen.polygon(&ellipse(c + vec2(0.0, b * 0.98), right, a * 0.9, b * 0.16), Color32::from_black_alpha(34));
        // Stiel und Blatt dahinter
        let top = c - vec2(0.0, b * 0.86);
        let u = (b * 0.5).min(40.0 * z);
        let stem = bezier_points([top + vec2(0.0, u * 0.2), top - vec2(0.0, u * 0.5), top + vec2(u * 0.05, -u * 0.85), top + vec2(u * 0.5, -u * 1.05)], 12);
        let at = along(&stem, u * 0.08);
        ribbon(pen, &at, u * 0.55, u * 0.3, mix(green, Color32::BLACK, 0.12));
        let tail: Vec<Pos2> = (0..=44).map(|i| i as f32 / 44.0).map(|t| top + vec2(-u * (0.2 + 1.7 * t) - u * 0.26 * (t * 15.0).sin() * t, -u * (0.2 + 0.45 * t) - u * 0.26 * (1.0 - (t * 15.0).cos()) * t)).collect();
        pen.polyline(&tail, 2.2 * z, green, false);
        let l = top + vec2(u * 0.35, -u * 0.05);
        smooth_leaf(pen, l, l + vec2(1.9, -0.62) * u, u * 0.42, mix(green, Color32::WHITE, 0.12));
        pen.polyline(&[l, l + vec2(1.6, -0.52) * u], 1.4 * z, mix(green, Color32::WHITE, 0.45), false);
        // Rippen von außen nach innen
        let dark = Color32::from_rgb(0xa8, 0x48, 0x10);
        for (x, wide, tall, t) in [(0.68, 0.36, 0.84, 0.3), (0.38, 0.42, 0.96, 0.15), (0.0, 0.42, 1.0, 0.0)] {
            for s in [-1.0, 1.0] {
                let q = c + vec2(x * a * s, 0.0);
                pen.polygon(&ellipse(q, right, a * wide, b * tall), mix(f, dark, t + 0.22));
                pen.polygon(&ellipse(q - vec2(s * a * 0.012, b * 0.01), right, a * (wide - 0.018), b * (tall - 0.025)), mix(f, dark, t));
                if x == 0.0 {
                    break;
                }
            }
        }
        // Glanz auf den Rippen, über und unter dem Text
        for (x, y) in [(-0.62, -0.42), (-0.2, -0.66), (0.24, -0.66)] {
            let q = c + vec2(x * a, y * b);
            pen.polyline(&bezier_points([q + vec2(-0.05 * a, 0.12 * b), q + vec2(-0.03 * a, 0.02 * b), q + vec2(0.0, -0.05 * b), q + vec2(0.03 * a, -0.1 * b)], 8), b * 0.06, mix(f, Color32::WHITE, 0.42), false);
        }
        p.stroke(pen);
    }

    /// Schneekugel auf einem Sockel; unten Schnee und Tannen, der Text schwebt darüber.
    fn snow_globe(&self, pen: &mut dyn Pen, p: &Plate) {
        let (z, r) = (self.z, p.r);
        let f = p.fill.unwrap_or(self.theme.background);
        let (c, k) = (r.center(), r.width().min(r.height()) / 2.0 * 0.9);
        let wood = Color32::from_rgb(0x9a, 0x4b, 0x3c);
        let foot = round_corners(&around(c, k, &[(-0.62, 0.78), (0.62, 0.78), (0.8, 1.22), (0.74, 1.3), (-0.74, 1.3), (-0.8, 1.22)]), k * 0.05);
        pen.polygon(&foot.iter().map(|q| *q + vec2(0.0, 4.0) * z).collect::<Vec<_>>(), Color32::from_black_alpha(70));
        pen.polygon(&foot, wood);
        pen.polyline(&around(c, k, &[(-0.7, 1.1), (0.7, 1.1)]), k * 0.035, Color32::from_rgb(0xe8, 0xb8, 0x58), false);
        pen.circle(c, k * 1.07, mix(self.theme.background, SNOW, 0.28), None);
        pen.circle(c, k, f, None);
        // Schnee: Kreisabschnitt mit welliger Kante
        let level = |x: f32| 0.6 - 0.05 * (x * 4.0 + 0.6).sin();
        let trees = [(-0.5, 0.28), (0.5, 0.32), (-0.68, 0.18), (0.69, 0.19)];
        for (x, h) in trees {
            fir(pen, c + vec2(x, level(x) + 0.05) * k, k * h, Color32::from_rgb(0x3f, 0x86, 0x6e), true);
        }
        let from = 0.62f32.asin();
        let mut ground: Vec<Pos2> = (0..=30).map(|i| from + (PI - 2.0 * from) * i as f32 / 30.0).map(|t| c + dir(t) * k * 0.985).collect();
        ground.extend((0..=20).map(|i| -0.76 + 1.52 * i as f32 / 20.0).map(|x| c + vec2(x, level(x)) * k));
        pen.fill_shape(&ground, SNOW);
        for i in 0..34 {
            let s = Seed::at(i, 61);
            let (t, m) = (PI + PI * s.f(1), 0.46 + 0.46 * s.f(2));
            pen.circle(c + dir(t) * k * m, k * (0.012 + 0.014 * s.f(3)), SNOW, Some((k * 0.005, mix(f, Color32::from_rgb(0x7f, 0xb4, 0xd8), 0.5))));
        }
        // Glas
        pen.circle(c, k, Color32::TRANSPARENT, Some((k * 0.025, mix(f, Color32::from_rgb(0x6f, 0xa8, 0xd0), 0.55))));
        let arc: Vec<Pos2> = (0..=16).map(|i| (196.0 + 3.2 * i as f32).to_radians()).map(|t| c + dir(t) * k * 0.9).collect();
        pen.polyline(&arc, k * 0.04, Color32::WHITE, false);
        p.stroke(pen);
    }
}
