//! Führung gerader und gewinkelter Beziehungen: aus wenigen möglichen Verläufen der beste, der an
//! Punkten vorbeikommt.

use super::*;

/// Aufschläge je getroffenem Punkt, je gekreuzter Linie und je Knick (Längeneinheiten).
const HIT: f32 = 5000.0;
const CROSSED: f32 = 150.0;
const BEND: f32 = 30.0;
/// So weit läuft eine gewinkelte Linie mindestens geradeaus, ehe sie abknickt.
const STUB: f32 = 10.0;

struct Judge<'a> {
    others: Vec<Rect>,
    own: [Rect; 2],
    lines: LineIndex<'a>,
}

impl<'a> Judge<'a> {
    fn new(scene: &Scene<'a>, from: &End, to: &End) -> Judge<'a> {
        // nur was in die Nähe der beiden Enden reicht
        let reach = grow(union(from.rect, to.rect), 400.0);
        let near = |r: &Rect| r.x < reach.right() && r.right() > reach.x && r.y < reach.bottom() && r.bottom() > reach.y;
        let others = scene.rects.iter().copied().filter(|r| near(r) && !same(*r, from.rect) && !same(*r, to.rect)).collect();
        Judge { others, own: [from.rect, to.rect], lines: LineIndex::new(scene.lines) }
    }

    fn cost(&self, pts: &[P]) -> f32 {
        let area = bounds_of(pts.iter().copied());
        let hit = |r: &Rect| r.x < area.right() + 8.0 && r.right() > area.x - 8.0 && r.y < area.bottom() + 8.0 && r.bottom() > area.y - 8.0 && pts.windows(2).any(|w| crate::route::seg_hits(w[0], w[1], *r));
        let hits = self.others.iter().filter(|r| hit(&grow(**r, 4.0))).count() + self.own.iter().filter(|r| hit(&grow(**r, -1.0))).count();
        let length: f32 = pts.windows(2).map(|w| len(sub(w[1], w[0]))).sum();
        length + hits as f32 * HIT + self.lines.crossings(pts) as f32 * CROSSED + pts.len().saturating_sub(2) as f32 * BEND
    }
}

/// Linienzug als Weg: je Strecke eine gerade Kurve.
fn path_of(pts: &[P]) -> Path {
    pts.windows(2).filter(|w| len(sub(w[1], w[0])) > 0.01).map(|w| [w[0], add(w[0], mul(sub(w[1], w[0]), 1.0 / 3.0)), add(w[0], mul(sub(w[1], w[0]), 2.0 / 3.0)), w[1]]).collect()
}

/// Ein vorgegebener Weg in Stufenform (von Hand gebogen oder vorläufig): vom Anfang waagrecht
/// zum Mittelstück bei halber Strecke plus `mid`, dann waagrecht ins Ende.
pub(crate) fn stepped(path: &[Curve], mid: f32) -> Option<Path> {
    let (a, b) = (path.first()?[0], path.last()?[3]);
    let m = (a.0 + b.0) / 2.0 + mid;
    Some(path_of(&[a, (m, a.1), (m, b.1), b]))
}

/// Richtung von `a` mit der Länge 1 (ohne Länge: null).
fn norm(a: P) -> P {
    mul(a, 1.0 / len(a).max(1e-3))
}

/// Weg durch die Punkte `pts`. `na` und `nb` sind die Außenrichtungen der beiden Ansatzseiten.
/// Gebogen: eine glatte Kurve durch alle Punkte; gewinkelt: nur waagrecht und senkrecht.
pub(crate) fn through(pts: &[P], na: P, nb: P, shape: crate::look::LineShape) -> Path {
    use crate::look::LineShape;
    match shape {
        LineShape::Straight => path_of(pts),
        LineShape::Elbow => {
            // am Anfang quer zur Ansatzseite hinaus, danach abwechselnd
            let mut flat = na.0 != 0.0;
            let mut out = vec![pts[0]];
            for (k, w) in pts.windows(2).enumerate() {
                if k + 2 == pts.len() {
                    // ins Ende senkrecht zu dessen Seite
                    flat = nb.0 == 0.0;
                }
                out.push(if flat { (w[1].0, w[0].1) } else { (w[0].0, w[1].1) });
                out.push(w[1]);
                flat = !flat;
            }
            path_of(&out)
        }
        LineShape::Curve => {
            let n = pts.len();
            let reach = |a: P, b: P| len(sub(b, a)) / 3.0;
            // Richtung je Punkt: an den Enden quer zur Seite, dazwischen von Nachbar zu Nachbar
            let dir = |k: usize| match k {
                0 => na,
                k if k + 1 == n => mul(nb, -1.0),
                k => norm(sub(pts[k + 1], pts[k - 1])),
            };
            (0..n - 1).map(|k| [pts[k], add(pts[k], mul(dir(k), reach(pts[k], pts[k + 1]))), sub(pts[k + 1], mul(dir(k + 1), reach(pts[k], pts[k + 1]))), pts[k + 1]]).collect()
        }
    }
}

/// Gerade Beziehung: die Ansatzstellen so, dass sie frei und kurz läuft.
pub(crate) fn straight(scene: &Scene, from: &End, to: &End) -> Option<Path> {
    let judge = Judge::new(scene, from, to);
    let (sa, sb) = (slots(from, to.rect.center(), &judge.others), slots(to, from.rect.center(), &judge.others));
    let pairs = sa.iter().flat_map(|a| sb.iter().map(move |b| (a, b)));
    let best = pairs.map(|(a, b)| (judge.cost(&[a.at, b.at]) + a.cost + b.cost, [a.at, b.at])).min_by(|x, y| x.0.total_cmp(&y.0))?;
    Some(path_of(&best.1))
}

/// Gewinkelte Beziehung aus waagrechten und senkrechten Strecken. `mid` ist der von Hand
/// gewählte Versatz des mittleren Teilstücks gegenüber der Mitte zwischen den Enden (0 = frei).
pub(crate) fn elbow(scene: &Scene, from: &End, to: &End, mid: f32) -> Option<Path> {
    let judge = Judge::new(scene, from, to);
    let (sa, sb) = (slots(from, to.rect.center(), &judge.others), slots(to, from.rect.center(), &judge.others));
    // je Seite die beste Stelle
    let best_of = |s: &'_ [Slot]| -> Vec<usize> { (0..s.len()).filter(|&i| i == 0 || s[i - 1].side != s[i].side).collect() };
    let mut best: Option<(f32, Vec<P>)> = None;
    for &i in &best_of(&sa) {
        for &j in &best_of(&sb) {
            let (a, b) = (&sa[i], &sb[j]);
            let (na, nb) = (NORMALS[a.side], NORMALS[b.side]);
            let (flat_a, flat_b) = (na.0 != 0.0, nb.0 != 0.0);
            // läuft `p` weit genug vor der Seite mit Außenrichtung `n` an `q`?
            let out = |q: P, p: P, n: P| dot(sub(p, q), n) >= STUB;
            let mut take = |pts: &[P]| {
                let cost = judge.cost(pts) + a.cost + b.cost;
                if best.as_ref().is_none_or(|x| cost < x.0) {
                    best = Some((cost, pts.to_vec()));
                }
            };
            if flat_a != flat_b {
                if mid != 0.0 {
                    continue;
                }
                let corner = if flat_a { (b.at.0, a.at.1) } else { (a.at.0, b.at.1) };
                if out(a.at, corner, na) && out(b.at, corner, nb) {
                    take(&[a.at, corner, b.at]);
                }
                continue;
            }
            if mid != 0.0 && !flat_a {
                continue;
            }
            // Lage des mittleren Teilstücks: in der Mitte, außen herum oder knapp neben einem Punkt
            let along = |p: P| if flat_a { p.0 } else { p.1 };
            let (u, v) = (along(a.at), along(b.at));
            let half = (u + v) / 2.0;
            let mut at = vec![half, u.min(v) - 24.0, u.max(v) + 24.0];
            if mid != 0.0 {
                at = vec![half + mid];
            } else {
                let reach = grow(union(from.rect, to.rect), 160.0);
                for r in judge.others.iter().filter(|r| r.x < reach.right() && r.right() > reach.x && r.y < reach.bottom() && r.bottom() > reach.y) {
                    let (lo, hi) = if flat_a { (r.x, r.right()) } else { (r.y, r.bottom()) };
                    at.extend([lo - 10.0, hi + 10.0]);
                }
            }
            for m in at {
                let (p, q) = if flat_a { ((m, a.at.1), (m, b.at.1)) } else { ((a.at.0, m), (b.at.0, m)) };
                if mid != 0.0 || (out(a.at, p, na) && out(b.at, q, nb)) {
                    take(&[a.at, p, q, b.at]);
                }
            }
        }
    }
    best.map(|b| path_of(&b.1))
}
