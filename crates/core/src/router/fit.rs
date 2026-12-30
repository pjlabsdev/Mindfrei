//! Ersetzt eine dichte, glatte Punktfolge durch wenige kubische Kurven (nach Schneider): an den
//! Nahtstellen dieselbe Richtung, also kein Knick.

use super::*;

/// Größte Abweichung der Kurven von der Punktfolge.
const TOLERANCE: f32 = 0.8;

/// `t0` zeigt am Anfang in den Weg hinein, `t1` am Ende zurück in den Weg.
pub(super) fn fit(pts: &[P], t0: P, t1: P) -> Path {
    let mut pts = pts.to_vec();
    pts.dedup_by(|a, b| len(sub(*a, *b)) < 0.05);
    let mut out = Vec::new();
    if pts.len() >= 2 {
        piece(&pts, t0, t1, &mut out);
    }
    even_bends(&mut out);
    out
}

/// Stärkster Eingriff in eine Hebellänge (Anteil), damit die Kurve nah am Band bleibt.
const STRETCH: (f32, f32) = (0.6, 1.6);

/// Gleicht an jeder Nahtstelle die Krümmung beider Seiten an: nur die Hebellängen ändern sich, die
/// Richtungen bleiben. So gehen die Bögen ohne sichtbare „Ecke“ ineinander über.
fn even_bends(path: &mut Path) {
    for _ in 0..2 {
        for i in 1..path.len() {
            let (l, r) = (path[i - 1], path[i]);
            let seam = r[0];
            // Höhe des zweiten Ziehpunkts über der Tangente und Hebellänge auf jeder Seite
            let side = |near: P, far: P| {
                let t = sub(near, seam);
                let a = len(t);
                let u = unit(t);
                let v = sub(far, near);
                (a, u.0 * v.1 - u.1 * v.0, u)
            };
            let (a0, h0, u0) = side(l[2], l[1]);
            let (a1, h1, u1) = side(r[1], r[2]);
            // Die linke Seite läuft rückwärts: ihre Krümmung hat das umgekehrte Vorzeichen.
            let k0 = -2.0 / 3.0 * h0 / (a0 * a0).max(1e-3);
            let k1 = 2.0 / 3.0 * h1 / (a1 * a1).max(1e-3);
            if a0 < 0.5 || a1 < 0.5 || k0 * k1 <= 0.0 {
                continue;
            }
            let k = (k0 * k1).sqrt() * k0.signum();
            let want = |h: f32, a: f32| (2.0 / 3.0 * h.abs() / k.abs()).sqrt().clamp(a * STRETCH.0, a * STRETCH.1);
            path[i - 1][2] = add(seam, mul(u0, want(h0, a0)));
            path[i][1] = add(seam, mul(u1, want(h1, a1)));
        }
    }
}

fn piece(pts: &[P], t0: P, t1: P, out: &mut Path) {
    let (a, b) = (pts[0], pts[pts.len() - 1]);
    if pts.len() == 2 {
        let l = len(sub(b, a)) / 3.0;
        out.push([a, add(a, mul(t0, l)), add(b, mul(t1, l)), b]);
        return;
    }
    // Lage der Punkte auf der Kurve nach der Weglänge, danach zweimal verbessert
    let mut u = vec![0.0f32; pts.len()];
    for i in 1..pts.len() {
        u[i] = u[i - 1] + len(sub(pts[i], pts[i - 1]));
    }
    let total = u[pts.len() - 1].max(1e-3);
    u.iter_mut().for_each(|v| *v /= total);
    let mut worst = (f32::INFINITY, pts.len() / 2);
    for _ in 0..4 {
        let c = solve(pts, &u, t0, t1, total);
        worst = pts.iter().zip(&u).enumerate().map(|(i, (p, &t))| (len(sub(crate::route::at(&c, t), *p)), i)).max_by(|x, y| x.0.total_cmp(&y.0)).unwrap_or(worst);
        if worst.0 < TOLERANCE {
            out.push(c);
            return;
        }
        for (t, p) in u.iter_mut().zip(pts) {
            *t = nearer(&c, *t, *p);
        }
    }
    let k = worst.1.clamp(1, pts.len() - 2);
    let t = unit(sub(pts[k - 1], pts[k + 1]));
    piece(&pts[..=k], t0, t, out);
    piece(&pts[k..], mul(t, -1.0), t1, out);
}

/// Beste Kurve bei festen Enden und Richtungen (kleinste Quadrate über die beiden Hebellängen).
fn solve(pts: &[P], u: &[f32], t0: P, t1: P, total: f32) -> Curve {
    let (a, b) = (pts[0], pts[pts.len() - 1]);
    let (mut c00, mut c01, mut c11, mut x0, mut x1) = (0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32);
    for (p, &t) in pts.iter().zip(u) {
        let s = 1.0 - t;
        let (b0, b1, b2, b3) = (s * s * s, 3.0 * s * s * t, 3.0 * s * t * t, t * t * t);
        let (v0, v1) = (mul(t0, b1), mul(t1, b2));
        let rest = sub(*p, add(mul(a, b0 + b1), mul(b, b2 + b3)));
        c00 += dot(v0, v0);
        c01 += dot(v0, v1);
        c11 += dot(v1, v1);
        x0 += dot(v0, rest);
        x1 += dot(v1, rest);
    }
    let det = c00 * c11 - c01 * c01;
    let (mut l0, mut l1) = ((x0 * c11 - x1 * c01) / det, (c00 * x1 - c01 * x0) / det);
    // unbrauchbare Hebel (rückwärts oder weit über das Ziel hinaus): Drittel der Weglänge
    if !(l0 > total * 0.05 && l1 > total * 0.05 && l0 < total * 0.75 && l1 < total * 0.75) {
        (l0, l1) = (total / 3.0, total / 3.0);
    }
    [a, add(a, mul(t0, l0)), add(b, mul(t1, l1)), b]
}

/// Ein Newton-Schritt zur Stelle der Kurve, die `p` am nächsten liegt.
fn nearer(c: &Curve, t: f32, p: P) -> f32 {
    let s = 1.0 - t;
    let d = sub(crate::route::at(c, t), p);
    let (e0, e1, e2) = (sub(c[1], c[0]), sub(c[2], c[1]), sub(c[3], c[2]));
    let d1 = mul(add(add(mul(e0, s * s), mul(e1, 2.0 * s * t)), mul(e2, t * t)), 3.0);
    let d2 = mul(add(mul(sub(e1, e0), s), mul(sub(e2, e1), t)), 6.0);
    let q = dot(d1, d1) + dot(d, d2);
    if q.abs() < 1e-6 { t } else { (t - dot(d, d1) / q).clamp(0.0, 1.0) }
}
