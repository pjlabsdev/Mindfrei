//! Ringanordnungen: Sonnendiagramm und Blasen.

use super::*;
use std::f32::consts::TAU;

/// Höchstens dieser Winkel für einen Ast mit Umrandung: so bleibt sein Umriss ganz auf seiner
/// Seite der Mitte und schließt nichts Fremdes ein.
const FRAME_SPAN: f32 = TAU * 0.27;

/// Punkt auf einem Ring: Abschnitt (Anfangs- und Endwinkel) und Platzbedarf.
struct Spot {
    id: NodeId,
    d: usize,
    a0: f32,
    a1: f32,
    framed: bool,
    /// Platzbedarf vom Mittelpunkt weg und quer dazu, bei diesem Winkel
    size: (f32, f32),
}

impl Spot {
    fn mid(&self) -> f32 {
        (self.a0 + self.a1) / 2.0
    }
}

/// Platz eines Punkts mit Sprechblase darüber: Größe und Lage des Punkts darin.
fn cell(cx: &Ctx, id: NodeId) -> (f32, f32, Rect, Option<Rect>) {
    let (w, h) = cx.size(id);
    match cx.callout_size(id) {
        Some((cw, ch)) => {
            let bw = w.max(cw);
            (bw, h + CALLOUT_GAP + ch, Rect { x: (bw - w) / 2.0, y: ch + CALLOUT_GAP, w, h }, Some(Rect { x: (bw - cw) / 2.0, y: 0.0, w: cw, h: ch }))
        }
        None => (w, h, Rect { x: 0.0, y: 0.0, w, h }, None),
    }
}

/// Winkel aller Punkte, von oben im Uhrzeigersinn. `need` ist der Bogenbedarf eines Punkts,
/// `size(id, Winkel, Umrandungen darum)` sein Platzbedarf.
fn seat(cx: &Ctx, root: NodeId, order: &[(NodeId, usize)], need: &dyn Fn(NodeId) -> f32, size: &dyn Fn(NodeId, f32, usize) -> (f32, f32)) -> Vec<Spot> {
    // Bogenbedarf eines Asts: seine Unterpunkte zusammen, mindestens aber er selbst auf seinem
    // Ring (weiter innen ist der Ring enger, derselbe Text braucht mehr Winkel)
    let mut arc: std::collections::HashMap<NodeId, f32> = Default::default();
    for &(id, d) in order.iter().rev() {
        let kids: f32 = cx.kids(id).iter().map(|c| arc[c]).sum();
        arc.insert(id, kids.max((need(id) + 12.0) / d.max(1) as f32));
    }
    let mut spots: Vec<Spot> = Vec::new();
    let mut stack = vec![(root, 0usize, -TAU / 4.0, TAU * 0.75, 0usize)];
    while let Some((id, d, a0, a1, outer)) = stack.pop() {
        let kids = cx.kids(id);
        let total: f32 = kids.iter().map(|c| arc[c]).sum::<f32>().max(1e-3);
        let mut a = a0;
        for &c in &kids {
            let span = (a1 - a0) * arc[&c] / total;
            let framed = cx.framed(c);
            let (mut s0, mut s1) = (a, a + span);
            if framed && span > FRAME_SPAN {
                (s0, s1) = (a + (span - FRAME_SPAN) / 2.0, a + (span + FRAME_SPAN) / 2.0);
            }
            let frames = outer + framed as usize;
            spots.push(Spot { id: c, d: d + 1, a0: s0, a1: s1, framed, size: size(c, (s0 + s1) / 2.0, frames) });
            stack.push((c, d + 1, s0, s1, frames));
            a += span;
        }
    }
    spots
}

/// Blasen füllen ihren Abschnitt nicht: Ring `d` so eng ziehen, wie seine Punkte nebeneinander
/// Platz haben (`wide` ist der Radius, bei dem jeder in seinen Abschnitt passt).
fn snug(spots: &[Spot], d: usize, inner: f32, wide: f32, space: f32) -> f32 {
    let mut ring: Vec<&Spot> = spots.iter().filter(|s| s.d == d).collect();
    ring.sort_by(|a, b| a.mid().total_cmp(&b.mid()));
    let least = ring.iter().map(|s| inner + s.size.0 / 2.0).fold(0.0, f32::max).min(wide);
    let n = ring.len();
    let round = |s: &Spot| s.size.0.hypot(s.size.1) / 2.0;
    let most = ring.iter().map(|s| round(s)).fold(0.0, f32::max);
    // Punkte passen, wenn sich die Kästen quer zu ihrem Strahl nicht berühren
    let fits = |r: f32| {
        (0..n).all(|i| {
            (1..n).map(|k| (ring[i], ring[(i + k) % n])).map(|(a, b)| (a, b, (b.mid() - a.mid()).rem_euclid(TAU))).take_while(|t| t.2 < TAU / 4.0 && r * t.2 < 4.0 * most + 40.0).all(|(a, b, turn)| {
                // Abstand der beiden Strahlen auf dem Ring gegen die halben Breiten
                let need = (a.size.1 + b.size.1) / 2.0 * (turn / 2.0).cos() + (a.size.0 + b.size.0) / 2.0 * (turn / 2.0).sin() + 14.0 * space;
                2.0 * r * (turn / 2.0).sin() >= need
            })
        })
    };
    let (mut lo, mut hi) = (least, wide);
    if fits(lo) {
        return lo;
    }
    for _ in 0..12 {
        let mid = (lo + hi) / 2.0;
        if fits(mid) { hi = mid } else { lo = mid }
    }
    hi
}

/// Ringe um die Mitte: jede Ebene auf einem Kreis, Winkel nach Platzbedarf. Jeder Punkt
/// passt samt Rand in seinen Abschnitt, deshalb überlappt nichts und kein Text läuft über eine
/// Grenze. `sunburst`: Ringabschnitte als Flächen, ohne Äste.
pub(super) fn rings(cx: &Ctx, root: NodeId, root_rect: Rect, sunburst: bool) -> (Block, Vec<Panel>) {
    let mut order = vec![(root, 0usize)];
    let mut i = 0;
    while let Some(&(id, d)) = order.get(i) {
        order.extend(cx.kids(id).into_iter().map(|c| (c, d + 1)));
        i += 1;
    }
    let size = |id: NodeId, a: f32, frames: usize| {
        let (w, h, ..) = cell(cx, id);
        if frames > 0 {
            // Umrisse brauchen in jeder Richtung denselben Rand
            let diag = w.hypot(h) + 2.0 * FRAME_PAD * frames as f32;
            return (diag, diag);
        }
        let (s, c) = (a.sin().abs(), a.cos().abs());
        (w * c + h * s, w * s + h * c)
    };
    // Ein liegender Text braucht oben und unten viel Bogen, an den Seiten wenig. Der Bedarf
    // hängt also vom Winkel ab, der sich aus dem Bedarf ergibt: ein paar Mal annähern.
    let mut spots = seat(cx, root, &order, &|id| { let (w, h, ..) = cell(cx, id); w.hypot(h) }, &size);
    for _ in 0..3 {
        let across: std::collections::HashMap<NodeId, f32> = spots.iter().map(|s| (s.id, s.size.1)).collect();
        spots = seat(cx, root, &order, &|id| across.get(&id).copied().unwrap_or(0.0), &size);
    }
    let max_d = spots.iter().map(|n| n.d).max().unwrap_or(0);
    // Blasen brauchen Weg für ihre Äste, Ringe nur Luft um den Text
    let space = SPACING.with(|s| s.get());
    let gap = if sunburst { 18.0 } else { 34.0 } * space;
    let mut radius = vec![0.0f32; max_d + 1];
    // Rand der Punkte je Ring: innen und außen
    let mut edge = vec![(0.0f32, root_rect.w.hypot(root_rect.h) / 2.0); max_d + 1];
    for d in 1..=max_d {
        let inner = edge[d - 1].1;
        let mut r = 0.0f32;
        for s in spots.iter().filter(|s| s.d == d) {
            let (deep, wide) = s.size;
            let half = (s.a1 - s.a0) / 2.0;
            r = r.max(inner + gap + deep / 2.0);
            let tan = half.min(TAU / 4.0 - 0.02).tan();
            if tan > 1e-5 {
                r = r.max(deep / 2.0 + (wide / 2.0 + 8.0 * space) / tan);
            }
            if s.framed {
                // die innere Kante des Umrisses bleibt außerhalb der Punkte weiter innen
                r = r.max((inner + deep / 2.0 + gap / 2.0) / half.min(TAU / 6.0).cos());
            }
        }
        // „Weit“ rückt die Ringe auch dort auseinander, wo die Texte den Platz bestimmen
        radius[d] = (r * (1.0 + (space - 1.0).max(0.0) * 0.4)).min(1.0e5);
        if !sunburst && !spots.iter().any(|s| s.framed) {
            radius[d] = snug(&spots, d, inner + gap, radius[d], space);
        }
        for s in spots.iter().filter(|s| s.d == d) {
            let (lo, hi) = (radius[d] - s.size.0 / 2.0, (radius[d] + s.size.0 / 2.0).hypot(s.size.1 / 2.0));
            edge[d] = if edge[d].0 == 0.0 { (lo, hi) } else { (edge[d].0.min(lo), edge[d].1.max(hi)) };
        }
    }
    let mut out = Block::new(root, root_rect, Dir::Right, 0);
    for s in &spots {
        let a = s.mid();
        let (w, h, node, callout) = cell(cx, s.id);
        let (x, y) = (radius[s.d] * a.cos() - w / 2.0, radius[s.d] * a.sin() - h / 2.0);
        let at = |r: Rect| Rect { x: r.x + x, y: r.y + y, ..r };
        let r = at(node);
        out.items.push((s.id, r, if sunburst { Dir::Spine } else { Dir::Free }, cx.depth(s.id)));
        out.bbox = union(out.bbox, r);
        if let Some(c) = callout {
            out.put_callout(s.id, at(c));
        }
    }
    let mut panels = Vec::new();
    if sunburst && max_d > 0 {
        // Grenze vor Ring d: zwischen dem Rand der inneren und der äußeren Punkte
        let mut bounds: Vec<f32> = (1..=max_d).map(|d| (edge[d - 1].1 + edge[d].0) / 2.0).collect();
        bounds.push(edge[max_d].1 + gap / 2.0);
        let disc = |r: f32| Rect { x: -r, y: -r, w: 2.0 * r, h: 2.0 * r };
        panels.push(Panel { id: root, rect: disc(bounds[0]), tone: Tone::Soft, ring: Some([0.0, bounds[0], 0.0, TAU]) });
        for s in &spots {
            let tone = match s.d {
                1 => Tone::Strong,
                2 => Tone::Soft,
                _ => Tone::Faint,
            };
            panels.push(Panel { id: s.id, rect: disc(bounds[s.d]), tone, ring: Some([bounds[s.d - 1], bounds[s.d], s.a0, s.a1]) });
        }
        out.bbox = union(out.bbox, disc(bounds[max_d]));
    }
    let ids: Vec<NodeId> = spots.iter().map(|s| s.id).collect();
    outer_summaries(cx, &mut out, &ids, Outer::Sides);
    (out, panels)
}

/// Blasen: gerade Äste vom Rand des Elternpunkts zum Rand des Punkts (beides Ellipsen).
pub(super) fn spokes(map: &Map, root: NodeId, placed: &[Placed], index: &[Option<usize>]) -> Links {
    let mut out = Links::new();
    for p in placed {
        let n = &map.nodes[p.id];
        if p.id == root || p.dir != Dir::Free || n.free.is_some() {
            continue;
        }
        let Some(pp) = n.parent.and_then(|q| index[q]).map(|i| &placed[i]) else { continue };
        out.push((p.id, vec![ellipse_exit(pp.rect, p.rect.center()), ellipse_exit(p.rect, pp.rect.center())]));
    }
    out
}

/// Punkt auf der Ellipse in `r` in Richtung `to` (von der Mitte aus).
fn ellipse_exit(r: Rect, to: (f32, f32)) -> (f32, f32) {
    let (cx, cy) = r.center();
    let (dx, dy) = (to.0 - cx, to.1 - cy);
    let k = ((dx / (r.w / 2.0).max(1.0)).powi(2) + (dy / (r.h / 2.0).max(1.0)).powi(2)).sqrt();
    if k < 1e-6 { (cx, cy) } else { (cx + dx / k, cy + dy / k) }
}
