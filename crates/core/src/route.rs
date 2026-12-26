//! Linienführung: Äste und Beziehungen als kubische Kurven, die anderen Punkten und Linien
//! ausweichen, und von Hand gebogene Linien (Ziehpunkte relativ zu Anfang und Ende).

use crate::layout::{Dir, Layout, Placed, Rect};
use crate::model::{Map, MapStyle, NodeId, Shape};
use std::collections::HashMap;

mod align;
mod grid;
mod memo;
mod incremental;
mod arrows;
mod passes;
pub(crate) use grid::*;
pub use memo::*;
use align::*;
use incremental::*;
use passes::*;
pub use arrows::*;

pub type P = (f32, f32);
/// Kubische Kurve: Anfang, zwei Ziehpunkte, Ende (Weltkoordinaten).
pub type Curve = [P; 4];
/// Mehrteilige Linie aus kubischen Kurven.
pub use crate::router::Path;
/// Ziehpunkte einer gebogenen Linie, relativ gespeichert.
pub type Bend = [P; 2];

/// Punkt auf der Kurve bei `t` (0..=1).
pub fn at(c: &Curve, t: f32) -> P {
    let u = 1.0 - t;
    let (a, b, cc, d) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
    (a * c[0].0 + b * c[1].0 + cc * c[2].0 + d * c[3].0, a * c[0].1 + b * c[1].1 + cc * c[2].1 + d * c[3].1)
}

/// `n + 1` Punkte entlang der Kurve.
pub fn sample(c: &Curve, n: usize) -> Vec<P> {
    let n = n.max(1);
    (0..=n).map(|i| at(c, i as f32 / n as f32)).collect()
}

/// Ziehpunkte einer Kurve relativ zu ihrem Anfang bzw. Ende (so wie sie gespeichert werden).
pub fn bend_of(c: &Curve) -> [P; 2] {
    [(c[1].0 - c[0].0, c[1].1 - c[0].1), (c[2].0 - c[3].0, c[2].1 - c[3].1)]
}

/// Kurve aus Anfang, Ende und gespeicherten Ziehpunkten.
pub fn with_bend(a: P, b: P, bend: [P; 2]) -> Curve {
    [a, (a.0 + bend[0].0, a.1 + bend[0].1), (b.0 + bend[1].0, b.1 + bend[1].1), b]
}

/// Kurve so weit verbiegen, dass sie bei `t` durch `through` läuft; Anfang und Ende bleiben, beide
/// Ziehpunkte wandern um dasselbe Stück.
pub fn pull(c: &Curve, t: f32, through: P) -> Curve {
    let t = t.clamp(0.05, 0.95);
    let (now, k) = (at(c, t), 3.0 * t * (1.0 - t));
    let d = ((through.0 - now.0) / k, (through.1 - now.1) / k);
    [c[0], (c[1].0 + d.0, c[1].1 + d.1), (c[2].0 + d.0, c[2].1 + d.1), c[3]]
}

/// Liegt die Kante am unteren Rand (unterstrichene Punkte) oder in der Mitte?
fn anchor_y(p: &Placed, style: &MapStyle) -> f32 {
    if style.underlined(p.depth) {
        p.rect.bottom()
    } else {
        p.rect.center().1
    }
}

/// Anschlusspunkte einer Kante (Weltkoordinaten); `None` für freie Themen.
pub fn edge_points(parent: &Placed, child: &Placed, style: &MapStyle) -> Option<(P, P)> {
    let pr = parent.rect;
    let cr = child.rect;
    Some(match child.dir {
        Dir::Right => ((pr.right(), anchor_y(parent, style)), (cr.x, anchor_y(child, style))),
        Dir::Left => ((pr.x, anchor_y(parent, style)), (cr.right(), anchor_y(child, style))),
        Dir::Down => ((pr.center().0, pr.bottom()), (cr.center().0, cr.y)),
        Dir::Up => ((pr.center().0, pr.y), (cr.center().0, cr.bottom())),
        Dir::List => ((pr.x + 12.0, pr.bottom()), (cr.x, cr.center().1)),
        Dir::ListUp => ((pr.x + 12.0, pr.y), (cr.x, cr.center().1)),
        Dir::Spine => ((pr.right(), pr.center().1), (cr.x, cr.center().1)),
        Dir::Free => return None,
    })
}

/// Übliche Kurve: waagrecht (bzw. senkrecht) aus dem Elternpunkt, Wendung auf halbem Weg.
fn shaped(a: P, b: P, vertical: bool, t1: f32, t2: f32) -> Curve {
    if vertical {
        let (y1, y2) = (a.1 + (b.1 - a.1) * t1, a.1 + (b.1 - a.1) * t2);
        [a, (a.0, y1), (b.0, y2), b]
    } else {
        let (x1, x2) = (a.0 + (b.0 - a.0) * t1, a.0 + (b.0 - a.0) * t2);
        [a, (x1, a.1), (x2, b.1), b]
    }
}

/// Standardkurve ohne Ausweichen.
pub fn default_curve(a: P, b: P, vertical: bool) -> Curve {
    shaped(a, b, vertical, 0.5, 0.5)
}

#[cfg(test)]
mod tests;
