//! Hauptäste des Designs „Erntezeit“: jede Astfarbe ist ein anderes Gemüse, sein Stiel zeigt zur Mitte.

use super::*;

impl Scene<'_> {
    /// Platz der Farbe im Farbschema: So bleibt ein Ast sein Gemüse, auch in anderen Farben.
    fn crop(&self, f: Color32) -> usize {
        let far = |c: Color32| {
            let d = |a: u8, b: u8| (a as i32 - b as i32).pow(2);
            d(c.r(), f.r()) + d(c.g(), f.g()) + d(c.b(), f.b())
        };
        (1..=6).min_by_key(|k| far(self.hue(*k))).unwrap_or(1)
    }

    pub(super) fn vegetable(&self, pen: &mut dyn Pen, p: &Plate) {
        let (z, r) = (self.z, p.r);
        let Some(f) = p.fill else { return p.stroke(pen) };
        // `out` zeigt vom Gemüse zur Mitte
        let out = vec2(if p.left { 1.0 } else { -1.0 }, 0.0);
        let h = r.height().min(46.0 * z);
        let half = r.height() / 2.0;
        let stem = p.stem(0.0);
        let end = pos2(if p.left { r.left() } else { r.right() }, r.center().y);
        let green = Color32::from_rgb(0x4f, 0x7f, 0x2f);
        let fresh = Color32::from_rgb(0x7f, 0xae, 0x42);
        let (dark, light) = (mix(f, Color32::BLACK, 0.2), mix(f, Color32::WHITE, 0.45));
        let shine = |pen: &mut dyn Pen, from: f32, to: f32| {
            let y = r.top() + r.height() * 0.16;
            let x = |t: f32| r.left() + half + (r.width() - 2.0 * half) * t;
            let (a, b) = if p.left { (1.0 - to, 1.0 - from) } else { (from, to) };
            pen.polyline(&[pos2(x(a), y), pos2(x(b), y)], 2.0 * z, light, false);
        };
        // spitz zulaufendes Ende
        let point = |pen: &mut dyn Pen, len: f32, wide: f32| {
            let a = end + out * half;
            let n = vec2(0.0, half * wide);
            let tip = end - out * len;
            let mut v = bezier_points([a - n, a - n - out * half * 0.95, tip + out * len * 0.75, tip], 16);
            v.extend(bezier_points([tip, tip + out * len * 0.75, a + n - out * half * 0.95, a + n], 16).into_iter().skip(1));
            pen.fill_shape(&v, f);
        };
        match self.crop(f) {
            2 => {
                // Möhre mit Kraut
                for (a, l) in [(-0.95f32, 0.62), (-0.5, 0.82), (0.0, 0.72), (0.5, 0.82), (0.95, 0.62)] {
                    frond(pen, stem - out * h * 0.1, (out + vec2(0.0, a)).normalized() * h * l, if a == 0.0 { fresh } else { green });
                }
                point(pen, h * 0.5, 1.0);
                p.fill(pen);
                for (t, top) in [(0.1, true), (0.3, false), (0.52, true), (0.74, false), (0.9, true)] {
                    let x = r.left() + half + (r.width() - 2.0 * half) * t;
                    let y = if top { r.top() } else { r.bottom() };
                    let s = if top { 1.0 } else { -1.0 };
                    pen.polyline(&[pos2(x, y + s * 0.6 * z), pos2(x + 1.0 * z, y + s * h * 0.17)], 1.2 * z, dark, false);
                }
            }
            3 => {
                // Aubergine mit Kelch
                p.fill(pen);
                shine(pen, 0.12, 0.8);
                pen.polyline(&[stem, stem + out * h * 0.28], h * 0.17, green, false);
                for a in [-0.85, -0.3, 0.3, 0.85] {
                    let from = stem + out * h * 0.1 + vec2(0.0, a * h * 0.12);
                    leaf(pen, from, stem - out * h * (0.42 - 0.12 * f32::abs(a)) + vec2(0.0, a * half * 0.95), h * 0.13, green);
                }
            }
            4 => {
                // Erbsenschote: Erbsen schauen oben heraus
                let n = ((r.width() - half * 1.6) / (h * 0.42)).floor().clamp(2.0, 40.0) as usize;
                let gap = (r.width() - half * 1.6) / n as f32;
                for k in 0..n {
                    let c = pos2(r.left() + half * 0.8 + (k as f32 + 0.5) * gap, r.top() + h * 0.07);
                    pen.circle(c, h * 0.2, mix(fresh, Color32::WHITE, 0.16), None);
                    pen.circle(c - vec2(h, h) * 0.06, h * 0.05, Color32::from_white_alpha(150), None);
                }
                point(pen, h * 0.38, 1.0);
                p.fill(pen);
                let y = r.bottom() - r.height() * 0.13;
                pen.polyline(&[pos2(r.left() + half, y), pos2(r.right() - half, y)], 1.4 * z, light, false);
                for a in [-0.8, 0.8] {
                    leaf(pen, stem + out * h * 0.08, stem - out * h * 0.2 + vec2(0.0, a * h * 0.5), h * 0.1, green);
                }
            }
            5 => {
                // Rote Bete: Wurzelfaden und Blätter mit roten Rippen
                for a in [-0.8, 0.0, 0.8] {
                    let tip = stem + (out + vec2(0.0, a)).normalized() * h * 0.85;
                    leaf(pen, stem - out * h * 0.05, tip, h * 0.15, if a == 0.0 { fresh } else { green });
                    pen.polyline(&[stem, stem.lerp(tip, 0.8)], 1.5 * z, mix(f, Color32::WHITE, 0.15), false);
                }
                point(pen, h * 0.85, 0.5);
                p.fill(pen);
                shine(pen, 0.05, 0.55);
                let y = r.bottom() - r.height() * 0.13;
                pen.polyline(&[pos2(r.left() + half * 1.3, y), pos2(r.right() - half * 1.3, y)], 1.0 * z, dark, false);
            }
            6 => {
                // Gurke mit Blüte
                p.fill(pen);
                for (y, a, b) in [(0.13, 0.0, 0.3), (0.13, 0.42, 0.7), (0.13, 0.82, 1.0), (0.87, 0.06, 0.5), (0.87, 0.62, 0.95)] {
                    let x = |t: f32| r.left() + half * 0.9 + (r.width() - 1.8 * half) * t;
                    let y = r.top() + r.height() * y;
                    pen.polyline(&[pos2(x(a), y), pos2(x(b), y)], 1.7 * z, mix(f, fresh, 0.65), false);
                }
                let c = stem + out * h * 0.02;
                for k in 0..5 {
                    let t = (k as f32 / 5.0 + 0.1) * std::f32::consts::TAU;
                    leaf(pen, c, c + vec2(t.cos(), t.sin()) * h * 0.34, h * 0.12, Color32::from_rgb(0xf6, 0xc6, 0x2e));
                }
                pen.circle(c, h * 0.08, Color32::from_rgb(0xd8, 0x8a, 0x14), None);
            }
            _ => {
                // Tomate mit Stielansatz
                p.fill(pen);
                shine(pen, 0.14, 0.6);
                calyx(pen, stem, h * 0.42, green);
            }
        }
        p.stroke(pen);
    }
}
