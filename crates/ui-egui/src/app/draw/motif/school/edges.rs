//! Linien der Schul-Designs; Stärke und Farbe kommen immer aus dem Design oder der Wahl der Person.

use super::super::food::things::chalk;
use super::*;

impl Scene<'_> {
    pub(in super::super) fn school_edge(&self, pen: &mut dyn Pen, o: School, pts: &[Pos2], w: f32, col: Color32, small: bool) {
        let Some(&b) = pts.last() else { return };
        let z = self.z;
        if small {
            return self.school_twig(pen, o, pts, w, col, b);
        }
        let at = along(pts, 6.0 * z);
        let mid = at.get(at.len() / 2).copied();
        match o {
            School::Planner => {
                pen.polyline(pts, w, col, false);
                // Kästchen mit Haken in der Mitte
                if let Some((q, _)) = mid {
                    let i = &mut Ink { pen, c: q, r: 7.0 * z };
                    i.pen.rect(Rect::from_center_size(q, vec2(13.0, 13.0) * z), 3.0 * z, Color32::WHITE, Some((1.8 * z, col)));
                    i.line(h(0x3aa66a), 0.32, &[(-0.5, 0.0), (-0.1, 0.45), (0.6, -0.5)]);
                }
            }
            School::Register => {
                // Leder mit Naht
                pen.polyline(pts, w * 1.5, mix(col, Color32::BLACK, 0.25), false);
                pen.polyline(pts, w * 1.2, col, false);
                dashed_polyline(pen, pts, w * 0.3, mix(col, Color32::WHITE, 0.7), Some((5.0 * z, 3.4 * z)));
            }
            School::Marking => {
                // schnelle Schlangenlinie, wie unter einem Fehler
                pen.polyline(&wave(pts, 3.0 * z, 17.0 * z, 0.0), w, col, false);
            }
            School::Blackboard => chalk(pen, pts, w, col, z, (b.y / z.max(0.01)) as i32 as u32),
            School::StaffRoom => {
                pen.polyline(pts, w, col, false);
                // Teppichleiste: feine Gegenlinie
                pen.polyline(pts, w * 0.3, mix(col, Color32::WHITE, 0.6), false);
            }
            School::Subjects => {
                pen.polyline(pts, w * 1.25, col, false);
                pen.polyline(pts, w * 0.35, mix(col, Color32::WHITE, 0.5), false);
                if let Some((q, d)) = mid {
                    pencil(pen, q, d, z, mix(col, h(0xffb52e), 0.75));
                }
            }
            School::Learning => {
                // Gedanken laufen als Funken über die Linie
                pen.polyline(pts, w, col, false);
                for (n, (q, _)) in at.iter().enumerate().filter(|(k, _)| k % 5 == 3) {
                    if n % 2 == 0 {
                        pen.circle(*q, 4.2 * z, self.theme.background, Some((1.6 * z, col)));
                    } else {
                        sparkle(pen, *q, 7.5 * z, mix(col, h(0xffc21f), 0.8));
                    }
                }
            }
            School::Notebook => {
                // Tinte: an- und abschwellend
                let u = along(&wave(pts, 1.6 * z, 60.0 * z, 0.0), 3.0 * z);
                for (k, s) in u.windows(2).enumerate() {
                    pen.polyline(&[s[0].0, s[1].0], w * (0.85 + 0.35 * (k as f32 * 0.21).sin()), col, false);
                }
            }
            School::Maths => {
                // Maßband mit Teilstrichen
                pen.polyline(pts, w * 2.3, mix(col, Color32::BLACK, 0.12), false);
                pen.polyline(pts, w * 2.0, mix(col, Color32::WHITE, 0.55), false);
                for (n, (q, d)) in at.iter().enumerate().skip(1) {
                    let len = if n % 5 == 0 { 1.5 } else { 0.8 };
                    let s = normal(*d) * w;
                    pen.polyline(&[*q - s, *q - s * (1.0 - len)], 1.1 * z, mix(col, Color32::BLACK, 0.4), false);
                }
            }
            School::Science => {
                // Glasrohr, darin Blasen
                pen.polyline(pts, w * 2.0, mix(col, Color32::WHITE, 0.35), false);
                pen.polyline(pts, w * 1.55, mix(col, Color32::WHITE, 0.85), false);
                pen.polyline(pts, w * 0.9, col, false);
                for (n, (q, d)) in at.iter().enumerate().filter(|(k, _)| k % 3 == 1) {
                    pen.circle(*q + normal(*d) * w * if n % 2 == 0 { 0.16 } else { -0.16 }, w * 0.24, Color32::WHITE, None);
                }
            }
            School::FirstDay => {
                // Wachsmalstift: drei lockere Striche
                for (k, t) in [(0.0, 0.5), (2.1, 0.32), (4.0, 0.0)] {
                    pen.polyline(&wave(pts, 1.8 * z, (38.0 + 9.0 * k) * z, k), w * 0.55, mix(col, Color32::WHITE, t), false);
                }
            }
        }
    }

    fn school_twig(&self, pen: &mut dyn Pen, o: School, pts: &[Pos2], w: f32, col: Color32, b: Pos2) {
        let z = self.z;
        match o {
            School::Marking => pen.polyline(&wave(pts, 1.4 * z, 12.0 * z, 0.0), w * 0.9, col, false),
            School::Blackboard => pen.polyline(pts, w, col.gamma_multiply(0.85), false),
            School::Register => dashed_polyline(pen, pts, w, col, Some((6.0 * z, 3.0 * z))),
            _ => pen.polyline(pts, w * 0.9, col, false),
        }
        // Farbe wechselt mit der Höhe, damit eine Reihe nicht eintönig wird
        let k = (b.y / z * 0.05).rem_euclid(6.0) as usize % 6 + 1;
        let i = &mut Ink { pen, c: b, r: z };
        match o {
            School::Planner => i.bar(self.hue(k), (-3.6, -3.6), (3.6, 3.6), 1.2),
            School::Marking => i.line(col, 1.7, &[(-3.4, 0.2), (-1.0, 3.0), (4.0, -3.6)]),
            School::Blackboard => i.star(self.hue(k), 0.0, 0.0, 4.8, 5, 0.45),
            School::Learning => sparkle(i.pen, b, 5.6 * z, mix(col, h(0xffb81f), 0.8)),
            School::Subjects => pencil(i.pen, b, vec2(1.0, 0.0), z * 0.42, self.hue(k)),
            School::Notebook => i.dot(col, 0.0, 0.0, 2.8),
            School::Maths => {
                i.line(col, 1.6, &[(-3.6, 0.0), (3.6, 0.0)]);
                if k % 2 == 0 {
                    i.line(col, 1.6, &[(0.0, -3.6), (0.0, 3.6)]);
                }
            }
            School::Science => {
                i.dot(self.hue(k), 0.0, 0.0, 3.8);
                i.dot(Color32::WHITE, -1.2, -1.2, 1.1);
            }
            School::Register => i.poly(col, &[(0.0, -4.2), (4.2, 0.0), (0.0, 4.2), (-4.2, 0.0)]),
            School::StaffRoom | School::FirstDay => i.dot(self.hue(k), 0.0, 0.0, 3.8),
        }
    }
}

/// Bleistift um `c`, die Spitze zeigt nach `d`.
pub(super) fn pencil(pen: &mut dyn Pen, c: Pos2, d: egui::Vec2, s: f32, col: Color32) {
    let v = |a: f32, b: f32, w: f32| [(a, -w), (b, -w), (b, w), (a, w)];
    pen.polygon(&put(c, d, s, &v(-14.0, -10.0, 4.6)), h(0xf08a9a));
    pen.polygon(&put(c, d, s, &v(-10.0, -7.0, 4.6)), h(0xc4ced6));
    pen.polygon(&put(c, d, s, &v(-7.0, 7.0, 4.6)), col);
    pen.polygon(&put(c, d, s, &[(-7.0, -1.4), (7.0, -1.4), (7.0, 1.4), (-7.0, 1.4)]), mix(col, Color32::WHITE, 0.4));
    pen.polygon(&put(c, d, s, &[(7.0, -4.6), (15.0, 0.0), (7.0, 4.6)]), h(0xf3d9b0));
    pen.polygon(&put(c, d, s, &[(12.0, -1.7), (15.0, 0.0), (12.0, 1.7)]), h(0x3a3a3a));
}
