//! Schrift- und Abstandsgrößen, Umrissformen und Dreiecke.

use super::*;

// ---------- Maße ----------

pub fn font_size(depth: usize) -> f32 {
    crate::model::base_font_size(depth)
}

pub fn padding(depth: usize, shape: Shape) -> egui::Vec2 {
    match depth {
        0 => vec2(24.0, 13.0),
        1 => vec2(16.0, 9.0),
        _ if matches!(shape, Shape::Underline | Shape::Plain) => vec2(6.0, 4.0),
        _ if shape == Shape::Capsule => vec2(14.0, 6.0),
        _ => vec2(10.0, 6.0),
    }
}

/// Innenrand nach der Form einer Designvorlage.
pub(super) fn design_padding(shape: u8, depth: usize) -> egui::Vec2 {
    let base = match depth {
        0 => vec2(24.0, 13.0),
        1 => vec2(16.0, 9.0),
        _ => vec2(10.0, 6.0),
    };
    match shape {
        5 | 6 => vec2(6.0, if depth == 0 { 8.0 } else { 4.0 }),
        11 => vec2(base.x + 4.0, base.y),
        3 | 4 | 13 => vec2(base.x * 1.5, base.y * 1.5),
        7..=10 => vec2(base.x * 1.6, base.y * 1.2),
        _ => base,
    }
}

pub const WRAP: [f32; 3] = [260.0, 230.0, 300.0];

/// Umbruchbreite eines Punkts: eigene Textbreite oder die der Ebene.
pub fn wrap_width(map: &Map, id: NodeId, depth: usize) -> f32 {
    map.nodes[id].prop_f32(crate::model::P_WIDTH).map_or(WRAP[depth.min(2)], |w| (w - 2.0 * node_pad(map, id, depth).x).max(16.0))
}

/// Innenrand eines Punkts: eigener Wert oder der von Ebene und Form.
pub fn node_pad(map: &Map, id: NodeId, depth: usize) -> egui::Vec2 {
    match map.nodes[id].prop_f32(crate::model::P_PADDING) {
        Some(p) => vec2(p, (p * 0.6).max(2.0)),
        None => match design_of(map) {
            Some((d, _)) => design_padding(d.level(depth, map.nodes[id].free.is_some()).shape, depth),
            None => padding(depth, map.style.shape),
        },
    }
}

/// Strichart „dashed“/„dotted“ einer Eigenschaft.
pub(super) fn dashed_prop(v: &[(String, String)]) -> bool {
    matches!(crate::more::kv_get(v, "dash"), Some("dashed" | "dotted"))
}

/// Umriss einer eigenen Form (geschlossen, im Uhrzeigersinn).
pub fn shape_outline(kind: &str, r: Rect) -> Option<Vec<Pos2>> {
    let c = r.center();
    let (hw, hh) = (r.width() / 2.0, r.height() / 2.0);
    Some(match kind {
        "ellipse" => (0..48).map(|k| {
            let a = k as f32 / 48.0 * std::f32::consts::TAU;
            pos2(c.x + hw * a.cos(), c.y + hh * a.sin())
        }).collect(),
        "diamond" => vec![pos2(c.x, r.top()), pos2(r.right(), c.y), pos2(c.x, r.bottom()), pos2(r.left(), c.y)],
        "hexagon" => {
            let k = (hh * 0.6).min(hw * 0.4);
            vec![pos2(r.left() + k, r.top()), pos2(r.right() - k, r.top()), pos2(r.right(), c.y), pos2(r.right() - k, r.bottom()), pos2(r.left() + k, r.bottom()), pos2(r.left(), c.y)]
        }
        "cloud" => (0..96).map(|k| {
            let a = k as f32 / 96.0 * std::f32::consts::TAU;
            // Bögen: der Radius schwankt zwölfmal um den Umfang
            let bump = 1.0 + 0.09 * (a * 12.0).sin().abs();
            pos2(c.x + hw * bump * a.cos() * 0.92, c.y + hh * bump * a.sin() * 0.92)
        }).collect(),
        "parallelogram" => {
            let k = (hh * 0.6).min(hw * 0.3);
            vec![pos2(r.left() + k, r.top()), pos2(r.right(), r.top()), pos2(r.right() - k, r.bottom()), pos2(r.left(), r.bottom())]
        }
        "octagon" => {
            let k = (hh * 0.55).min(hw * 0.3);
            vec![
                pos2(r.left() + k, r.top()),
                pos2(r.right() - k, r.top()),
                pos2(r.right(), r.top() + k),
                pos2(r.right(), r.bottom() - k),
                pos2(r.right() - k, r.bottom()),
                pos2(r.left() + k, r.bottom()),
                pos2(r.left(), r.bottom() - k),
                pos2(r.left(), r.top() + k),
            ]
        }
        "arrow" => {
            let k = hh.min(hw * 0.3);
            vec![r.left_top(), pos2(r.right() - k, r.top()), pos2(r.right(), c.y), pos2(r.right() - k, r.bottom()), r.left_bottom()]
        }
        "speech" => {
            // Sprechblase: Körper oben, Spitze unten links
            let tail = r.height() * 0.26;
            let body = Rect::from_min_max(r.min, pos2(r.right(), r.bottom() - tail));
            let rad = (body.height() * 0.3).min(10.0 * (r.height() / 40.0).max(0.5));
            let mut pts = Vec::with_capacity(48);
            let corners = [(body.right() - rad, body.top() + rad, -90.0f32), (body.right() - rad, body.bottom() - rad, 0.0), (body.left() + rad, body.bottom() - rad, 90.0), (body.left() + rad, body.top() + rad, 180.0)];
            for (i, (cx, cy, a0)) in corners.into_iter().enumerate() {
                if i == 2 {
                    // Unterkante: vor der linken unteren Ecke die Spitze einfügen
                    let x0 = body.left() + body.width() * 0.34;
                    pts.push(pos2(x0, body.bottom()));
                    pts.push(pos2(body.left() + body.width() * 0.12, r.bottom()));
                    pts.push(pos2(body.left() + body.width() * 0.2, body.bottom()));
                }
                for k in 0..=6 {
                    let a = (a0 + 90.0 * k as f32 / 6.0).to_radians();
                    pts.push(pos2(cx + rad * a.cos(), cy + rad * a.sin()));
                }
            }
            pts
        }
        "cylinder" => {
            let e = (r.height() * 0.16).min(hw * 0.5);
            let mut pts = Vec::with_capacity(52);
            // oberer Rand (hintere Hälfte der Ellipse), rechte Seite, Boden, linke Seite
            for k in 0..=24 {
                let a = std::f32::consts::PI + std::f32::consts::PI * k as f32 / 24.0;
                pts.push(pos2(c.x + hw * a.cos(), r.top() + e + e * a.sin()));
            }
            for k in 0..=24 {
                let a = std::f32::consts::PI * k as f32 / 24.0;
                pts.push(pos2(c.x + hw * a.cos(), r.bottom() - e + e * a.sin()));
            }
            pts
        }
        "wave" => {
            // Zettel mit welliger Unterkante
            let a = r.height() * 0.08;
            let mut pts = vec![r.left_top(), r.right_top()];
            for k in 0..=32 {
                let t = 1.0 - k as f32 / 32.0;
                pts.push(pos2(r.left() + r.width() * t, r.bottom() - a - a * (t * std::f32::consts::TAU).sin()));
            }
            pts
        }
        _ => return None,
    })
}

/// Linienzug mit abgerundeten Ecken (Radius höchstens die halbe Länge der anliegenden Stücke).
pub fn round_corners(pts: &[Pos2], radius: f32) -> Vec<Pos2> {
    if pts.len() < 3 {
        return pts.to_vec();
    }
    let mut out = vec![pts[0]];
    for k in 1..pts.len() - 1 {
        let (p, q, n) = (pts[k - 1], pts[k], pts[k + 1]);
        let rad = radius.min(p.distance(q) / 2.0).min(q.distance(n) / 2.0);
        if rad < 0.5 {
            out.push(q);
            continue;
        }
        let a = q + (p - q).normalized() * rad;
        let b = q + (n - q).normalized() * rad;
        for i in 0..=6 {
            let t = i as f32 / 6.0;
            // quadratische Bézierkurve mit der Ecke als Stützpunkt
            let u = 1.0 - t;
            out.push(pos2(u * u * a.x + 2.0 * u * t * q.x + t * t * b.x, u * u * a.y + 2.0 * u * t * q.y + t * t * b.y));
        }
    }
    out.push(pts[pts.len() - 1]);
    out
}

/// Rand der Deckfläche eines Zylinders (vordere Hälfte der oberen Ellipse).
pub fn cylinder_rim(r: Rect) -> Vec<Pos2> {
    let e = (r.height() * 0.16).min(r.width() * 0.25);
    (0..=24)
        .map(|k| {
            let a = std::f32::consts::PI * k as f32 / 24.0;
            pos2(r.center().x + r.width() / 2.0 * a.cos(), r.top() + e + e * a.sin())
        })
        .collect()
}

/// Innenfläche einer eigenen Form, in der Text, Bild und Symbole stehen.
pub fn shape_inner(kind: Option<&str>, r: Rect) -> Rect {
    match kind {
        Some("diamond") => Rect::from_center_size(r.center(), vec2(r.width() / 1.5, r.height() / 1.6)),
        Some("ellipse" | "cloud") => Rect::from_center_size(r.center(), vec2(r.width() / 1.2, r.height() / 1.3)),
        Some("hexagon") => Rect::from_center_size(r.center(), vec2((r.width() - r.height() * 0.8).max(8.0), r.height())),
        Some("parallelogram") => Rect::from_center_size(r.center(), vec2((r.width() - r.height() * 0.6).max(8.0), r.height())),
        Some("octagon") => Rect::from_center_size(r.center(), vec2(r.width() / 1.15, r.height() / 1.1)),
        Some("arrow") => Rect::from_min_size(r.min, vec2((r.width() - r.height() * 0.6).max(8.0), r.height())),
        Some("speech") => Rect::from_min_size(r.min, vec2(r.width(), r.height() / 1.35)),
        Some("cylinder") => Rect::from_min_max(pos2(r.left(), r.top() + r.height() * 0.29), r.max),
        Some("wave") => Rect::from_min_size(r.min, vec2(r.width(), r.height() / 1.25)),
        _ => r,
    }
}

/// Außenmaß einer eigenen Form um einen Inhalt der Größe `w` × `h`.
pub fn shape_outer(kind: Option<&str>, w: f32, h: f32) -> (f32, f32) {
    match kind {
        Some("diamond") => (w * 1.5, h * 1.6),
        Some("ellipse" | "cloud") => (w * 1.2, h * 1.3),
        Some("hexagon") => (w + h * 0.8, h),
        Some("parallelogram") => (w + h * 0.6, h),
        Some("octagon") => (w * 1.15, h * 1.1),
        Some("arrow") => (w + h * 0.6, h),
        Some("speech") => (w, h * 1.35),
        Some("cylinder") => (w, h / 0.71),
        Some("wave") => (w, h * 1.25),
        _ => (w, h),
    }
}

/// Rechter Winkel mit runden Ecken von `a` nach `b` (Knick bei 40 % des Wegs).
pub(super) fn round_elbow(a: Pos2, b: Pos2, vertical: bool, radius: f32) -> Vec<Pos2> {
    // in waagrechter Lage rechnen, senkrecht durch Tausch der Achsen
    let (a2, b2) = if vertical { (pos2(a.y, a.x), pos2(b.y, b.x)) } else { (a, b) };
    let mx = a2.x + (b2.x - a2.x) * 0.4;
    let dy = b2.y - a2.y;
    let k = radius.min(dy.abs() / 2.0).min((mx - a2.x).abs()).min((b2.x - mx).abs());
    let sx = (b2.x - a2.x).signum();
    let sy = dy.signum();
    let mut pts = vec![a2];
    if k > 0.5 {
        let arc = |c: Pos2, from: f32, to: f32, pts: &mut Vec<Pos2>| {
            for j in 0..=6 {
                let t = from + (to - from) * j as f32 / 6.0;
                pts.push(pos2(c.x + k * t.cos(), c.y + k * t.sin()));
            }
        };
        use std::f32::consts::FRAC_PI_2;
        // erste Ecke: waagrecht hinein, senkrecht hinaus
        let c1 = pos2(mx - sx * k, a2.y + sy * k);
        let (f1, t1) = (-sy * FRAC_PI_2, if sx > 0.0 { 0.0 } else { std::f32::consts::PI });
        arc(c1, f1, if sx > 0.0 { t1 } else { if sy > 0.0 { -std::f32::consts::PI } else { std::f32::consts::PI } }, &mut pts);
        // zweite Ecke: senkrecht hinein, waagrecht hinaus
        let c2 = pos2(mx + sx * k, b2.y - sy * k);
        let f2 = if sx > 0.0 { std::f32::consts::PI } else { 0.0 };
        let t2 = sy * FRAC_PI_2;
        let f2 = if sx > 0.0 && sy < 0.0 { -std::f32::consts::PI } else { f2 };
        arc(c2, f2, t2, &mut pts);
    } else {
        pts.push(pos2(mx, a2.y));
        pts.push(pos2(mx, b2.y));
    }
    pts.push(b2);
    if vertical {
        pts.iter().map(|q| pos2(q.y, q.x)).collect()
    } else {
        pts
    }
}

/// Umriss eines Rechtecks mit runden Ecken als geschlossener Linienzug.
pub fn rounded_ring(r: Rect, radius: f32) -> Vec<Pos2> {
    let k = radius.min(r.width() / 2.0).min(r.height() / 2.0).max(0.0);
    let mut pts = Vec::new();
    let corners = [(r.right() - k, r.top() + k, -90.0f32), (r.right() - k, r.bottom() - k, 0.0), (r.left() + k, r.bottom() - k, 90.0), (r.left() + k, r.top() + k, 180.0)];
    for (cx, cy, a0) in corners {
        for j in 0..=6 {
            let a = (a0 + 15.0 * j as f32).to_radians();
            pts.push(pos2(cx + k * a.cos(), cy + k * a.sin()));
        }
    }
    pts.push(pts[0]);
    pts
}

/// Ist der Umriss konvex (darf mit einem Polygon gefüllt werden)?
pub(super) fn convex(kind: &str) -> bool {
    !matches!(kind, "cloud" | "speech" | "wave")
}

/// Zerlegt ein einfaches Polygon in Dreiecke (Ohrenschneiden); liefert Indizes in `pts`.
pub fn triangulate(pts: &[Pos2]) -> Vec<[usize; 3]> {
    let n = pts.len();
    if n < 3 {
        return Vec::new();
    }
    let area: f32 = (0..n).map(|i| { let (a, b) = (pts[i], pts[(i + 1) % n]); a.x * b.y - b.x * a.y }).sum();
    let sign = if area >= 0.0 { 1.0 } else { -1.0 };
    let cross = |a: Pos2, b: Pos2, c: Pos2| ((b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x)) * sign;
    let mut idx: Vec<usize> = (0..n).collect();
    let mut out = Vec::with_capacity(n - 2);
    let mut guard = 0;
    while idx.len() > 3 && guard < n * n {
        guard += 1;
        let m = idx.len();
        let mut cut = None;
        for k in 0..m {
            let (ia, ib, ic) = (idx[(k + m - 1) % m], idx[k], idx[(k + 1) % m]);
            let (a, b, c) = (pts[ia], pts[ib], pts[ic]);
            if cross(a, b, c) <= 1e-6 {
                continue;
            }
            let ear = idx.iter().all(|&j| {
                if j == ia || j == ib || j == ic {
                    return true;
                }
                let p = pts[j];
                !(cross(a, b, p) > 0.0 && cross(b, c, p) > 0.0 && cross(c, a, p) > 0.0)
            });
            if ear {
                cut = Some(k);
                out.push([ia, ib, ic]);
                break;
            }
        }
        match cut {
            Some(k) => {
                idx.remove(k);
            }
            // entartet (z. B. doppelte Punkte): Rest als Fächer
            None => break,
        }
    }
    for k in 1..idx.len().saturating_sub(1) {
        out.push([idx[0], idx[k], idx[k + 1]]);
    }
    out
}

// ---------- Symbole ----------

/// Bildet Punkte des 16er-Rasters, um `deg` Grad im Uhrzeigersinn um die Mitte gedreht, auf `c` ab.
pub(super) fn rotator(c: Pos2, s: f32, deg: f32) -> impl Fn(f32, f32) -> Pos2 {
    let (sn, cs) = deg.to_radians().sin_cos();
    move |x: f32, y: f32| {
        let (dx, dy) = ((x - 8.0) * s / 16.0, (y - 8.0) * s / 16.0);
        pos2(c.x + dx * cs - dy * sn, c.y + dx * sn + dy * cs)
    }
}

/// Zacken eines fünfzackigen Sterns (außen, innen im Wechsel), Spitze oben.
pub(super) fn star_points(c: Pos2, r: f32) -> Vec<Pos2> {
    (0..10)
        .map(|k| {
            let a = -std::f32::consts::FRAC_PI_2 + std::f32::consts::TAU * k as f32 / 10.0;
            let rr = if k % 2 == 0 { r } else { r * 0.45 };
            pos2(c.x + rr * a.cos(), c.y + rr * a.sin() + r * 0.08)
        })
        .collect()
}

/// Konvexe Teilstücke eines Sterns: das innere Fünfeck und die fünf Zacken.
pub(super) fn star_pieces(c: Pos2, r: f32) -> Vec<Vec<Pos2>> {
    let p = star_points(c, r);
    let mut v = vec![(0..5).map(|k| p[2 * k + 1]).collect::<Vec<_>>()];
    for k in 0..5 {
        v.push(vec![p[(2 * k + 9) % 10], p[2 * k], p[2 * k + 1]]);
    }
    v
}

/// Schneidet ein konvexes Vieleck an der Senkrechten `x = xmax` ab (behält die linke Seite).
pub(super) fn clip_left(pts: &[Pos2], xmax: f32) -> Vec<Pos2> {
    let mut out = Vec::new();
    for i in 0..pts.len() {
        let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
        if a.x <= xmax {
            out.push(a);
        }
        if (a.x <= xmax) != (b.x <= xmax) {
            let t = (xmax - a.x) / (b.x - a.x);
            out.push(pos2(xmax, a.y + (b.y - a.y) * t));
        }
    }
    out
}

pub(super) const PRIO: [u32; 10] = [0xE5484D, 0xF2811D, 0xF2C230, 0x2BA471, 0x2F7DD1, 0x8E6BD8, 0x16A3A3, 0x8D6E4C, 0x6B7785, 0x2E3440];

/// Farben der Beteiligten (Person 1 bis 7).
pub(super) const AVATAR: [u32; 7] = [0xE5484D, 0x2F7DD1, 0x2BA471, 0xF2811D, 0x8E6BD8, 0x16A3A3, 0xD6477F];

pub(super) fn hex(v: u32) -> Color32 {
    Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

thread_local! {
    /// Lage der gezeichneten Symbole (Bildschirm) im letzten Bild der Arbeitsfläche, für Klicks
    pub(super) static ICON_HITS: std::cell::RefCell<Vec<(Rect, NodeId, String)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Welches Symbol liegt unter dem Zeiger (aus dem letzten Bild)?
pub fn icon_hit(pos: Pos2) -> Option<(NodeId, String)> {
    ICON_HITS.with(|h| h.borrow().iter().find(|(r, _, _)| r.contains(pos)).map(|(_, id, n)| (*id, n.clone())))
}
