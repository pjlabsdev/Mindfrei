//! Spalten der Zeitachsen und Tabellenanordnungen.

use super::*;

/// Hauptast auf einer Achse mit seiner Liste darunter (darüber); Hauptast links bei `x`.
pub(super) fn spine_column(cx: &Ctx, c: NodeId, x: f32, off: f32, below: bool) -> Block {
    let (w, h) = cx.size(c);
    let node = Rect { x, y: off - h / 2.0, w, h };
    let mut b = Block::new(c, node, Dir::Spine, 1);
    let kids = cx.kids(c);
    let indent = LIST_INDENT + cx.frame_room(&kids);
    let list_dir = if below { Dir::List } else { Dir::ListUp };
    let mut ly = if below { node.bottom() + LIST_GAP } else { node.y - LIST_GAP };
    let (mut y0, mut y1, mut right) = (f32::MAX, f32::MIN, node.right());
    for k in kids {
        let mut kb = cx.block(k, list_dir);
        let dy = if below { ly - kb.bbox.y } else { ly - kb.bbox.bottom() };
        kb.shift(node.x + indent, dy);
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
    // Umrandungen der Zeilen bzw. Spalten liegen innerhalb der Gitterlinien
    let pad = 14.0 + cx.frame_room(kids);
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
                colw[c] = colw[c].max(b.bbox.w + 2.0 * pad);
                rowh[r] = rowh[r].max(b.bbox.h + 2.0 * pad);
            }
        }
    }
    let top = if tree { rh + 2.0 * pad } else { 0.0 };
    let total_w = colw.iter().sum::<f32>().max(if tree { rw + 2.0 * pad } else { 0.0 });
    let mut out = Block::new(root, Rect { x: total_w / 2.0 - rw / 2.0, y: pad, w: rw, h: rh }, Dir::Right, 0);
    let mut y = top;
    for (r, row) in grid.into_iter().enumerate() {
        let mut x = 0.0;
        for (c, b) in row.into_iter().enumerate() {
            if let Some(mut b) = b {
                if b.items[0].0 == root {
                    out.items[0].1 = Rect { x: x + pad, y: y + pad, w: rw, h: rh };
                    out.bbox = out.items[0].1;
                } else {
                    let (dx, dy) = (x + pad - b.bbox.x, y + pad - b.bbox.y);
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
    // Zusammenfassungen der Hauptäste: neben ihrer Zeile bzw. unter ihrer Spalte
    outer_summaries(cx, &mut out, kids, if kind == LayoutKind::Matrix { Outer::Right } else { Outer::Below });
    // Mitte des zentralen Themas in den Ursprung wie bei den anderen Anordnungen
    let (cx0, cy0) = out.items[0].1.center();
    out.shift(-cx0, -cy0);
    let lines = lines.into_iter().map(|l| l.into_iter().map(|(x, y)| (x - cx0, y - cy0)).collect()).collect();
    (out, lines)
}

/// Kopf einer Tabellenzeile bzw. -spalte: nur der Hauptast (seine Unterpunkte stehen in den Zellen).
pub(super) fn cell_head(cx: &Ctx, c: NodeId) -> Block {
    let (w, h) = cx.size(c);
    let node = Rect { x: 0.0, y: 0.0, w, h };
    let mut b = Block::new(c, node, Dir::Spine, 1);
    if let Some(r) = cx.callout_rect(c, node, Dir::List, &[]) {
        b.put_callout(c, r);
    }
    b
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
            cur = Some(Block { bbox: it.1, items: vec![it], summaries: Vec::new(), callouts: Vec::new(), frames: Vec::new() });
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
    for f in side.frames {
        if let Some(b) = out.iter_mut().find(|b| b.items.iter().any(|i| f.contains(i.1.center().0, i.1.center().1))) {
            b.bbox = union(b.bbox, f);
            b.frames.push(f);
        }
    }
    out
}

/// Wohin die Zusammenfassungen außen neben eine fertige Anordnung kommen.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Outer {
    Right,
    Below,
    /// links oder rechts, je nachdem wo der Ast liegt
    Sides,
}

/// Spalte äußerer Zusammenfassungen: belegte Spannen und ihre Breite.
#[derive(Default)]
struct OuterColumn {
    taken: Vec<(f32, f32)>,
    width: f32,
}

/// Gewählter Platz einer äußeren Zusammenfassung: Seite, Spalte, Ausdehnung des Asts, Größe.
struct OuterSpot {
    id: NodeId,
    side: usize,
    column: usize,
    branch: Rect,
    size: (f32, f32),
}

/// Zusammenfassungen von `ids` außen neben den Block setzen: Klammer über die Spanne des Asts,
/// Beschriftung daneben. Überschneiden sich Spannen, rückt die nächste eine Spalte weiter.
pub(super) fn outer_summaries(cx: &Ctx, b: &mut Block, ids: &[NodeId], place: Outer) {
    if !ids.iter().any(|&c| cx.map.nodes[c].summary.is_some()) {
        return;
    }
    // Ausdehnung jedes Asts (Eltern stehen vor ihren Kindern)
    let mut ext: std::collections::HashMap<NodeId, Rect> = b.items.iter().map(|i| (i.0, i.1)).collect();
    for i in b.items.iter().rev() {
        let r = ext[&i.0];
        if let Some(e) = cx.map.nodes[i.0].parent.and_then(|p| ext.get_mut(&p)) {
            *e = union(*e, r);
        }
    }
    let around = b.bbox;
    // je Richtung
    let mut columns: [Vec<OuterColumn>; 2] = Default::default();
    let mut chosen: Vec<OuterSpot> = Vec::new();
    for &id in ids {
        let (Some((sw, sh)), Some(&r)) = (cx.summary_size(id), ext.get(&id)) else { continue };
        if cx.kids(id).is_empty() {
            continue;
        }
        let left = place == Outer::Sides && r.center().0 < around.center().0;
        let below = place == Outer::Below;
        let (a, z, len, thick) = if below { (r.x, r.right(), sw, sh) } else { (r.y, r.bottom(), sh, sw) };
        let mid = (a + z) / 2.0;
        let need = (a.min(mid - len / 2.0) - 6.0, z.max(mid + len / 2.0) + 6.0);
        let cols = &mut columns[left as usize];
        let k = cols.iter().position(|c| c.taken.iter().all(|t| need.1 <= t.0 || t.1 <= need.0)).unwrap_or(cols.len());
        if k == cols.len() {
            cols.push(OuterColumn::default());
        }
        cols[k].taken.push(need);
        cols[k].width = cols[k].width.max(thick);
        chosen.push(OuterSpot { id, side: left as usize, column: k, branch: r, size: (sw, sh) });
    }
    for OuterSpot { id, side, column: k, branch: r, size: (sw, sh) } in chosen {
        let before: f32 = columns[side][..k].iter().map(|c| c.width + 2.0 * SUMMARY_GAP).sum::<f32>() + SUMMARY_GAP / 2.0;
        let (at, dir, label, span) = if place == Outer::Below {
            let at = around.bottom() + before;
            (at, Dir::Down, Rect { x: r.center().0 - sw / 2.0, y: at + SUMMARY_GAP, w: sw, h: sh }, (r.x, r.right()))
        } else if side == 1 {
            let at = around.x - before;
            (at, Dir::Left, Rect { x: at - SUMMARY_GAP - sw, y: r.center().1 - sh / 2.0, w: sw, h: sh }, (r.y, r.bottom()))
        } else {
            let at = around.right() + before;
            (at, Dir::Right, Rect { x: at + SUMMARY_GAP, y: r.center().1 - sh / 2.0, w: sw, h: sh }, (r.y, r.bottom()))
        };
        b.bbox = union(b.bbox, label);
        b.summaries.push(SummaryBox { id, span, at, dir, label });
    }
}
