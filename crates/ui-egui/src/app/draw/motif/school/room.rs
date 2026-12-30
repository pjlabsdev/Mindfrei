//! Klassenzimmer: Tafel, Konferenztisch und Schulhaus.

use super::*;

impl Scene<'_> {
    /// Tafel mit Holzrahmen; auf der Ablage liegen Kreide und Schwamm.
    pub(super) fn slate(&self, pen: &mut dyn Pen, p: &Plate) {
        let (z, f) = (self.z, self.center_fill(p));
        let (wood, dark) = (h(0xb27a42), h(0x7d5129));
        let q = p.r.expand(14.0 * z);
        pen.rect(q.expand(1.6 * z), 5.0 * z, dark, None);
        pen.rect(q, 4.0 * z, wood, None);
        pen.rect(q.shrink(7.0 * z), 2.0 * z, dark, None);
        let face = q.shrink(8.2 * z);
        pen.rect(face, 1.5 * z, f, None);
        // Wischspuren
        for (k, t) in [0.2f32, 0.62].into_iter().enumerate() {
            let y = face.top() + face.height() * (0.24 + 0.5 * k as f32);
            let a = pos2(face.left() + face.width() * t, y);
            pen.polyline(&[a, a + vec2(face.width() * 0.2, -6.0 * z)], 9.0 * z, mix(f, Color32::WHITE, 0.045), false);
        }
        for c in [q.left_top(), q.right_top(), q.left_bottom(), q.right_bottom()] {
            pen.circle(c + (q.center() - c).normalized() * 5.0 * z, 1.5 * z, dark, None);
        }
        let shelf = Rect::from_min_max(pos2(q.left() + 8.0 * z, q.bottom() - 1.0 * z), pos2(q.right() - 8.0 * z, q.bottom() + 9.0 * z));
        pen.rect(shelf.translate(vec2(0.0, 2.4 * z)), 3.0 * z, dark, None);
        pen.rect(shelf, 3.0 * z, mix(wood, Color32::WHITE, 0.15), None);
        let y = shelf.top();
        for (k, c) in [h(0xffffff), h(0xf9de7a), h(0xf5a5bc)].into_iter().enumerate() {
            let x = shelf.left() + (10.0 + 22.0 * k as f32) * z;
            pen.rect(Rect::from_min_max(pos2(x, y - 4.5 * z), pos2(x + 17.0 * z, y + 1.0 * z)), 2.0 * z, c, None);
        }
        let s = Rect::from_min_max(pos2(shelf.right() - 38.0 * z, y - 11.0 * z), pos2(shelf.right() - 9.0 * z, y + 1.0 * z));
        pen.rect(s, 3.0 * z, h(0xf2c14a), None);
        pen.rect(Rect::from_min_max(s.min, pos2(s.right(), s.top() + 5.0 * z)), 2.0 * z, h(0x5a7f9c), None);
    }

    /// Konferenztisch von oben: Stühle, Blätter und Tassen ringsum.
    pub(super) fn round_table(&self, pen: &mut dyn Pen, p: &Plate) {
        let (z, f) = (self.z, self.center_fill(p));
        let table = p.r.expand(22.0 * z);
        let chair = |pen: &mut dyn Pen, c: Pos2, out: egui::Vec2, k: usize| {
            let col = self.hue(k % 9 + 1);
            let v = |x0: f32, x1: f32, w: f32| [(x0, -w), (x1, -w), (x1, w), (x0, w)];
            pen.fill_shape(&round_corners(&put(c, out, z, &v(-3.0, 15.0, 13.0)), 5.0 * z), col);
            pen.fill_shape(&round_corners(&put(c, out, z, &v(13.0, 19.0, 14.0)), 3.0 * z), mix(col, h(0x5a3a22), 0.55));
        };
        let across = ((table.width() / (52.0 * z)).floor() as usize).clamp(2, 14);
        let mut k = 0;
        for n in 0..across {
            let x = table.left() + table.width() * (n as f32 + 0.5) / across as f32;
            chair(pen, pos2(x, table.top()), vec2(0.0, -1.0), k);
            chair(pen, pos2(x, table.bottom()), vec2(0.0, 1.0), k + 4);
            k += 1;
        }
        let side = (((table.height() - 20.0 * z) / (44.0 * z)).floor() as usize).clamp(1, 8);
        for n in 0..side {
            let y = table.top() + table.height() * (n as f32 + 0.5) / side as f32;
            chair(pen, pos2(table.left(), y), vec2(-1.0, 0.0), k + 2);
            chair(pen, pos2(table.right(), y), vec2(1.0, 0.0), k + 6);
            k += 1;
        }
        pen.rect(table.translate(vec2(0.0, 3.0 * z)), 20.0 * z, mix(f, h(0x5a3a1a), 0.55), None);
        pen.rect(table, 20.0 * z, mix(f, h(0x8a5a2a), 0.22), None);
        pen.rect(table.shrink(3.0 * z), 17.0 * z, f, None);
        // Blätter und Tassen am Rand, die Mitte bleibt für den Text
        for n in 0..across {
            let x = table.left() + table.width() * (n as f32 + 0.5) / across as f32;
            for (y, s) in [(table.top() + 12.0 * z, 1.0), (table.bottom() - 12.0 * z, -1.0)] {
                let c = pos2(x, y);
                if (n + (s < 0.0) as usize) % 2 == 0 {
                    pen.polygon(&put(c, dir(0.12 * s), z, &[(-9.0, -6.5), (9.0, -6.5), (9.0, 6.5), (-9.0, 6.5)]), h(0xfffdf6));
                    for l in [-2.4, 1.2] {
                        pen.polyline(&put(c, dir(0.12 * s), z, &[(-6.0, l), (5.0, l)]), 1.0 * z, h(0xb7bfca), false);
                    }
                } else {
                    pen.circle(c + vec2(6.6, 0.0) * z, 2.4 * z, Color32::TRANSPARENT, Some((1.6 * z, h(0xffffff))));
                    pen.circle(c, 6.4 * z, h(0xffffff), None);
                    pen.circle(c, 4.6 * z, h(0x7a4a2a), None);
                }
            }
        }
    }

    /// Schulhaus: der Text steht auf dem Mittelbau, daneben Flügel mit Fenstern.
    pub(super) fn school_house(&self, pen: &mut dyn Pen, p: &Plate) {
        let (z, r, f) = (self.z, p.r, self.center_fill(p));
        let (roof, glass, line) = (self.hue(0), h(0x9ad3ee), mix(f, h(0x7a4a2a), 0.4));
        let base = r.bottom() + 42.0 * z;
        let wing = 52.0 * z;
        let main = Rect::from_min_max(pos2(r.left() - 12.0 * z, r.top() - 10.0 * z), pos2(r.right() + 12.0 * z, base));
        for s in [-1.0f32, 1.0] {
            let x = if s < 0.0 { main.left() } else { main.right() };
            let top = main.top() + main.height() * 0.24;
            let w = Rect::from_two_pos(pos2(x - s * 4.0 * z, top), pos2(x + s * wing, base));
            pen.rect(w, 0.0, mix(f, h(0xe0a868), 0.35), None);
            pen.fill_shape(&[pos2(x - s * 2.0 * z, top - 15.0 * z), pos2(x + s * (wing - 8.0 * z), top - 15.0 * z), pos2(x + s * (wing + 7.0 * z), top + 1.0 * z), pos2(x - s * 2.0 * z, top + 1.0 * z)], mix(roof, Color32::BLACK, 0.12));
            let rows = (((base - top - 12.0 * z) / (30.0 * z)).floor() as i32).clamp(1, 5);
            for k in 0..rows {
                let y = top + 11.0 * z + (base - top - 14.0 * z) * k as f32 / rows as f32;
                for t in [10.0, 30.0] {
                    let q = Rect::from_two_pos(pos2(x + s * t * z, y), pos2(x + s * (t + 14.0) * z, y + 18.0 * z));
                    pen.rect(q, 1.5 * z, glass, Some((1.8 * z, Color32::WHITE)));
                    pen.polyline(&[q.center_top(), q.center_bottom()], 1.2 * z, Color32::WHITE, false);
                }
            }
        }
        // Mast und Fahne hinter dem Giebel
        let m = main.center().x;
        let rise = (main.width() * 0.26).clamp(40.0 * z, 58.0 * z);
        let tip = main.top() - rise;
        pen.polyline(&[pos2(m, tip + 4.0 * z), pos2(m, tip - 32.0 * z)], 2.0 * z, h(0x77818a), false);
        pen.fill_shape(&bezier_points([pos2(m, tip - 32.0 * z), pos2(m + 9.0 * z, tip - 38.0 * z), pos2(m + 16.0 * z, tip - 25.0 * z), pos2(m + 26.0 * z, tip - 30.0 * z)], 8).into_iter().chain(bezier_points([pos2(m + 26.0 * z, tip - 16.0 * z), pos2(m + 16.0 * z, tip - 11.0 * z), pos2(m + 9.0 * z, tip - 24.0 * z), pos2(m, tip - 18.0 * z)], 8)).collect::<Vec<_>>(), self.hue(4));
        pen.rect(main, 2.0 * z, f, Some((1.0 * z, line)));
        pen.fill_shape(&[pos2(main.left() - 12.0 * z, main.top() + 2.0 * z), pos2(m, tip), pos2(main.right() + 12.0 * z, main.top() + 2.0 * z)], roof);
        pen.polyline(&[pos2(main.left() - 12.0 * z, main.top() + 2.0 * z), pos2(main.right() + 12.0 * z, main.top() + 2.0 * z)], 3.0 * z, mix(roof, Color32::BLACK, 0.25), false);
        let c = pos2(m, main.top() - rise * 0.38);
        pen.circle(c, 11.5 * z, Color32::WHITE, Some((2.0 * z, mix(roof, Color32::BLACK, 0.3))));
        pen.polyline(&[c + vec2(0.0, -7.5) * z, c, c + vec2(5.0, 2.6) * z], 1.7 * z, h(0x3a4048), false);
        // Tür mit Stufen, daneben Fenster
        let door = Rect::from_min_max(pos2(m - 11.0 * z, base - 31.0 * z), pos2(m + 11.0 * z, base));
        pen.rect(door, 5.0 * z, h(0x8a5530), None);
        pen.polyline(&[door.center_top(), door.center_bottom()], 1.2 * z, h(0x5f3719), false);
        pen.circle(door.center() + vec2(3.4, 2.0) * z, 1.4 * z, h(0xf5d36a), None);
        let n = ((main.width() / 2.0 - 22.0 * z) / (26.0 * z)).floor().clamp(0.0, 12.0) as i32;
        for k in 0..n {
            for s in [-1.0, 1.0] {
                let x = m + s * (32.0 + 26.0 * k as f32) * z;
                pen.rect(Rect::from_center_size(pos2(x, base - 19.0 * z), vec2(15.0, 17.0) * z), 1.5 * z, glass, Some((1.8 * z, Color32::WHITE)));
            }
        }
        pen.rect(Rect::from_min_max(pos2(main.left() - wing - 10.0 * z, base), pos2(main.right() + wing + 10.0 * z, base + 7.0 * z)), 3.0 * z, h(0x8fc06a), None);
        pen.rect(Rect::from_min_max(pos2(m - 19.0 * z, base - 1.0 * z), pos2(m + 19.0 * z, base + 5.0 * z)), 1.5 * z, h(0xcfc4b4), None);
    }
}
