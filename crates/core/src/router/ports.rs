//! Anschlüsse an Rechtecken und die öffentlichen Einstiege.

use super::*;

pub(super) fn seg_dist(p: P, a: P, b: P) -> f32 {
    seg_near(p, a, b).0
}

/// Seite von `r`, an der `p` liegt: 0 links, 1 rechts, 2 oben, 3 unten.
pub(super) fn side_index(r: Rect, p: P) -> usize {
    let c = r.center();
    // außerhalb: Seite nach der Lage zur Mitte; innen: nächster Rand
    let (dx, dy) = ((p.0 - c.0) / r.w.max(1.0), (p.1 - c.1) / r.h.max(1.0));
    if !r.contains(p.0, p.1) {
        return if dx.abs() >= dy.abs() { if dx < 0.0 { 0 } else { 1 } } else if dy < 0.0 { 2 } else { 3 };
    }
    let d = [(p.0 - r.x).abs(), (r.right() - p.0).abs(), (p.1 - r.y).abs(), (r.bottom() - p.1).abs()];
    (0..4).min_by(|&a, &b| d[a].total_cmp(&d[b])).unwrap_or(0)
}

pub(super) const NORMALS: [P; 4] = [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)];

/// Richtung senkrecht aus der Seite von `r`, an der `p` liegt (Anschluss wie an einem Port).
pub(super) fn side_normal(r: Rect, p: P) -> P {
    NORMALS[side_index(r, p)]
}

pub(super) fn same(a: Rect, b: Rect) -> bool {
    (a.x - b.x).abs() < 0.01 && (a.y - b.y).abs() < 0.01 && (a.w - b.w).abs() < 0.01 && (a.h - b.h).abs() < 0.01
}

/// Schnittpunkt der Linie von der Mitte von `r` nach `toward` mit dem (leicht erweiterten) Rand.
pub fn border_point(r: Rect, toward: P, gap: f32) -> P {
    let c = r.center();
    let (dx, dy) = (toward.0 - c.0, toward.1 - c.1);
    if dx.abs() < 1e-3 && dy.abs() < 1e-3 {
        return c;
    }
    let sx = if dx.abs() > 1e-3 { (r.w / 2.0 + gap) / dx.abs() } else { f32::INFINITY };
    let sy = if dy.abs() > 1e-3 { (r.h / 2.0 + gap) / dy.abs() } else { f32::INFINITY };
    let s = sx.min(sy);
    (c.0 + dx * s, c.1 + dy * s)
}

/// Nächster Punkt am (um `gap` erweiterten) Rand von `r` zu `p` – dort setzt die Linie an,
/// ohne quer über den Punkt oder seine Nachbarn zu laufen.
pub(super) fn attach(r: Rect, p: P, gap: f32) -> P {
    let g = grow(r, gap);
    if !g.contains(p.0, p.1) {
        return (p.0.clamp(g.x, g.right()), p.1.clamp(g.y, g.bottom()));
    }
    border_point(r, p, gap)
}

/// Stelle `p` am Rand von `r` in den mittleren Teil ihrer Seite rücken (keine Ecken).
pub(super) fn mid_port(r: Rect, p: P, gap: f32, busy: [bool; 4]) -> P {
    let mut k = side_index(r, p);
    if busy[k] {
        // nächste freie Seite (zuerst die quer liegenden)
        let order: [usize; 3] = if k < 2 { [2, 3, 1 - k] } else { [0, 1, 5 - k] };
        if let Some(&f) = order.iter().find(|&&o| !busy[o]) {
            k = f;
        }
    }
    let n = NORMALS[k];
    let c = r.center();
    if n.0 != 0.0 {
        let zone = (r.h * 0.2).min(6.0);
        (if n.0 < 0.0 { r.x - gap } else { r.right() + gap }, p.1.clamp(c.1 - zone, c.1 + zone))
    } else {
        let zone = r.w * 0.25;
        (p.0.clamp(c.0 - zone, c.0 + zone), if n.1 < 0.0 { r.y - gap } else { r.bottom() + gap })
    }
}

/// Linie zwischen zwei Punkten (Beziehung): beginnt an einer freien Stelle rund um `from`,
/// endet am Rand von `to`, weicht allen `scene.rects` aus und meidet `scene.lines`.
/// `from` und `to` dürfen in `scene.rects` stehen.
pub fn connect(scene: &Scene, from: Rect, to: Rect, busy_from: [bool; 4], busy_to: [bool; 4]) -> Option<Path> {
    let others: Vec<Rect> = scene.rects.iter().copied().filter(|r| !same(*r, from) && !same(*r, to)).collect();
    let mut rects = others.clone();
    rects.push(from);
    rects.push(to);
    let sc = Scene { rects: &rects, lines: scene.lines };
    let span = union(from, to);
    let margin = 100.0 + 0.25 * span.w.max(span.h);
    // Startstellen: ein Ring rund um den Anfangspunkt
    let ring = grow(from, CLEAR + 10.0);
    let mut start = Vec::new();
    // nur der mittlere Teil jeder Seite: Linien treten nicht an Ecken aus
    for k in 3..=9 {
        let t = k as f32 / 12.0;
        // Seiten, an denen Äste hängen, bleiben frei
        let side = [(ring.x, ring.y + ring.h * t), (ring.right(), ring.y + ring.h * t), (ring.x + ring.w * t, ring.y), (ring.x + ring.w * t, ring.bottom())];
        start.extend((0..4).filter(|&k| !busy_from[k]).map(|k| side[k]));
    }
    for grow_by in [margin, margin * 3.0] {
        let Some(pts) = find_points(&sc, grow(span, grow_by), &start, None, None, Goal::Around(to, busy_to)) else { continue };
        // Anschluss am Anfang zur gewählten Startstelle (auch wenn sie schon am Ziel liegt)
        let Some(&p0) = pts.first() else { continue };
        let mut all = vec![mid_port(from, attach(from, p0, 2.0), 2.0, busy_from)];
        all.extend(pts.iter().copied());
        let last = *all.last()?;
        all.push(mid_port(to, attach(to, last, 4.0), 4.0, busy_to));
        all.dedup_by(|a, b| len(sub(*a, *b)) < 1.0);
        // Wegmarken dicht am Rand machen Knicke: weglassen, wenn die Strecke ohne sie frei bleibt
        let free = |a: P, b: P| !others.iter().any(|r| crate::route::seg_hits(a, b, grow(*r, CLEAR))) && !scene.lines.iter().any(|&(c, d)| crate::route::seg_cross(a, b, c, d));
        if all.len() > 3 && free(all[0], all[2]) {
            all.remove(1);
        }
        let n = all.len();
        if n > 3 && free(all[n - 3], all[n - 1]) {
            all.remove(n - 2);
        }
        // Anschluss senkrecht aus der Seite des Anfangs und senkrecht in die Seite des Ziels
        let (first, last) = (all[0], *all.last()?);
        let d0 = side_normal(from, first);
        let n1 = side_normal(to, last);
        return Some(finish(&all, Some(d0), Some(mul(n1, -1.0)), &others, scene.lines, false));
    }
    None
}

/// Ast vom festen Anfang `a` (Richtung `da`) zum festen Ende `b` (Ankunftsrichtung `db`),
/// wenn eine einfache Kurve nicht ohne Berührung auskommt. `parent`/`child` dürfen in
/// `scene.rects` stehen.
pub fn branch(scene: &Scene, a: P, da: P, parent: Rect, b: P, db: P, child: Rect) -> Option<Path> {
    let others: Vec<Rect> = scene.rects.iter().copied().filter(|r| !same(*r, parent) && !same(*r, child)).collect();
    let mut rects = others.clone();
    rects.push(parent);
    rects.push(child);
    let sc = Scene { rects: &rects, lines: scene.lines };
    let s = add(a, mul(da, CLEAR + 12.0));
    // Anlauf am Ende: irgendwo auf der Geraden vor dem Ende, damit die Linie ohne Haken ankommt
    let e = sub(b, mul(db, CLEAR + 12.0));
    let e_far = sub(b, mul(db, CLEAR + 160.0));
    let span = union(Rect { x: a.0.min(b.0), y: a.1.min(b.1), w: (a.0 - b.0).abs(), h: (a.1 - b.1).abs() }, union(parent, child));
    let margin = 60.0 + 0.25 * span.w.max(span.h);
    // Äste: ein Versuch; findet sich kein Weg, bleibt die beste einfache Kurve
    for grow_by in [margin] {
        let Some(pts) = find_points(&sc, grow(span, grow_by), &[s], Some(da), Some(db), Goal::Ray(e, e_far)) else { continue };
        let mut all = vec![a];
        all.extend(pts);
        all.push(b);
        all.dedup_by(|x, y| len(sub(*x, *y)) < 1.0);
        return Some(finish(&all, Some(da), Some(db), &others, scene.lines, true));
    }
    None
}
