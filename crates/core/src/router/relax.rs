//! Elastisches Band: zieht einen gefundenen Weg glatt, ohne dass er die Seite eines Punkts oder
//! einer Linie wechselt.

use super::*;

/// Runden aus Glätten und Anhalten an Hindernissen.
const ROUNDS: usize = 14;
/// So weit bleibt das Band beim Glätten vor einer Linie stehen.
const LINE_GAP: f32 = 6.0;

/// Gleichmäßig verteilte Punkte entlang eines Linienzugs, mit `n` Teilstücken.
fn even(poly: &[P], n: usize) -> Vec<P> {
    let total: f32 = poly.windows(2).map(|w| len(sub(w[1], w[0]))).sum();
    let mut out = vec![poly[0]];
    let (mut seg, mut done) = (0, 0.0);
    for i in 1..n {
        let want = total * i as f32 / n as f32;
        while seg + 2 < poly.len() && done + len(sub(poly[seg + 1], poly[seg])) < want {
            done += len(sub(poly[seg + 1], poly[seg]));
            seg += 1;
        }
        let d = sub(poly[seg + 1], poly[seg]);
        out.push(add(poly[seg], mul(unit(d), (want - done).min(len(d)))));
    }
    out.push(poly[poly.len() - 1]);
    out
}

/// Glatteste Lage aller Punkte bei gegebenen Haltekräften: kleinste Summe aus Biegung (`bend`
/// je zweiter Differenz) und Spannung, dazu `hold[i]` = (Kraft, Stelle). Die Spannung zieht jedes
/// Teilstück auf seinen Wunsch in `want`: gleich lange Stücke, sonst drängten sich die Punkte in
/// einer Kehre auf einer Spitze zusammen.
fn settle(hold: &[(f64, P)], want: &[P], bend: f64) -> Vec<P> {
    let n = hold.len();
    // symmetrisches Gleichungssystem mit zwei Nebendiagonalen
    let mut a = vec![[0.0f64; 3]; n];
    for i in 0..n - 1 {
        a[i][0] += 1.0;
        a[i + 1][0] += 1.0;
        a[i][1] -= 1.0;
    }
    for i in 0..n.saturating_sub(2) {
        a[i][0] += bend;
        a[i + 1][0] += 4.0 * bend;
        a[i + 2][0] += bend;
        a[i][1] -= 2.0 * bend;
        a[i + 1][1] -= 2.0 * bend;
        a[i][2] += bend;
    }
    let mut x: Vec<(f64, f64)> = hold.iter().map(|&(w, p)| (w * p.0 as f64, w * p.1 as f64)).collect();
    for (row, h) in a.iter_mut().zip(hold) {
        row[0] += h.0;
    }
    for (i, w) in want.iter().enumerate() {
        (x[i].0, x[i].1) = (x[i].0 - w.0 as f64, x[i].1 - w.1 as f64);
        (x[i + 1].0, x[i + 1].1) = (x[i + 1].0 + w.0 as f64, x[i + 1].1 + w.1 as f64);
    }
    // Zerlegung L·D·Lᵀ und Einsetzen
    for i in 0..n {
        let d = a[i][0];
        for k in 1..=2usize {
            if i + k >= n {
                break;
            }
            let l = a[i][k] / d;
            for m in k..=2usize {
                if i + m < n {
                    let v = a[i][m];
                    a[i + k][m - k] -= l * v;
                }
            }
            (x[i + k].0, x[i + k].1) = (x[i + k].0 - l * x[i].0, x[i + k].1 - l * x[i].1);
        }
    }
    for i in (0..n).rev() {
        let (mut u, mut v) = x[i];
        for k in 1..=2usize {
            if i + k < n {
                u -= a[i][k] * x[i + k].0;
                v -= a[i][k] * x[i + k].1;
            }
        }
        x[i] = (u / a[i][0], v / a[i][0]);
    }
    x.into_iter().map(|(u, v)| (u as f32, v as f32)).collect()
}

/// Wie weit darf ein Punkt von `a` nach `b` rücken (0..=1), ehe er in ein Rechteck gerät?
fn enter(a: P, b: P, r: &Rect) -> Option<f32> {
    let d = sub(b, a);
    let (mut lo, mut hi) = (0.0f32, 1.0f32);
    for (p, v, x0, x1) in [(a.0, d.0, r.x, r.right()), (a.1, d.1, r.y, r.bottom())] {
        if v.abs() < 1e-6 {
            if p <= x0 || p >= x1 {
                return None;
            }
        } else {
            let (t0, t1) = ((x0 - p) / v, (x1 - p) / v);
            (lo, hi) = (lo.max(t0.min(t1)), hi.min(t0.max(t1)));
        }
    }
    (lo < hi).then_some(lo)
}

/// Rechtecke rund um einen Punkt des Bands. Zwischen zwei Runden rückt er meist nur ein Stück: Die
/// Auswahl gilt weiter, solange er in `zone` bleibt.
#[derive(Clone)]
struct Around {
    zone: Rect,
    /// Rechteck mit Abstand und ohne
    walls: Vec<(Rect, Rect)>,
}

impl Around {
    fn of(&mut self, area: Rect, walls: &[(Rect, Rect)]) -> &[(Rect, Rect)] {
        let z = self.zone;
        if !(area.x >= z.x && area.y >= z.y && area.right() <= z.right() && area.bottom() <= z.bottom()) {
            self.zone = grow(area, 24.0);
            let far = grow(self.zone, 1.0);
            self.walls.clear();
            self.walls.extend(walls.iter().filter(|(w, _)| w.x < far.right() && w.right() > far.x && w.y < far.bottom() && w.bottom() > far.y));
        }
        &self.walls
    }
}

/// Fester Anfang bzw. festes Ende: Laufrichtung und Länge des geraden Stücks.
pub(super) struct Lead {
    pub(super) dir: P,
    pub(super) len: f32,
}

/// Zieht den Weg `poly` glatt. `walls`: Rechtecke samt Abstand. `soft`: Länge, über die sich eine
/// Biegung verteilt (größer = weitere Bögen).
pub(super) fn relax(poly: &[P], start: Lead, end: Lead, walls: &[Rect], lines: &LineIndex, soft: f32) -> Vec<P> {
    let total: f32 = poly.windows(2).map(|w| len(sub(w[1], w[0]))).sum();
    if total < 1.0 {
        return poly.to_vec();
    }
    let n = ceil(total / 8.0).clamp(8.0, 90.0) as usize;
    let step = total / n as f32;
    let mut at = even(poly, n);
    const FIXED: f64 = 1e7;
    let mut hold: Vec<(f64, P)> = at.iter().map(|&p| (0.0, p)).collect();
    // gerades Stück an beiden Enden, mindestens so viel, dass die Richtung stimmt
    let keep = |l: f32| ((l / step).round() as usize).clamp(1, n / 3);
    let (first, last) = (keep(start.len), n - keep(end.len));
    for (i, h) in hold.iter_mut().enumerate().take(first + 1) {
        *h = (FIXED, add(poly[0], mul(start.dir, step.min(start.len.max(3.0) / first as f32) * i as f32)));
    }
    for (i, h) in hold.iter_mut().enumerate().skip(last) {
        *h = (FIXED, sub(poly[poly.len() - 1], mul(end.dir, step.min(end.len.max(3.0) / (n - last) as f32) * (n - i) as f32)));
    }
    let bend = ((soft / step) as f64).powi(2);
    let near = grow(bounds_of(poly.iter().copied()), 60.0);
    // zwischen zwei Punkten darf die Strecke die Ecke eines Rechtecks höchstens streifen
    let walls: Vec<(Rect, Rect)> = walls.iter().copied().filter(|r| r.x < near.right() && r.right() > near.x && r.y < near.bottom() && r.bottom() > near.y).map(|r| (r, grow(r, -4.0))).collect();
    let mut around = vec![Around { zone: Rect { x: f32::INFINITY, y: 0.0, w: 0.0, h: 0.0 }, walls: Vec::new() }; n + 1];
    let crossed = |a: P, b: P| {
        let mut n = 0;
        lines.any_near(a, b, 0.0, |p, q| {
            n += crate::route::seg_cross(a, b, p, q) as usize;
            false
        });
        n
    };
    let mut out = at.clone();
    for round in 0..ROUNDS {
        // Spannung: jedes Teilstück will etwas kürzer sein als der Schnitt
        let mean = out.windows(2).map(|w| len(sub(w[1], w[0]))).sum::<f32>() / n as f32;
        let want: Vec<P> = out.windows(2).map(|w| mul(unit(sub(w[1], w[0])), mean * 0.86)).collect();
        out = settle(&hold, &want, bend);
        // Halt an Hindernissen: anfangs nachgiebig, damit das Band noch rutschen kann
        let firm = bend.max(1.0) * 0.004 * 1.6f64.powi(round as i32);
        let mut calm = true;
        for i in first + 1..last {
            let (a, b) = (at[i], out[i]);
            let d = len(sub(b, a));
            let (l, r) = (at[i - 1], at[i + 1]);
            // alles Folgende bleibt zwischen diesen vier Stellen
            let walls = around[i].of(bounds_of([a, b, l, r]), &walls);
            let blocked = |a: P, b: P| walls.iter().filter(|(_, r)| r.w > 0.0 && r.h > 0.0 && enter(a, b, r).is_some()).count();
            // steckt der Punkt schon in einem Rechteck (Weg führt notgedrungen hindurch), hält es ihn nicht
            let mut t = walls.iter().filter(|(r, _)| !r.contains(a.0, a.1)).filter_map(|(r, _)| enter(a, b, r)).fold(1.0f32, f32::min);
            if d > 0.05 {
                let reach = add(b, mul(sub(b, a), LINE_GAP / d));
                lines.any_near(a, reach, 0.0, |p, q| {
                    if crate::route::seg_cross(a, reach, p, q) {
                        let (u, v, w) = (sub(reach, a), sub(q, p), sub(p, a));
                        let s = (w.0 * v.1 - w.1 * v.0) / (u.0 * v.1 - u.1 * v.0) * (d + LINE_GAP);
                        t = t.min(((s - LINE_GAP) / d).max(0.0));
                    }
                    false
                });
            }
            // auch die Strecken zu den Nachbarn bleiben frei: sonst rutschten zwei Punkte links
            // und rechts an einem Rechteck vorbei
            let old = (blocked(l, a) + blocked(a, r), crossed(l, a) + crossed(a, r));
            let mut to = b;
            for k in [1.0, 0.5, 0.2, 0.0] {
                to = add(a, mul(sub(b, a), t * 0.999 * k));
                if k == 0.0 || (blocked(l, to) + blocked(to, r) <= old.0 && crossed(l, to) + crossed(to, r) <= old.1) {
                    t *= k;
                    break;
                }
            }
            at[i] = to;
            hold[i] = if t < 1.0 { (firm, to) } else { (0.0, to) };
            calm &= t * d < 0.4;
        }
        if calm && round > 5 {
            break;
        }
    }
    // die Haltekraft an den Enden ist endlich: genaue Stelle einsetzen
    (out[0], out[n]) = (poly[0], poly[poly.len() - 1]);
    out
}
