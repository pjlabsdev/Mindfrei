//! Fischgräte, Tabellen- und Ringanordnungen.

use super::*;

/// Hauptast auf einer Achse mit seiner Liste darunter (darüber); Hauptast links bei `x`.
pub(super) fn spine_column(cx: &Ctx, c: NodeId, x: f32, off: f32, below: bool) -> Block {
    let (w, h) = cx.size(c);
    let node = Rect { x, y: off - h / 2.0, w, h };
    let mut b = Block { items: vec![(c, node, Dir::Spine, 1)], summaries: Vec::new(), callouts: Vec::new(), bbox: node };
    let list_dir = if below { Dir::List } else { Dir::ListUp };
    let mut ly = if below { node.bottom() + LIST_GAP } else { node.y - LIST_GAP };
    let (mut y0, mut y1, mut right) = (f32::MAX, f32::MIN, node.right());
    for k in cx.kids(c) {
        let mut kb = cx.block(k, list_dir);
        let dy = if below { ly - kb.bbox.y } else { ly - kb.bbox.bottom() };
        kb.shift(node.x + LIST_INDENT, dy);
        ly = if below { kb.bbox.bottom() + LIST_GAP } else { kb.bbox.y - LIST_GAP };
        y0 = y0.min(kb.bbox.y);
        y1 = y1.max(kb.bbox.bottom());
        right = right.max(kb.bbox.right());
        b.absorb(kb);
    }
    // Zusammenfassung eines Hauptasts: Klammer rechts neben seinen Unterpunkten
    if let (Some((sw, sh)), true) = (cx.summary_size(c), y1 > y0) {
        let at = right + SUMMARY_GAP / 2.0;
        let label = Rect { x: at + SUMMARY_GAP, y: (y0 + y1) / 2.0 - sh / 2.0, w: sw, h: sh };
        b.bbox = union(b.bbox, label);
        b.summaries.push(SummaryBox { id: c, span: (y0, y1), at, dir: Dir::Right, label });
    }
    b
}

/// Tabellen-Anordnungen (Matrix in Zeilen oder Spalten, Baumtabelle): Punkte in Zellen,
/// Gitterlinien als Achsen. Die Mitte steht links oben (Baumtabelle: als Titel über der Tabelle).
pub(super) fn table_layout(cx: &Ctx, root: NodeId, kids: &[NodeId], kind: LayoutKind, (rw, rh): (f32, f32)) -> (Block, Vec<Vec<(f32, f32)>>) {
    const P: f32 = 14.0;
    // Zelle: Punkt mit seinen Unterpunkten als eingerückte Liste, ohne Linie zum Kopf
    let cell = |id: NodeId| -> Block {
        let mut b = cx.block(id, Dir::List);
        b.items[0].2 = Dir::Spine;
        b
    };
    let tree = kind == LayoutKind::TreeTable;
    // Zellen[Zeile][Spalte]; `None` = leer. Die Mitte steht links oben (Baumtabelle: darüber).
    let mut grid: Vec<Vec<Option<Block>>> = Vec::new();
    let root_cell = || Some(Block::new(root, Rect { x: 0.0, y: 0.0, w: rw, h: rh }, Dir::Right, 0));
    if kind == LayoutKind::Matrix {
        grid.push(vec![root_cell()]);
        for &c in kids {
            let mut row = vec![Some(cell_head(cx, c))];
            row.extend(cx.kids(c).into_iter().map(|k| Some(cell(k))));
            grid.push(row);
        }
    } else {
        let mut head = if tree { Vec::new() } else { vec![root_cell()] };
        head.extend(kids.iter().map(|&c| Some(cell_head(cx, c))));
        grid.push(head);
        if tree {
            let mut row = Vec::new();
            for &c in kids {
                let mut col: Option<Block> = None;
                let mut y = 0.0f32;
                for k in cx.kids(c) {
                    let mut b = cell(k);
                    let dy = y - b.bbox.y;
                    b.shift(0.0, dy);
                    y = b.bbox.bottom() + LIST_GAP;
                    match col.as_mut() {
                        Some(cb) => cb.absorb(b),
                        None => col = Some(b),
                    }
                }
                row.push(col);
            }
            if row.iter().any(Option::is_some) {
                grid.push(row);
            }
        } else {
            let depth = kids.iter().map(|&c| cx.kids(c).len()).max().unwrap_or(0);
            for j in 0..depth {
                let mut row = vec![None];
                row.extend(kids.iter().map(|&c| cx.kids(c).get(j).map(|&k| cell(k))));
                grid.push(row);
            }
        }
    }
    let ncols = grid.iter().map(Vec::len).max().unwrap_or(1).max(1);
    let mut colw = vec![60.0f32; ncols];
    let mut rowh = vec![30.0f32; grid.len()];
    for (r, row) in grid.iter().enumerate() {
        for (c, b) in row.iter().enumerate() {
            if let Some(b) = b {
                colw[c] = colw[c].max(b.bbox.w + 2.0 * P);
                rowh[r] = rowh[r].max(b.bbox.h + 2.0 * P);
            }
        }
    }
    let top = if tree { rh + 2.0 * P } else { 0.0 };
    let total_w = colw.iter().sum::<f32>().max(if tree { rw + 2.0 * P } else { 0.0 });
    let mut out = Block::new(root, Rect { x: total_w / 2.0 - rw / 2.0, y: P, w: rw, h: rh }, Dir::Right, 0);
    let mut y = top;
    for (r, row) in grid.into_iter().enumerate() {
        let mut x = 0.0;
        for (c, b) in row.into_iter().enumerate() {
            if let Some(mut b) = b {
                if b.items[0].0 == root {
                    out.items[0].1 = Rect { x: x + P, y: y + P, w: rw, h: rh };
                    out.bbox = out.items[0].1;
                } else {
                    let (dx, dy) = (x + P - b.bbox.x, y + P - b.bbox.y);
                    b.shift(dx, dy);
                    out.absorb(b);
                }
            }
            x += colw[c];
        }
        y += rowh[r];
    }
    // Gitterlinien
    let bottom = y;
    let mut lines = vec![vec![(0.0, 0.0), (total_w, 0.0)]];
    let mut yy = top;
    for h in &rowh {
        if yy > 0.0 {
            lines.push(vec![(0.0, yy), (total_w, yy)]);
        }
        yy += h;
    }
    lines.push(vec![(0.0, bottom), (total_w, bottom)]);
    let mut xx = 0.0;
    for w in &colw {
        lines.push(vec![(xx, if tree && xx > 0.0 { top } else { 0.0 }), (xx, bottom)]);
        xx += w;
    }
    lines.push(vec![(total_w, 0.0), (total_w, bottom)]);
    out.bbox = union(out.bbox, Rect { x: 0.0, y: 0.0, w: total_w, h: bottom });
    // Mitte des zentralen Themas in den Ursprung wie bei den anderen Anordnungen
    let (cx0, cy0) = out.items[0].1.center();
    out.shift(-cx0, -cy0);
    let lines = lines.into_iter().map(|l| l.into_iter().map(|(x, y)| (x - cx0, y - cy0)).collect()).collect();
    (out, lines)
}

/// Kopf einer Tabellenzeile bzw. -spalte: nur der Hauptast (seine Unterpunkte stehen in den Zellen).
pub(super) fn cell_head(cx: &Ctx, c: NodeId) -> Block {
    let (w, h) = cx.size(c);
    Block::new(c, Rect { x: 0.0, y: 0.0, w, h }, Dir::Spine, 1)
}

/// Ergebnis von [`rings`]: Block, Achsen und eigene Kantenführung.
pub(super) type Rings = (Block, Vec<Vec<(f32, f32)>>, Vec<(NodeId, Vec<(f32, f32)>)>);

/// Ringe um die Mitte: jede Ebene auf einem Kreis, Winkel nach Anzahl der Blätter. Der Abstand
/// der Mittelpunkte ist überall mindestens die Diagonale der Punkte, deshalb überlappt nichts.
/// `sunburst`: Ringe und Trennlinien als Achsen, ohne Äste; sonst gerade Äste zum Elternpunkt.
pub(super) fn rings(cx: &Ctx, root: NodeId, root_rect: Rect, sunburst: bool) -> Rings {
    use std::f32::consts::TAU;
    fn leaves(cx: &Ctx, id: NodeId) -> f32 {
        let k = cx.kids(id);
        if k.is_empty() { 1.0 } else { k.iter().map(|&c| crate::model::deep(|| leaves(cx, c))).sum() }
    }
    // (id, Elternpunkt, Ebene, Winkelanfang, Winkelende); los geht es oben
    let mut nodes: Vec<(NodeId, NodeId, usize, f32, f32)> = Vec::new();
    let mut stack = vec![(root, 0usize, -TAU / 4.0, TAU * 0.75)];
    while let Some((id, d, a0, a1)) = stack.pop() {
        let kids = cx.kids(id);
        let total: f32 = kids.iter().map(|&c| leaves(cx, c)).sum::<f32>().max(1.0);
        let mut a = a0;
        for &c in &kids {
            let span = (a1 - a0) * leaves(cx, c) / total;
            nodes.push((c, id, d + 1, a, a + span));
            stack.push((c, d + 1, a, a + span));
            a += span;
        }
    }
    let diag = |id: NodeId| {
        let (w, h) = cx.size(id);
        (w * w + h * h).sqrt()
    };
    let max_d = nodes.iter().map(|n| n.2).max().unwrap_or(0);
    let gap = 16.0;
    let mut radius = vec![0.0f32; max_d + 1];
    let mut ring_diag = vec![0.0f32; max_d + 1];
    ring_diag[0] = (root_rect.w * root_rect.w + root_rect.h * root_rect.h).sqrt();
    for d in 1..=max_d {
        let mut at: Vec<(f32, f32)> = nodes.iter().filter(|n| n.2 == d).map(|n| ((n.3 + n.4) / 2.0, diag(n.0))).collect();
        at.sort_by(|a, b| a.0.total_cmp(&b.0));
        ring_diag[d] = at.iter().map(|a| a.1).fold(0.0, f32::max);
        let mut r = radius[d - 1] + (ring_diag[d - 1] + ring_diag[d]) / 2.0 + gap;
        if at.len() > 1 {
            for i in 0..at.len() {
                let (a, da) = at[i];
                let (b, db) = at[(i + 1) % at.len()];
                let delta = if i + 1 == at.len() { b + TAU - a } else { b - a };
                let s = (delta.min(TAU / 2.0) / 2.0).sin();
                if s > 1e-4 {
                    r = r.max(((da + db) / 2.0 + gap) / (2.0 * s));
                }
            }
        }
        radius[d] = r.min(1.0e5);
    }
    let mut out = Block::new(root, root_rect, Dir::Right, 0);
    for &(id, _, d, a0, a1) in &nodes {
        let a = (a0 + a1) / 2.0;
        let (w, h) = cx.size(id);
        let r = Rect { x: radius[d] * a.cos() - w / 2.0, y: radius[d] * a.sin() - h / 2.0, w, h };
        out.items.push((id, r, if sunburst { Dir::Spine } else { Dir::Free }, cx.depth(id)));
        out.bbox = union(out.bbox, r);
    }
    let mut axes = Vec::new();
    let mut links = Vec::new();
    if sunburst && max_d > 0 {
        let circle = |r: f32| -> Vec<(f32, f32)> { (0..=96).map(|k| (r * (k as f32 / 96.0 * TAU).cos(), r * (k as f32 / 96.0 * TAU).sin())).collect() };
        // Grenze vor Ring d: zwischen dem Rand der inneren und der äußeren Punkte
        let mut bounds: Vec<f32> = (1..=max_d).map(|d| ((radius[d - 1] + ring_diag[d - 1] / 2.0) + (radius[d] - ring_diag[d] / 2.0)) / 2.0).collect();
        bounds.push(radius[max_d] + ring_diag[max_d] / 2.0 + gap / 2.0);
        for &r in &bounds {
            axes.push(circle(r));
        }
        for &(_, _, d, a0, _) in &nodes {
            let (r0, r1) = (bounds[d - 1], bounds[d]);
            axes.push(vec![(r0 * a0.cos(), r0 * a0.sin()), (r1 * a0.cos(), r1 * a0.sin())]);
        }
        let outer = bounds[max_d];
        out.bbox = union(out.bbox, Rect { x: -outer, y: -outer, w: 2.0 * outer, h: 2.0 * outer });
    } else if !sunburst {
        // gerade Äste vom Rand des Elternpunkts zum Rand des Punkts
        let rect_of = |id: NodeId| out.items.iter().find(|it| it.0 == id).map(|it| it.1);
        for &(id, par, _, _, _) in &nodes {
            if let (Some(a), Some(b)) = (rect_of(par), rect_of(id)) {
                links.push((id, vec![rect_exit(a, b.center()), rect_exit(b, a.center())]));
            }
        }
    }
    (out, axes, links)
}

/// Punkt auf dem Rand von `r` in Richtung `to` (von der Mitte aus).
pub(super) fn rect_exit(r: Rect, to: (f32, f32)) -> (f32, f32) {
    let (cx, cy) = r.center();
    let (dx, dy) = (to.0 - cx, to.1 - cy);
    if dx.abs() < 1e-6 && dy.abs() < 1e-6 {
        return (cx, cy);
    }
    let tx = if dx.abs() > 1e-6 { (r.w / 2.0) / dx.abs() } else { f32::MAX };
    let ty = if dy.abs() > 1e-6 { (r.h / 2.0) / dy.abs() } else { f32::MAX };
    let t = tx.min(ty);
    (cx + dx * t, cy + dy * t)
}

/// Zerlegt einen Block aus mehreren Hauptästen wieder in je einen Block pro Hauptast.
pub(super) fn split_by_branch(side: Block, group: &[NodeId]) -> Vec<Block> {
    let mut out: Vec<Block> = Vec::new();
    let mut cur: Option<Block> = None;
    for it in side.items {
        if group.contains(&it.0) {
            if let Some(b) = cur.take() {
                out.push(b);
            }
            cur = Some(Block { bbox: it.1, items: vec![it], summaries: Vec::new(), callouts: Vec::new() });
        } else if let Some(b) = cur.as_mut() {
            b.bbox = union(b.bbox, it.1);
            b.items.push(it);
        }
    }
    out.extend(cur);
    for s in side.summaries {
        if let Some(b) = out.iter_mut().find(|b| b.items.iter().any(|i| i.0 == s.id)) {
            b.bbox = union(b.bbox, s.label);
            b.summaries.push(s);
        }
    }
    for (id, r) in side.callouts {
        if let Some(b) = out.iter_mut().find(|b| b.items.iter().any(|i| i.0 == id)) {
            b.put_callout(id, r);
        }
    }
    out
}
