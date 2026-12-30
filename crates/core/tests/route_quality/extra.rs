//! Weitere Messwerte: spitze Kreuzungen, Krümmungssprünge, Beschriftung und Halt beim Verschieben.

use super::*;

/// Kreuzungen, deren Winkel unter 30 Grad liegt.
pub fn acute(a: &[P], b: &[P]) -> usize {
    let flat = |u: &[P], v: &[P]| {
        let (d, e) = ((u[1].0 - u[0].0, u[1].1 - u[0].1), (v[1].0 - v[0].0, v[1].1 - v[0].1));
        (d.0 * e.0 + d.1 * e.1).abs() / (d.0.hypot(d.1) * e.0.hypot(e.1)).max(1e-6) > 0.866
    };
    a.windows(2).map(|u| b.windows(2).filter(|v| cross(u[0], u[1], v[0], v[1]) && flat(u, v)).count()).sum()
}

/// Krümmung einer kubischen Kurve an ihrem Anfang (mit Vorzeichen).
fn curvature(c: [P; 4]) -> f32 {
    let (u, v) = ((c[1].0 - c[0].0, c[1].1 - c[0].1), (c[2].0 - c[1].0, c[2].1 - c[1].1));
    2.0 / 3.0 * (u.0 * v.1 - u.1 * v.0) / u.0.hypot(u.1).max(1e-3).powi(3)
}

/// Nahtstellen, an denen die Krümmung deutlich springt.
pub fn kinks(path: &route::Path) -> usize {
    path.windows(2)
        .filter(|w| {
            let [a, b, c, d] = w[0];
            (-curvature([d, c, b, a]) - curvature(w[1])).abs() > 1.0 / 60.0
        })
        .count()
}

/// Läge eine kurze Beschriftung in der Mitte der Linie über einem Punkt oder einer anderen Beziehung?
pub fn label_clash(pts: &[P], l: &Layout, paths: &[Option<Vec<P>>], own: usize) -> bool {
    let total: f32 = pts.windows(2).map(|w| dist(w[0], w[1])).sum();
    let mut done = 0.0;
    let mut mid = pts[0];
    for w in pts.windows(2) {
        done += dist(w[0], w[1]);
        if done >= total * 0.5 {
            mid = w[1];
            break;
        }
    }
    let b = Rect { x: mid.0 - 30.0, y: mid.1 - 9.0, w: 60.0, h: 18.0 };
    l.placed.iter().any(|p| p.rect.x < b.right() && b.x < p.rect.right() && p.rect.y < b.bottom() && b.y < p.rect.bottom())
        || paths.iter().enumerate().any(|(j, q)| j != own && q.as_ref().is_some_and(|q| touches(q, b)))
}

/// Beziehungen, die ihren Verlauf stark ändern, obwohl nur ein Punkt um 5 rückt.
pub fn jumps(m: &Map, kind: LayoutKind, before: &Layout) -> usize {
    let mut moved = m.clone();
    let Some(a) = moved.arrows.first().map(|a| a.to) else { return 0 };
    let o = moved.nodes[a].offset.unwrap_or((0.0, 0.0));
    moved.nodes[a].offset = Some((o.0, o.1 + 5.0));
    let after = arrange(&moved, kind);
    (0..m.arrows.len())
        .filter(|&i| {
            let (Some(p), Some(q)) = (route::arrow_path(before, i), route::arrow_path(&after, i)) else { return false };
            let (p, q) = (points(p), points(q));
            p.iter().any(|&x| q.windows(2).map(|w| seg_dist(x, w[0], w[1])).fold(f32::INFINITY, f32::min) > 30.0)
        })
        .count()
}
