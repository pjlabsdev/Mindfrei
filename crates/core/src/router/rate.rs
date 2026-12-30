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

/// Aufschlag je Richtungswechsel über ein einfaches S hinaus und je Länge, die vom Ziel wegführt.
const WIGGLE: f32 = 150.0;
const AWAY: f32 = 0.6;

/// Unruhe eines ganzen Wegs: Schlangenlinien und Rückwärtslaufen.
pub(super) fn unrest(pts: &[P]) -> f32 {
    let (Some(&first), Some(&last)) = (pts.first(), pts.last()) else { return 0.0 };
    let chord = unit(sub(last, first));
    let (mut away, mut run, mut sign, mut turns) = (0.0f32, 0.0f32, 0.0f32, 0usize);
    for w in pts.windows(2) {
        away += (-dot(sub(w[1], w[0]), chord)).max(0.0);
    }
    for w in pts.windows(3) {
        let (u, v) = (sub(w[1], w[0]), sub(w[2], w[1]));
        let a = (u.0 * v.1 - u.1 * v.0).atan2(dot(u, v));
        if a * run < 0.0 {
            run = 0.0;
        }
        run += a;
        // erst ab etwa neun Grad zählt ein Bogen als Richtung
        if run.abs() > 0.15 && run.signum() != sign {
            sign = run.signum();
            turns += 1;
        }
    }
    turns.saturating_sub(2) as f32 * WIGGLE + away * AWAY
}

/// Punkte einer Linie in kurzen Abschnitten mit ihren Rahmen: ein Rechteck prüft nur die
/// Abschnitte, die es berühren kann.
struct Chunks<'a> {
    pts: &'a [P],
    all: Rect,
    boxes: Vec<Rect>,
}

impl<'a> Chunks<'a> {
    const LEN: usize = 8;

    fn new(pts: &'a [P]) -> Self {
        Self { pts, all: bounds_of(pts.iter().copied()), boxes: pts.chunks(Self::LEN).map(|c| bounds_of(c.iter().copied())).collect() }
    }

    fn near(a: Rect, r: Rect) -> bool {
        r.x <= a.right() && r.right() >= a.x && r.y <= a.bottom() && r.bottom() >= a.y
    }

    /// Zahl der Punkte in `r`.
    fn inside(&self, r: Rect) -> f32 {
        if !Self::near(self.all, r) {
            return 0.0;
        }
        self.boxes.iter().zip(self.pts.chunks(Self::LEN)).filter(|(b, _)| Self::near(**b, r)).map(|(_, c)| c.iter().filter(|p| r.contains(p.0, p.1)).count()).sum::<usize>() as f32
    }
}

/// Bewertet eine Linie von `from` nach `to`. `rects` ohne die beiden eigenen Punkte.
pub(super) fn rate(path: &[Curve], rects: &[Rect], frames: &[Rect], own: [Rect; 2], lines: &LineIndex) -> Rating {
    rate_below(path, rects, frames, own, lines, &|_| false).unwrap_or(Rating { total: f32::INFINITY, clean: false, touch: true, crossed: 0 })
}

/// Wie `rate`, bricht aber ab, sobald die Summe bis dahin schon `enough` ist (sie wächst nur).
pub(super) fn rate_below(path: &[Curve], rects: &[Rect], frames: &[Rect], own: [Rect; 2], lines: &LineIndex, enough: &dyn Fn(f32) -> bool) -> Option<Rating> {
    let pts = dense(path);
    let chunks = Chunks::new(&pts);
    let inside = |r: Rect| chunks.inside(r);
    let form = shape(&pts) + unrest(&pts);
    let mut bad = 0.0;
    for r in rects {
        // weiter weg als der größte Streifabstand: kostet nichts
        if !Chunks::near(chunks.all, grow(*r, 5.0)) {
            continue;
        }
        let n = inside(grow(*r, 1.0));
        if n > 0.0 {
            bad += 8000.0 + 60.0 * n;
            if enough(bad + form) {
                return None;
            }
        } else {
            // streifen: je näher, desto schlechter
            bad += [(3.0, 700.0), (5.0, 500.0)].iter().filter(|(d, _)| inside(grow(*r, *d)) > 0.0).map(|(_, cost)| cost).sum::<f32>();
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
    if enough(bad + form) {
        return None;
    }
    let touch = bad > 0.0;
    let crossed = lines.crossings(&pts);
    bad += crossed as f32 * CROSS;
    if enough(bad + form) {
        return None;
    }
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
    Some(Rating { total: bad + form, clean: bad == 0.0, touch, crossed })
}
