//! Letzter Schritt der Anordnung: freie Verschiebungen, Umrandungen, Linien und Umriss.

use super::*;

pub(super) type Links = Vec<(NodeId, Vec<(f32, f32)>)>;

/// Punkte eines Blocks mit ihren Sprechblasen, dazu der Index je Punkt.
pub(super) fn place(n: usize, items: &[(NodeId, Rect, Dir, usize)], callouts: &[(NodeId, Rect)]) -> (Vec<Placed>, Vec<Option<usize>>) {
    let mut index = vec![None; n];
    let mut placed = Vec::with_capacity(items.len());
    for &(id, rect, dir, depth) in items {
        index[id] = Some(placed.len());
        placed.push(Placed { id, rect, depth, dir, callout: None });
    }
    for &(id, r) in callouts {
        if let Some(p) = index.get(id).copied().flatten().and_then(|i| placed.get_mut(i)) {
            p.callout = Some(r);
        }
    }
    (placed, index)
}

/// Was eine Anordnung außer den Punkten festlegt.
#[derive(Default)]
pub(super) struct Extras {
    pub(super) axes: Vec<Vec<(f32, f32)>>,
    pub(super) links: Links,
    /// Gelenke der Fischgräte; ihre Linien entstehen erst aus den fertigen Lagen
    pub(super) joints: Joints,
    pub(super) panels: Vec<Panel>,
}

pub(super) fn finish(map: &Map, root: NodeId, kind: LayoutKind, all: Block, extras: Extras) -> Layout {
    let Extras { mut axes, mut links, joints, mut panels } = extras;
    let n = map.nodes.len();
    let flat = all.flat();
    let (mut placed, index) = place(n, &flat.items, &flat.callouts);
    let mut summaries = flat.summaries;
    let mut bounds = all.bbox;
    // Frei verschobene Punkte: Teilbaum um die gespeicherte Verschiebung versetzen.
    // Verschachtelte Verschiebungen addieren sich, weil jeder Nachfahre mitwandert.
    if placed.iter().any(|p| p.id != root && map.nodes[p.id].offset.is_some()) {
        let mut moved = vec![(0.0f32, 0.0f32); n];
        // `placed` ist in Vorordnung (Eltern vor Kindern) – Verschiebung von oben nach unten aufsummieren
        for p in &placed {
            let own = if p.id == root { (0.0, 0.0) } else { map.nodes[p.id].offset.unwrap_or((0.0, 0.0)) };
            let inherited = match map.nodes[p.id].parent {
                Some(par) if p.id != root && index[par].is_some() => moved[par],
                _ => (0.0, 0.0),
            };
            moved[p.id] = (inherited.0 + own.0, inherited.1 + own.1);
        }
        for p in placed.iter_mut() {
            p.shift(moved[p.id]);
        }
        for sb in summaries.iter_mut() {
            sb.shift(moved.get(sb.id).copied().unwrap_or((0.0, 0.0)));
        }
        if placed.iter().any(|p| map.nodes[p.id].boundary.is_some()) {
            settle(map, root, kind, &mut placed, &index, &mut summaries, &mut moved);
        }
        bounds = placed.iter().fold(placed[0].rect, |b, p| p.callout.map_or(union(b, p.rect), |c| union(union(b, p.rect), c)));
        for sb in &summaries {
            bounds = union(bounds, sb.label);
        }
        // eigene Kantenführung: Ende wandert mit dem Punkt, der Rest mit dem Elternpunkt
        for (id, pts) in links.iter_mut() {
            let base = map.nodes[*id].parent.map_or((0.0, 0.0), |p| moved[p]);
            let end = moved[*id];
            let last = pts.len().saturating_sub(1);
            for (i, q) in pts.iter_mut().enumerate() {
                let d = if i == last { end } else { base };
                *q = (q.0 + d.0, q.1 + d.1);
            }
        }
    }
    // Heimatlage der Mitte: Bezugspunkt freier Themen
    let mut anchor = index[root].and_then(|i| placed.get(i)).map_or((0.0, 0.0), |p| p.rect.center());
    // Das zentrale Thema bewegt sich allein: seine Äste bleiben liegen, nur ihre Linien folgen
    let center = if root == map.root && kind.center_moves_alone() { map.nodes[root].offset } else { None };
    if let (Some(d), Some(i)) = (center, index[root]) {
        placed[i].shift(d);
        bounds = placed.iter().fold(placed[0].rect, |b, p| p.callout.map_or(union(b, p.rect), |c| union(union(b, p.rect), c)));
        for sb in &summaries {
            bounds = union(bounds, sb.label);
        }
        for (_, pts) in links.iter_mut().filter(|l| map.nodes[l.0].parent == Some(root)) {
            // der Anfang geht mit, das erste Stück bleibt senkrecht
            if let Some(&home) = pts.first() {
                pts[0] = (home.0 + d.0, home.1 + d.1);
                if let Some(q) = pts.get_mut(1).filter(|q| q.0 == home.0) {
                    q.0 += d.0;
                }
            }
        }
    }
    // Linien, die ganz aus den fertigen Lagen folgen
    if kind.fishbone() {
        links = fish_links(map, &placed, &index, &joints, matches!(kind, LayoutKind::FishboneTop | LayoutKind::FishboneBottom));
    } else if kind == LayoutKind::Bubble {
        links = spokes(map, root, &placed, &index);
    }
    // nach Punkt sortiert, damit `Layout::link` schnell sucht
    links.sort_by_key(|l| l.0);
    // Verschiebung der ganzen Map
    let shift = if root == map.root { map.shift() } else { (0.0, 0.0) };
    if shift != (0.0, 0.0) {
        placed.iter_mut().for_each(|p| p.shift(shift));
        summaries.iter_mut().for_each(|s| s.shift(shift));
        for q in axes.iter_mut().flatten().chain(links.iter_mut().flat_map(|l| l.1.iter_mut())) {
            *q = (q.0 + shift.0, q.1 + shift.1);
        }
        for p in &mut panels {
            p.rect.x += shift.0;
            p.rect.y += shift.1;
        }
        bounds.x += shift.0;
        bounds.y += shift.1;
        anchor = (anchor.0 + shift.0, anchor.1 + shift.1);
    }
    for a in axes.iter().chain(links.iter().map(|l| &l.1)) {
        for &(x, y) in a {
            bounds = union(bounds, Rect { x, y, w: 0.0, h: 0.0 });
        }
    }
    bounds = panels.iter().fold(bounds, |b, p| union(b, p.rect));
    let frames = frames(map, root, kind, &placed, &summaries);
    for f in &frames {
        if f.outline.is_empty() {
            bounds = union(bounds, f.rect);
        }
        for &(x, y) in &f.outline {
            bounds = union(bounds, Rect { x, y, w: 0.0, h: 0.0 });
        }
    }
    let mut l = Layout { placed, index, bounds, kind, root, anchor, summaries, axes, links, panels, frames, curves: Default::default(), arrow_paths: Default::default(), plain_bounds: bounds, provisional: false };
    reroute(&mut l, map);
    l
}
