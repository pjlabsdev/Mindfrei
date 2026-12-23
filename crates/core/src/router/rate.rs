//! Note einer Linie: Berührungen, Kreuzungen und wie ruhig sie verläuft.

use super::*;

pub(super) struct Rating {
    /// Summe, kleiner ist besser
    pub(super) total: f32,
    /// weder Berührung noch Kreuzung noch Gleichlauf mit einer anderen Linie
    pub(super) clean: bool,
    /// streift oder durchquert einen Punkt oder eine fremde Umrandung
    pub(super) touch: bool,
    /// gekreuzte Linien
    pub(super) crossed: usize,
}

/// Punkte etwa alle sechs Einheiten.
pub(super) fn dense(path: &[Curve]) -> Vec<P> {
    let mut out = Vec::new();
    for (k, c) in path.iter().enumerate() {
        let hull = len(sub(c[1], c[0])) + len(sub(c[2], c[1])) + len(sub(c[3], c[2]));
        let n = ceil(hull / 6.0).clamp(4.0, 200.0) as usize;
        out.extend(crate::route::sample(c, n).into_iter().skip(usize::from(k > 0)));
    }
    out
}

/// Weglänge und Biegung. Eine Biegung zählt umso mehr, je enger sie ist.
pub(super) fn shape(pts: &[P]) -> f32 {
    let mut sum = 0.0;
    for w in pts.windows(2) {
        sum += len(sub(w[1], w[0]));
    }
    for w in pts.windows(3) {
        let (u, v) = (sub(w[1], w[0]), sub(w[2], w[1]));
        let (lu, lv) = (len(u), len(v));
        if lu < 1e-3 || lv < 1e-3 {
            continue;
        }
        let a = (u.0 * v.1 - u.1 * v.0).atan2(dot(u, v)).abs();
        let bow = a / ((lu + lv) * 0.5);
        sum += (a * bow).min(1.0) * 2400.0 * if bow > 1.0 / 16.0 { 2.0 } else { 1.0 };
    }
    sum
}

/// Bewertet eine Linie von `from` nach `to`. `rects` ohne die beiden eigenen Punkte.
pub(super) fn rate(path: &[Curve], rects: &[Rect], frames: &[Rect], own: [Rect; 2], lines: &LineIndex) -> Rating {
    let pts = dense(path);
    let bb = bounds_of(pts.iter().copied());
    let inside = |r: Rect| {
        let near = r.x <= bb.right() && r.right() >= bb.x && r.y <= bb.bottom() && r.bottom() >= bb.y;
        if near { pts.iter().filter(|p| r.contains(p.0, p.1)).count() as f32 } else { 0.0 }
    };
    let mut bad = 0.0;
    for r in rects {
        let n = inside(grow(*r, 1.0));
        if n > 0.0 {
            bad += 8000.0 + 60.0 * n;
        } else {
            // streifen: je näher, desto schlechter
            bad += [(3.0, 700.0), (5.0, 150.0)].iter().filter(|(d, _)| inside(grow(*r, *d)) > 0.0).map(|(_, cost)| cost).sum::<f32>();
        }
    }
    for r in frames {
        let n = inside(*r);
        if n > 0.0 {
            bad += 1500.0 + 60.0 * n;
        }
    }
    for r in own {
        let n = inside(grow(r, -1.0));
        if n > 0.0 {
            bad += 1500.0 + 60.0 * n;
        }
    }
    let touch = bad > 0.0;
    let crossed = lines.crossings(&pts);
    bad += crossed as f32 * CROSS;
    for w in pts.windows(2) {
        let d = sub(w[1], w[0]);
        let m = mul(add(w[0], w[1]), 0.5);
        let beside = lines.any_near(m, m, 6.0, |p, q| {
            let v = sub(q, p);
            seg_dist(m, p, q) < 6.0 && dot(d, v).abs() > 0.88 * len(d) * len(v)
        });
        if beside {
            bad += 6.0 * len(d);
        }
    }
    Rating { total: bad + shape(&pts), clean: bad == 0.0, touch, crossed }
}
