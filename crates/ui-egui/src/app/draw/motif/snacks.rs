//! Designs, die jeweils ein Gericht sind: Burger, Pizza, Spiegelei, Wassermelone. Zutaten in
//! `snacks/things`, Hintergründe in `snacks/backdrop`.

use super::*;
use std::f32::consts::{PI, TAU};

mod backdrop;
mod things;
use things::*;

const BUN: Color32 = Color32::from_rgb(0xe3, 0x9a, 0x45);
const MUSTARD: Color32 = Color32::from_rgb(0xf2, 0xb8, 0x1f);
const KETCHUP: Color32 = Color32::from_rgb(0xd2, 0x40, 0x2f);
const SALAD: Color32 = Color32::from_rgb(0x6f, 0xb0, 0x3f);
const CHEDDAR: Color32 = Color32::from_rgb(0xff, 0xc2, 0x33);
const RIND: Color32 = Color32::from_rgb(0x2c, 0x7a, 0x3a);
const SEED: Color32 = Color32::from_rgb(0x3a, 0x18, 0x20);
const OLIVE: Color32 = Color32::from_rgb(0x2f, 0x2b, 0x33);
const BASIL: Color32 = Color32::from_rgb(0x4f, 0x92, 0x3c);

/// Platz für das Zeichen am Linienende vor einem Text.
pub(super) fn mark(o: Snack, z: f32) -> f32 {
    match o {
        Snack::Burger => 2.6 * z,
        Snack::Pizza | Snack::Egg => 4.4 * z,
        Snack::Melon => 4.0 * z,
    }
}

/// Höhe des Burgerdeckels bei der Breite `w` des Fleischs.
pub(super) fn lid(w: f32, z: f32) -> f32 {
    (w * 0.3).clamp(34.0 * z, 60.0 * z)
}

/// Mittlere Breite des Eiweißes rund um den Dotter der Breite `w`.
pub(super) fn spread(w: f32, z: f32) -> f32 {
    (w * 0.18).clamp(20.0 * z, 46.0 * z)
}

/// Zeichen Nr. `k` eines Gerichts.
pub(super) fn snack_thing(i: &mut Ink, o: Snack, k: usize, tint: Color32, out: f32) {
    let (c, r) = (i.c, i.r);
    match o {
        Snack::Burger => ingredient(i.pen, k, c, r),
        Snack::Pizza => pizza_slice(i.pen, k, c, vec2(out, 0.0), r * 1.14),
        Snack::Egg => yolk_ball(i.pen, c, vec2(r * 0.68, r * 0.68), tint),
        Snack::Melon => melon_wedge(i.pen, c - vec2(0.0, r * 0.42), r, mix(tint, Color32::from_rgb(0xe8, 0x3c, 0x50), 0.35)),
    }
}

impl Scene<'_> {
    pub(super) fn snack_edge(&self, pen: &mut dyn Pen, o: Snack, pts: &[Pos2], w: f32, col: Color32, small: bool) {
        let Some(&b) = pts.last() else { return };
        let z = self.z;
        match o {
            Snack::Burger => {
                // Ketchup und Senf, umeinander geschlängelt
                let shine = |pen: &mut dyn Pen, v: &[Pos2], c: Color32| {
                    pen.polyline(v, w, c, false);
                    pen.polyline(&v.iter().map(|p| *p - vec2(0.0, w * 0.22)).collect::<Vec<_>>(), w * 0.24, mix(c, Color32::WHITE, 0.5), false);
                };
                if small {
                    shine(pen, &wave(pts, 1.8 * z, 15.0 * z, 0.0), col);
                    pen.circle(b, 2.6 * z, col, None);
                    return;
                }
                shine(pen, &wave(pts, 4.6 * z, 34.0 * z, PI), MUSTARD);
                shine(pen, &wave(pts, 4.6 * z, 34.0 * z, 0.0), col);
            }
            Snack::Pizza => {
                // Käsefaden: an den Enden breit, in der Mitte lang gezogen
                let at = along(pts, 4.0 * z);
                let n = at.len().saturating_sub(1).max(1) as f32;
                for (k, v) in at.windows(2).enumerate() {
                    let t = 2.0 * (k as f32 + 0.5) / n - 1.0;
                    pen.polyline(&[v[0].0, v[1].0], w * (0.75 + if small { 0.4 } else { 1.7 } * t.powi(4)), col, false);
                }
                if small {
                    pen.circle(b, 4.2 * z, Color32::from_rgb(0xe0, 0x50, 0x38), None);
                    pen.circle(b - vec2(1.2, 1.3) * z, 1.1 * z, Color32::from_white_alpha(190), None);
                    return;
                }
                // Tropfen, die nach unten hängen
                for (k, (p, _)) in at.iter().enumerate().filter(|(k, _)| k % 9 == 5 && k + 5 < at.len()) {
                    let l = (5.0 + 5.0 * Seed::at(k as i32, 5).f(1)) * z;
                    pen.polyline(&[*p, *p + vec2(0.0, l)], w * 0.42, col, false);
                    pen.circle(*p + vec2(0.0, l), w * 0.36, col, None);
                }
            }
            Snack::Egg => {
                // Eiweiß mit einem Faden Dotter
                let white = Color32::from_rgb(0xff, 0xfe, 0xfb);
                pen.polyline(&pts.iter().map(|p| *p + vec2(0.3, 1.5) * z).collect::<Vec<_>>(), w * 1.9, Color32::from_black_alpha(22), false);
                pen.polyline(pts, w * 1.9, white, false);
                pen.polyline(pts, w * 0.7, col, false);
                if small {
                    pen.circle(b, 4.6 * z, white, None);
                    pen.circle(b, 2.7 * z, col, None);
                }
            }
            Snack::Melon => {
                // Schale mit hellem Zickzack
                pen.polyline(pts, w * if small { 1.0 } else { 1.7 }, col, false);
                if small {
                    let back = pts.iter().rev().find(|p| p.distance(b) > 1.0).copied().unwrap_or(b - vec2(1.0, 0.0));
                    melon_seed(pen, b, b - back, 4.0 * z, SEED);
                    return;
                }
                let at = along(pts, 4.5 * z);
                let v: Vec<Pos2> = at.iter().enumerate().map(|(k, (p, d))| *p + normal(*d) * w * if k % 2 == 0 { 0.42 } else { -0.42 }).collect();
                pen.polyline(&v, w * 0.36, mix(col, Color32::from_rgb(0xc9, 0xe8, 0x8e), 0.62), false);
            }
        }
    }

    pub(super) fn snack_node(&self, pen: &mut dyn Pen, o: Snack, p: &Plate) {
        let z = self.z;
        let h = p.r.height().min(46.0 * z);
        match (o, p.depth == 0) {
            (Snack::Burger, true) => self.burger(pen, p),
            (Snack::Pizza, true) => self.pizza(pen, p),
            (Snack::Egg, true) => self.fried_egg(pen, p),
            (Snack::Melon, true) => self.melon(pen, p),
            (Snack::Burger, _) => {
                self.pill(pen, p);
                self.badge(pen, Motif::Snack(o), p, h * 0.6, 0.38);
            }
            (Snack::Pizza, _) => {
                self.pill(pen, p);
                self.badge(pen, Motif::Snack(o), p, h * 0.62, 0.4);
            }
            (Snack::Egg, _) => {
                let white = p.fill.unwrap_or(Color32::WHITE);
                let mut ring = p.ring.clone();
                ring.extend(p.ring.first().copied());
                let c = p.r.center();
                // Rand aus zerlaufenem Eiweiß, je Punkt etwas anders
                let turn = (p.r.width() / z * 0.37).sin() * 3.0;
                let blob = |grow: f32| -> Vec<Pos2> {
                    let at = along(&ring, 4.0 * z);
                    let n = at.len().saturating_sub(1).max(1);
                    at.iter()
                        .take(n)
                        .enumerate()
                        .map(|(k, (q, d))| {
                            let t = k as f32 / n as f32 * TAU;
                            let out = if normal(*d).dot(*q - c) < 0.0 { -normal(*d) } else { normal(*d) };
                            *q + out * (grow + 1.6 * (t * 7.0 + turn).sin() + 1.2 * (t * 4.0 - turn).cos()) * z
                        })
                        .collect()
                };
                pen.fill_shape(&blob(2.0).iter().map(|q| *q + vec2(1.0, 3.0) * z).collect::<Vec<_>>(), Color32::from_black_alpha(26));
                let rim = blob(2.2);
                pen.fill_shape(&rim, white);
                // zarter Rand in der Farbe des Asts, damit sie auch ohne Dotter zu sehen ist
                if let Some((w, c)) = p.stroke {
                    closed(pen, &rim, w, c.gamma_multiply(0.75));
                }
                let yolk = p.stroke.map_or(CHEDDAR, |s| s.1);
                let k = h * 0.56;
                let q = p.stem(-k * 0.1);
                let around: Vec<Pos2> = (0..40).map(|i| i as f32 / 40.0 * TAU).map(|t| q + dir(t) * k * (1.02 + 0.07 * (t * 5.0 + turn).sin())).collect();
                pen.fill_shape(&around, white);
                self.badge(pen, Motif::Snack(o), &Plate { fill: Some(yolk), pick: p.pick, ring: Vec::new(), ..*p }, k * 0.92, 0.11);
            }
            (Snack::Melon, _) => {
                let Some(f) = p.fill else { return p.stroke(pen) };
                let (w, rind) = p.stroke.unwrap_or((2.0 * z, RIND));
                p.area(pen, &p.moved(vec2(0.0, 0.0), 1.6 * z), rind);
                p.area(pen, &p.moved(vec2(0.0, 0.0), 1.6 * z - w), mix(f, Color32::from_rgb(0xf6, 0xff, 0xe6), 0.82));
                p.area(pen, &p.moved(vec2(0.0, 0.0), 0.2 * z - w), f);
                // Kerne am freien Ende
                let far = if p.left { p.r.left() + p.r.height() * 0.22 } else { p.r.right() - p.r.height() * 0.22 };
                for (x, y) in [(0.0, -0.2), (0.07, 0.2)] {
                    let s = if p.left { 1.0 } else { -1.0 };
                    melon_seed(pen, pos2(far - s * x * h, p.r.center().y + y * h), vec2(s, y * 2.0), 3.0 * z, SEED);
                }
                self.badge(pen, Motif::Snack(o), p, h * 0.62, 0.42);
            }
        }
    }

    /// Burger von der Seite: Der Text steht auf dem Fleisch, darüber und darunter der Rest.
    fn burger(&self, pen: &mut dyn Pen, p: &Plate) {
        let (z, r) = (self.z, p.r);
        let Some(f) = p.fill else { return p.stroke(pen) };
        let (c, a) = (r.center().x, r.width() / 2.0);
        let slab = |pen: &mut dyn Pen, grow: f32, top: f32, h: f32, col: Color32| {
            pen.rect(Rect::from_min_max(pos2(r.left() - grow * z, top), pos2(r.right() + grow * z, top + h * z)), h * z * 0.48, col, None);
        };
        // untere Brothälfte
        let base = Rect::from_min_max(pos2(r.left() - 3.0 * z, r.bottom() - 8.0 * z), pos2(r.right() + 3.0 * z, r.bottom() + 20.0 * z));
        pen.polygon(&ellipse(pos2(c, base.bottom() + 1.0 * z), vec2(1.0, 0.0), a * 1.02, 5.0 * z), Color32::from_black_alpha(30));
        pen.rect(base, 12.0 * z, BUN, None);
        pen.rect(Rect::from_min_max(pos2(base.left() + 5.0 * z, r.bottom()), pos2(base.right() - 5.0 * z, r.bottom() + 5.0 * z)), 2.0 * z, mix(BUN, Color32::WHITE, 0.5), None);
        // Deckel
        let foot = r.top() - 19.0 * z;
        let tall = lid(r.width(), z);
        let dome = |k: f32, low: f32| -> Vec<Pos2> {
            (0..=40).map(|i| PI + PI * i as f32 / 40.0).map(|t| pos2(c + t.cos().signum() * t.cos().abs().powf(0.72) * (a + 7.0 * z) * k, foot - t.sin().abs().powf(0.78) * tall * k + low)).collect()
        };
        pen.rect(Rect::from_min_max(pos2(c - a - 7.0 * z, foot - 7.0 * z), pos2(c + a + 7.0 * z, foot + 5.0 * z)), 5.0 * z, mix(BUN, Color32::BLACK, 0.1), None);
        pen.polygon(&dome(1.0, 0.0), BUN);
        pen.polygon(&dome(0.88, -tall * 0.09), mix(BUN, Color32::from_rgb(0xff, 0xc8, 0x78), 0.4));
        let rows = [(0.36, 4), (0.58, 3), (0.76, 2)];
        for (row, (up, n)) in rows.into_iter().enumerate() {
            for i in 0..n * 2 {
                let x = ((i as f32 + 0.5) / n as f32 - 1.0) * (0.86 - 0.62 * up * up) + 0.04 * if row % 2 == 0 { 1.0 } else { -1.0 };
                let lean = vec2(1.0, x * 0.9 + 0.5 * (i as f32 * 2.3 + row as f32).sin());
                pen.polygon(&ellipse(pos2(c + x * a, foot - up * tall), lean, 3.6 * z, 2.0 * z), Color32::from_rgb(0xff, 0xf1, 0xd2));
            }
        }
        // Tomate, Salat
        slab(pen, 1.0, r.top() - 18.0 * z, 8.0, KETCHUP);
        pen.polyline(&[pos2(r.left() + 6.0 * z, r.top() - 15.5 * z), pos2(r.right() - 6.0 * z, r.top() - 15.5 * z)], 1.5 * z, mix(KETCHUP, Color32::WHITE, 0.4), false);
        let line = [pos2(r.left() - 8.0 * z, r.top() - 7.0 * z), pos2(r.right() + 8.0 * z, r.top() - 7.0 * z)];
        let frill = wave(&line, 3.4 * z, 17.0 * z, 0.0);
        pen.polyline(&frill, 8.0 * z, SALAD, false);
        pen.polyline(&frill.iter().map(|q| *q - vec2(0.0, 1.8 * z)).collect::<Vec<_>>(), 1.8 * z, mix(SALAD, Color32::WHITE, 0.4), false);
        // Fleisch mit Röstspuren am Rand
        p.fill(pen);
        for i in 0..(r.width() / (9.0 * z)).clamp(4.0, 90.0) as u32 {
            let s = Seed::at(i as i32, 9);
            let y = if s.f(1) < 0.5 { r.top() + (3.0 + 4.0 * s.f(2)) * z } else { r.bottom() - (3.0 + 4.0 * s.f(2)) * z };
            let x = r.left() + 9.0 * z + (r.width() - 18.0 * z) * s.f(3);
            pen.polygon(&ellipse(pos2(x, y), vec2(1.0, 0.2), 3.2 * z, 1.4 * z), mix(f, if s.f(4) < 0.5 { Color32::BLACK } else { Color32::WHITE }, 0.13));
        }
        // Käse: liegt oben auf, die Ecken schmelzen über den Rand
        slab(pen, 3.0, r.top() - 3.0 * z, 5.0, CHEDDAR);
        let deep = (r.height() * 0.3).min(16.0 * z);
        for (x, l) in [(-0.86, 1.0), (-0.42, 0.6), (0.3, 0.55), (0.8, 1.05)] {
            let q = pos2(c + x * a, r.top());
            pen.fill_shape(&round_corners(&[q + vec2(-15.0 * z, 0.0), q + vec2(15.0 * z, 0.0), q + vec2(2.0 * z, deep * l)], 4.0 * z), CHEDDAR);
        }
        p.stroke(pen);
    }

    /// Pizza von oben: Rand, Soße, Käse und Belag; die Mitte bleibt für den Text frei.
    fn pizza(&self, pen: &mut dyn Pen, p: &Plate) {
        let (z, r) = (self.z, p.r);
        let cheese = p.fill.unwrap_or(CHEDDAR);
        let (c, k) = (r.center(), r.width().min(r.height()) / 2.0);
        let crust = Color32::from_rgb(0xdd, 0x9b, 0x4e);
        pen.circle(c + vec2(1.0, 5.0) * z, k * 1.13, Color32::from_black_alpha(70), None);
        // Rand mit Blasen und dunklen Stellen
        let rim: Vec<Pos2> = (0..90).map(|i| i as f32 / 90.0 * TAU).map(|t| c + dir(t) * k * (1.115 + 0.012 * (t * 9.0).sin() + 0.008 * (t * 5.0).cos())).collect();
        pen.fill_shape(&rim, crust);
        for i in 0..26 {
            let s = Seed::at(i, 17);
            let t = (i as f32 + s.f(1)) / 26.0 * TAU;
            let col = if s.f(2) < 0.4 { mix(crust, Color32::from_rgb(0x7a, 0x42, 0x1a), 0.5) } else { mix(crust, Color32::WHITE, 0.3) };
            pen.polygon(&ellipse(c + dir(t) * k * (1.03 + 0.05 * s.f(3)), normal(dir(t)), k * (0.03 + 0.04 * s.f(4)), k * 0.02), col);
        }
        let sauce: Vec<Pos2> = (0..90).map(|i| i as f32 / 90.0 * TAU).map(|t| c + dir(t) * k * (0.985 + 0.012 * (t * 11.0).sin())).collect();
        pen.fill_shape(&sauce, Color32::from_rgb(0xc4, 0x40, 0x26));
        let melt: Vec<Pos2> = (0..120).map(|i| i as f32 / 120.0 * TAU).map(|t| c + dir(t) * k * (0.92 + 0.018 * (t * 13.0).sin() + 0.012 * (t * 7.0).cos())).collect();
        pen.fill_shape(&melt, cheese);
        for i in 0..34 {
            let s = Seed::at(i, 23);
            let q = c + dir(s.f(1) * TAU) * k * (0.5 + 0.38 * s.f(2));
            pen.circle(q, k * (0.02 + 0.03 * s.f(3)), mix(cheese, if s.f(4) < 0.6 { Color32::WHITE } else { crust }, 0.35), None);
        }
        // Schnitte
        for i in 0..8 {
            let d = dir((i as f32 + 0.5) / 8.0 * TAU);
            pen.polyline(&[c + d * k * 0.52, c + d * k * 1.1], k * 0.014, mix(cheese, Color32::from_rgb(0x9a, 0x4a, 0x1a), 0.55), false);
        }
        // Belag auf jedem Stück, seitlich vom Text kleiner
        for i in 0..8 {
            let t = i as f32 / 8.0 * TAU;
            let q = |dt: f32, m: f32| c + dir(t + dt) * k * m;
            if i % 2 == 1 {
                salami(pen, q(0.0, 0.72), k * 0.13);
                olive_ring(pen, q(0.27, 0.8), k * 0.05);
                basil(pen, q(-0.24, 0.84), dir(t + 1.9), k * 0.13);
            } else if i % 4 == 2 {
                mushroom(pen, q(-0.2, 0.77), dir(t + 1.3), k * 0.13);
                salami(pen, q(0.17, 0.79), k * 0.11);
            } else {
                olive_ring(pen, q(-0.19, 0.8), k * 0.05);
                basil(pen, q(0.12, 0.8), dir(t + 0.6), k * 0.12);
            }
        }
        p.stroke(pen);
    }

    /// Spiegelei mit dem Text im Dotter.
    fn fried_egg(&self, pen: &mut dyn Pen, p: &Plate) {
        let (z, r) = (self.z, p.r);
        let c = r.center();
        let (a, b) = (r.width() / 2.0, r.height() / 2.0);
        let run = spread(r.width(), z);
        let blob = |grow: f32, d: egui::Vec2| -> Vec<Pos2> {
            (0..120)
                .map(|i| i as f32 / 120.0 * TAU)
                .map(|t| {
                    let m = grow + run * (1.0 + 0.2 * (3.0 * t + 1.9).sin() + 0.13 * (5.0 * t - 0.9).cos() + 0.07 * (8.0 * t).sin());
                    c + vec2(t.cos() * (a + m), t.sin() * (b + m * 0.92)) + d
                })
                .collect()
        };
        pen.fill_shape(&blob(1.0 * z, vec2(2.0, 6.0) * z), Color32::from_black_alpha(34));
        // knuspriger Rand, dann Eiweiß
        pen.fill_shape(&blob(1.5 * z, egui::Vec2::ZERO), Color32::from_rgb(0xe6, 0xc0, 0x86));
        pen.fill_shape(&blob(-1.5 * z, egui::Vec2::ZERO), Color32::from_rgb(0xff, 0xfe, 0xfb));
        for i in 0..26 {
            let s = Seed::at(i, 41);
            let t = s.f(1) * TAU;
            let m = run * (0.2 + 0.55 * s.f(2));
            pen.circle(c + vec2(t.cos() * (a + m), t.sin() * (b + m)), (0.8 + 0.9 * s.f(3)) * z, Color32::from_rgb(0x4a, 0x40, 0x38), None);
        }
        yolk_ball(pen, c, vec2(a, b), p.fill.unwrap_or(CHEDDAR));
        p.stroke(pen);
    }

    /// Aufgeschnittene Wassermelone; der Text steht im Fruchtfleisch, die Kerne liegen im Kreis.
    fn melon(&self, pen: &mut dyn Pen, p: &Plate) {
        let (z, r) = (self.z, p.r);
        let f = p.fill.unwrap_or(self.theme.background);
        let rind = p.stroke.map_or(RIND, |s| s.1);
        let (c, k) = (r.center(), r.width().min(r.height()) / 2.0);
        pen.circle(c + vec2(1.0, 5.0) * z, k * 1.1, Color32::from_black_alpha(34), None);
        pen.circle(c, k * 1.1, rind, None);
        // gezackte helle Streifen der Schale
        let zig: Vec<Pos2> = (0..=96).map(|i| (i, i as f32 / 96.0 * TAU)).map(|(i, t)| c + dir(t) * k * if i % 2 == 0 { 1.075 } else { 1.035 }).collect();
        pen.polyline(&zig, k * 0.018, mix(rind, Color32::from_rgb(0xc9, 0xe8, 0x8e), 0.6), false);
        pen.circle(c, k * 1.0, Color32::from_rgb(0xd8, 0xee, 0xb4), None);
        pen.circle(c, k * 0.965, Color32::from_rgb(0xfb, 0xf6, 0xe6), None);
        pen.circle(c, k * 0.925, mix(f, Color32::WHITE, 0.28), None);
        pen.circle(c, k * 0.885, f, None);
        for i in 0..18 {
            let t = (i as f32 + 0.5) / 18.0 * TAU;
            // seitlich bleibt Platz für lange Zeilen
            if t.sin().abs() > 0.4 {
                melon_seed(pen, c + dir(t) * k * if i % 2 == 0 { 0.8 } else { 0.71 }, dir(t), k * 0.045, SEED);
            }
        }
        // Glanz oben links
        let arc: Vec<Pos2> = (0..=14).map(|i| (206.0 + 3.0 * i as f32).to_radians()).map(|t| c + dir(t) * k * 0.84).collect();
        pen.polyline(&arc, k * 0.022, mix(f, Color32::WHITE, 0.5), false);
    }
}
