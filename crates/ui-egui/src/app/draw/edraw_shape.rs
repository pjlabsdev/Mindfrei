//! Themenformen wie in EdrawMind: Umriss, Textfläche und Außenmaß aus ThemeShapeStyle.xml.

use egui::{pos2, Pos2, Rect};

/// Koordinate: (Bezug, Anteil). Bezug 1 = Breite, 2 = Höhe, 5 = kürzere Seite,
/// 6 = Breite minus Anteil der kürzeren Seite, 7 = Höhe minus Anteil der kürzeren Seite.
pub(super) type C = (u8, f32);

#[derive(Clone, Copy)]
pub(super) enum Op {
    M(C, C),
    L(C, C),
    /// Bézierkurve: zwei Stützpunkte, dann der Endpunkt
    C(C, C, C, C, C, C),
}

pub(super) struct Geo {
    pub id: u8,
    /// 0 = Ränder in Punkt, 1 = waagrecht als Anteil der Höhe, 2 = Kreis (gleiche Seiten), 3 = Ränder als Anteil
    pub mode: u8,
    /// Textfläche: links, oben, rechts, unten
    pub inset: [f32; 4],
    /// Seitenverhältnis der Vorlage (Breite / Höhe); schmaler wird die Form nicht
    pub ratio: f32,
    pub paths: &'static [&'static [Op]],
}

use super::edraw_geo::GEOS;

/// Eigene Formen von Mindfrei, die einer Form von EdrawMind entsprechen (Name, Nummer).
pub const KINDS: &[(&str, u8)] = &[
    ("ellipse", 2),
    ("circle", 3),
    ("diamond", 6),
    ("parallelogram", 7),
    ("hexagon", 8),
    ("octagon", 9),
    ("cloud", 11),
    ("flower", 12),
    ("burst", 14),
    ("heart", 17),
    ("arrow", 26),
    ("leaf", 27),
    ("star", 30),
    ("tag", 34),
    ("triangle", 35),
];

/// Form einer Ebene in einer Designvorlage (Nummer aus PresetThemeShape.xml) als eigene Form.
pub fn design_kind(style: u8) -> Option<&'static str> {
    Some(match style {
        3 => "ellipse",
        4 => "circle",
        7 => "diamond",
        8 => "parallelogram",
        9 => "hexagon",
        10 => "octagon",
        12 => "cloud",
        13 => "flower",
        24 => "leaf",
        _ => return None,
    })
}

pub(super) fn by_kind(kind: &str) -> Option<&'static Geo> {
    let id = KINDS.iter().find(|(k, _)| *k == kind)?.1;
    GEOS.iter().find(|g| g.id == id)
}

fn at(c: C, r: Rect) -> f32 {
    let (w, h) = (r.width(), r.height());
    let m = w.min(h);
    let (b, p) = c;
    match b {
        1 => p * w,
        2 => p * h,
        5 => p * m,
        6 => w - p * m,
        7 => h - p * m,
        _ => 0.0,
    }
}

fn pt(x: C, y: C, r: Rect) -> Pos2 {
    pos2(r.left() + at(x, r), r.top() + at(y, r))
}

/// Geschlossener Umriss (erster Teilweg) im Rechteck `r`, ohne doppelten Endpunkt.
pub(super) fn outline(g: &Geo, r: Rect) -> Vec<Pos2> {
    let mut pts: Vec<Pos2> = Vec::with_capacity(96);
    for op in g.paths.first().copied().unwrap_or(&[]) {
        match *op {
            Op::M(x, y) => {
                if !pts.is_empty() {
                    break;
                }
                pts.push(pt(x, y, r));
            }
            Op::L(x, y) => pts.push(pt(x, y, r)),
            Op::C(a, b, c, d, x, y) => {
                let p0 = *pts.last().unwrap_or(&r.min);
                let (p1, p2, p3) = (pt(a, b, r), pt(c, d, r), pt(x, y, r));
                for i in 1..=12 {
                    let t = i as f32 / 12.0;
                    let u = 1.0 - t;
                    let (k0, k1, k2, k3) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
                    pts.push(pos2(
                        k0 * p0.x + k1 * p1.x + k2 * p2.x + k3 * p3.x,
                        k0 * p0.y + k1 * p1.y + k2 * p2.y + k3 * p3.y,
                    ));
                }
            }
        }
    }
    while pts.len() > 2 && pts[0].distance(pts[pts.len() - 1]) < 0.01 {
        pts.pop();
    }
    pts
}

/// Anteile der Ränder (links, oben, rechts, unten); Werte ≥ 1 sind Punkte und stecken schon im Innenrand.
fn fractions(g: &Geo) -> [f32; 4] {
    let f = |v: f32| if v < 1.0 { v } else { 0.0 };
    [f(g.inset[0]), f(g.inset[1]), f(g.inset[2]), f(g.inset[3])]
}

/// Fläche für den Text innerhalb der Form.
pub(super) fn inner(g: &Geo, r: Rect) -> Rect {
    let [l, t, rr, b] = fractions(g);
    let (w, h) = (r.width(), r.height());
    match g.mode {
        0 => r,
        1 => Rect::from_min_max(pos2(r.left() + l * h, r.top() + t * h), pos2(r.right() - rr * h, r.bottom() - b * h)),
        _ => Rect::from_min_max(pos2(r.left() + l * w, r.top() + t * h), pos2(r.right() - rr * w, r.bottom() - b * h)),
    }
}

/// Außenmaß der Form um eine Textfläche der Größe `w` × `h`.
pub(super) fn outer(g: &Geo, w: f32, h: f32) -> (f32, f32) {
    let [l, t, r, b] = fractions(g);
    let keep = |v: f32| (1.0 - v).max(0.2);
    match g.mode {
        0 => (w, h),
        1 => {
            let hh = h / keep(t + b);
            (w + (l + r) * hh, hh)
        }
        2 => {
            let s = (w / keep(l + r)).max(h / keep(t + b));
            (s, s)
        }
        _ => {
            let (w, h) = (w / keep(l + r), h / keep(t + b));
            (w.max(h * g.ratio), h)
        }
    }
}

/// Darf der Umriss als konvexes Polygon gefüllt werden?
pub(super) fn convex(kind: &str) -> bool {
    matches!(kind, "ellipse" | "circle" | "diamond" | "parallelogram" | "hexagon" | "octagon" | "arrow" | "tag" | "triangle")
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::vec2;

    #[test]
    fn every_kind_has_a_closed_outline_inside_its_box() {
        let r = Rect::from_min_size(pos2(10.0, 20.0), vec2(200.0, 100.0));
        for (k, _) in KINDS {
            let g = by_kind(k).unwrap_or_else(|| panic!("{k} fehlt"));
            let pts = outline(g, r);
            assert!(pts.len() >= 3, "{k}");
            for p in &pts {
                assert!(r.expand(12.0).contains(*p), "{k}: {p:?}");
            }
            let i = inner(g, r);
            assert!(i.width() > 0.0 && i.height() > 0.0 && r.contains_rect(i), "{k}");
            let (w, h) = outer(g, 100.0, 30.0);
            assert!(w >= 100.0 && h >= 30.0, "{k}");
        }
    }

    #[test]
    fn circle_is_round() {
        let g = by_kind("circle").unwrap();
        let (w, h) = outer(g, 120.0, 20.0);
        assert_eq!(w, h);
    }
}
