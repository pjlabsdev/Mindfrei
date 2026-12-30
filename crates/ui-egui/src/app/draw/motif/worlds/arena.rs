//! Bilder der Mitte für Sport.

use super::ball_things::bicycle;
use super::sport_things::shoe;
use super::*;

impl Scene<'_> {
    pub(super) fn arena(&self, pen: &mut dyn Pen, o: World, p: &Plate) {
        match o {
            World::Skiing => return self.goggles(pen, p),
            World::Running => return self.stadium(pen, p),
            _ => {}
        }
        let f = p.fill.unwrap_or(self.theme.background);
        let (c, r) = (p.r.center(), p.r.width().min(p.r.height()) / 2.0);
        let half = (self.root_half() / r).min(0.6);
        let i = &mut Ink { pen, c, r };
        match o {
            World::Bodybuilding => {
                // Kugelhantel: Griff oben, Farbring, flacher Boden
                let iron = h(0x4a505c);
                i.oval(Color32::from_black_alpha(90), 0.0, 1.03, 0.86, 0.09);
                for (col, w, d) in [(h(0x3a3f49), 0.27, 0.0), (iron, 0.19, -0.02), (h(0x7d8593), 0.05, -0.07)] {
                    i.curve(col, w, [(-0.5, -0.72 + d), (-0.86, -1.72 + d), (0.86, -1.72 + d), (0.5, -0.72 + d)]);
                }
                i.dot(h(0x3a3f49), 0.0, 0.0, 1.05);
                i.dot(iron, -0.02, -0.03, 0.99);
                i.dot(h(0xf0452f), 0.0, 0.0, 0.9);
                i.dot(f, 0.0, 0.0, 0.83);
                i.arc(Color32::from_white_alpha(70), 0.05, 0.0, 0.0, 0.96, (196.0, 236.0));
                let y = (half + 0.24).max(0.46);
                if y < 0.64 {
                    for s in [-1.0, 1.0] {
                        i.line(h(0xf0452f), 0.03, &[(-0.2, s * y), (0.2, s * y)]);
                        for x in [-0.2, 0.2] {
                            i.line(h(0xc9ced6), 0.045, &[(x, s * y - 0.08), (x, s * y + 0.08)]);
                            i.line(h(0xc9ced6), 0.035, &[(x * 1.28, s * y - 0.05), (x * 1.28, s * y + 0.05)]);
                        }
                    }
                }
            }
            World::Tennis => {
                i.oval(Color32::from_black_alpha(40), 0.06, 1.05, 0.8, 0.1);
                i.dot(h(0xb4c832), 0.0, 0.0, 1.02);
                i.dot(f, -0.02, -0.02, 0.98);
                // Naht am Rand, der Text bleibt frei; Filz als kurze Haare
                for s in [-1.0, 1.0] {
                    let v: Vec<(f32, f32)> = (-14..=14).map(|n| n as f32 / 14.0 * 0.49).map(|t| (s * (1.75 - t.cos()), t.sin())).collect();
                    i.line(mix(f, Color32::BLACK, 0.12), 0.085, &v);
                    i.line(Color32::WHITE, 0.06, &v);
                }
                for n in 0..80 {
                    let s = Seed::at(n, 5);
                    let d = dir(s.f(1) * TAU) * (0.86 + 0.16 * s.f(2));
                    let e = d + dir(s.f(3) * TAU) * 0.035;
                    i.line(if n % 2 == 0 { h(0xc3d63c) } else { h(0xeef98a) }, 0.012, &[(d.x, d.y), (e.x, e.y)]);
                }
            }
            World::Football => {
                i.oval(Color32::from_black_alpha(50), 0.05, 1.05, 0.84, 0.1);
                let ink = h(0x1f262b);
                i.dot(ink, 0.0, 0.0, 1.03);
                i.dot(f, 0.0, 0.0, 0.99);
                for n in 0..5 {
                    let t = n as f32 / 5.0 * TAU - PI / 2.0;
                    let at = |a: f32, k: f32| {
                        let d = dir(t + a) * k;
                        (d.x, d.y)
                    };
                    // Fünfeck am Rand, Nähte dazwischen
                    i.poly(ink, &[at(-0.3, 0.99), at(-0.22, 0.86), at(0.0, 0.76), at(0.22, 0.86), at(0.3, 0.99), at(0.15, 1.01), at(0.0, 1.02), at(-0.15, 1.01)]);
                    i.line(h(0x9aa3a8), 0.018, &[at(0.22, 0.86), at(PI / 5.0, 0.76), at(TAU / 5.0 - 0.22, 0.86)]);
                }
                i.arc(Color32::from_black_alpha(18), 0.08, 0.0, 0.0, 0.93, (20.0, 110.0));
            }
            World::Triathlon => {
                // drei Bögen im Kreis, auf jedem ein Zeichen
                let hues = [h(0x2c86b8), h(0xef8a2c), h(0x4aa35a)];
                i.dot(Color32::from_black_alpha(18), 0.0, 0.05, 1.12);
                for (n, c) in hues.into_iter().enumerate() {
                    let t = -90.0 + 120.0 * n as f32;
                    i.sector(c, (0.88, 1.12), (t - 58.0, t + 58.0));
                    i.sector(mix(c, Color32::WHITE, 0.45), (0.97, 1.0), (t - 55.0, t + 55.0));
                }
                i.dot(f, 0.0, 0.0, 0.9);
                for (n, c) in hues.into_iter().enumerate() {
                    let d = dir((-90.0 + 120.0 * n as f32).to_radians()) * 1.02;
                    i.dot(Color32::WHITE, d.x, d.y, 0.3);
                    i.dot(c, d.x, d.y, 0.265);
                    let mut j = i.sub(d.x, d.y, 0.18);
                    match n {
                        0 => {
                            j.dot(Color32::WHITE, 0.5, -0.36, 0.26);
                            j.curve(Color32::WHITE, 0.24, [(-0.8, 0.0), (-0.5, -0.7), (-0.2, -0.6), (0.2, 0.0)]);
                            for y in [0.24, 0.7] {
                                j.curve(Color32::WHITE, 0.16, [(-0.96, y), (-0.4, y - 0.4), (0.3, y + 0.4), (0.96, y - 0.04)]);
                            }
                        }
                        1 => bicycle(&mut j, Color32::WHITE, Color32::WHITE),
                        _ => shoe(&mut j, Color32::WHITE, c, mix(c, Color32::WHITE, 0.6)),
                    }
                }
            }
            _ => {}
        }
        p.stroke(pen);
    }

    /// Skibrille: Band, Rahmen und ein Glas, in dessen Rändern sich der Berg spiegelt.
    fn goggles(&self, pen: &mut dyn Pen, p: &Plate) {
        let (z, r) = (self.z, p.r);
        let f = p.fill.unwrap_or(self.theme.background);
        let (navy, orange) = (h(0x1f3f58), h(0xf07a2c));
        // Band läuft links und rechts hinaus
        for s in [-1.0, 1.0] {
            let x = if s < 0.0 { r.left() } else { r.right() };
            let q = Rect::from_two_pos(pos2(x - s * 14.0 * z, r.center().y - r.height() * 0.26), pos2(x + s * 40.0 * z, r.center().y + r.height() * 0.26));
            pen.rect(q, 6.0 * z, orange, None);
            for d in [-0.12, 0.12] {
                let y = r.center().y + d * r.height();
                pen.polyline(&[pos2(x + s * 14.0 * z, y), pos2(x + s * 37.0 * z, y)], 2.0 * z, mix(orange, Color32::WHITE, 0.5), false);
            }
        }
        let frame = |g: f32, dip: f32| -> Vec<Pos2> {
            let q = r.expand(g);
            let k = (q.height() * 0.42).min(34.0 * z);
            let (n, m) = (26.0 * z, q.center().x);
            let turn = |x: f32, y: f32, from: f32| (0..=10).map(move |j| (from + 9.0 * j as f32).to_radians()).map(move |t| pos2(x, y) + dir(t) * k);
            let mut v: Vec<Pos2> = turn(q.left() + k, q.top() + k, 180.0).chain(turn(q.right() - k, q.top() + k, 270.0)).chain(turn(q.right() - k, q.bottom() - k, 0.0)).collect();
            // unten eine Aussparung für die Nase
            v.extend(bezier_points([pos2(m + n, q.bottom()), pos2(m + n * 0.4, q.bottom()), pos2(m + n * 0.5, q.bottom() - dip), pos2(m, q.bottom() - dip)], 8));
            v.extend(bezier_points([pos2(m, q.bottom() - dip), pos2(m - n * 0.5, q.bottom() - dip), pos2(m - n * 0.4, q.bottom()), pos2(m - n, q.bottom())], 8).into_iter().skip(1));
            v.extend(turn(q.left() + k, q.bottom() - k, 90.0));
            v
        };
        pen.fill_shape(&frame(17.0 * z, 14.0 * z).iter().map(|q| *q + vec2(0.0, 4.0 * z)).collect::<Vec<_>>(), Color32::from_black_alpha(34));
        pen.fill_shape(&frame(16.0 * z, 13.0 * z), navy);
        pen.fill_shape(&frame(11.0 * z, 11.0 * z), h(0xffffff));
        pen.fill_shape(&frame(7.0 * z, 9.0 * z), mix(f, h(0x7fc0e6), 0.6));
        pen.rect(r.expand2(vec2(3.0, 1.0) * z), (r.height() * 0.36).min(26.0 * z), f, None);
        // Lichtstreifen oben links
        let a = r.left_top() + vec2(22.0, 0.5) * z;
        pen.polyline(&[a, a + vec2(40.0 * z, 0.0)], 3.0 * z, Color32::WHITE, false);
        pen.polyline(&[a + vec2(48.0 * z, 0.0), a + vec2(56.0 * z, 0.0)], 3.0 * z, Color32::WHITE, false);
        p.stroke(pen);
    }

    /// Stadion von oben: rote Bahnen um den Rasen, Startlinien rechts oben.
    fn stadium(&self, pen: &mut dyn Pen, p: &Plate) {
        let (z, r) = (self.z, p.r);
        let f = p.fill.unwrap_or(self.theme.background);
        let track = h(0xd2573f);
        let oval = |pen: &mut dyn Pen, g: f32, c: Color32, line: Option<(f32, Color32)>| {
            let q = r.expand(g);
            pen.rect(q, q.height() / 2.0, c, line);
        };
        oval(pen, 38.0 * z, Color32::from_black_alpha(18), None);
        oval(pen, 36.0 * z, mix(track, Color32::BLACK, 0.12), None);
        oval(pen, 34.0 * z, track, None);
        for n in 0..4 {
            oval(pen, (10.0 + 8.0 * n as f32) * z, Color32::TRANSPARENT, Some((1.3 * z, h(0xfff1e8))));
        }
        oval(pen, 3.0 * z, h(0xfff1e8), None);
        oval(pen, 1.0 * z, mix(f, h(0x7fb45a), 0.5), None);
        oval(pen, -3.0 * z, f, None);
        // Ziellinie als Schachbrett
        let x = r.right() - r.height() * 0.5 - 6.0 * z;
        for a in 0..8 {
            for b in 0..2 {
                let q = pos2(x + b as f32 * 4.0 * z, r.bottom() + (3.0 + 3.9 * a as f32) * z);
                pen.rect(Rect::from_min_size(q, vec2(4.0, 3.9) * z), 0.0, if (a + b) % 2 == 0 { Color32::WHITE } else { h(0x2b2523) }, None);
            }
        }
        // gestaffelte Starts mit Bahnnummern
        for n in 0..4 {
            let x = r.left() + r.height() * 0.5 + (4.0 + 15.0 * n as f32) * z;
            let y = r.top() - (3.0 + 8.0 * n as f32) * z;
            pen.polyline(&[pos2(x, y), pos2(x, y - 7.0 * z)], 2.0 * z, Color32::WHITE, false);
        }
        p.stroke(pen);
    }
}
