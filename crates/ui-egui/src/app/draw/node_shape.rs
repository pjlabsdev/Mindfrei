//! Form und Füllung eines Themas: Fläche, Umriss, Verlauf und Muster.

use super::*;

impl Scene<'_> {
    /// Eigene Füllfarbe eines Themas. Ein Verlauf ohne Farbe nimmt die des Asts, wenn das Thema
    /// sonst keine Füllung hätte, sonst wäre er auf dem Papier nicht zu sehen.
    pub(super) fn own_fill(&self, p: &Placed) -> Option<Color32> {
        let n = &self.map.nodes[p.id];
        if crate::theme::is_no_color(n.background.as_deref()) {
            return None;
        }
        let gradient = || crate::more::kv_get(&crate::more::kv(n.prop(crate::model::P_FILL)), "gradient").is_some_and(|g| g != "none");
        n.background.as_deref().and_then(parse_hex).or_else(|| (self.unfilled(p) && gradient()).then(|| branch_color(self.map, self.theme, p.id)))
    }

    /// Weder eigene Form noch Design noch Ebene geben dem Thema eine Füllung.
    pub(super) fn unfilled(&self, p: &Placed) -> bool {
        node_shape(self.map, &self.map.nodes[p.id], p.depth).is_none() && design_of(self.map).map_or(p.depth >= 2, |(x, _)| x.level(p.depth, p.dir == Dir::Free).fill.is_none())
    }

    /// Fläche und Umriss nach eigener Form, Design oder Ebene; liefert die Textfarbe dazu.
    pub(super) fn node_shape(&self, pen: &mut dyn Pen, p: &Placed, r: Rect) -> Color32 {
        let map = self.map;
        let t = self.theme;
        let z = self.z;
        let n = &map.nodes[p.id];
        let col = branch_color(map, t, p.id);
        let d = p.depth;
        let shape = map.style.shape;
        let free = p.dir == Dir::Free;
        // „Keine Farbe“: keine Füllung, nur der Umriss bleibt sichtbar
        let no_fill = crate::theme::is_no_color(n.background.as_deref());
        let bg = self.own_fill(p);
        let plain_text = if n.link.is_some() { t.link } else { t.text };
        let own_shape = node_shape(map, n, d);
        let outline = own_shape.and_then(|k| shape_outline(k, r));
        let own = own_shape.map(|k| {
            // eigene Form: Füllung wie Hauptthemen (bzw. Hintergrundfarbe), Rand in Astfarbe
            let fill = if no_fill || (d == 1 && bg.is_none() && branch_uncolored(map, p.id)) { Color32::TRANSPARENT } else { bg.unwrap_or(if d <= 1 || free { col } else { mix(t.background, col, if t.dark { 0.22 } else { 0.12 }) }) };
            let lw = 1.6 * z.sqrt();
            // ohne Kasten: nur eine selbst gewählte Farbe liegt hinter dem Text
            let bare = matches!(k, "underline" | "plain");
            if let Some(b) = bg.filter(|_| bare) {
                pen.rect(r, 4.0 * z, b, None);
            }
            match (&outline, k) {
                (Some(pts), k) => {
                    if convex(k) {
                        pen.polygon(pts, fill);
                    } else if fill.a() > 0 {
                        pen.fill_shape(pts, fill);
                    }
                    let mut ring = pts.clone();
                    ring.push(pts[0]);
                    pen.polyline(&ring, lw, col, false);
                    if k == "cylinder" {
                        pen.polyline(&cylinder_rim(r), lw, col, false);
                    }
                }
                (None, "underline") => pen.polyline(&[r.left_bottom(), r.right_bottom()], 2.0 * z.sqrt(), col, false),
                (None, "plain") => {}
                (None, "capsule") => pen.rect(r, capsule_radius(r, d, z), fill, Some((lw, col))),
                (None, "rect") => pen.rect(r, 1.5 * z, fill, Some((lw, col))),
                (None, "sticky") => {
                    pen.rect(r, 2.0 * z, fill, None);
                    let f = 14.0 * z;
                    pen.polygon(&[r.right_bottom() - vec2(f, 0.0), r.right_bottom() - vec2(0.0, f), r.right_bottom() - vec2(f, f)], mix(fill, Color32::BLACK, 0.18));
                }
                _ => pen.rect(r, 7.0 * z, fill, Some((lw, col))),
            }
            if fill.a() == 0 || (bare && bg.is_none()) { plain_text } else { on(fill) }
        });
        if let Some(c) = own {
            c
        } else if let Some(c) = self.design_node(pen, p, r, bg, no_fill) {
            c
        } else if d == 0 {
            let radius = capsule_radius(r, 0, z);
            if no_fill {
                pen.rect(r, radius, Color32::TRANSPARENT, Some((2.0 * z.sqrt(), t.root_fill)));
                plain_text
            } else {
                let fill = bg.unwrap_or(t.root_fill);
                pen.rect(r, radius, fill, None);
                if bg.is_some() { on(fill) } else { t.root_text }
            }
        } else if d == 1 || free {
            if no_fill || (bg.is_none() && branch_uncolored(map, p.id)) {
                pen.rect(r, 9.0 * z, Color32::TRANSPARENT, Some((1.6 * z.sqrt(), col)));
                plain_text
            } else {
                let fill = bg.unwrap_or(col);
                pen.rect(r, 9.0 * z, fill, None);
                if bg.is_none() {
                    pen.polyline(&[r.left_bottom() + vec2(6.0 * z, 1.5 * z), r.right_bottom() + vec2(-6.0 * z, 1.5 * z)], 2.0 * z, col.gamma_multiply(0.45), false);
                }
                on(fill)
            }
        } else {
            let tint = mix(t.background, col, if t.dark { 0.22 } else { 0.12 });
            let fill = if no_fill || (d == 1 && bg.is_none() && branch_uncolored(map, p.id)) { Color32::TRANSPARENT } else { bg.unwrap_or(tint) };
            let lw = (if d == 2 { 2.0 } else { 1.4 }) * z.sqrt();
            match shape {
                Shape::Underline => {
                    if let Some(b) = bg {
                        pen.rect(r, 4.0 * z, b, None);
                    }
                    pen.polyline(&[r.left_bottom(), r.right_bottom()], (if d == 2 { 2.2 } else { 1.4 }) * z.sqrt(), col, false);
                }
                Shape::Rounded => pen.rect(r, 7.0 * z, fill, Some((lw, col))),
                Shape::Rect => pen.rect(r, 1.5 * z, fill, Some((lw, col))),
                Shape::Capsule => pen.rect(r, capsule_radius(r, d, z), fill, Some((lw, col))),
                Shape::Plain => {
                    if let Some(b) = bg {
                        pen.rect(r, 4.0 * z, b, None);
                    }
                }
            }
            if let Some(b) = bg {
                on(b)
            } else {
                plain_text
            }
        }
    }

    /// Eckenrundung und Vieleck, denen Schatten, Verlauf und eigener Rahmen eines Themas folgen.
    pub(super) fn node_outline(&self, p: &Placed, r: Rect) -> (f32, Option<Vec<Pos2>>) {
        let z = self.z;
        let round = r.height() / 2.0;
        if let Some(k) = node_shape(self.map, &self.map.nodes[p.id], p.depth) {
            let corner = match k {
                "capsule" => capsule_radius(r, p.depth, z),
                "rect" => 1.5 * z,
                "sticky" => 2.0 * z,
                _ => 7.0 * z,
            };
            return (corner, shape_outline(k, r));
        }
        let free = p.dir == Dir::Free;
        if let Some((d, _)) = design_of(self.map) {
            let lk = d.level(p.depth, free);
            return (level_radius(lk.shape, lk.round, r, p.depth, z), design_kind(lk.shape).and_then(|k| shape_outline(k, r)));
        }
        let corner = match (p.depth, self.map.style.shape) {
            (0, _) => capsule_radius(r, 0, z),
            (1, _) => 9.0 * z,
            _ if free => 9.0 * z,
            (_, Shape::Rounded) => 7.0 * z,
            (_, Shape::Rect) => 1.5 * z,
            (_, Shape::Capsule) => capsule_radius(r, p.depth, z),
            (_, Shape::Underline | Shape::Plain) => 4.0 * z,
        };
        (corner.min(round), None)
    }
}

/// Rundung einer Kapsel: bei einer oder zwei Zeilen ein Halbkreis, bei mehr nur so rund, dass die
/// Ecken des Texts innerhalb bleiben. Er beginnt um den Innenrand (a, b) neben der Ecke und liegt
/// bis zum Halbmesser a + b + √(2ab) im Bogen.
pub(super) fn capsule_radius(r: Rect, depth: usize, z: f32) -> f32 {
    let pad = padding(depth, Shape::Capsule);
    (r.height() / 2.0).min((pad.x + pad.y + (2.0 * pad.x * pad.y).sqrt()) * z)
}

/// Eckenrundung der Form `shape` einer Ebene in einer Designvorlage.
pub(super) fn level_radius(shape: u8, round: f32, r: Rect, depth: usize, z: f32) -> f32 {
    match shape {
        1 => (round * z).min(r.height() / 2.0),
        2 => 0.0,
        11 => capsule_radius(r, depth, z),
        24 => r.height() * 0.4,
        _ => 4.0 * z,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Die Ecke des Texts liegt im Bogen, auch bei sehr hohen Punkten; eine Zeile bleibt ein Halbkreis.
    #[test]
    fn long_text_stays_inside_a_capsule() {
        for depth in 0..3 {
            let pad = padding(depth, Shape::Capsule);
            for (high, z) in [(30.0, 1.0), (300.0, 1.0), (300.0, 2.0), (900.0, 0.5)] {
                let r = Rect::from_min_size(Pos2::ZERO, vec2(400.0, high * z));
                let k = capsule_radius(r, depth, z);
                if high < 40.0 {
                    assert_eq!(k, r.height() / 2.0);
                } else {
                    let corner = pos2(pad.x, pad.y) * z;
                    assert!((corner - pos2(k, k)).length() <= k + 0.01, "{depth} {high} {z}");
                }
            }
        }
    }
}
