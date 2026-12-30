//! Designs mit Tieren vom Bauernhof: Punkte und Linien; Köpfe der Tiere in `animals/heads`,
//! Hintergründe in `animals/backdrop`.

use super::*;
use std::f32::consts::{PI, TAU};

mod backdrop;
mod heads;
use heads::*;

const BEAK: Color32 = Color32::from_rgb(0xf0, 0x94, 0x2a);
const COMB: Color32 = Color32::from_rgb(0xd1, 0x3b, 0x32);
const HIDE: Color32 = Color32::from_rgb(0x4a, 0x32, 0x26);
const STRAW: Color32 = Color32::from_rgb(0xe3, 0xb8, 0x5a);

/// Platz für das Zeichen am Linienende vor einem Text.
pub(super) fn mark(o: Animals, z: f32) -> f32 {
    match o {
        Animals::Henhouse | Animals::Pigs => 1.0 * z,
        Animals::Cows => 4.5 * z,
        Animals::Farm => 3.0 * z,
    }
}

/// Hühnerfuß an `c`, Zehen nach `d`.
fn footprint(pen: &mut dyn Pen, c: Pos2, d: egui::Vec2, s: f32, col: Color32) {
    let w = s * 0.17;
    for t in [(0.95, 0.0), (0.72, 0.58), (0.72, -0.58), (-0.45, 0.0)] {
        pen.polyline(&put(c, d, s, &[(0.0, 0.0), t]), w, col, false);
    }
}

/// Linie mit Kringeln wie ein Ringelschwanz; an den Enden läuft sie glatt aus.
fn curly(pts: &[Pos2], r: f32, turn: f32) -> Vec<Pos2> {
    let at = along(pts, turn / 14.0);
    let n = at.len().saturating_sub(1).max(1);
    // ganze Kringel, damit Anfang und Ende auf der Linie liegen
    let turns = (n as f32 / 14.0).round().max(1.0);
    at.iter()
        .enumerate()
        .map(|(k, (p, d))| {
            let t = k as f32 / n as f32;
            let amp = r * (t * PI).sin().max(0.0).powf(0.45);
            let a = t * turns * TAU;
            *p + *d * a.sin() * amp + normal(*d) * (a.cos() - 1.0) * amp * 0.5 + normal(*d) * amp * 0.5
        })
        .collect()
}

/// Blüte mit `n` Blättern.
fn flower(pen: &mut dyn Pen, c: Pos2, r: f32, n: usize, petal: Color32, heart: Color32) {
    for k in 0..n {
        let t = (k as f32 / n as f32 - 0.25) * TAU;
        leaf(pen, c, c + vec2(t.cos(), t.sin()) * r, r * 0.27, petal);
    }
    pen.circle(c, r * 0.28, heart, None);
}

impl Scene<'_> {
    pub(super) fn animal_edge(&self, pen: &mut dyn Pen, o: Animals, pts: &[Pos2], w: f32, col: Color32, small: bool) {
        let Some(&b) = pts.last() else { return };
        let z = self.z;
        match o {
            Animals::Henhouse => {
                // Spur im Sand, darauf abwechselnd linker und rechter Fuß
                pen.polyline(pts, w * 1.3, col.gamma_multiply(0.24), false);
                let (step, s) = if small { (9.0 * z, 5.0 * z) } else { (12.0 * z, 7.4 * z) };
                let at = along(pts, step);
                for (k, (p, d)) in at.iter().enumerate().filter(|(k, _)| *k > 0 && k + 1 < at.len()) {
                    let side = if k % 2 == 0 { 1.0 } else { -1.0 };
                    footprint(pen, *p + normal(*d) * side * s * 0.36, *d, s, col);
                }
            }
            Animals::Pigs => {
                let v = if small { curly(pts, 3.1 * z, 10.5 * z) } else { curly(pts, 6.0 * z, 19.0 * z) };
                pen.polyline(&v, w, col, false);
                let up: Vec<Pos2> = v.iter().map(|p| *p - vec2(0.0, w * 0.22)).collect();
                pen.polyline(&up, w * 0.25, mix(col, Color32::WHITE, 0.55), false);
            }
            Animals::Cows => {
                // Lederriemen mit Naht
                pen.polyline(&pts.iter().map(|p| *p + vec2(0.4, 1.4) * z).collect::<Vec<_>>(), w, Color32::from_black_alpha(36), false);
                pen.polyline(pts, w, col, false);
                dashed_polyline(pen, pts, w * 0.22, mix(col, Color32::WHITE, 0.7), Some((3.6 * z, 2.6 * z)));
                if small {
                    flower(pen, b, 6.6 * z, 6, col, Color32::from_rgb(0xf4, 0xc4, 0x3a));
                }
            }
            Animals::Farm => {
                // Feldweg: zwei Fahrspuren, dazwischen Gras
                let grass = Color32::from_rgb(0x8c, 0xb0, 0x55);
                if small {
                    pen.polyline(pts, w, col, false);
                    pen.circle(b, 2.8 * z, col, None);
                    return;
                }
                pen.polyline(pts, w * 2.0, mix(col, Color32::WHITE, 0.35), false);
                for s in [-1.0, 1.0] {
                    let v: Vec<Pos2> = along(pts, 6.0 * z).iter().map(|(p, d)| *p + normal(*d) * s * w * 0.62).collect();
                    pen.polyline(&v, w * 0.45, col, false);
                }
                for (p, d) in along(pts, 7.0 * z) {
                    pen.polyline(&[p - d * 1.4 * z, p + d * 1.4 * z], w * 0.34, grass, false);
                }
            }
        }
    }

    pub(super) fn animal_node(&self, pen: &mut dyn Pen, o: Animals, p: &Plate) {
        let root = p.depth == 0;
        match o {
            Animals::Henhouse if root => self.hen(pen, p),
            Animals::Pigs if root => self.pig_face(pen, p),
            Animals::Cows if root => self.cow_face(pen, p),
            Animals::Cows => self.cowhide(pen, p),
            Animals::Farm if root => self.barn(pen, p),
            Animals::Henhouse | Animals::Pigs | Animals::Farm => {
                let (z, r) = (self.z, p.r);
                let h = r.height().min(46.0 * z);
                let out = if p.left { 1.0 } else { -1.0 };
                let kind = match o {
                    Animals::Henhouse => Head::Chick,
                    Animals::Pigs => Head::Pig,
                    _ => Head::ALL[self.nearest(p.fill, 6)],
                };
                if let (Some(f), Head::Pig) = (p.fill, kind) {
                    // Ringelschwanz am anderen Ende
                    let q = pos2(if p.left { r.left() } else { r.right() } + out * r.height() * 0.22, r.top() + r.height() * 0.14);
                    let tail: Vec<Pos2> = (0..=26).map(|k| k as f32 / 26.0).map(|t| q + vec2(-out * (t * 9.0 + 3.4 * (t * 10.0).sin()), -t * 6.0 - 3.4 * (1.0 - (t * 10.0).cos())) * z).collect();
                    pen.polyline(&tail, 2.3 * z, mix(f, Color32::from_rgb(0xc0, 0x50, 0x68), 0.4), false);
                }
                p.fill(pen);
                p.stroke(pen);
                if let Some(f) = p.fill {
                    let y = r.top() + r.height() * 0.16;
                    let (a, b) = if p.left { (0.5, 0.95) } else { (0.95, 0.5) };
                    pen.polyline(&[pos2(r.left() + r.height() * a, y), pos2(r.right() - r.height() * b, y)], 1.6 * z, mix(f, Color32::WHITE, 0.55), false);
                }
                let k = h * 0.6;
                head(pen, kind, p.stem(-k * 0.32), k, p.fill.unwrap_or(self.theme.background));
            }
        }
    }

    /// Platz der Farbe unter den ersten `n` Astfarben (ab 0): So behält jeder Ast sein Tier.
    fn nearest(&self, f: Option<Color32>, n: usize) -> usize {
        let Some(f) = f else { return 0 };
        let d = |a: u8, b: u8| (a as i32 - b as i32).pow(2);
        (0..n).min_by_key(|k| Some(self.hue(k + 1)).map(|c| d(c.r(), f.r()) + d(c.g(), f.g()) + d(c.b(), f.b()))).unwrap_or(0)
    }

    /// Henne, die im Stroh auf ihren Eiern sitzt.
    fn hen(&self, pen: &mut dyn Pen, p: &Plate) {
        let (z, r) = (self.z, p.r);
        let Some((w, line)) = p.stroke else { return p.fill(pen) };
        let body = p.fill.unwrap_or(self.theme.background);
        let (c, a, b) = (r.center(), r.width() / 2.0, r.height() / 2.0);
        // Schwanzfedern
        let from = c + vec2(a * 0.62, -b * 0.35);
        let u = b.min(42.0 * z);
        for (deg, l, t) in [(-14.0f32, 1.3, 0.34), (-36.0, 1.5, 0.2), (-58.0, 1.45, 0.08), (-80.0, 1.25, 0.0)] {
            let d = vec2(deg.to_radians().cos(), deg.to_radians().sin());
            smooth_leaf(pen, from, from + d * u * l, u * 0.17, mix(line, Color32::BLACK, 0.05));
            smooth_leaf(pen, from, from + d * u * (l - 0.05), u * 0.13, mix(body, line, 0.18 + t));
        }
        // Hals und Kopf
        let k = u * 0.5;
        let q = c + vec2(-a * 0.7, -b * 0.42 - u * 0.6);
        for (dx, dy, s) in [(-0.45, -0.8, 0.36), (0.05, -1.12, 0.42), (0.55, -0.85, 0.36)] {
            pen.circle(q + vec2(dx, dy) * k, k * s, COMB, None);
        }
        for dx in [-0.75, -0.42] {
            pen.polygon(&ellipse(q + vec2(dx, 0.75) * k, vec2(0.0, 1.0), k * 0.34, k * 0.2), COMB);
        }
        pen.polygon(&[q + vec2(-0.85, -0.32) * k, q + vec2(-1.55, 0.08) * k, q + vec2(-0.8, 0.36) * k], BEAK);
        let neck = [q + vec2(0.9, -0.42) * k, c + vec2(-a * 0.35, -b * 0.88), c + vec2(-a * 0.93, -b * 0.18), q + vec2(-0.93, 0.36) * k];
        pen.polygon(&neck, body);
        pen.polyline(&[neck[0], neck[1]], w, line, false);
        pen.polyline(&[neck[3], neck[2]], w, line, false);
        pen.circle(q, k, body, Some((w, line)));
        pen.polygon(&[q + vec2(0.86, -0.4) * k, neck[1], neck[2], q + vec2(-0.86, 0.36) * k], body);
        pen.circle(q + vec2(-0.32, -0.12) * k, k * 0.14, Color32::from_rgb(0x2b, 0x1d, 0x14), None);
        p.fill(pen);
        p.stroke(pen);
        // der Hals geht ohne Linie in den Körper über
        pen.polygon(&[neck[0].lerp(neck[1], 0.75), c + vec2(-a * 0.42, -b * 0.72), c + vec2(-a * 0.78, -b * 0.3), neck[3].lerp(neck[2], 0.75)], body);
        // Federn auf dem Flügel
        for (x, y) in [(0.56, 0.52), (0.7, 0.42), (0.42, 0.66)] {
            let o = c + vec2(a * x, b * y);
            let v = bezier_points([o - vec2(7.0, 3.0) * z, o + vec2(-4.0, 4.0) * z, o + vec2(4.0, 4.0) * z, o + vec2(7.0, -3.0) * z], 8);
            pen.polyline(&v, 1.2 * z, mix(body, line, 0.6), false);
        }
        // Eier und Stroh
        for (x, k) in [(-0.42, 1usize), (0.4, 3), (0.12, 2), (-0.14, 5)] {
            let e = pos2(c.x + a * x, r.bottom() - 0.5 * z);
            pen.polygon(&ellipse(e, vec2(1.0, 0.0), 9.0 * z, 7.0 * z), mix(self.hue(k), Color32::BLACK, 0.2));
            pen.polygon(&ellipse(e, vec2(1.0, 0.0), 8.0 * z, 6.0 * z), self.hue(k));
        }
        let n = ((a / (4.2 * z)) as usize).clamp(10, 60);
        for i in 0..n * 2 {
            let h = Seed::at(i as i32, 77);
            let t = (i % n) as f32 / (n - 1) as f32 * 2.0 - 1.0;
            let x = c.x + t * a * 0.74 + (h.f(1) - 0.5) * 6.0 * z;
            let y = r.bottom() + (3.0 + 7.0 * (1.0 - t * t) * h.f(2)) * z;
            let d = vec2(1.0, (h.f(3) - 0.5) * 0.9 - t * 0.35).normalized() * (9.0 + 6.0 * h.f(4)) * z;
            pen.polyline(&[pos2(x, y) - d, pos2(x, y) + d], 1.8 * z, mix(STRAW, if h.f(5) < 0.5 { Color32::WHITE } else { Color32::from_rgb(0x9a, 0x6a, 0x24) }, 0.3 * h.f(6)), false);
        }
    }

    /// Schweinegesicht: Augen und Rüssel über, Mund unter dem Text.
    fn pig_face(&self, pen: &mut dyn Pen, p: &Plate) {
        let r = p.r;
        let (c, k) = (r.center(), r.width().min(r.height()) / 2.0);
        let f = p.fill.unwrap_or(self.theme.background);
        let dark = mix(f, Color32::from_rgb(0xc8, 0x4c, 0x6a), 0.42);
        for s in [-1.0, 1.0] {
            let at = |v: &[(f32, f32)]| -> Vec<Pos2> { round_corners(&v.iter().map(|(x, y)| c + vec2(x * s, *y) * k).collect::<Vec<_>>(), k * 0.07) };
            pen.fill_shape(&at(&[(0.36, -0.86), (0.6, -1.12), (0.98, -1.06), (0.98, -0.78), (0.82, -0.5)]), mix(f, dark, 0.35));
            pen.fill_shape(&at(&[(0.5, -0.8), (0.66, -1.0), (0.9, -0.98), (0.9, -0.76), (0.78, -0.58)]), dark);
        }
        pen.circle(c, k, f, None);
        for s in [-1.0, 1.0] {
            pen.circle(c + vec2(s * 0.68, 0.36) * k, k * 0.13, mix(f, dark, 0.45), None);
        }
        eyes(pen, c - vec2(0.0, 0.76 * k), k * 0.235, k * 0.075);
        let q = c - vec2(0.0, 0.53 * k);
        pen.polygon(&ellipse(q, vec2(1.0, 0.0), k * 0.26, k * 0.155), dark);
        pen.polygon(&ellipse(q - vec2(0.0, 0.02 * k), vec2(1.0, 0.0), k * 0.226, k * 0.123), mix(f, dark, 0.5));
        for s in [-1.0, 1.0] {
            pen.polygon(&ellipse(q + vec2(s * 0.11, -0.02) * k, vec2(0.0, 1.0), k * 0.07, k * 0.04), mix(dark, Color32::BLACK, 0.45));
        }
        let m = |x: f32, y: f32| c + vec2(x, y) * k;
        pen.polyline(&bezier_points([m(-0.24, 0.54), m(-0.12, 0.71), m(0.12, 0.71), m(0.24, 0.54)], 14), k * 0.03, mix(dark, Color32::BLACK, 0.3), false);
        // vierblättriges Kleeblatt hinter dem Ohr
        clover(pen, c + vec2(-0.76, -0.94) * k, k * 0.19, 0.4, Color32::from_rgb(0x5f, 0xa0, 0x3c));
        p.stroke(pen);
    }

    /// Kuhgesicht mit Hörnern, Ohren, Fleck und breitem Maul.
    fn cow_face(&self, pen: &mut dyn Pen, p: &Plate) {
        let r = p.r;
        let (c, k) = (r.center(), r.width().min(r.height()) / 2.0);
        let f = p.fill.unwrap_or(self.theme.background);
        let (w, line) = p.stroke.unwrap_or((0.0, HIDE));
        let horn = Color32::from_rgb(0xe6, 0xd3, 0xa8);
        for s in [-1.0, 1.0] {
            let v = |x: f32, y: f32| c + vec2(x * s, y) * k;
            smooth_leaf(pen, v(0.72, -0.6), v(1.24, -0.66), k * 0.15, line);
            smooth_leaf(pen, v(0.8, -0.6), v(1.16, -0.65), k * 0.08, Color32::from_rgb(0xf0, 0xb3, 0xa8));
            let mut h = bezier_points([v(0.3, -0.9), v(0.36, -1.08), v(0.52, -1.02), v(0.55, -1.15)], 10);
            h.extend(bezier_points([v(0.55, -1.15), v(0.72, -1.0), v(0.66, -0.9), v(0.56, -0.8)], 10).into_iter().skip(1));
            pen.fill_shape(&h, horn);
        }
        pen.circle(c, k, f, None);
        // Fleck um ein Auge, zweiter am Rand gegenüber; beide folgen dem Kreis
        let rim = |deg: f32| c + vec2(deg.to_radians().cos(), deg.to_radians().sin()) * k;
        let patch = |pen: &mut dyn Pen, from: f32, to: f32, m1: (f32, f32), m2: (f32, f32)| {
            let mut v: Vec<Pos2> = (0..=16).map(|i| rim(from + (to - from) * i as f32 / 16.0)).collect();
            v.extend(bezier_points([rim(to), c + vec2(m1.0, m1.1) * k, c + vec2(m2.0, m2.1) * k, rim(from)], 14).into_iter().skip(1).take(13));
            pen.fill_shape(&v, line);
        };
        patch(pen, 262.0, 338.0, (0.5, -0.22), (0.02, -0.3));
        patch(pen, 158.0, 196.0, (-0.76, -0.2), (-0.72, 0.24));
        eyes(pen, c - vec2(0.0, 0.48 * k), k * 0.38, k * 0.075);
        let q = c + vec2(0.0, 0.6 * k);
        let pink = Color32::from_rgb(0xf2, 0xbd, 0xb0);
        pen.polygon(&ellipse(q, vec2(1.0, 0.0), k * 0.5, k * 0.27), pink);
        for s in [-1.0, 1.0] {
            pen.polygon(&ellipse(q + vec2(s * 0.24, -0.06) * k, vec2(1.0, 0.35 * s), k * 0.07, k * 0.045), mix(pink, HIDE, 0.7));
        }
        let smile = bezier_points([q + vec2(-0.2, 0.08) * k, q + vec2(-0.08, 0.17) * k, q + vec2(0.08, 0.17) * k, q + vec2(0.2, 0.08) * k], 10);
        pen.polyline(&smile, k * 0.022, mix(pink, HIDE, 0.6), false);
        pen.circle(c, k, Color32::TRANSPARENT, Some((w, line)));
    }

    /// Schild aus geflecktem Fell, am Riemen eine Glocke.
    fn cowhide(&self, pen: &mut dyn Pen, p: &Plate) {
        let (z, r) = (self.z, p.r);
        p.area(pen, &p.moved(vec2(0.8, 2.6) * z, 0.0), Color32::from_black_alpha(30));
        p.fill(pen);
        let h = r.height().min(46.0 * z);
        let spot = p.stroke.map_or(HIDE, |s| s.1);
        // Flecken in drei Ecken, der Text bleibt frei
        let inner = p.radius.min(r.height() / 2.0);
        let far = if p.left { -1.0 } else { 1.0 };
        for (sx, sy, lx, ly) in [(far, -1.0, 0.85, 0.52), (-far, 1.0, 0.75, 0.34), (-far, -1.0, 0.5, 0.22)] {
            let corner = r.center() + vec2(sx * r.width() / 2.0, sy * r.height() / 2.0);
            let v = |x: f32, y: f32| corner - vec2(sx * x, sy * y);
            let (lx, ly) = ((lx * h).max(inner + z).min(r.width() * 0.45), (ly * h).max(inner + z));
            let mut ring = vec![v(lx, 0.0)];
            ring.extend((0..=8).map(|i| i as f32 / 8.0 * PI / 2.0).map(|t| v(inner * (1.0 - t.sin()), inner * (1.0 - t.cos()))));
            ring.push(v(0.0, ly));
            ring.extend(bezier_points([v(0.0, ly), v(h * 0.2, ly * 0.95), v(h * 0.16, h * 0.15), v(lx, 0.0)], 10).into_iter().skip(1).take(9));
            pen.fill_shape(&ring, spot);
        }
        p.stroke(pen);
        // die Astfarbe trägt der Riemen, der die Glocke hält
        let k = h * 0.5;
        bell(pen, p.stem(-k * 0.35), k);
    }

    /// Rote Scheune mit Dach und Heuluke.
    fn barn(&self, pen: &mut dyn Pen, p: &Plate) {
        let (z, r) = (self.z, p.r);
        let Some(f) = p.fill else { return p.stroke(pen) };
        let trim = p.stroke.map_or(Color32::WHITE, |s| s.1);
        let roof = Color32::from_rgb(0x5a, 0x3d, 0x38);
        let (c, h) = (r.center().x, 34.0 * z);
        let w = r.width() / 2.0;
        let line = |x: f32, y: f32| pos2(c + x, r.top() - y);
        // Giebel mit geknicktem Dach
        let gable = [line(-w, 0.0), line(-w * 0.72, h * 0.62), line(0.0, h), line(w * 0.72, h * 0.62), line(w, 0.0)];
        pen.polygon(&gable, mix(f, Color32::BLACK, 0.08));
        p.area(pen, &p.moved(vec2(0.0, 3.0) * z, 0.0), Color32::from_black_alpha(36));
        p.fill(pen);
        // Bretter
        let n = (r.width() / (13.0 * z)).round().clamp(4.0, 80.0);
        for k in 1..n as usize {
            let x = r.left() + r.width() * k as f32 / n;
            pen.polyline(&[pos2(x, r.top() + 2.0 * z), pos2(x, r.bottom() - 2.0 * z)], 1.0 * z, mix(f, Color32::BLACK, 0.14), false);
        }
        // Heuluke
        let q = Rect::from_center_size(line(0.0, h * 0.42), vec2(24.0, 14.0) * z);
        pen.rect(q, 1.0 * z, Color32::from_rgb(0x4a, 0x22, 0x1c), Some((1.8 * z, trim)));
        for k in 0..9u32 {
            let s = Seed::at(k as i32, 31);
            let a = pos2(q.left() + (3.0 + 18.0 * s.f(1)) * z, q.bottom() - 1.5 * z);
            pen.polyline(&[a, a + vec2((s.f(2) - 0.5) * 9.0, -4.0 - 5.0 * s.f(3)) * z], 1.6 * z, STRAW, false);
        }
        p.stroke(pen);
        let mut eaves = gable.to_vec();
        eaves[0] += vec2(-6.0, 4.0) * z;
        eaves[4] += vec2(6.0, 4.0) * z;
        pen.polyline(&eaves, 6.5 * z, roof, false);
        pen.polyline(&eaves.iter().map(|q| *q - vec2(0.0, 1.6) * z).collect::<Vec<_>>(), 1.2 * z, mix(roof, Color32::WHITE, 0.3), false);
        // Kreuzstreben an den Seiten des Tors
        let d = (r.height() * 0.3).min(14.0 * z);
        for (x, s) in [(r.left(), 1.0), (r.right(), -1.0)] {
            for (y, t) in [(r.top(), 1.0), (r.bottom(), -1.0)] {
                pen.polyline(&[pos2(x, y + t * d), pos2(x + s * d, y)], 2.0 * z, trim, false);
            }
        }
    }
}
