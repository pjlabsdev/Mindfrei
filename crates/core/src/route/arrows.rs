//! Beziehungspfeile: Anschlüsse, Bögen und Griffe.

use super::*;
use crate::look::{ArrowLook, LineShape};
use crate::router::{connect, elbow, score, sketch, stepped, straight, through, End, Scene, NORMALS};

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
    layout.frames.iter().filter(move |f| !has(f.id, from) && !has(f.id, to)).flat_map(|f| f.tiles())
}

/// Punkte, an denen die Beziehung `a` in dieser Anordnung ansetzt: Ist ein Ende eingeklappt, sein
/// nächstes sichtbares Oberthema. `None`, wenn nichts zu sehen ist oder beide Enden dort
/// zusammenfallen.
pub fn arrow_ends(layout: &Layout, map: &Map, a: &crate::model::Arrow) -> Option<(NodeId, NodeId)> {
    let shown = |mut id: NodeId| {
        while layout.get(id).is_none() {
            id = map.nodes.get(id)?.parent?;
        }
        Some(id)
    };
    let (from, to) = (shown(a.from)?, shown(a.to)?);
    (from != to).then_some((from, to))
}

/// Feste Linien der Zeichnung mit ihren beiden Punkten: geführte Äste, Listenwinkel, eigene
/// Kanten der Anordnung und Zeitachsen (Gitter und Ringe nicht: die lassen sich nicht umgehen).
pub(super) struct Drawn {
    ends: Option<(NodeId, NodeId)>,
    bounds: Rect,
    pts: Vec<P>,
}

pub(super) fn drawn(layout: &Layout, map: &Map, edges: &[EdgeMemo]) -> Vec<Drawn> {
    let mut out = Vec::new();
    // je Liste: wie weit ihr Stamm schon gezeichnet ist
    let mut trunk: HashMap<(NodeId, bool), f32> = HashMap::new();
    let mut push = |ends, pts: Vec<P>| {
        if let Some(bounds) = path_box_of(pts.iter()) {
            out.push(Drawn { ends, bounds, pts });
        }
    };
    for (i, p) in layout.placed.iter().enumerate() {
        let Some(par) = map.nodes[p.id].parent else { continue };
        if let Some(pts) = layout.link(p.id) {
            push(Some((par, p.id)), pts.to_vec());
        } else if let Some(path) = &edges[i].path {
            push(Some((par, p.id)), trace(path));
        } else if let (Dir::List | Dir::ListUp, Some(pp)) = (p.dir, layout.get(par)) {
            // der Stamm ist allen Unterpunkten gemeinsam: jeder trägt nur sein Stück ab dem vorigen bei
            if let Some((a, b)) = edge_points(pp, p, &map.style) {
                let up = p.dir == Dir::ListUp;
                let to = trunk.entry((par, up)).or_insert(a.1);
                if (*to < b.1) != up {
                    push(None, vec![(a.0, *to), (a.0, b.1)]);
                    *to = b.1;
                }
                push(Some((par, p.id)), vec![(a.0, b.1), b]);
            }
        }
    }
    for a in &layout.axes {
        push(None, a.clone());
    }
    out
}

/// Linienzug eines Wegs, etwa alle zwölf Einheiten ein Punkt.
pub(super) fn trace(path: &Path) -> Vec<P> {
    let mut out = Vec::new();
    for (k, c) in path.iter().enumerate() {
        let d = |p: P, q: P| ((p.0 - q.0).powi(2) + (p.1 - q.1).powi(2)).sqrt();
        let n = ((d(c[0], c[1]) + d(c[1], c[2]) + d(c[2], c[3])) / 12.0).clamp(4.0, 120.0) as usize;
        out.extend(sample(c, n).into_iter().skip(usize::from(k > 0)));
    }
    out
}

/// Weg einer Beziehung um Punkte, Äste und die übrigen Beziehungen (`others`, je Linienzug)
/// herum. `simple`: nur der beste einfache Bogen, ohne Wegsuche.
pub(super) fn route_arrow(layout: &Layout, map: &Map, drawn: &[Drawn], others: &[Option<Vec<P>>], i: usize, simple: bool, keep: Option<&Path>) -> Option<Path> {
    let a = &map.arrows[i];
    let (ia, ib) = arrow_ends(layout, map, a)?;
    let (pa, pb) = (layout.get(ia)?, layout.get(ib)?);
    let area = arrow_area(pa.rect, pb.rect, None);
    let mut rects: Vec<Rect> = layout.placed.iter().flat_map(|p| [Some(p.rect), p.callout]).flatten().chain(layout.summaries.iter().map(|s| s.label)).filter(|r| overlaps(*r, area)).collect();
    rects.retain(|r| r.w > 0.0 && r.h > 0.0);
    let frames: Vec<Rect> = foreign_frames(layout, map, ia, ib).filter(|r| overlaps(*r, area)).collect();
    let mut lines: Vec<(P, P)> = Vec::new();
    let near = |lines: &mut Vec<(P, P)>, pts: &[P]| lines.extend(pts.windows(2).map(|w| (w[0], w[1])).filter(|w| overlaps(seg_rect(w.0, w.1), area)));
    // Stellen, an denen an den beiden Punkten schon Linien ansetzen
    let (mut used_a, mut used_b) = (Vec::new(), Vec::new());
    for d in drawn.iter().filter(|d| overlaps(d.bounds, area)) {
        near(&mut lines, &d.pts);
        if let (Some((par, child)), Some(&f), Some(&l)) = (d.ends, d.pts.first(), d.pts.last()) {
            for (id, used) in [(ia, &mut used_a), (ib, &mut used_b)] {
                used.extend([(par, f), (child, l)].iter().filter(|e| e.0 == id).map(|e| e.1));
            }
        }
    }
    for (b, pts) in map.arrows.iter().zip(others).enumerate().filter(|(j, _)| *j != i).map(|(_, x)| x) {
        let Some(pts) = pts else { continue };
        near(&mut lines, pts);
        if let (Some(&f), Some(&l)) = (pts.first(), pts.last()) {
            let Some((bf, bt)) = arrow_ends(layout, map, b) else { continue };
            for (id, used) in [(ia, &mut used_a), (ib, &mut used_b)] {
                used.extend([(bf, f), (bt, l)].iter().filter(|e| e.0 == id).map(|e| e.1));
            }
        }
    }
    let round = matches!(layout.kind, crate::model::LayoutKind::Bubble);
    let look = ArrowLook::of(a);
    let side = |k: usize| look.sides[k].map(usize::from);
    let from = End { fixed: side(0), rect: pa.rect, busy: busy_sides(layout, map, ia), used: used_a, gap: 0.0, round, corner: corner(map, pa) };
    let to = End { fixed: side(1), rect: pb.rect, busy: busy_sides(layout, map, ib), used: used_b, gap: 4.0, round, corner: corner(map, pb) };
    let scene = Scene { rects: &rects, frames: &frames, lines: &lines };
    // von Hand gebogene Beziehungen bleiben, wie sie waren
    match look.shape {
        LineShape::Straight if a.bend.is_none() => return straight(&scene, &from, &to),
        LineShape::Elbow if a.bend.is_none() => return elbow(&scene, &from, &to, look.mid),
        _ => {}
    }
    let found = connect(&scene, &from, &to, simple);
    // ein weiterer Durchgang nimmt den neuen Weg nur, wenn er besser ist als der alte
    match (keep, found) {
        (Some(old), Some(new)) => Some(if score(&scene, &from, &to, old) <= score(&scene, &from, &to, &new) { old.clone() } else { new }),
        (_, found) => found,
    }
}

/// Eckenhalbmesser eines Punkts: Kapseln sind an den Seiten halbrund. Designs zeichnen ihre
/// Formen selbst, dort bleibt es beim Rechteck.
fn corner(map: &Map, p: &crate::layout::Placed) -> f32 {
    let style = &map.style;
    let shape = match p.depth {
        0 => None,
        1 => style.main_shape,
        _ => Some(style.shape),
    };
    if style.design.is_none() && shape == Some(Shape::Capsule) {
        p.rect.h.min(p.rect.w) / 2.0
    } else {
        0.0
    }
}

/// Vorläufiger Weg einer Beziehung: ein Bogen, der nur seine beiden Punkte kennt.
pub(super) fn sketch_arrow(layout: &Layout, map: &Map, i: usize) -> Option<Path> {
    let (ia, ib) = arrow_ends(layout, map, &map.arrows[i])?;
    let round = matches!(layout.kind, crate::model::LayoutKind::Bubble);
    let sides = ArrowLook::of(&map.arrows[i]).sides;
    let end = |id, gap, k: usize| {
        let p = layout.get(id)?;
        Some(End { fixed: sides[k].map(usize::from), rect: p.rect, busy: busy_sides(layout, map, id), used: Vec::new(), gap, round, corner: corner(map, p) })
    };
    shaped(&map.arrows[i], sketch(&end(ia, 0.0, 0)?, &end(ib, 4.0, 1)?)?)
}

/// Weg einer Beziehung (Weltkoordinaten), wie ihn die Anordnung berechnet hat.
pub fn arrow_path(layout: &Layout, i: usize) -> Option<&Path> {
    layout.arrow_paths.get(i)?.as_ref()
}

/// Ziehpunkte einer Beziehung als eine Kurve: Anfang, erster und letzter Ziehpunkt, Ende.
pub fn arrow_curve(layout: &Layout, _map: &Map, i: usize) -> Option<Curve> {
    arrow_path(layout, i).and_then(handle_of)
}

/// Eine Kurve aus Anfang und Ende eines mehrteiligen Wegs (für die Ziehpunkte): gleiche
/// Richtungen an den Enden, die Ziehpunkte auf etwa einem Drittel der Weglänge.
pub fn handle_of(p: &Path) -> Option<Curve> {
    let (f, l) = (p.first()?, p.last()?);
    if p.len() == 1 {
        return Some(*f);
    }
    let dist = |a: P, b: P| ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt();
    let total: f32 = trace(p).windows(2).map(|w| dist(w[0], w[1])).sum();
    let pull = |a: P, b: P| {
        let k = total * 0.3 / dist(a, b).max(1e-3);
        (a.0 + (b.0 - a.0) * k, a.1 + (b.1 - a.1) * k)
    };
    Some([f[0], pull(f[0], f[1]), pull(l[3], l[2]), l[3]])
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

/// Von Hand geführte Beziehung: durch ihre Wegpunkte oder mit ihren Ziehpunkten gebogen.
pub(super) fn hand_arrow(layout: &Layout, map: &Map, i: usize) -> Option<Path> {
    let look = ArrowLook::of(map.arrows.get(i)?);
    if look.via.is_empty() {
        return bent_arrow(layout, map, i);
    }
    via_arrow(layout, map, i, &look)
}

/// Mitte zwischen den beiden Punkten einer Beziehung: Von dort aus zählen ihre Wegpunkte.
pub fn via_origin(layout: &Layout, map: &Map, i: usize) -> Option<P> {
    let (from, to) = arrow_ends(layout, map, map.arrows.get(i)?)?;
    let (a, b) = (layout.get(from)?.rect.center(), layout.get(to)?.rect.center());
    Some(((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0))
}

/// Weg durch die Wegpunkte, in der Form der Beziehung.
fn via_arrow(layout: &Layout, map: &Map, i: usize, look: &ArrowLook) -> Option<Path> {
    let (from, to) = arrow_ends(layout, map, &map.arrows[i])?;
    let (ra, rb) = (layout.get(from)?.rect, layout.get(to)?.rect);
    let origin = via_origin(layout, map, i)?;
    let via: Vec<P> = look.via.points().iter().map(|p| (origin.0 + p.0, origin.1 + p.1)).collect();
    let (first, last) = (*via.first()?, *via.last()?);
    let side = |k: usize, r: Rect, toward: P| look.sides[k].map(usize::from).map_or_else(|| side_toward(r, toward), |s| NORMALS[s]);
    let (na, nb) = (side(0, ra, first), side(1, rb, last));
    let mut pts = vec![port(ra, na, first, 0.0)];
    pts.extend(via);
    pts.push(port(rb, nb, last, 4.0));
    Some(through(&pts, na, nb, look.shape))
}

/// Von Hand gebogene Beziehung.
pub(super) fn bent_arrow(layout: &Layout, map: &Map, i: usize) -> Option<Path> {
    let a = map.arrows.get(i)?;
    let (ca, cb, bend) = (layout.get(a.from)?.rect.center(), layout.get(a.to)?.rect.center(), a.bend?);
    let curve = with_controls(layout, map, i, (ca.0 + bend[0].0, ca.1 + bend[0].1), (cb.0 + bend[1].0, cb.1 + bend[1].1))?;
    shaped(a, vec![curve])
}

/// Ein fertiger Bogen in der Form der Beziehung: gewinkelte werden zu Stufen.
fn shaped(a: &crate::model::Arrow, path: Path) -> Option<Path> {
    let look = ArrowLook::of(a);
    match look.shape {
        LineShape::Elbow => stepped(&path, look.mid),
        _ => Some(path),
    }
}

/// Beziehung mit gegebenen Ziehpunkten: Endpunkte auf der Seite, zu der der Ziehpunkt zeigt – in
/// deren Mitte, nicht an der Ecke.
fn with_controls(layout: &Layout, map: &Map, i: usize, c1: P, c2: P) -> Option<Curve> {
    let a = map.arrows.get(i)?;
    let (ra, rb) = (layout.get(a.from)?.rect, layout.get(a.to)?.rect);
    Some([port(ra, side_toward(ra, c1), c1, 0.0), c1, c2, port(rb, side_toward(rb, c2), c2, 4.0)])
}

/// Beziehung an ihrer Mitte ziehen: Ziehpunkte, mit denen die Kurve (anfangs `start`) bei `t` durch
/// `through` läuft. Beim Biegen wandern auch die Enden an ihren Punkten, deshalb schrittweise.
pub fn pull_arrow(layout: &Layout, map: &Map, i: usize, start: &Curve, t: f32, through: P) -> Option<Bend> {
    let off = |c: &Curve| {
        let q = at(c, t);
        (q.0 - through.0).powi(2) + (q.1 - through.1).powi(2)
    };
    let mut c = with_controls(layout, map, i, start[1], start[2])?;
    let mut best = c;
    for _ in 0..12 {
        let p = pull(&c, t, through);
        c = with_controls(layout, map, i, p[1], p[2])?;
        if off(&c) < off(&best) {
            best = c;
        }
    }
    arrow_bend_of(layout, map, i, &best)
}

/// Gespeicherte Ziehpunkte einer Beziehung aus einer Kurve (relativ zu den Punktmitten).
pub fn arrow_bend_of(layout: &Layout, map: &Map, i: usize, c: &Curve) -> Option<[P; 2]> {
    let a = map.arrows.get(i)?;
    let ca = layout.get(a.from)?.rect.center();
    let cb = layout.get(a.to)?.rect.center();
    Some([(c[1].0 - ca.0, c[1].1 - ca.1), (c[2].0 - cb.0, c[2].1 - cb.1)])
}
