//! Bilder der Mitte für unterwegs.

use super::*;
use super::outing_things::*;

impl Scene<'_> {
    pub(super) fn outing(&self, pen: &mut dyn Pen, o: Idea, p: &Plate) {
        if o == Idea::Hiking {
            return self.signpost(pen, p);
        }
        let f = p.fill.unwrap_or(self.theme.background);
        let (c, r) = (p.r.center(), p.r.width().min(p.r.height()) / 2.0);
        let half = (self.root_half() / r).min(0.6);
        let i = &mut Ink { pen, c, r };
        match o {
            Idea::Mountains => {
                // Gipfel über dem Nebel; im Nebel steht der Text
                i.dot(h(0xffffff), 0.0, 0.0, 1.03);
                i.dot(h(0xa9d3ec), 0.0, 0.0, 1.0);
                i.dot(h(0xfff0b8), 0.52, -0.62, 0.13);
                let y = -(half + 0.14).clamp(0.26, 0.6);
                let foot = 0.1;
                peak(i, -0.5, -0.86, 0.46, 0.86 + foot, h(0x7f9cb2));
                peak(i, 0.46, -0.72, 0.5, 0.72 + foot, h(0x7f9cb2));
                peak(i, -0.02, -1.24, 0.66, 1.24 + foot, h(0x4f718c));
                below(i, mix(f, h(0xa9c6da), 0.4), 1.0, y - 0.07, 0.05, 2.5);
                below(i, f, 1.0, y, 0.045, 3.0);
                let w = (half + 0.3).clamp(0.5, 0.72);
                for (n, x) in [-0.7f32, -0.52, -0.33, -0.15, 0.05, 0.24, 0.42, 0.6, 0.74].into_iter().enumerate() {
                    let q = i.at(x, w + 0.14);
                    pine(i.pen, q, r * [0.2, 0.26, 0.22][n % 3], if n % 2 == 0 { h(0x3f7a63) } else { h(0x558f76) });
                }
                below(i, h(0x3f7a63), 1.0, w + 0.1, 0.02, 2.0);
            }
            Idea::Travel => {
                let sea = f;
                i.dot(mix(sea, h(0x2f86ab), 0.35), 0.0, 0.0, 1.0);
                i.dot(sea, -0.02, -0.02, 0.965);
                // Land nur am Rand, damit der Text auf dem Meer steht
                let land = h(0x9ccb86);
                i.blob(land, (-0.62, -0.72), &[[(-0.3, -0.98), (0.0, -0.96), (0.12, -0.8)], [(0.2, -0.62), (-0.06, -0.62), (-0.16, -0.46)], [(-0.3, -0.36), (-0.44, -0.5), (-0.62, -0.42)], [(-0.76, -0.4), (-0.78, -0.56), (-0.62, -0.72)]]);
                i.blob(land, (0.36, -0.86), &[[(0.6, -0.78), (0.78, -0.58), (0.86, -0.36)], [(0.76, -0.28), (0.6, -0.42), (0.5, -0.46)], [(0.3, -0.52), (0.26, -0.74), (0.36, -0.86)]]);
                i.blob(land, (-0.2, 0.5), &[[(0.1, 0.42), (0.4, 0.5), (0.36, 0.66)], [(0.3, 0.84), (0.06, 0.8), (0.0, 0.94)], [(-0.14, 0.92), (-0.36, 0.6), (-0.2, 0.5)]]);
                i.blob(land, (0.6, 0.5), &[[(0.72, 0.46), (0.82, 0.5), (0.76, 0.6)], [(0.7, 0.7), (0.54, 0.72), (0.52, 0.62)], [(0.5, 0.54), (0.54, 0.5), (0.6, 0.5)]]);
                let net = mix(sea, h(0x2f86ab), 0.2);
                for y in [-0.68f32, 0.68] {
                    let e = (0.92 - y * y).sqrt();
                    i.line(net, 0.01, &[(-e, y), (e, y)]);
                }
                for k in [0.4f32, 0.8] {
                    for s in [-1.0, 1.0] {
                        for (a, b) in [(-88.0f32, -28.0), (28.0, 88.0)] {
                            let v: Vec<(f32, f32)> = (0..=12).map(|n| (a + (b - a) * n as f32 / 12.0).to_radians()).map(|t| (s * k * t.cos() * 0.96, t.sin() * 0.96)).collect();
                            i.line(net, 0.01, &v);
                        }
                    }
                }
                i.arc(Color32::from_white_alpha(170), 0.04, 0.0, 0.0, 0.88, (196.0, 224.0));
                // Flugbahn um die Kugel
                let red = h(0xd2603a);
                let (orbit, r1) = (i.at(0.0, 0.0), r);
                let v: Vec<Pos2> = (0..=60).map(|n| (-205.0 + 164.0 * n as f32 / 60.0f32).to_radians()).map(|t| orbit + dir(t) * r1 * 1.13).collect();
                dashed_polyline(i.pen, &v, 0.022 * r1, red, Some((0.07 * r1, 0.05 * r1)));
                let d = dir((-38.0f32).to_radians()) * 1.13;
                plane(i, d.x, d.y, 0.17, 52.0, red);
                let d = dir((155.0f32).to_radians()) * 1.13;
                i.dot(red, d.x, d.y, 0.05);
            }
            Idea::Seaside => {
                // Rettungsring; der Text steht in der hellen Mitte
                let (red, white) = (h(0xe0503f), h(0xffffff));
                i.dot(Color32::from_black_alpha(26), 0.0, 0.05, 1.12);
                for n in 0..4 {
                    let t = 90.0 * n as f32 + 45.0;
                    i.arc(h(0xd0ab72), 0.035, 0.0, 0.0, 1.16, (t - 36.0, t + 36.0));
                }
                i.ring(white, 0.26, 0.0, 0.0, 0.99);
                for n in 0..4 {
                    let t = 90.0 * n as f32 + 45.0;
                    i.sector(red, (0.86, 1.12), (t - 22.0, t + 22.0));
                    for d in [-24.0, 24.0] {
                        i.sector(h(0xd0ab72), (0.84, 1.14), (t + d - 2.4, t + d + 2.4));
                    }
                }
                i.ring(Color32::from_black_alpha(22), 0.03, 0.0, 0.0, 1.105);
                i.dot(f, 0.0, 0.0, 0.86);
                i.ring(Color32::from_black_alpha(26), 0.02, 0.0, 0.0, 0.865);
                let y = (half + 0.2).clamp(0.4, 0.66);
                below(i, h(0x9fd9ea), 0.85, y, 0.03, 3.0);
                below(i, h(0x55b3d3), 0.85, y + 0.1, 0.03, 2.5);
                i.boat(h(0xd2603a), h(0xfff3dc), 0.0, y - 0.02, 0.1);
                for (x, k) in [(-0.2, 0.1), (0.16, 0.07)] {
                    i.bird(h(0x4f7f93), 0.18, x, -y - 0.04 - x * 0.3, k);
                }
            }
            Idea::Sunrise => {
                for (k, a) in [(1.36, 0.16), (1.18, 0.3)] {
                    i.dot(h(0xffc27d).gamma_multiply(a), 0.0, 0.0, k);
                }
                for n in 0..13 {
                    let d = dir(PI * (1.02 + 0.96 * n as f32 / 12.0));
                    let far = if n % 2 == 0 { 1.38 } else { 1.24 };
                    let t = normal(d) * 0.035;
                    i.poly(if n % 2 == 0 { h(0xf7935a) } else { h(0xffbe55) }, &[(d.x * 1.06 + t.x, d.y * 1.06 + t.y), (d.x * far, d.y * far), (d.x * 1.06 - t.x, d.y * 1.06 - t.y)]);
                }
                i.dot(h(0xf9b25c), 0.0, 0.0, 1.0);
                i.dot(f, 0.0, 0.02, 0.95);
                i.dot(mix(f, Color32::WHITE, 0.3), 0.0, 0.06, 0.78);
                let y = (half + 0.2).clamp(0.42, 0.66);
                below(i, h(0x7fbfdc), 1.0, y, 0.015, 3.0);
                for (n, (w, d)) in [(0.6, 0.07), (0.42, 0.15), (0.5, 0.23), (0.26, 0.31), (0.16, 0.39)].into_iter().enumerate() {
                    if y + d > 0.94 {
                        continue;
                    }
                    let e = (0.96 - (y + d).powi(2)).max(0.0).sqrt().min(w);
                    i.line(if n % 2 == 0 { h(0xffe39a) } else { h(0xfffaf0) }, 0.03, &[(-e, y + d), (e, y + d)]);
                }
                for (x, dy, k) in [(-0.24, 0.0, 0.1), (0.02, -0.1, 0.08), (0.24, 0.02, 0.07)] {
                    i.bird(h(0x9a5a3c), 0.16, x, dy - (half + 0.3).clamp(0.5, 0.74), k);
                }
            }
            Idea::Sunset => {
                for (k, a) in [(1.14, 0.18), (1.07, 0.3)] {
                    i.dot(h(0xff7a4f).gamma_multiply(a), 0.0, 0.0, k);
                }
                // Verlauf nach unten ins Rote
                i.dot(f, 0.0, 0.0, 1.0);
                let deep = h(0xf2556f);
                let top = (half + 0.12).clamp(0.24, 0.6);
                let n = 14;
                for k in 0..n {
                    let y = top + (0.97 - top) * k as f32 / n as f32;
                    let next = top + (0.97 - top) * (k + 1) as f32 / n as f32;
                    let (a, b) = ((1.0 - y * y).sqrt(), (1.0 - next * next).sqrt());
                    i.poly(mix(f, deep, (k + 1) as f32 / n as f32), &[(-a, y), (a, y), (b, next + 0.004), (-b, next + 0.004)]);
                }
                // Streifen des Horizonts
                let sky = mix(self.theme.background, h(0x8a2f57), 0.5);
                for (y, w) in [(0.62, 0.014), (0.72, 0.024), (0.83, 0.036)] {
                    let y = f32::max(y, half + 0.18);
                    let e = (1.04 - y * y).max(0.0).sqrt();
                    i.line(sky, w, &[(-e, y), (e, y)]);
                }
                let night = h(0x2a0f33);
                i.cap(night, 0.0, 2.1, 1.28, (227.0, 313.0));
                i.palm(night, night, -0.66, 1.05, 0.56);
                i.palm(night, night, 0.6, 1.05, 0.48);
                for (x, dy, k) in [(-0.2, 0.0, 0.1), (0.1, -0.08, 0.08)] {
                    i.bird(h(0x7a2f3f), 0.17, x, dy - (half + 0.3).clamp(0.5, 0.74), k);
                }
            }
            _ => {}
        }
        p.stroke(pen);
    }

    /// Wegweiser: Brett mit spitzen Enden am Pfosten, darüber ein kleines Schild mit dem Wegzeichen.
    fn signpost(&self, pen: &mut dyn Pen, p: &Plate) {
        let (z, r) = (self.z, p.r);
        let f = p.fill.unwrap_or(self.theme.background);
        let dark = mix(f, h(0x5a3414), 0.62);
        let (c, tip) = (r.center(), (r.height() * 0.32).min(26.0 * z));
        let post = |pen: &mut dyn Pen, a: f32, b: f32| {
            pen.rect(Rect::from_min_max(pos2(c.x - 7.0 * z, a), pos2(c.x + 7.0 * z, b)), 2.0 * z, dark, None);
            pen.rect(Rect::from_min_max(pos2(c.x - 4.0 * z, a + 2.0 * z), pos2(c.x - 1.5 * z, b - 2.0 * z)), z, mix(dark, f, 0.35), None);
        };
        post(pen, r.top() - 40.0 * z, r.bottom() + 28.0 * z);
        // kleines Schild mit rot-weißem Zeichen
        let y = r.top() - 20.0 * z;
        let small = [pos2(c.x - 34.0 * z, y - 11.0 * z), pos2(c.x + 30.0 * z, y - 11.0 * z), pos2(c.x + 43.0 * z, y), pos2(c.x + 30.0 * z, y + 11.0 * z), pos2(c.x - 34.0 * z, y + 11.0 * z)];
        pen.fill_shape(&round_corners(&small, 2.0 * z), mix(f, dark, 0.25));
        pen.rect(Rect::from_center_size(pos2(c.x - 14.0 * z, y), vec2(15.0, 12.0) * z), 1.5 * z, Color32::WHITE, None);
        pen.rect(Rect::from_center_size(pos2(c.x - 14.0 * z, y), vec2(15.0, 4.2) * z), 0.0, h(0xc2412d), None);
        pine(pen, pos2(c.x + 14.0 * z, y + 8.0 * z), 17.0 * z, h(0x4f7a3c));
        // Gras und Pilze am Fuß
        let foot = r.bottom() + 30.0 * z;
        for n in 0..13 {
            let t = n as f32 - 6.0;
            leaf(pen, pos2(c.x + t * 4.4 * z, foot), pos2(c.x + t * 6.2 * z, foot - (17.0 - t.abs()) * z), 2.2 * z, if n % 2 == 0 { h(0x7da35a) } else { h(0x5f8a45) });
        }
        let i = &mut Ink { pen, c: pos2(c.x + 26.0 * z, foot), r: 9.0 * z };
        i.bar(h(0xfff3dc), (-0.24, -0.9), (0.24, 0.0), 0.1);
        i.cap(h(0xc2412d), 0.0, -0.8, 0.85, (180.0, 360.0));
        for (x, y) in [(-0.4, -1.05), (0.1, -1.35), (0.46, -1.0)] {
            i.dot(Color32::WHITE, x, y, 0.12);
        }
        // Brett
        let board = |d: f32, g: f32| {
            let q = r.expand(g).translate(vec2(0.0, d));
            round_corners(&[q.left_top(), q.right_top(), pos2(q.right() + tip, q.center().y), q.right_bottom(), q.left_bottom(), pos2(q.left() - tip, q.center().y)], 3.0 * z)
        };
        pen.fill_shape(&board(3.0 * z, 0.0), Color32::from_black_alpha(46));
        pen.fill_shape(&board(0.0, 0.0), dark);
        pen.fill_shape(&board(0.0, -2.2 * z), f);
        let n = (r.height() / (13.0 * z)).round().clamp(2.0, 12.0) as i32;
        for k in 1..n {
            let y = r.top() + r.height() * k as f32 / n as f32;
            let s = Seed::at(k, 31);
            let v: Vec<Pos2> = (0..=16).map(|m| m as f32 / 16.0).map(|t| pos2(r.left() + r.width() * (0.02 + 0.96 * t), y + (t * 7.0 + 5.0 * s.f(1)).sin() * 1.4 * z)).collect();
            pen.polyline(&v, 0.8 * z, mix(f, dark, 0.24), false);
        }
        for x in [r.left() + 5.0 * z, r.right() - 5.0 * z] {
            pen.circle(pos2(x, c.y), 2.2 * z, mix(dark, Color32::BLACK, 0.2), None);
        }
        p.stroke(pen);
    }
}
