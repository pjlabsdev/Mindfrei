//! Designs für Lebensmittel und Ernährung: Punkte und Linien; Hintergründe in `food/backdrop`,
//! Zeichnungen von Besteck, Obst und Gemüse in `food/things`.

use super::*;

mod backdrop;
pub(super) mod things;
mod vegetables;
use things::*;

/// Platz für das Zeichen am Linienende vor einem Text (0 = keines).
pub(super) fn mark(o: Food, z: f32) -> f32 {
    match o {
        Food::Harvest => 3.0 * z,
        Food::Citrus => 4.0 * z,
        Food::Chalkboard => 3.0 * z,
        Food::Table => 0.0,
    }
}

impl Scene<'_> {
    pub(super) fn food_edge(&self, pen: &mut dyn Pen, o: Food, pts: &[Pos2], w: f32, col: Color32, small: bool) {
        let (Some(&a), Some(&b)) = (pts.first(), pts.last()) else { return };
        let z = self.z;
        match o {
            Food::Harvest => {
                // Stängel, der zum Gemüse hin dünner wird, mit einzelnen Blättern
                let at = along(pts, 6.0 * z);
                ribbon(pen, &at, w * if small { 1.0 } else { 1.35 }, w * 0.75, col);
                let light: Vec<Pos2> = pts.iter().map(|p| *p - vec2(0.0, w * 0.22)).collect();
                pen.polyline(&light, w * 0.22, mix(col, Color32::WHITE, 0.4), false);
                if small {
                    let d = at.last().map_or(vec2(1.0, 0.0), |v| v.1);
                    leaf(pen, b - d * 5.0 * z, b + (d - normal(d) * 0.55) * 5.0 * z, 2.0 * z, col);
                    return;
                }
                for (k, (p, d)) in at.iter().enumerate().filter(|(k, _)| k % 5 == 3 && k + 3 < at.len()) {
                    let side = if (k / 5) % 2 == 0 { 1.0 } else { -1.0 };
                    let tip = *p + (*d * 0.8 + normal(*d) * side) * 11.0 * z;
                    leaf(pen, *p, tip, 3.6 * z, mix(col, Color32::from_rgb(0x9c, 0xc2, 0x4e), 0.35));
                    pen.polyline(&[*p, p.lerp(tip, 0.75)], 0.7 * z, mix(col, Color32::BLACK, 0.12), false);
                }
            }
            Food::Citrus => {
                // Saft: läuft dünner werdend aus, daneben Spritzer
                let at = along(pts, 5.0 * z);
                ribbon(pen, &at, w * 1.5, w * 0.6, col);
                let shine: Vec<Pos2> = pts.iter().map(|p| *p - vec2(0.0, w * 0.24)).collect();
                pen.polyline(&shine, w * 0.22, mix(col, Color32::WHITE, 0.6), false);
                let d = at.last().map_or(vec2(1.0, 0.0), |v| v.1);
                if small {
                    drop(pen, b, d, 4.0 * z, col);
                    return;
                }
                for (k, (p, d)) in at.iter().enumerate().filter(|(k, _)| k % 7 == 4 && k + 3 < at.len()) {
                    let side = if (k / 7) % 2 == 0 { 1.0 } else { -1.0 };
                    let q = *p + normal(*d) * side * (w * 1.5 + 2.5 * z);
                    pen.circle(q, (1.3 + (k % 3) as f32 * 0.5) * z, col, None);
                }
            }
            Food::Chalkboard => {
                chalk(pen, pts, w, col, z, (a.distance(b) / z * 4.0) as u32);
                if small {
                    pen.circle(b, 2.6 * z, col, None);
                }
            }
            Food::Table => {
                // Küchengarn: heller Faden mit farbiger Wicklung
                let shade: Vec<Pos2> = pts.iter().map(|p| *p + vec2(0.6, 1.8) * z).collect();
                pen.polyline(&shade, w, Color32::from_black_alpha(40), false);
                pen.polyline(pts, w * 1.15, mix(col, Color32::BLACK, 0.12), false);
                pen.polyline(pts, w * 0.85, Color32::from_rgb(0xff, 0xfa, 0xf0), false);
                for (p, d) in along(pts, 4.6 * z) {
                    let (n, t) = (normal(d) * w * 0.42, d * w * 0.5);
                    pen.polyline(&[p + n + t, p - n - t], w * 0.55, col, false);
                }
            }
        }
    }

    pub(super) fn food_node(&self, pen: &mut dyn Pen, o: Food, p: &Plate) {
        let root = p.depth == 0;
        match o {
            Food::Harvest if root => self.basket(pen, p),
            // die sechs Gemüse des Farbschemas sind selbst das Bild, alles andere sitzt vor dem Schild
            Food::Harvest if self.crop_only(p) => self.vegetable(pen, p),
            Food::Citrus if root => self.big_slice(pen, p),
            Food::Citrus | Food::Harvest => {
                p.fill(pen);
                p.stroke(pen);
                let Some(f) = p.fill else { return };
                let (z, r) = (self.z, p.r);
                let y = r.top() + r.height() * 0.17;
                pen.polyline(&[pos2(r.left() + r.height() * 0.9, y), pos2(r.right() - r.height() * 0.55, y)], 1.5 * z, mix(f, Color32::WHITE, 0.55), false);
                self.badge(pen, Motif::Food(o), p, r.height().min(40.0 * z) * 0.6, 0.35);
            }
            Food::Chalkboard => {
                self.sign(pen, p);
                self.food_badge(pen, o, p);
            }
            Food::Table if root => self.plate_setting(pen, p),
            Food::Table if p.depth >= 2 && !p.board() => {
                p.area(pen, &p.moved(vec2(0.8, 1.8) * self.z, 0.0), Color32::from_black_alpha(26));
                p.fill(pen);
                p.stroke(pen);
            }
            Food::Table => {
                self.cutting_board(pen, p);
                self.food_badge(pen, o, p);
            }
        }
    }

    /// Zeigt dieser Punkt der „Erntezeit“ kein eigenes Bild?
    fn crop_only(&self, p: &Plate) -> bool {
        let first = mindfrei_core::edraw::things::of_design(1038);
        p.pick.thing.is_none_or(|t| !p.pick.own && first.iter().take(6).any(|f| f.key == t.key))
    }

    fn food_badge(&self, pen: &mut dyn Pen, o: Food, p: &Plate) {
        if p.depth == 1 {
            self.badge(pen, Motif::Food(o), p, p.r.height().min(40.0 * self.z) * 0.6, 0.55);
        }
    }

    /// Weidenkorb, über dessen Rand das Gemüse schaut.
    fn basket(&self, pen: &mut dyn Pen, p: &Plate) {
        let (z, r) = (self.z, p.r);
        let Some(f) = p.fill else { return p.stroke(pen) };
        let green = Color32::from_rgb(0x5f, 0x8a, 0x38);
        let u = (r.width() / 7.6).clamp(6.0 * z, 19.0 * z);
        let top = r.top() + 2.0 * z;
        let at = |x: f32| pos2(r.center().x + x * u, top);
        // von hinten nach vorn: Blätter, Möhre, Aubergine, Tomaten, Rübe
        for (x, lean) in [(-2.6, -0.5), (-1.9, -0.15), (2.4, 0.3), (3.0, 0.6), (0.3, 0.0)] {
            leaf(pen, at(x), at(x) + vec2(lean, -1.0) * u * 1.75, u * 0.42, mix(green, Color32::WHITE, if x > 0.0 { 0.12 } else { 0.0 }));
        }
        let (carrot, plum, tomato, beet) = (self.hue(2), self.hue(3), self.hue(1), self.hue(5));
        let c = at(-1.5) - vec2(0.0, u * 0.5);
        for k in [-0.5, 0.0, 0.5] {
            leaf(pen, c - vec2(0.0, u * 0.4), c + vec2(k - 0.25, -1.5) * u, u * 0.17, green);
        }
        pen.circle(c, u * 0.62, carrot, None);
        pen.polyline(&[c + vec2(-0.3, 0.0) * u, c + vec2(0.1, 0.05) * u], z, mix(carrot, Color32::BLACK, 0.2), false);
        let c = at(1.55) - vec2(0.0, u * 0.45);
        pen.circle(c, u * 0.8, plum, None);
        for k in [-0.7, 0.0, 0.7] {
            leaf(pen, c - vec2(0.0, u * 0.85), c + vec2(k, -0.2) * u, u * 0.2, green);
        }
        pen.polyline(&[c - vec2(0.0, u * 0.7), c - vec2(-0.12 * u, u * 1.2)], u * 0.18, green, false);
        let c = at(0.05) - vec2(0.0, u * 0.35);
        tomato_ball(pen, c, u * 0.92, tomato, green);
        let c = at(-2.75) - vec2(0.0, u * 0.15);
        pen.circle(c, u * 0.6, beet, None);
        pen.circle(at(2.75) - vec2(0.0, u * 0.12), u * 0.58, self.hue(4), None);
        pen.circle(at(2.6) - vec2(0.0, u * 0.3), u * 0.15, mix(self.hue(4), Color32::WHITE, 0.45), None);
        // Korb mit Geflecht
        p.area(pen, &p.moved(vec2(0.0, 3.0) * z, 0.0), Color32::from_black_alpha(40));
        p.fill(pen);
        let (light, dark) = (mix(f, Color32::WHITE, 0.13), mix(f, Color32::BLACK, 0.14));
        let rows = ((r.height() / (7.0 * z)).round() as usize).clamp(3, 40);
        let h = r.height() / rows as f32;
        let step = 15.0 * z;
        for row in 1..rows {
            let y = r.top() + (row as f32 + 0.5) * h;
            let inset = if row + 2 > rows { 10.0 * z } else { 3.0 * z };
            let mut x = r.left() + inset + if row % 2 == 0 { 0.0 } else { step / 2.0 };
            while x + step * 0.62 < r.right() - inset {
                pen.polyline(&[pos2(x, y), pos2(x + step * 0.62, y)], h * 0.42, if row % 2 == 0 { light } else { dark }, false);
                x += step;
            }
        }
        // geflochtener Rand
        let rim = Rect::from_min_max(r.min - vec2(4.0, 2.0) * z, pos2(r.right() + 4.0 * z, r.top() + 6.5 * z));
        pen.rect(rim, 4.0 * z, mix(f, Color32::BLACK, 0.22), None);
        let mut x = rim.left() + 5.0 * z;
        while x < rim.right() - 5.0 * z {
            pen.polyline(&[pos2(x - 2.0 * z, rim.bottom() - 2.2 * z), pos2(x + 2.0 * z, rim.top() + 2.2 * z)], 2.2 * z, light, false);
            x += 7.0 * z;
        }
        p.stroke(pen);
    }

    /// Orangenscheibe: Schale, weiße Haut, Fruchtfleisch rundum; die Mitte bleibt für den Text frei.
    fn big_slice(&self, pen: &mut dyn Pen, p: &Plate) {
        let (z, r) = (self.z, p.r);
        let peel = p.stroke.map_or(self.hue(0), |s| s.1);
        let pith = p.fill.unwrap_or(self.theme.background);
        let k = r.width().min(r.height()) / 2.0;
        let c = r.center();
        // Blätter am Rand oben
        for (deg, l) in [(-62.0f32, 0.36), (-38.0, 0.3)] {
            let d = vec2(deg.to_radians().cos(), deg.to_radians().sin());
            let (a, b) = (c + d * k * 0.97, c + (d + vec2(0.12, 0.05)) * k * (1.0 + l));
            smooth_leaf(pen, a, b, k * 0.13, Color32::from_rgb(0x6d, 0xa8, 0x3a));
            pen.polyline(&[a, a.lerp(b, 0.8)], z, Color32::from_rgb(0x4f, 0x85, 0x2a), false);
        }
        pen.circle(c, k, peel, None);
        pen.circle(c, k * 0.93, pith, None);
        let n = 14;
        for i in 0..n {
            let at = |t: f32, q: f32| {
                let a = (i as f32 + t) / n as f32 * std::f32::consts::TAU;
                c + vec2(a.cos(), a.sin()) * k * q
            };
            let flesh = mix(peel, Color32::WHITE, if i % 2 == 0 { 0.14 } else { 0.24 });
            // außen rund, die Ecken weich
            let mut v = vec![at(0.2, 0.7), at(0.12, 0.72), at(0.05, 0.84), at(0.06, 0.865), at(0.1, 0.885)];
            v.extend((0..=8).map(|j| at(0.16 + 0.085 * j as f32, 0.9)));
            v.extend([at(0.9, 0.885), at(0.94, 0.865), at(0.95, 0.84), at(0.88, 0.72), at(0.8, 0.7)]);
            pen.polygon(&v, flesh);
            pen.polyline(&[at(0.38, 0.75), at(0.34, 0.84)], k * 0.014, mix(flesh, Color32::WHITE, 0.6), false);
            pen.polyline(&[at(0.62, 0.77), at(0.66, 0.85)], k * 0.014, mix(flesh, Color32::WHITE, 0.6), false);
        }
    }

    /// Schild der Speisetafel, von Hand mit Kreide gezogen.
    fn sign(&self, pen: &mut dyn Pen, p: &Plate) {
        let (z, r) = (self.z, p.r);
        let Some((w, c)) = p.stroke else { return p.fill(pen) };
        if p.depth == 0 {
            // gekreuztes Besteck über dem Rahmen
            let q = pos2(r.center().x, r.top() - 15.0 * z);
            spoon(pen, q, vec2(0.75, -0.66), 34.0 * z, c);
            fork(pen, q, vec2(-0.75, -0.66), 34.0 * z, c);
        } else {
            // Bandenden hinter dem Schild
            let (l, d, h) = (11.0 * z, 4.0 * z, r.height());
            for s in [-1.0f32, 1.0] {
                let x = if s < 0.0 { r.left() } else { r.right() };
                let tail = [pos2(x - s * 6.0 * z, r.top() + d), pos2(x + s * l, r.top() + d), pos2(x + s * l * 0.5, r.top() + d + h / 2.0), pos2(x + s * l, r.bottom() + d), pos2(x - s * 6.0 * z, r.bottom() + d)];
                pen.fill_shape(&tail, mix(self.theme.background, c, 0.3));
                chalk(pen, &tail, w * 0.8, c, z, 7);
            }
        }
        p.fill(pen);
        let ring = |pen: &mut dyn Pen, grow: f32, w: f32, c: Color32, seed: u32| {
            let mut v = p.moved(vec2(0.0, 0.0), grow);
            v.extend(v.first().copied());
            chalk(pen, &v, w, c, z, seed);
        };
        ring(pen, 0.0, w, c, 3);
        if p.depth == 0 {
            ring(pen, 5.0 * z, w * 0.55, c.gamma_multiply(0.75), 11);
        } else {
            // zweiter, dünner Strich wie nachgezogen
            let v: Vec<Pos2> = [r.left_bottom() + vec2(5.0, -3.0) * z, r.right_bottom() + vec2(-5.0, -3.6) * z].into();
            chalk(pen, &v, w * 0.5, c.gamma_multiply(0.7), z, 5);
        }
    }

    /// Teller mit Besteck; der Rand zeigt die Anteile einer ausgewogenen Mahlzeit.
    fn plate_setting(&self, pen: &mut dyn Pen, p: &Plate) {
        let (z, r) = (self.z, p.r);
        let k = r.width().min(r.height()) / 2.0;
        let c = r.center();
        let steel = Color32::from_rgb(0x8d, 0x9a, 0xa6);
        let gap = k + (k * 0.1).max(7.0 * z) + 5.0 * z;
        let up = vec2(0.0, -1.0);
        for (d, col) in [(vec2(1.0, 2.0) * z, Color32::from_black_alpha(36)), (vec2(0.0, 0.0), steel)] {
            fork(pen, c - vec2(gap, 0.0) + d, up, k * 1.5, col);
            knife(pen, c + vec2(gap, 0.0) + d, up, k * 1.5, col);
        }
        pen.circle(c + vec2(1.0, 4.0) * z, k * 1.01, Color32::from_black_alpha(34), None);
        pen.circle(c, k, p.fill.unwrap_or(Color32::TRANSPARENT), p.stroke);
        // halb Gemüse und Obst, je ein Viertel Eiweiß und Getreide
        for (from, to, col) in [(92.0f32, 268.0f32, self.hue(6)), (272.0, 358.0, self.hue(7)), (2.0, 88.0, self.hue(8))] {
            let n = 28;
            let arc: Vec<Pos2> = (0..=n).map(|i| (from + (to - from) * i as f32 / n as f32).to_radians()).map(|t| c + vec2(t.cos(), t.sin()) * k * 0.88).collect();
            pen.polyline(&arc, k * 0.085, col, false);
        }
        pen.circle(c, k * 0.78, Color32::TRANSPARENT, Some((1.0 * z, mix(steel, Color32::WHITE, 0.55))));
    }

    /// Schneidebrett mit Griff und Loch, durch das das Garn läuft.
    fn cutting_board(&self, pen: &mut dyn Pen, p: &Plate) {
        let (z, r) = (self.z, p.r);
        let Some(f) = p.fill else { return p.stroke(pen) };
        let s = if p.left { 1.0 } else { -1.0 };
        let h = r.height();
        let len = 17.0 * z;
        let side = p.stem(0.0);
        let grip = Rect::from_two_pos(side + vec2(-s * 8.0 * z, -h * 0.23), side + vec2(s * len, h * 0.23));
        let (dark, light) = (mix(f, Color32::BLACK, 0.2), mix(f, Color32::WHITE, 0.28));
        let shade = Color32::from_black_alpha(44);
        pen.rect(grip.translate(vec2(1.0, 3.0) * z), h * 0.23, shade, None);
        p.area(pen, &p.moved(vec2(1.0, 3.0) * z, 0.0), shade);
        // Kante des Bretts
        p.area(pen, &p.moved(vec2(0.0, 1.6) * z, 0.0), dark);
        pen.rect(grip, h * 0.23, f, None);
        p.fill(pen);
        let hole = side + vec2(s * (len - h * 0.23), 0.0);
        pen.circle(hole, h * 0.1, self.theme.background, Some((1.2 * z, dark)));
        // Maserung
        let i = 7.0 * z;
        for (y, a, b, bow) in [(0.12, 0.0, 0.62, 0.05), (0.2, 0.3, 1.0, -0.04), (0.8, 0.0, 0.45, -0.05), (0.88, 0.2, 1.0, 0.03), (0.5, 0.0, 1.0, 0.09)] {
            let x = |t: f32| r.left() + i + (r.width() - 2.0 * i) * t;
            let y = r.top() + h * y;
            let v = bezier_points([pos2(x(a), y), pos2(x(a + (b - a) * 0.3), y + h * bow), pos2(x(a + (b - a) * 0.7), y - h * bow), pos2(x(b), y)], 14);
            pen.polyline(&v, 1.0 * z, mix(f, dark, 0.42), false);
        }
        pen.polyline(&[pos2(r.left() + i, r.top() + 1.0 * z), pos2(r.right() - i, r.top() + 1.0 * z)], 1.2 * z, light, false);
        p.stroke(pen);
    }
}

impl Plate {
    /// Hat der Punkt die runden Ecken eines Brettchens (Hauptast, freies Thema)?
    fn board(&self) -> bool {
        self.stroke.is_none()
    }
}
