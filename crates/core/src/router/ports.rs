//! Anschlüsse an Rechtecken und die Einstiege: Beziehung (`connect`) und Ast (`branch`).

use super::*;

/// Außenrichtung je Seite: links, rechts, oben, unten.
pub(crate) const NORMALS: [P; 4] = [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)];

/// Aufschlag für eine Seite, an der Äste hängen.
const BUSY: f32 = 110.0;
/// Gerades Stück nach dem Anfang und vor der Pfeilspitze.
const LEAD_OUT: f32 = 12.0;
const LEAD_IN: f32 = 24.0;

/// Ein Ende einer Beziehung.
pub(crate) struct End {
    pub rect: Rect,
    /// Seiten, an denen Äste hängen
    pub busy: [bool; 4],
    /// Stellen am Rand, an denen schon Linien ansetzen
    pub used: Vec<P>,
    /// Abstand der Linie zum Rand (Platz für die Pfeilspitze)
    pub gap: f32,
    /// runder Punkt: nur nahe der Seitenmitte ansetzen, sonst hinge die Linie in der Luft
    pub round: bool,
    /// Halbmesser der Ecken: außerhalb des geraden Stücks rückt der Ansatz mit der Rundung nach innen
    pub corner: f32,
    /// von Hand festgelegte Seite
    pub fixed: Option<usize>,
}

/// Mögliche Anschlussstelle.
pub(super) struct Slot {
    pub(super) at: P,
    pub(super) side: usize,
    pub(super) cost: f32,
}

/// Bis zu drei Stellen je Seite, die beste jeder Seite zuerst.
pub(super) fn slots(e: &End, toward: P, others: &[Rect]) -> Vec<Slot> {
    let c = e.rect.center();
    let mut out = Vec::new();
    for (side, n) in NORMALS.into_iter().enumerate().filter(|(s, _)| e.fixed.is_none_or(|f| f == *s)) {
        let flat = n.0 == 0.0;
        // Abstand der Stellen, größter Versatz zur Mitte und Wunschstelle
        let (gap, reach, want) = if flat {
            let reach = e.rect.w * if e.round { 0.1 } else { 0.36 };
            (12.0, reach, ((toward.0 - c.0) * 0.5).clamp(-reach * 0.6, reach * 0.6))
        } else {
            let reach = if e.round { e.rect.h * 0.1 } else { (e.rect.h * 0.5 - 5.0).max(0.0) };
            (8.0, reach, 0.0)
        };
        let straight = (if flat { e.rect.w } else { e.rect.h }) / 2.0 - e.corner;
        let place = |o: f32| {
            let past = (o.abs() - straight).clamp(0.0, e.corner);
            let inset = e.corner - (e.corner * e.corner - past * past).sqrt();
            if flat { (c.0 + o, c.1 + n.1 * (e.rect.h / 2.0 - inset + e.gap)) } else { (c.0 + n.0 * (e.rect.w / 2.0 - inset + e.gap), c.1 + o) }
        };
        // wie viele Linien setzen an dieser Seite näher als `gap` an?
        let taken = |p: P| e.used.iter().filter(|u| (if flat { u.0 - p.0 } else { u.1 - p.1 }).abs() < gap * 0.9 && (if flat { u.1 - p.1 } else { u.0 - p.0 }).abs() < 8.0).count();
        let mut here: Vec<Slot> = (-6..=6)
            .map(|k| want + k as f32 * gap)
            .filter(|o| o.abs() <= reach.max(0.01))
            .map(|o| {
                let at = place(o);
                // vor der Seite muss Platz für das gerade Stück sein
                let stub = add(at, mul(n, LEAD_OUT + 4.0));
                let shut = others.iter().any(|r| crate::route::seg_hits(at, stub, grow(*r, 1.0)));
                Slot { at, side, cost: (o - want).abs() * 0.7 + taken(at) as f32 * 220.0 + if shut { 2500.0 } else { 0.0 } + if e.busy[side] { BUSY } else { 0.0 } }
            })
            .collect();
        here.sort_by(|a, b| a.cost.total_cmp(&b.cost));
        here.truncate(3);
        out.extend(here);
    }
    out
}

/// Bogen zwischen zwei Anschlüssen: senkrecht heraus und senkrecht hinein.
fn arc(s: P, n0: P, e: P, n1: P, wide: f32) -> Curve {
    let k = (len(sub(e, s)) * wide).clamp(14.0, 220.0);
    [s, add(s, mul(n0, k)), add(e, mul(n1, k)), e]
}

/// Vorläufiger Bogen einer Beziehung, ohne auf andere Punkte und Linien zu achten.
pub(crate) fn sketch(from: &End, to: &End) -> Option<Path> {
    let (sa, sb) = (slots(from, to.rect.center(), &[]), slots(to, from.rect.center(), &[]));
    let pairs = sa.iter().flat_map(|a| sb.iter().map(move |b| (a, b)));
    pairs
        .map(|(a, b)| {
            let c = arc(a.at, NORMALS[a.side], b.at, NORMALS[b.side], 0.42);
            (a.cost + b.cost + shape(&crate::route::sample(&c, 12)), c)
        })
        .min_by(|x, y| x.0.total_cmp(&y.0))
        .map(|(_, c)| vec![c])
}

/// Beziehung zwischen zwei Punkten. `scene.rects` darf die beiden Punkte enthalten.
/// Mit `simple` nur der beste einfache Bogen, ohne Wegsuche.
pub(crate) fn connect(scene: &Scene, from: &End, to: &End, simple: bool) -> Option<Path> {
    let others: Vec<Rect> = scene.rects.iter().copied().filter(|r| !same(*r, from.rect) && !same(*r, to.rect)).collect();
    let index = LineIndex::new(scene.lines);
    let own = [from.rect, to.rect];
    let note = |p: &[Curve]| rate(p, &others, scene.frames, own, &index);
    let (ca, cb) = (from.rect.center(), to.rect.center());
    let (sa, sb) = (slots(from, cb, &others), slots(to, ca, &others));
    // 1. einfache Bögen zwischen den besten Stellen je zweier Seiten, die schönsten zuerst
    let best_of = |s: &[Slot]| -> Vec<usize> { (0..s.len()).filter(|&i| i == 0 || s[i - 1].side != s[i].side).collect() };
    let mut arcs = Vec::new();
    for &i in &best_of(&sa) {
        for &j in &best_of(&sb) {
            let (a, b) = (&sa[i], &sb[j]);
            for wide in [0.2, 0.3, 0.42, 0.58, 0.8] {
                let c = arc(a.at, NORMALS[a.side], b.at, NORMALS[b.side], wide);
                arcs.push((a.cost + b.cost + shape(&dense(&[c])), a.cost + b.cost, c));
            }
        }
    }
    arcs.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut best: Option<(f32, bool, Path)> = None;
    for (least, gates, c) in arcs {
        if best.as_ref().is_some_and(|b| b.0 <= least) {
            break;
        }
        // schlechter als der beste bisher: nicht zu Ende bewerten
        let enough = |sum: f32| best.as_ref().is_some_and(|b| sum + gates >= b.0);
        let Some(r) = rate_below(&[c], &others, scene.frames, own, &index, &enough) else { continue };
        let total = r.total + gates;
        if best.as_ref().is_none_or(|b| total < b.0) {
            best = Some((total, r.clean, vec![c]));
        }
    }
    let direct = len(sub(cb, ca));
    if simple || best.as_ref().is_some_and(|b| b.1 && b.0 < direct * 1.35 + 130.0) {
        return best.map(|b| b.2);
    }
    // 2. Wegsuche und elastisches Band
    let span = union(from.rect, to.rect);
    let field = Field::new(grow(span, 120.0 + 0.3 * span.w.max(span.h)), scene);
    let gates = |s: &[Slot], lead: f32, sign: f32| -> Vec<Gate> { s.iter().map(|s| Gate { at: add(s.at, mul(NORMALS[s.side], lead)), dir: mul(NORMALS[s.side], sign), cost: s.cost }).collect() };
    let (starts, goals) = (gates(&sa, LEAD_OUT + 6.0, 1.0), gates(&sb, LEAD_IN + 2.0, -1.0));
    if let Some((i, j, cells)) = search(&field, &starts, &goals) {
        let (a, b) = (&sa[i], &sb[j]);
        let mut poly = vec![a.at, starts[i].at];
        // die äußeren Zellen liegen auf den geraden Stücken selbst
        poly.extend(cells.iter().skip(1).take(cells.len().saturating_sub(2)));
        poly.extend([goals[j].at, b.at]);
        let walls: Vec<Rect> = others.iter().map(|r| grow(*r, CLEAR)).chain(own.iter().map(|r| grow(*r, 3.0))).chain(scene.frames.iter().copied()).collect();
        for p in bands(&poly, (NORMALS[a.side], LEAD_OUT), (mul(NORMALS[b.side], -1.0), LEAD_IN), &walls, &index) {
            let r = note(&p);
            let total = r.total + a.cost + b.cost;
            if best.as_ref().is_none_or(|b| total < b.0) {
                best = Some((total, r.clean, p));
            }
            // die weiteste Fassung zuerst: stößt sie nirgends an und kreuzt nicht mehr als der
            // gefundene Weg, wird keine engere schöner
            if !r.touch && r.crossed <= index.crossings(&poly) {
                break;
            }
        }
    }
    best.map(|b| b.2)
}

/// Note eines fertigen Wegs in dieser Umgebung, zum Vergleich zweier Wege derselben Beziehung.
pub(crate) fn score(scene: &Scene, from: &End, to: &End, path: &[Curve]) -> f32 {
    let others: Vec<Rect> = scene.rects.iter().copied().filter(|r| !same(*r, from.rect) && !same(*r, to.rect)).collect();
    let index = LineIndex::new(scene.lines);
    let taken = |end: &End, p: P| end.used.iter().filter(|u| len(sub(**u, p)) < 7.0).count() as f32 * 220.0;
    let ends = path.first().zip(path.last()).map_or(0.0, |(a, b)| taken(from, a[0]) + taken(to, b[3]));
    rate(path, &others, scene.frames, [from.rect, to.rect], &index).total + ends
}

/// Glatte Fassungen eines gefundenen Wegs, von weiten zu engeren Bögen (erst auf Abruf berechnet).
fn bands<'a>(poly: &'a [P], (d0, l0): (P, f32), (d1, l1): (P, f32), walls: &'a [Rect], index: &'a LineIndex) -> impl Iterator<Item = Path> + 'a {
    let total: f32 = poly.windows(2).map(|w| len(sub(w[1], w[0]))).sum();
    let soft = (total * 0.2).clamp(24.0, 130.0);
    [1.0, 0.4, 0.15].into_iter().map(move |k| fit(&relax(poly, Lead { dir: d0, len: l0 }, Lead { dir: d1, len: l1 }, walls, index, soft * k), d0, mul(d1, -1.0)))
}

/// Ast vom festen Anfang `a` (Richtung `da`) zum festen Ende `b` (Ankunftsrichtung `db`),
/// wenn eine einfache Kurve nicht ohne Berührung auskommt. `parent`/`child` dürfen in
/// `scene.rects` stehen.
pub(crate) fn branch(scene: &Scene, a: P, da: P, parent: Rect, b: P, db: P, child: Rect) -> Option<Path> {
    let others: Vec<Rect> = scene.rects.iter().copied().filter(|r| !same(*r, parent) && !same(*r, child)).collect();
    let index = LineIndex::new(scene.lines);
    let span = union(bounds_of([a, b]), union(parent, child));
    let field = Field::new(grow(span, 60.0 + 0.25 * span.w.max(span.h)), scene);
    let (s, e) = (add(a, mul(da, 14.0)), sub(b, mul(db, 14.0)));
    let (_, _, cells) = search(&field, &[Gate { at: s, dir: da, cost: 0.0 }], &[Gate { at: e, dir: db, cost: 0.0 }])?;
    let mut poly = vec![a, s];
    poly.extend(cells.iter().skip(1).take(cells.len().saturating_sub(2)));
    poly.extend([e, b]);
    let walls: Vec<Rect> = others.iter().map(|r| grow(*r, CLEAR)).chain([parent, child].map(|r| grow(r, 3.0))).collect();
    let mut path = bands(&poly, (da, 4.0), (db, 4.0), &walls, &index).map(|p| (rate(&p, &others, &[], [parent, child], &index).total, p)).min_by(|x, y| x.0.total_cmp(&y.0))?.1;
    // mindestens zwei Teile: daran erkennt die Oberfläche einen Umweg (auch bei geraden Aststilen)
    if let [c] = path[..] {
        path = halves(&c).to_vec();
    }
    Some(path)
}

/// Teilt eine Kurve in der Mitte, ohne ihre Form zu ändern.
fn halves(c: &Curve) -> [Curve; 2] {
    let mid = |p: P, q: P| mul(add(p, q), 0.5);
    let (ab, bc, cd) = (mid(c[0], c[1]), mid(c[1], c[2]), mid(c[2], c[3]));
    let (abc, bcd) = (mid(ab, bc), mid(bc, cd));
    let m = mid(abc, bcd);
    [[c[0], ab, abc, m], [m, bcd, cd, c[3]]]
}

pub(super) fn same(a: Rect, b: Rect) -> bool {
    (a.x - b.x).abs() < 0.01 && (a.y - b.y).abs() < 0.01 && (a.w - b.w).abs() < 0.01 && (a.h - b.h).abs() < 0.01
}
