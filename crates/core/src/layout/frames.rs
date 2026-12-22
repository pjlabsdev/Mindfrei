//! Umrandungen: Fläche um einen Punkt und alles, was dazugehört, und Platz darum herum.

use super::*;

/// Rand zwischen einer Umrandung und ihrem Inhalt.
pub const FRAME_PAD: f32 = 10.0;

/// Fläche der Umrandung eines Punkts.
#[derive(Clone, Debug, PartialEq)]
pub struct Frame {
    pub id: NodeId,
    pub rect: Rect,
    /// Umriss, wenn ein Rechteck Fremdes einschließen würde (Ringanordnungen); sonst leer
    pub outline: Vec<(f32, f32)>,
}

impl Frame {
    /// Bereich der Fläche über dem Streifen `lo..hi`: waagrecht über einem Streifen in y
    /// (`across`), sonst senkrecht über einem Streifen in x. None: der Streifen liegt daneben.
    pub(crate) fn span(&self, lo: f32, hi: f32, across: bool) -> Option<(f32, f32)> {
        let r = self.rect;
        if self.outline.is_empty() {
            let (along, range) = if across { ((r.y, r.bottom()), (r.x, r.right())) } else { ((r.x, r.right()), (r.y, r.bottom())) };
            return (along.0 < hi && along.1 > lo).then_some(range);
        }
        let mut out: Option<(f32, f32)> = None;
        for (i, &a) in self.outline.iter().enumerate() {
            let b = self.outline[(i + 1) % self.outline.len()];
            // u läuft über den Streifen, v ist der gesuchte Bereich
            let ((au, av), (bu, bv)) = if across { ((a.1, a.0), (b.1, b.0)) } else { (a, b) };
            if au.max(bu) < lo || au.min(bu) > hi {
                continue;
            }
            let at = |u: f32| if (bu - au).abs() < 1e-3 { av } else { av + (bv - av) * (u - au) / (bu - au) };
            let ends = if (bu - au).abs() < 1e-3 { [av, bv] } else { [at(au.clamp(lo, hi)), at(bu.clamp(lo, hi))] };
            for v in ends {
                out = Some(out.map_or((v, v), |(x, y)| (x.min(v), y.max(v))));
            }
        }
        out
    }

    /// Weg, um den `r` ausweichen muss, bis es die Fläche nicht mehr berührt (0 = berührt nicht).
    pub(super) fn way_out(&self, r: &Rect, across: bool, back: bool) -> f32 {
        let (lo, hi, a, b) = if across { (r.y, r.bottom(), r.x, r.right()) } else { (r.x, r.right(), r.y, r.bottom()) };
        match self.span(lo, hi, across) {
            Some((p, q)) if a < q && b > p => if back { b - p } else { q - a },
            _ => 0.0,
        }
    }

    /// Die Fläche als Rechtecke für die Linienführung; ein Umriss wird in Streifen zerlegt.
    pub(crate) fn tiles(&self) -> Vec<Rect> {
        if self.outline.is_empty() {
            return vec![self.rect];
        }
        let (y0, y1) = self.outline.iter().fold((f32::MAX, f32::MIN), |(a, b), p| (a.min(p.1), b.max(p.1)));
        let n = ((y1 - y0) / 14.0).ceil().clamp(1.0, 48.0);
        let h = (y1 - y0) / n;
        (0..n as usize)
            .filter_map(|i| {
                let y = y0 + h * i as f32;
                // nur was in ganzer Höhe innen liegt: so ragt kein Streifen über den Umriss
                let ((a, b), (c, d)) = (self.span(y, y, true)?, self.span(y + h, y + h, true)?);
                let (x0, x1) = (a.max(c), b.min(d));
                (x1 > x0).then_some(Rect { x: x0, y, w: x1 - x0, h })
            })
            .collect()
    }
}

/// Klammer und Beschriftung einer Zusammenfassung.
pub(super) fn summary_area(s: &SummaryBox) -> Rect {
    let (a, b) = (s.span.0.min(s.span.1), s.span.0.max(s.span.1));
    let at = if matches!(s.dir, Dir::Left | Dir::Up) { s.at - 12.0 } else { s.at };
    let brace = if matches!(s.dir, Dir::Left | Dir::Right) { Rect { x: at, y: a, w: 12.0, h: b - a } } else { Rect { x: a, y: at, w: b - a, h: 12.0 } };
    union(s.label, brace)
}

/// Umrandungen aller sichtbaren Punkte, äußere vor inneren. Innere liegen mit Abstand in den
/// äußeren. Die Anordnung hält diese Flächen von allem frei, was nicht dazugehört.
pub(super) fn frames(map: &Map, root: NodeId, kind: LayoutKind, placed: &[Placed], summaries: &[SummaryBox]) -> Vec<Frame> {
    if !placed.iter().any(|p| map.nodes[p.id].boundary.is_some()) {
        return Vec::new();
    }
    let round = kind.rings();
    let mut own: Vec<Option<Rect>> = vec![None; map.nodes.len()];
    // so viele Umrandungen liegen ineinander (für den Abstand der Umrisse)
    let mut nested = vec![0usize; if round { map.nodes.len() } else { 0 }];
    for s in summaries {
        // Ringe: Zusammenfassungen stehen außen neben den Ringen, nicht im Rahmen
        if !round {
            own[s.id] = Some(own[s.id].map_or(summary_area(s), |r| union(r, summary_area(s))));
        }
    }
    let mut out = Vec::new();
    // von den Blättern zur Mitte (`placed`: Eltern vor Kindern)
    for p in placed.iter().rev() {
        let mut r = own[p.id].map_or(p.rect, |r| union(r, p.rect));
        if let Some(c) = p.callout {
            r = union(r, c);
        }
        if map.nodes[p.id].boundary.is_some() {
            r = grow_rect(r, FRAME_PAD);
            let mut outline = Vec::new();
            if round {
                nested[p.id] += 1;
                outline = hull(map, root, placed, p.id, FRAME_PAD * nested[p.id] as f32);
            }
            out.push(Frame { id: p.id, rect: r, outline });
        }
        let Some(par) = map.nodes[p.id].parent.filter(|_| p.id != root && p.dir_kept(map, root)) else { continue };
        own[par] = Some(own[par].map_or(r, |q| union(q, r)));
        if round {
            nested[par] = nested[par].max(nested[p.id]);
        }
    }
    out.reverse();
    out
}

impl Placed {
    /// Gehört der Punkt zur Fläche seines Elternpunkts? Freie Themen der Mitte nicht.
    fn dir_kept(&self, map: &Map, root: NodeId) -> bool {
        !(map.nodes[self.id].free.is_some() && map.nodes[self.id].parent == Some(root))
    }
}

/// Konvexe Hülle um den Teilbaum von `id`, mit Rand.
fn hull(map: &Map, root: NodeId, placed: &[Placed], id: NodeId, pad: f32) -> Vec<(f32, f32)> {
    let mut inside = std::collections::HashSet::from([id]);
    let mut pts = Vec::new();
    for p in placed {
        if p.id != id && !(p.dir_kept(map, root) && map.nodes[p.id].parent.is_some_and(|q| inside.contains(&q))) {
            continue;
        }
        inside.insert(p.id);
        for r in std::iter::once(p.rect).chain(p.callout) {
            let r = grow_rect(r, pad);
            pts.extend([(r.x, r.y), (r.right(), r.y), (r.right(), r.bottom()), (r.x, r.bottom())]);
        }
    }
    pts.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    pts.dedup();
    let turn = |o: (f32, f32), a: (f32, f32), b: (f32, f32)| (a.0 - o.0) * (b.1 - o.1) - (a.1 - o.1) * (b.0 - o.0);
    let half = |it: &mut dyn Iterator<Item = (f32, f32)>| {
        let mut h: Vec<(f32, f32)> = Vec::new();
        for p in it {
            while h.len() >= 2 && turn(h[h.len() - 2], h[h.len() - 1], p) <= 0.0 {
                h.pop();
            }
            h.push(p);
        }
        h.pop();
        h
    };
    let mut out = half(&mut pts.iter().copied());
    out.extend(half(&mut pts.iter().rev().copied()));
    out
}

/// Nach freien Verschiebungen: Fremdes aus den Umrandungen schieben. Ausweichen muss der Ast
/// neben der Umrandung (samt Unterpunkten); was er dabei anstößt, rückt mit.
pub(super) fn settle(map: &Map, root: NodeId, kind: LayoutKind, placed: &mut [Placed], index: &[Option<usize>], summaries: &mut [SummaryBox], moved: &mut [(f32, f32)]) {
    for _ in 0..12 {
        let all = frames(map, root, kind, placed, summaries);
        let mut pushed = false;
        'frames: for f in &all {
            // freie Themen gehören nicht zur Umrandung der Mitte
            if f.id == root {
                for &s in map.nodes[root].children.iter().filter(|&&s| map.nodes[s].free.is_some() && index[s].is_some()) {
                    let areas = branch_areas(map, placed, index, summaries, s);
                    let by = clearance(&areas, f, false, false);
                    if by > 0.0 {
                        push(map, placed, index, summaries, moved, s, (0.0, by), &mut Vec::new());
                        pushed = true;
                        break 'frames;
                    }
                }
            }
            let mut inner = f.id;
            while let Some(par) = map.nodes[inner].parent.filter(|&p| inner != root && index[p].is_some()) {
                for &s in map.nodes[par].children.iter().filter(|&&s| s != inner) {
                    let Some(own) = index[s].map(|i| (placed[i].rect, placed[i].dir)) else { continue };
                    let Some(node) = index[f.id].map(|i| placed[i].rect) else { continue };
                    let areas = branch_areas(map, placed, index, summaries, s);
                    let across = matches!(own.1, Dir::Down | Dir::Up | Dir::Spine);
                    let back = if across { own.0.center().0 < node.center().0 } else { own.0.center().1 < node.center().1 };
                    let by = clearance(&areas, f, across, back);
                    if by > 0.0 {
                        let by = if back { -by } else { by };
                        push(map, placed, index, summaries, moved, s, if across { (by, 0.0) } else { (0.0, by) }, &mut vec![inner]);
                        pushed = true;
                    }
                }
                if pushed {
                    // Flächen haben sich geändert: neu bestimmen
                    break 'frames;
                }
                inner = par;
            }
        }
        if !pushed {
            break;
        }
    }
}

/// Weg, um den `areas` in eine Richtung rücken müssen, bis keine mehr die Umrandung berührt.
fn clearance(areas: &[Rect], f: &Frame, across: bool, back: bool) -> f32 {
    let mut by = 0.0f32;
    for _ in 0..64 {
        let sign = if back { -by } else { by };
        let (dx, dy) = if across { (sign, 0.0) } else { (0.0, sign) };
        let more = areas
            .iter()
            .map(|a| f.way_out(&Rect { x: a.x + dx, y: a.y + dy, ..*a }, across, back))
            .fold(0.0, f32::max);
        if more <= 0.0 {
            break;
        }
        by += more + 8.0;
    }
    by
}

/// Punkte eines sichtbaren Asts (Index in `placed`).
fn branch(map: &Map, index: &[Option<usize>], id: NodeId) -> Vec<usize> {
    let mut out = Vec::new();
    let mut stack = vec![id];
    while let Some(n) = stack.pop() {
        if let Some(i) = index[n] {
            out.push(i);
            stack.extend(map.nodes[n].children.iter().copied());
        }
    }
    out
}

fn branch_areas(map: &Map, placed: &[Placed], index: &[Option<usize>], summaries: &[SummaryBox], id: NodeId) -> Vec<Rect> {
    let nodes = branch(map, index, id);
    let ids: std::collections::HashSet<NodeId> = nodes.iter().map(|&i| placed[i].id).collect();
    nodes.iter().flat_map(|&i| std::iter::once(placed[i].rect).chain(placed[i].callout)).chain(summaries.iter().filter(|s| ids.contains(&s.id)).map(summary_area)).collect()
}

/// Ast verschieben; Geschwister, die er dabei trifft, rücken um denselben Weg weiter.
#[allow(clippy::too_many_arguments)]
fn push(map: &Map, placed: &mut [Placed], index: &[Option<usize>], summaries: &mut [SummaryBox], moved: &mut [(f32, f32)], id: NodeId, d: (f32, f32), done: &mut Vec<NodeId>) {
    done.push(id);
    let before = branch_areas(map, placed, index, summaries, id);
    for i in branch(map, index, id) {
        placed[i].shift(d);
        let n = placed[i].id;
        moved[n] = (moved[n].0 + d.0, moved[n].1 + d.1);
        for s in summaries.iter_mut().filter(|s| s.id == n) {
            s.shift(d);
        }
    }
    let after: Vec<Rect> = before.iter().map(|r| Rect { x: r.x + d.0, y: r.y + d.1, ..*r }).collect();
    let Some(par) = map.nodes[id].parent else { return };
    for &s in &map.nodes[par].children {
        if done.contains(&s) || index[s].is_none() {
            continue;
        }
        let areas = branch_areas(map, placed, index, summaries, s);
        // nur neu getroffene Äste, nicht was der Benutzer schon übereinandergelegt hat
        if areas.iter().any(|a| after.iter().any(|r| overlaps(a, r)) && !before.iter().any(|r| overlaps(a, r))) {
            push(map, placed, index, summaries, moved, s, d, done);
        }
    }
}

impl Placed {
    pub(super) fn shift(&mut self, (dx, dy): (f32, f32)) {
        self.rect.x += dx;
        self.rect.y += dy;
        if let Some(c) = self.callout.as_mut() {
            c.x += dx;
            c.y += dy;
        }
    }
}

impl SummaryBox {
    pub(super) fn shift(&mut self, (dx, dy): (f32, f32)) {
        self.label.x += dx;
        self.label.y += dy;
        let (along, cross) = if matches!(self.dir, Dir::Down | Dir::Up) { (dx, dy) } else { (dy, dx) };
        self.span = (self.span.0 + along, self.span.1 + along);
        self.at += cross;
    }
}
