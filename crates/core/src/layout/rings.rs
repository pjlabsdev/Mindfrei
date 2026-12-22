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
    /// Durchmesser des Kreises um Punkt, Sprechblase und Ränder
    diag: f32,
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

/// Ringe um die Mitte: jede Ebene auf einem Kreis, Winkel nach Platzbedarf. Jeder Punkt
/// passt samt Rand in seinen Abschnitt, deshalb überlappt nichts und kein Text läuft über eine
/// Trennlinie. `sunburst`: Ringe und Trennlinien als Achsen, ohne Äste.
pub(super) fn rings(cx: &Ctx, root: NodeId, root_rect: Rect, sunburst: bool) -> (Block, Vec<Vec<(f32, f32)>>) {
    let own = |id: NodeId| {
        let (w, h, ..) = cell(cx, id);
        (w * w + h * h).sqrt()
    };
    // Bogenbedarf eines Asts: seine Unterpunkte zusammen, mindestens aber er selbst auf seinem
    // Ring (weiter innen ist der Ring enger, derselbe Text braucht mehr Winkel)
    let mut arc: std::collections::HashMap<NodeId, f32> = Default::default();
    let mut order = vec![(root, 0usize)];
    let mut i = 0;
    while let Some(&(id, d)) = order.get(i) {
        order.extend(cx.kids(id).into_iter().map(|c| (c, d + 1)));
        i += 1;
    }
    for &(id, d) in order.iter().rev() {
        let kids: f32 = cx.kids(id).iter().map(|c| arc[c]).sum();
        arc.insert(id, kids.max((own(id) + 12.0) / d.max(1) as f32));
    }
    // los geht es oben
    let mut spots: Vec<Spot> = Vec::new();
    let mut stack = vec![(root, 0usize, -TAU / 4.0, TAU * 0.75, 0usize)];
    let mut capped = false;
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
                capped = true;
            }
            let frames = outer + framed as usize;
            spots.push(Spot { id: c, d: d + 1, a0: s0, a1: s1, framed, diag: own(c) + 2.0 * FRAME_PAD * frames as f32 });
            stack.push((c, d + 1, s0, s1, frames));
            a += span;
        }
    }
    let max_d = spots.iter().map(|n| n.d).max().unwrap_or(0);
    let gap = 16.0;
    let mut radius = vec![0.0f32; max_d + 1];
    let mut ring = vec![0.0f32; max_d + 1];
    ring[0] = (root_rect.w * root_rect.w + root_rect.h * root_rect.h).sqrt();
    for d in 1..=max_d {
        ring[d] = spots.iter().filter(|s| s.d == d).map(|s| s.diag).fold(0.0, f32::max);
        let inner = radius[d - 1] + ring[d - 1] / 2.0;
        let mut r = inner + ring[d] / 2.0 + gap;
        for s in spots.iter().filter(|s| s.d == d) {
            let half = (s.a1 - s.a0) / 2.0;
            let sin = half.min(TAU / 4.0).sin();
            if sin > 1e-4 {
                r = r.max((s.diag / 2.0 + gap / 2.0) / sin);
            }
            if s.framed {
                // die innere Kante des Umrisses bleibt außerhalb der Punkte weiter innen
                r = r.max((inner + s.diag / 2.0 + gap / 2.0) / half.min(TAU / 6.0).cos());
            }
        }
        radius[d] = r.min(1.0e5);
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
    let mut axes = Vec::new();
    if sunburst && max_d > 0 {
        let circle = |r: f32| -> Vec<(f32, f32)> { (0..=96).map(|k| (r * (k as f32 / 96.0 * TAU).cos(), r * (k as f32 / 96.0 * TAU).sin())).collect() };
        // Grenze vor Ring d: zwischen dem Rand der inneren und der äußeren Punkte
        let mut bounds: Vec<f32> = (1..=max_d).map(|d| ((radius[d - 1] + ring[d - 1] / 2.0) + (radius[d] - ring[d] / 2.0)) / 2.0).collect();
        bounds.push(radius[max_d] + ring[max_d] / 2.0 + gap / 2.0);
        for &r in &bounds {
            axes.push(circle(r));
        }
        for s in &spots {
            let (r0, r1) = (bounds[s.d - 1], bounds[s.d]);
            // Endlinie nur, wo der Abschnitt nicht an den nächsten stößt
            for a in std::iter::once(s.a0).chain(capped.then_some(s.a1)) {
                axes.push(vec![(r0 * a.cos(), r0 * a.sin()), (r1 * a.cos(), r1 * a.sin())]);
            }
        }
        let outer = bounds[max_d];
        out.bbox = union(out.bbox, Rect { x: -outer, y: -outer, w: 2.0 * outer, h: 2.0 * outer });
    }
    let ids: Vec<NodeId> = spots.iter().map(|s| s.id).collect();
    outer_summaries(cx, &mut out, &ids, Outer::Sides);
    (out, axes)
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
