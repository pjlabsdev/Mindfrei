//! Beziehungspfeile: Anschlüsse, Bögen und Griffe.

use super::*;

/// Weg vorläufig mit seinen Enden mitziehen: jeder Ziehpunkt bewegt sich wie die Stelle auf dem
/// alten Rechteck, an der der Weg beginnt bzw. endet – dazwischen anteilig nach der Weglänge.
pub(super) fn stretch(path: &Path, (oa, na): (Rect, Rect), (ob, nb): (Rect, Rect)) -> Path {
    let follow = |o: Rect, n: Rect, p: P| {
        let u = if o.w > 0.0 { (p.0 - o.x) / o.w } else { 0.5 };
        let v = if o.h > 0.0 { (p.1 - o.y) / o.h } else { 0.5 };
        (n.x + u * n.w - p.0, n.y + v * n.h - p.1)
    };
    let (Some(first), Some(last)) = (path.first(), path.last()) else { return path.clone() };
    let (da, db) = (follow(oa, na, first[0]), follow(ob, nb, last[3]));
    if da == db {
        return path.iter().map(|c| c.map(|p| (p.0 + da.0, p.1 + da.1))).collect();
    }
    let pts: Vec<P> = path.iter().flatten().copied().collect();
    let mut acc = vec![0.0f32; pts.len()];
    for k in 1..pts.len() {
        acc[k] = acc[k - 1] + ((pts[k].0 - pts[k - 1].0).powi(2) + (pts[k].1 - pts[k - 1].1).powi(2)).sqrt();
    }
    let total = acc.last().copied().unwrap_or(0.0).max(1e-3);
    let mut k = 0;
    path.iter()
        .map(|c| {
            c.map(|p| {
                let t = acc[k] / total;
                k += 1;
                (p.0 + da.0 + (db.0 - da.0) * t, p.1 + da.1 + (db.1 - da.1) * t)
            })
        })
        .collect()
}

/// Umrandungen, zu denen keines der beiden Enden gehört: die Beziehung läuft außen herum.
fn foreign_frames<'a>(layout: &'a Layout, map: &'a Map, from: NodeId, to: NodeId) -> impl Iterator<Item = Rect> + 'a {
    let has = move |f: NodeId, id: NodeId| f == id || map.is_ancestor(f, id);
    layout.frames.iter().filter(move |f| f.outline.is_empty() && !has(f.id, from) && !has(f.id, to)).map(|f| f.rect)
}

/// Weg einer Beziehung bei gegebenen Hindernissen (Äste und die Beziehungen davor).
pub(super) fn route_arrow(layout: &Layout, map: &Map, obs: &Obstacles, i: usize) -> Option<Path> {
    let a = &map.arrows[i];
    let (pa, pb) = (layout.get(a.from)?, layout.get(a.to)?);
    if a.bend.is_some() {
        return simple_arrow(layout, map, i).map(|c| vec![c]);
    }
    let simple = simple_arrow(layout, map, i);
    // Bewertung: Punkte zählen stark, gekreuzte Linien weniger
    let (from, to) = (a.from, a.to);
    let score = |path: &Path| path.iter().map(|c| obs.cost(c, from, to, map)).sum::<f32>();
    let s_cost = simple.map(|c| score(&vec![c])).unwrap_or(f32::INFINITY);
    // der übliche flache Bogen, wenn er frei ist; sonst zählen Berührungen und Schönheit
    let (busy_a, busy_b) = (busy_sides(layout, map, a.from), busy_sides(layout, map, a.to));
    let flat = default_arrow(pa.rect, pb.rect, busy_a, busy_b);
    let crosses = |c: &Curve| foreign_frames(layout, map, from, to).any(|r| sample(c, 60).iter().any(|&(x, y)| r.contains(x, y)));
    if s_cost <= 0.0 && simple == Some(flat) && !crosses(&flat) {
        return simple.map(|c| vec![c]);
    }
    let span = crate::layout::union(pa.rect, pb.rect);
    let m = 300.0 + 0.6 * span.w.max(span.h);
    let area = Rect { x: span.x - m, y: span.y - m, w: span.w + 2.0 * m, h: span.h + 2.0 * m };
    let (mut rects, lines) = scene_near(layout, obs, area, &|sp, sc| sp == from || sc == from || sp == to || sc == to);
    rects.extend(foreign_frames(layout, map, from, to).filter(|r| overlaps(*r, area)));
    let eng = crate::router::connect(&crate::router::Scene { rects: &rects, lines: &lines }, pa.rect, pb.rect, busy_a, busy_b);
    let total = |p: &Path| score(p) * 8.0 + crate::router::ugliness(p);
    // durch einen Punkt hindurch ist immer schlechter als außen herum
    let through = |p: &Path| p.iter().flat_map(|c| sample(c, 60)).filter(|&(x, y)| rects.iter().any(|r| !same_rect(*r, pa.rect) && !same_rect(*r, pb.rect) && r.contains(x, y))).count();
    match (eng, simple) {
        (Some(e), Some(c)) => {
            let c = vec![c];
            let (te, tc) = (through(&e), through(&c));
            Some(if te < tc || (te == tc && total(&e) < total(&c)) { e } else { c })
        }
        (Some(e), None) => Some(e),
        (None, c) => c.map(|c| vec![c]),
    }
}

/// Weg einer Beziehung (Weltkoordinaten), wie ihn die Anordnung berechnet hat.
pub fn arrow_path(layout: &Layout, i: usize) -> Option<&Path> {
    layout.arrow_paths.get(i)?.as_ref()
}

/// Ziehpunkte einer Beziehung als eine Kurve: Anfang, erster und letzter Ziehpunkt, Ende.
pub fn arrow_curve(layout: &Layout, _map: &Map, i: usize) -> Option<Curve> {
    arrow_path(layout, i).and_then(handle_of)
}

/// Eine Kurve aus Anfang und Ende eines mehrteiligen Wegs (für die Ziehpunkte).
pub fn handle_of(p: &Path) -> Option<Curve> {
    let (f, l) = (p.first()?, p.last()?);
    Some([f[0], f[1], l[2], l[3]])
}

pub(super) fn same_rect(a: Rect, b: Rect) -> bool {
    (a.x - b.x).abs() < 0.01 && (a.y - b.y).abs() < 0.01 && (a.w - b.w).abs() < 0.01 && (a.h - b.h).abs() < 0.01
}

/// Seiten eines Punkts, an denen schon Äste ansetzen (links, rechts, oben, unten) –
/// dort soll keine Beziehung aus- oder eintreten.
pub(crate) fn busy_sides(layout: &Layout, map: &Map, id: NodeId) -> [bool; 4] {
    let mut busy = [false; 4];
    let Some(me) = layout.get(id) else { return busy };
    // eigener Ast vom Elternpunkt
    if map.nodes.get(id).and_then(|n| n.parent).is_some() {
        match me.dir {
            Dir::Right | Dir::List | Dir::ListUp | Dir::Spine => busy[0] = true,
            Dir::Left => busy[1] = true,
            Dir::Down => busy[2] = true,
            Dir::Up => busy[3] = true,
            Dir::Free => {}
        }
    }
    // Äste zu sichtbaren Unterpunkten
    for &c in map.nodes.get(id).map(|n| n.children.as_slice()).unwrap_or(&[]) {
        let Some(pc) = layout.get(c) else { continue };
        match pc.dir {
            Dir::Right | Dir::Spine => busy[1] = true,
            Dir::Left => busy[0] = true,
            Dir::Down | Dir::List => busy[3] = true,
            Dir::Up | Dir::ListUp => busy[2] = true,
            Dir::Free => {}
        }
    }
    busy
}

/// Seiten eines Punkts: Außenrichtung je Seite (links, rechts, oben, unten).
pub(super) const SIDES: [P; 4] = [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)];

/// Anschlussstelle auf einer Seite von `r` (um `gap` außerhalb): möglichst gegenüber von
/// `toward`, aber nie an einer Ecke – die Linie tritt in der Mitte der Seite senkrecht aus.
pub(super) fn port(r: Rect, side: P, toward: P, gap: f32) -> P {
    let c = r.center();
    if side.0 != 0.0 {
        let x = if side.0 < 0.0 { r.x - gap } else { r.right() + gap };
        let zone = (r.h * 0.2).min(6.0);
        (x, toward.1.clamp(c.1 - zone, c.1 + zone))
    } else {
        let y = if side.1 < 0.0 { r.y - gap } else { r.bottom() + gap };
        let zone = r.w * 0.25;
        (toward.0.clamp(c.0 - zone, c.0 + zone), y)
    }
}

/// Seite von `r`, auf die `p` zeigt (wie bei einem Strahl aus der Mitte).
pub(super) fn side_toward(r: Rect, p: P) -> P {
    let c = r.center();
    let (dx, dy) = ((p.0 - c.0) / r.w.max(1.0), (p.1 - c.1) / r.h.max(1.0));
    if dx.abs() >= dy.abs() {
        (dx.signum(), 0.0)
    } else {
        (0.0, dy.signum())
    }
}

/// Bogen zwischen zwei Anschlussstellen: senkrecht aus der Seite heraus und senkrecht in die
/// Zielseite hinein – so laufen Linien ruhig aus einem Punkt und ruhig in die Pfeilspitze.
pub(super) fn port_arc(s: P, n0: P, e: P, n1: P) -> Curve {
    let dist = ((e.0 - s.0).powi(2) + (e.1 - s.1).powi(2)).sqrt();
    let k = (dist * 0.42).clamp(28.0, 180.0);
    [s, (s.0 + n0.0 * k, s.1 + n0.1 * k), (e.0 + n1.0 * k, e.1 + n1.1 * k), e]
}

/// Alle Seitenpaare als Bögen, mit ihrem Formmaß (kurz, nicht rückwärts aus einer Seite).
pub(super) fn port_arcs(ra: Rect, rb: Rect, busy_a: [bool; 4], busy_b: [bool; 4], near: &[Rect]) -> Vec<(f32, Curve)> {
    let (ca, cb) = (ra.center(), rb.center());
    // Anschlüsse leicht zur rechten Seite der Laufrichtung: A→B und B→A liegen so nie aufeinander
    let v = (cb.0 - ca.0, cb.1 - ca.1);
    let vl = (v.0 * v.0 + v.1 * v.1).sqrt().max(1.0);
    let side = (-v.1 / vl * 40.0, v.0 / vl * 40.0);
    let mut out: Vec<(bool, f32, Curve)> = Vec::with_capacity(16);
    for (i0, n0) in SIDES.into_iter().enumerate() {
        for (i1, n1) in SIDES.into_iter().enumerate() {
            let s = port(ra, n0, (cb.0 + side.0, cb.1 + side.1), 0.0);
            let e = port(rb, n1, (ca.0 + side.0, ca.1 + side.1), 4.0);
            let d = (e.0 - s.0, e.1 - s.1);
            let c = port_arc(s, n0, e, n1);
            let pts = sample(&c, 24);
            let length: f32 = pts.windows(2).map(|w| ((w[1].0 - w[0].0).powi(2) + (w[1].1 - w[0].1).powi(2)).sqrt()).sum();
            // Seite zeigt vom Gegenüber weg: nur im Notfall
            let back = |n: P, v: P| if n.0 * v.0 + n.1 * v.1 <= 0.0 { 1.0 } else { 0.0 };
            let mut form = length + 600.0 * (back(n0, d) + back(n1, (-d.0, -d.1)));
            // läuft der Bogen durch einen der beiden Punkte selbst, ist er unbrauchbar
            let inner = pts[2..pts.len() - 2].iter().filter(|&&(x, y)| ra.contains(x, y) || rb.contains(x, y)).count();
            form += inner as f32 * 400.0;
            // Seite, an der schon ein Ast hängt: Linie würde auf dem Ast laufen (unten ausgeschlossen)
            let busy = busy_a[i0] || busy_b[i1];
            form += 450.0 * (busy_a[i0] as u8 + busy_b[i1] as u8) as f32;
            // vor der Seite muss Platz sein: das gerade Anlaufstück trifft keinen anderen Punkt
            let stub = |p: P, n: P| (1..=6).any(|k| {
                let q = (p.0 + n.0 * 3.0 * k as f32, p.1 + n.1 * 3.0 * k as f32);
                near.iter().any(|r| r.contains(q.0, q.1))
            });
            form += 2000.0 * (stub(s, n0) as u8 + stub(e, n1) as u8) as f32;
            out.push((busy, form, c));
        }
    }
    // belegte Seiten nur, wenn es gar keine freie Paarung gibt
    if out.iter().any(|o| !o.0) {
        out.retain(|o| !o.0);
    }
    let mut out: Vec<(f32, Curve)> = out.into_iter().map(|(_, f, c)| (f, c)).collect();
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out
}

/// Einfacher Bogen einer Beziehung: eigene Form oder der schönste Bogen zwischen zwei Seiten,
/// der am wenigsten Punkte durchquert.
pub(super) fn simple_arrow(layout: &Layout, map: &Map, i: usize) -> Option<Curve> {
    let a = map.arrows.get(i)?;
    let pa = layout.get(a.from)?;
    let pb = layout.get(a.to)?;
    let (ca, cb) = (pa.rect.center(), pb.rect.center());
    if let Some(bend) = a.bend {
        // Endpunkte auf der Seite, zu der der Ziehpunkt zeigt – in deren Mitte, nicht an der Ecke
        let c1 = (ca.0 + bend[0].0, ca.1 + bend[0].1);
        let c2 = (cb.0 + bend[1].0, cb.1 + bend[1].1);
        let s = port(pa.rect, side_toward(pa.rect, c1), c1, 0.0);
        let e = port(pb.rect, side_toward(pb.rect, c2), c2, 4.0);
        return Some([s, c1, c2, e]);
    }
    let (busy_a, busy_b) = (busy_sides(layout, map, a.from), busy_sides(layout, map, a.to));
    let (start, end) = (ca, cb);
    // nur Punkte in der Nähe prüfen
    let len = ((end.0 - start.0).powi(2) + (end.1 - start.1).powi(2)).sqrt();
    let reach = len * 0.6 + 200.0;
    let bx = Rect { x: start.0.min(end.0) - reach, y: start.1.min(end.1) - reach, w: (end.0 - start.0).abs() + 2.0 * reach, h: (end.1 - start.1).abs() + 2.0 * reach };
    let near: Vec<Rect> = layout
        .placed
        .iter()
        .filter(|p| p.id != a.from && p.id != a.to && p.rect.x < bx.right() && p.rect.right() > bx.x && p.rect.y < bx.bottom() && p.rect.bottom() > bx.y)
        .map(|p| p.rect)
        .chain(foreign_frames(layout, map, a.from, a.to).filter(|r| overlaps(*r, bx)))
        .collect();
    // dicht abtasten: auch das kurze Stück vor der Spitze darf durch keinen Punkt laufen
    let arcs = port_arcs(pa.rect, pb.rect, busy_a, busy_b, &near);
    let cost = |c: &Curve| {
        let pts = sample(c, 80);
        // nur Punkte, die die Kurve überhaupt erreichen kann
        let (mut x0, mut y0, mut x1, mut y1) = (f32::INFINITY, f32::INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY);
        for &(x, y) in &pts {
            (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
        }
        let reach: Vec<&Rect> = near.iter().filter(|r| r.x <= x1 && r.right() >= x0 && r.y <= y1 && r.bottom() >= y0).collect();
        pts.iter().filter(|&&(x, y)| reach.iter().any(|r| r.contains(x, y))).count() as f32
    };
    arcs.into_iter().map(|(form, c)| (cost(&c) * 300.0 + form, c)).min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, c)| c)
}

/// Der übliche Bogen einer Beziehung (ohne Ausweichen): kürzestes Seitenpaar.
pub(super) fn default_arrow(ra: Rect, rb: Rect, busy_a: [bool; 4], busy_b: [bool; 4]) -> Curve {
    port_arcs(ra, rb, busy_a, busy_b, &[])[0].1
}

/// Gespeicherte Ziehpunkte einer Beziehung aus einer Kurve (relativ zu den Punktmitten).
pub fn arrow_bend_of(layout: &Layout, map: &Map, i: usize, c: &Curve) -> Option<[P; 2]> {
    let a = map.arrows.get(i)?;
    let ca = layout.get(a.from)?.rect.center();
    let cb = layout.get(a.to)?.rect.center();
    Some([(c[1].0 - ca.0, c[1].1 - ca.1), (c[2].0 - cb.0, c[2].1 - cb.1)])
}
