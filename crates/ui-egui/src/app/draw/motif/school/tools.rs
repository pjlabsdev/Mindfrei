//! Schulsachen: Ranzen, Glühbirne, Taschenrechner und Rundkolben.

use super::*;

impl Scene<'_> {
    /// Schulranzen: der Text steht auf der Klappe, oben schauen Stifte heraus.
    pub(super) fn satchel(&self, pen: &mut dyn Pen, p: &Plate) {
        let (z, r, f) = (self.z, p.r, self.center_fill(p));
        let (dark, light, sun) = (mix(f, Color32::BLACK, 0.28), mix(f, Color32::WHITE, 0.22), h(0xffd45a));
        let m = r.center().x;
        let body = wider(r, z, 12.0, 14.0, 12.0, 60.0);
        // Stifte und Lineal
        for (k, (x, up)) in [(-0.62f32, 40.0), (-0.46, 48.0), (0.4, 44.0), (0.6, 36.0)].into_iter().enumerate() {
            let c = pos2(m + body.width() * 0.5 * x, body.top() + 6.0 * z);
            let col = self.hue([1, 3, 5, 2][k]);
            pen.polygon(&around(c, z, &[(-5.0, 0.0), (-5.0, 12.0 - up), (5.0, 12.0 - up), (5.0, 0.0)]), col);
            pen.polygon(&around(c, z, &[(-5.0, 12.0 - up), (0.0, -up), (5.0, 12.0 - up)]), h(0xf3d9b0));
            pen.polygon(&around(c, z, &[(-1.8, 4.4 - up), (0.0, -up), (1.8, 4.4 - up)]), mix(col, Color32::BLACK, 0.25));
        }
        // Griff
        let grip = 22.0 * z;
        pen.polyline(&round_corners(&[pos2(m - grip, body.top() + 2.0 * z), pos2(m - grip, body.top() - 14.0 * z), pos2(m + grip, body.top() - 14.0 * z), pos2(m + grip, body.top() + 2.0 * z)], 9.0 * z), 7.0 * z, dark, false);
        for s in [-1.0f32, 1.0] {
            let x = if s < 0.0 { body.left() } else { body.right() };
            pen.rect(Rect::from_two_pos(pos2(x - s * 6.0 * z, body.bottom() - 50.0 * z), pos2(x + s * 14.0 * z, body.bottom() - 6.0 * z)), 7.0 * z, dark, None);
            pen.rect(Rect::from_two_pos(pos2(x, body.bottom() - 38.0 * z), pos2(x + s * 11.0 * z, body.bottom() - 32.0 * z)), 2.0 * z, h(0xe9f3a2), None);
        }
        pen.rect(body, 15.0 * z, dark, None);
        pen.rect(body.shrink(2.2 * z), 13.0 * z, mix(f, Color32::BLACK, 0.1), None);
        // Vortasche
        let pocket = Rect::from_min_max(pos2(body.left() + 16.0 * z, r.bottom() + 17.0 * z), pos2(body.right() - 16.0 * z, body.bottom() - 7.0 * z));
        pen.rect(pocket, 8.0 * z, light, Some((1.4 * z, dark)));
        pen.polyline(&[pocket.left_top() + vec2(9.0, 9.0) * z, pocket.right_top() + vec2(-9.0, 9.0) * z], 1.8 * z, dark, false);
        Ink { pen, c: pocket.center() + vec2(0.0, 5.0 * z), r: z }.star(sun, 0.0, 0.0, 8.5, 5, 0.48);
        // Klappe mit Rückstrahlern und Schnallen
        let flap = wider(r, z, 12.0, 14.0, 12.0, 9.0);
        pen.rect(flap.translate(vec2(0.0, 2.6 * z)), 15.0 * z, dark, None);
        pen.rect(flap, 15.0 * z, f, None);
        for s in [-1.0, 1.0] {
            let x = m + s * flap.width() * 0.3;
            pen.rect(Rect::from_center_size(pos2(x, flap.bottom() + 5.0 * z), vec2(12.0, 22.0) * z), 3.0 * z, dark, None);
            pen.rect(Rect::from_center_size(pos2(x, flap.bottom() + 7.0 * z), vec2(16.0, 11.0) * z), 3.0 * z, sun, None);
            pen.rect(Rect::from_center_size(pos2(x, flap.bottom() + 7.0 * z), vec2(7.0, 4.0) * z), 1.0 * z, mix(sun, h(0x8a5a10), 0.55), None);
        }
        pen.polyline(&[flap.left_top() + vec2(18.0, 6.0) * z, flap.right_top() + vec2(-18.0, 6.0) * z], 1.6 * z, light, false);
    }

    /// Glühbirne mit Strahlen; der Text steht im Glas.
    pub(super) fn bulb(&self, pen: &mut dyn Pen, p: &Plate) {
        let (r, f) = (p.r, self.center_fill(p));
        let k = r.width().min(r.height()) / 2.0;
        let (a, b) = (r.width() / 2.0 / k, r.height() / 2.0 / k);
        let i = &mut Ink { pen, c: r.center(), r: k };
        i.pen.polygon(&ellipse(i.c, vec2(1.0, 0.0), k * (a + 0.17), k * (b + 0.17)), mix(self.theme.background, f, 0.38));
        for n in 0..14 {
            let d = dir((n as f32 + 0.5) / 14.0 * TAU);
            // unten sitzt der Sockel
            if d.y > 0.86 {
                continue;
            }
            let at = |t: f32| (d.x * (a + t), d.y * (b + t));
            i.line(mix(f, h(0xf0a92a), 0.55), 0.05, &[at(0.25), at(if n % 2 == 0 { 0.44 } else { 0.36 })]);
        }
        let metal = h(0xb3bcc9);
        i.soft(metal, 0.05, &[(-0.3, b - 0.1), (0.3, b - 0.1), (0.27, b + 0.42), (-0.27, b + 0.42)]);
        for y in [0.1, 0.22, 0.34] {
            i.line(h(0x7d8899), 0.045, &[(-0.3, b + y - 0.02), (0.3, b + y + 0.03)]);
        }
        i.soft(h(0x56606f), 0.05, &[(-0.2, b + 0.42), (0.2, b + 0.42), (0.1, b + 0.58), (-0.1, b + 0.58)]);
        i.pen.polygon(&ellipse(i.c, vec2(1.0, 0.0), k * (a + 0.035), k * (b + 0.035)), mix(f, h(0xd98c10), 0.42));
        i.pen.polygon(&ellipse(i.c, vec2(1.0, 0.0), k * a, k * b), f);
        i.pen.polygon(&ellipse(i.c - vec2(0.0, 0.04 * k), vec2(1.0, 0.0), k * a * 0.86, k * b * 0.84), mix(f, Color32::WHITE, 0.26));
        let shine: Vec<Pos2> = (0..=14).map(|n| (200.0 + 50.0 * n as f32 / 14.0f32).to_radians()).map(|t| i.c + vec2(t.cos() * (a - 0.09), t.sin() * (b - 0.09)) * k).collect();
        i.pen.polyline(&shine, 0.05 * k, Color32::WHITE, false);
    }

    /// Taschenrechner: der Text steht in der Anzeige, darunter die Tasten.
    pub(super) fn calculator(&self, pen: &mut dyn Pen, p: &Plate) {
        let (z, r, f) = (self.z, p.r, self.center_fill(p));
        let (case, dark) = (h(0x33505a), h(0x213840));
        let body = wider(r, z, 16.0, 32.0, 16.0, 106.0);
        pen.rect(body.translate(vec2(0.0, 4.0 * z)), 15.0 * z, dark, None);
        pen.rect(body, 15.0 * z, case, None);
        pen.rect(body.shrink(3.0 * z), 12.0 * z, mix(case, Color32::WHITE, 0.09), None);
        // Solarzellen
        let cells = Rect::from_min_max(pos2(body.right() - 78.0 * z, body.top() + 9.0 * z), pos2(body.right() - 16.0 * z, body.top() + 20.0 * z));
        pen.rect(cells, 2.0 * z, h(0x5a3a34), None);
        for k in 1..4 {
            let x = cells.left() + cells.width() * k as f32 / 4.0;
            pen.polyline(&[pos2(x, cells.top()), pos2(x, cells.bottom())], 1.0 * z, h(0x8a625a), false);
        }
        pen.polyline(&[body.left_top() + vec2(18.0, 14.5) * z, body.left_top() + vec2(48.0, 14.5) * z], 3.0 * z, mix(case, Color32::WHITE, 0.45), false);
        pen.rect(r.expand(6.0 * z), 7.0 * z, dark, None);
        pen.rect(r.expand(3.0 * z), 5.0 * z, f, None);
        // Tasten
        let pad = Rect::from_min_max(pos2(body.left() + 12.0 * z, r.bottom() + 15.0 * z), body.max - vec2(12.0, 10.0) * z);
        let cols = ((pad.width() / (34.0 * z)).round() as usize).clamp(4, 9);
        let (w, t) = (pad.width() / cols as f32, pad.height() / 4.0);
        for row in 0..4 {
            for c in 0..cols {
                let q = Rect::from_min_size(pad.min + vec2(w * c as f32, t * row as f32), vec2(w, t)).shrink2(vec2(2.6, 2.2) * z);
                let last = c + 1 == cols;
                let col = if last && row == 3 { h(0xf28a3a) } else if last { h(0xf8c987) } else if row == 0 { h(0x9fbcc0) } else { h(0xf1f6f4) };
                pen.rect(q.translate(vec2(0.0, 1.6 * z)), 4.0 * z, dark, None);
                pen.rect(q, 4.0 * z, col, None);
                if last {
                    let i = &mut Ink { pen, c: q.center(), r: 4.2 * z };
                    let ink = h(0x3a2a18);
                    match row {
                        0 => {
                            i.line(ink, 0.36, &[(-0.8, 0.0), (0.8, 0.0)]);
                            i.dot(ink, 0.0, -0.75, 0.26);
                            i.dot(ink, 0.0, 0.75, 0.26);
                        }
                        1 => {
                            i.line(ink, 0.36, &[(-0.7, -0.7), (0.7, 0.7)]);
                            i.line(ink, 0.36, &[(-0.7, 0.7), (0.7, -0.7)]);
                        }
                        2 => {
                            i.line(ink, 0.36, &[(-0.85, 0.0), (0.85, 0.0)]);
                            i.line(ink, 0.36, &[(0.0, -0.85), (0.0, 0.85)]);
                        }
                        _ => {
                            i.line(ink, 0.36, &[(-0.85, -0.4), (0.85, -0.4)]);
                            i.line(ink, 0.36, &[(-0.85, 0.4), (0.85, 0.4)]);
                        }
                    }
                } else if row > 0 {
                    pen.circle(q.center(), 1.7 * z, h(0x8fa39f), None);
                }
            }
        }
    }

    /// Rundkolben: der Text steht in der Flüssigkeit, aus dem Hals steigen Blasen.
    pub(super) fn round_flask(&self, pen: &mut dyn Pen, p: &Plate) {
        let (r, f) = (p.r, self.center_fill(p));
        let k = r.width().min(r.height()) / 2.0;
        let (a, b) = (r.width() / 2.0 / k, r.height() / 2.0 / k);
        let (glass, rim) = (mix(self.theme.background, h(0xcfeef2), 0.75), h(0x8fb9c2));
        let i = &mut Ink { pen, c: r.center(), r: k };
        // Korkring
        i.pen.polygon(&ellipse(i.at(0.0, b + 0.13), vec2(1.0, 0.0), 0.64 * k, 0.13 * k), h(0x8a5f38));
        i.pen.polygon(&ellipse(i.at(0.0, b + 0.09), vec2(1.0, 0.0), 0.64 * k, 0.12 * k), h(0xc4935c));
        // Hals mit Rand
        i.poly(rim, &[(-0.27, -b - 0.62), (0.27, -b - 0.62), (0.27, 0.1 - b), (-0.27, 0.1 - b)]);
        i.poly(glass, &[(-0.225, -b - 0.62), (0.225, -b - 0.62), (0.225, 0.16 - b), (-0.225, 0.16 - b)]);
        i.pen.polygon(&ellipse(i.c, vec2(1.0, 0.0), k * (a + 0.11), k * (b + 0.11)), rim);
        i.pen.polygon(&ellipse(i.c, vec2(1.0, 0.0), k * (a + 0.068), k * (b + 0.068)), glass);
        i.poly(glass, &[(-0.225, -b - 0.2), (0.225, -b - 0.2), (0.225, 0.1 - b), (-0.225, 0.1 - b)]);
        i.bar(rim, (-0.34, -b - 0.7), (0.34, -b - 0.58), 0.05);
        i.pen.polygon(&ellipse(i.c, vec2(1.0, 0.0), k * a, k * b), f);
        // Spiegel der Flüssigkeit oben, Blasen am Rand
        let bright = mix(f, Color32::WHITE, 0.45);
        i.pen.polygon(&ellipse(i.at(0.0, -b * 0.8), vec2(1.0, 0.0), k * a * 0.56, 0.09 * k), bright);
        for (x, y, s) in [(-0.7, 0.42, 0.075), (-0.56, 0.62, 0.05), (0.66, 0.5, 0.085), (0.5, 0.7, 0.05), (0.78, 0.26, 0.045), (-0.8, 0.16, 0.04)] {
            i.dot(bright, x * a, y * b, s);
        }
        for (n, (x, y, s)) in [(0.05, 0.3, 0.07), (-0.09, 0.5, 0.05), (0.02, 0.8, 0.09), (0.2, 0.9, 0.05)].into_iter().enumerate() {
            i.dot(self.hue(n + 2), x, -b - y, s);
        }
        let shine: Vec<Pos2> = (0..=14).map(|n| (196.0 + 46.0 * n as f32 / 14.0f32).to_radians()).map(|t| i.c + vec2(t.cos() * (a - 0.08), t.sin() * (b - 0.08)) * k).collect();
        i.pen.polyline(&shine, 0.05 * k, mix(f, Color32::WHITE, 0.75), false);
    }
}
