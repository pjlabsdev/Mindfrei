//! Linien der eigenen Designs.

use super::*;

/// Abgeschrägter Winkel wie im Liniennetzplan: gerade, 45°, gerade.
fn chamfer(a: Pos2, b: Pos2, vertical: bool) -> Vec<Pos2> {
    let (p, q) = if vertical { (pos2(a.y, a.x), pos2(b.y, b.x)) } else { (a, b) };
    let (dx, dy) = (q.x - p.x, q.y - p.y);
    let k = (dx.abs() * 0.34).min(dy.abs() / 2.0);
    let (sx, sy) = (dx.signum(), dy.signum());
    let mx = p.x + dx * 0.5;
    let pts = [p, pos2(mx - k * sx, p.y), pos2(mx, p.y + k * sy), pos2(mx, q.y - k * sy), pos2(mx + k * sx, q.y), q];
    pts.iter().map(|v| if vertical { pos2(v.y, v.x) } else { *v }).collect()
}

/// Rechter Winkel über die Mitte.
fn elbow(a: Pos2, b: Pos2, vertical: bool) -> Vec<Pos2> {
    let m = a.lerp(b, 0.5);
    if vertical { vec![a, pos2(a.x, m.y), pos2(b.x, m.y), b] } else { vec![a, pos2(m.x, a.y), pos2(m.x, b.y), b] }
}

/// Linienzug, am Ende um `cut` gekürzt.
fn trim_end(pts: &[Pos2], cut: f32) -> Vec<Pos2> {
    let mut v = pts.to_vec();
    let mut left = cut;
    while let [.., p, q] = v.as_slice() {
        let (p, q) = (*p, *q);
        let len = p.distance(q);
        v.pop();
        if len > left {
            v.push(q + (p - q) * (left / len));
            break;
        }
        left -= len;
    }
    v
}

impl Scene<'_> {
    /// Weg einer Linie nach der Bildidee; gebogene und umgeleitete Äste behalten ihre Kurve.
    pub(in super::super) fn motif_points(&self, m: Motif, a: Pos2, b: Pos2, path: &[[Pos2; 4]], vertical: bool, detour: bool) -> Vec<Pos2> {
        if !detour {
            match m {
                Motif::Metro | Motif::Circuit => return chamfer(a, b, vertical),
                Motif::Drafting | Motif::Pixel | Motif::Glass => return elbow(a, b, vertical),
                Motif::Office(o) if office::angular(o) => return elbow(a, b, vertical),
                Motif::Plan(o) if plan::corner(o).is_some() => return elbow(a, b, vertical),
                Motif::Stars | Motif::Folded => return vec![a, b],
                Motif::Pinboard => {
                    // Schnur hängt durch
                    let sag = vec2(0.0, (a.distance(b) * 0.2).min(26.0 * self.z));
                    return bezier_points([a, a.lerp(b, 0.3) + sag, a.lerp(b, 0.7) + sag, b], 18);
                }
                _ => {}
            }
        }
        path.iter().enumerate().flat_map(|(k, c)| bezier_points(*c, 22).into_iter().skip(usize::from(k > 0))).collect()
    }

    /// Linie zu einem Punkt der Ebene `depth`; `w` ist schon auf den Zoom umgerechnet.
    pub(in super::super) fn motif_edge(&self, pen: &mut dyn Pen, m: Motif, pts: &[Pos2], w: f32, col: Color32, depth: usize) {
        let (Some(&a), Some(&b)) = (pts.first(), pts.last()) else { return };
        if col.a() == 0 || a.distance(b) < 0.5 {
            return;
        }
        let z = self.z;
        let bg = self.theme.background;
        let small = depth >= 2;
        // Zeichen am Linienende (Haltestelle, Stern, Lötauge …) stehen mit Abstand vor dem Text
        let mark = match m {
            Motif::Metro => w * 0.95,
            Motif::Stars => w * 3.0,
            Motif::Circuit | Motif::DeepSea | Motif::Contours => w * 1.6,
            Motif::Office(o) => office::mark(o, w),
            Motif::Plan(o) => plan::mark(o, z),
            Motif::Food(o) => food::mark(o, z),
            Motif::Animals(o) => animals::mark(o, z),
            Motif::Snack(o) => snacks::mark(o, z),
            Motif::Season(o) => seasons::mark(o, z),
            Motif::Idea(o) => ideas::mark(o, z),
            Motif::World(o) => worlds::mark(o, z),
            Motif::School(_) => 4.6 * z,
            _ => 0.0,
        };
        let cut;
        let (pts, b) = if small && mark > 0.0 {
            cut = trim_end(pts, (mark + 3.0 * z).min(a.distance(b) * 0.5));
            (cut.as_slice(), cut.last().copied().unwrap_or(b))
        } else {
            (pts, b)
        };
        match m {
            Motif::Metro => {
                pen.polyline(&round_corners(pts, 5.0 * z), w, col, false);
                if small {
                    // Haltestelle vor dem Namen
                    pen.circle(b, w * 0.95, Color32::WHITE, Some((w * 0.55, self.theme.text)));
                }
            }
            Motif::Stars => {
                for (p, _) in along(pts, 7.0 * z).iter().skip(1) {
                    pen.circle(*p, w * 0.62, col.gamma_multiply(0.75), None);
                }
                if small {
                    pen.circle(b, w * 3.6, col.gamma_multiply(0.18), None);
                    sparkle(pen, b, w * 5.0, mix(col, Color32::WHITE, 0.4));
                }
            }
            Motif::Drafting => {
                // Strichpunktlinie mit Maßpfeil
                let at = along(pts, 4.0 * z);
                for (k, v) in at.windows(2).enumerate() {
                    if !matches!(k % 8, 5 | 7) {
                        pen.polyline(&[v[0].0, v[1].0], w, col, false);
                    }
                }
                let back = pts.iter().rev().find(|p| p.distance(b) > 1.0).copied().unwrap_or(a);
                arrow_head(pen, back, b, 8.0 * z, col);
                pen.circle(a, w * 1.3, col, None);
            }
            Motif::Circuit => {
                pen.polyline(pts, w * 1.9, bg, false);
                pen.polyline(pts, w, col, false);
                if small {
                    pen.circle(b, w * 1.6, bg, Some((w, col)));
                } else {
                    for p in [a, b] {
                        pen.circle(p, w * 1.2, col, None);
                    }
                }
            }
            Motif::Herbarium => {
                let at = along(pts, 6.0 * z);
                ribbon(pen, &at, w * if small { 1.0 } else { 1.7 }, w * 0.6, col);
                let every = if small { 3 } else { 2 };
                for (k, (p, d)) in at.iter().enumerate().skip(2) {
                    if k % every != 0 || k + 2 > at.len() {
                        continue;
                    }
                    let side = if (k / every) % 2 == 0 { 1.0 } else { -1.0 };
                    let l = (if small { 7.0 } else { 12.0 }) * z;
                    leaf(pen, *p, *p + (*d * 0.75 + normal(*d) * side) * l, l * 0.3, mix(col, self.theme.branches[0], 0.35));
                }
            }
            Motif::Riso => {
                // zweite Farbe versetzt gedruckt
                let off = vec2(1.6, 1.9) * z;
                let shade: Vec<Pos2> = pts.iter().map(|p| *p + off).collect();
                pen.polyline(&shade, w, Color32::from_rgb(0x2a, 0x3a, 0x8c).gamma_multiply(0.8), false);
                pen.polyline(pts, w, col, false);
            }
            Motif::Kintsugi => {
                let at = along(pts, 9.0 * z);
                let n = at.len();
                let amp = 2.3 * z;
                // aus der Weglänge gewürfelt: beim Verschieben bleibt der Sprung derselbe
                let h = Seed((a.distance(b) / z * 8.0) as u32);
                let vein: Vec<Pos2> = at.iter().enumerate().map(|(k, (p, d))| if k == 0 || k + 1 == n { *p } else { *p + normal(*d) * (h.f(k as u32) - 0.5) * 2.0 * amp }).collect();
                pen.polyline(&vein, w * 2.3, col.gamma_multiply(0.16), false);
                pen.polyline(&vein, w, col, false);
                pen.polyline(&vein, w * 0.3, mix(col, Color32::WHITE, 0.65), false);
                for (k, (p, d)) in at.iter().enumerate().skip(2).step_by(4).filter(|(k, _)| k + 2 < n) {
                    let side = if h.f(k as u32 + 90) < 0.5 { 1.0 } else { -1.0 };
                    let q = *p + (*d * 0.8 + normal(*d) * side) * 7.0 * z;
                    pen.polyline(&[vein[k], vein[k].lerp(q, 0.5) + *d * 1.5 * z, q], w * 0.45, col.gamma_multiply(0.85), false);
                }
            }
            Motif::Folded => {
                // Papierstreifen: läuft spitz zu, eine Hälfte liegt im Schatten
                let d = (b - a).normalized();
                let n = normal(d) * w * if small { 0.6 } else { 0.9 };
                let light = if n.y < 0.0 { 1.0 } else { -1.0 };
                pen.polygon(&[a + n * light, b + n * light * 0.25, b, a], mix(col, Color32::WHITE, 0.24));
                pen.polygon(&[a, b, b - n * light * 0.25, a - n * light], mix(col, Color32::BLACK, 0.2));
            }
            Motif::Neon => glow(pen, pts, w, col),
            Motif::Contours => {
                // Wanderweg
                pen.polyline(pts, w * 1.9, bg.gamma_multiply(0.85), false);
                dashed_polyline(pen, pts, w, col, Some((8.0 * z, 5.5 * z)));
                if small {
                    pen.circle(b, w * 1.5, Color32::WHITE, Some((w * 0.7, col)));
                }
            }
            Motif::Stitched => stitches(pen, pts, w, col, z),
            Motif::Glass => {
                let lead = Color32::from_rgb(0x1d, 0x2b, 0x3a);
                pen.polyline(pts, w + 3.4 * z.sqrt(), lead, false);
                pen.polyline(pts, w * 0.8, col, false);
                pen.polyline(&pts.iter().map(|p| *p - vec2(0.0, w * 0.16)).collect::<Vec<_>>(), w * 0.2, mix(col, Color32::WHITE, 0.5), false);
            }
            Motif::DeepSea => {
                let at = along(pts, 4.0 * z);
                let n = at.len().max(2) as f32;
                let wave: Vec<(Pos2, egui::Vec2)> = at
                    .iter()
                    .enumerate()
                    .map(|(k, (p, d))| {
                        let t = k as f32 / (n - 1.0);
                        // an den Enden ruhig, dazwischen wie Tang in der Strömung
                        let amp = (t * std::f32::consts::PI).sin() * if small { 1.8 } else { 3.6 } * z;
                        (*p + normal(*d) * (k as f32 * 0.55).sin() * amp, *d)
                    })
                    .collect();
                ribbon(pen, &wave, w * 1.5, w * 0.55, col);
                if small {
                    pen.circle(b, w * 1.5, mix(bg, Color32::BLACK, 0.3), Some((w * 0.6, col)));
                }
            }
            Motif::Pinboard => {
                let shade: Vec<Pos2> = pts.iter().map(|p| *p + vec2(1.5, 3.0) * z).collect();
                pen.polyline(&shade, w, Color32::from_black_alpha(48), false);
                pen.polyline(pts, w, col, false);
                pen.polyline(pts, w * 0.35, mix(col, Color32::WHITE, 0.35), false);
            }
            Motif::Office(o) => self.office_edge(pen, o, pts, w, col, small),
            Motif::Plan(o) => self.plan_edge(pen, o, pts, w, col, small),
            Motif::Food(o) => self.food_edge(pen, o, pts, w, col, small),
            Motif::Animals(o) => self.animal_edge(pen, o, pts, w, col, small),
            Motif::Snack(o) => self.snack_edge(pen, o, pts, w, col, small),
            Motif::Season(o) => self.season_edge(pen, o, pts, w, col, small),
            Motif::Idea(o) => self.idea_edge(pen, o, pts, w, col, small),
            Motif::World(o) => self.world_edge(pen, o, pts, w, col, small),
            Motif::School(o) => self.school_edge(pen, o, pts, w, col, small),
            Motif::Pixel => {
                let s = w.max(1.5);
                for (p, _) in along(pts, s * 1.9) {
                    pen.rect(Rect::from_center_size(p, vec2(s, s)), 0.0, col, None);
                }
            }
        }
    }
}

/// Leuchtröhre: weicher Schein, Farbe, heller Kern.
pub(super) fn glow(pen: &mut dyn Pen, pts: &[Pos2], w: f32, c: Color32) {
    for (k, a) in [(5.2, 0.07), (3.4, 0.12), (2.1, 0.24)] {
        pen.polyline(pts, w * k, c.gamma_multiply(a), false);
    }
    pen.polyline(pts, w, c, false);
    pen.polyline(pts, w * 0.36, mix(c, Color32::WHITE, 0.78), false);
}

/// Garn: einzelne Stiche mit Schatten und Glanz.
pub(super) fn stitches(pen: &mut dyn Pen, pts: &[Pos2], w: f32, c: Color32, z: f32) {
    let at = along(pts, 5.2 * z);
    for v in at.chunks(2) {
        let [p, q] = v else { continue };
        let q0 = p.0.lerp(q.0, 1.15);
        let d = vec2(0.0, w * 0.35);
        pen.polyline(&[p.0 + d, q0 + d], w, Color32::from_black_alpha(50), false);
        pen.polyline(&[p.0, q0], w, c, false);
        pen.polyline(&[p.0.lerp(q0, 0.2) - d * 0.6, p.0.lerp(q0, 0.8) - d * 0.6], w * 0.28, mix(c, Color32::WHITE, 0.5), false);
    }
}
