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
    let gap = list_gap(false);
    let mut ly = if below { node.bottom() + gap } else { node.y - gap };
    let (mut y0, mut y1, mut right) = (f32::MAX, f32::MIN, node.right());
    for k in kids {
        let mut kb = cx.block(k, list_dir);
        let dy = if below { ly - kb.bbox.y } else { ly - kb.bbox.bottom() };
        kb.shift(node.x + indent, dy);
        let gap = list_gap(kb.has_more());
        ly = if below { kb.bbox.bottom() + gap } else { kb.bbox.y - gap };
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

/// Abstand zwischen den Zellen einer Tabelle.
const CELL_GAP: f32 = 6.0;

/// Tabellen-Anordnungen (Matrix in Zeilen oder Spalten, Baumtabelle): Punkte in getönten Zellen.
/// Die Mitte steht als Titel über der Tabelle, bei Spalten links daneben.
pub(super) fn table_layout(cx: &Ctx, root: NodeId, kids: &[NodeId], kind: LayoutKind, (rw, rh): (f32, f32)) -> (Block, Vec<Panel>) {
    // Umrandungen der Zeilen bzw. Spalten liegen innerhalb der Zellen
    let pad = 14.0 * SPACING.with(|s| s.get()) + cx.frame_room(kids);
    // Zelle: Punkt mit seinen Unterpunkten als eingerückte Liste, ohne Linie zum Kopf
    let cell = |id: NodeId| -> Block {
        let mut b = cx.block(id, Dir::List);
        b.node.2 = Dir::Spine;
        b
    };
    let across = kind == LayoutKind::Matrix;
    // Zellen[Zeile][Spalte] ohne die Mitte; `None` = leer
    let mut grid: Vec<Vec<Option<Block>>> = Vec::new();
    if across {
        for &c in kids {
            grid.push(std::iter::once(cell_head(cx, c)).chain(cx.kids(c).into_iter().map(cell)).map(Some).collect());
        }
    } else if !kids.is_empty() {
        grid.push(kids.iter().map(|&c| Some(cell_head(cx, c))).collect());
        if kind == LayoutKind::TreeTable {
            let row: Vec<Option<Block>> = kids
                .iter()
                .map(|&c| {
                    let mut col: Option<Block> = None;
                    let mut y = 0.0f32;
                    for mut b in cx.kids(c).into_iter().map(cell) {
                        let dy = y - b.bbox.y;
                        b.shift(0.0, dy);
                        y = b.bbox.bottom() + list_gap(b.has_more());
                        match col.as_mut() {
                            Some(cb) => cb.absorb(b),
                            None => col = Some(b),
                        }
                    }
                    col
                })
                .collect();
            if row.iter().any(Option::is_some) {
                grid.push(row);
            }
        } else {
            let depth = kids.iter().map(|&c| cx.kids(c).len()).max().unwrap_or(0);
            for j in 0..depth {
                grid.push(kids.iter().map(|&c| cx.kids(c).get(j).map(|&k| cell(k))).collect());
            }
        }
    }
    // Die ersten Punkte einer Zeile stehen auf einer Höhe
    let mut line = vec![0.0f32; grid.len()];
    let ncols = grid.iter().map(Vec::len).max().unwrap_or(0);
    let mut colw = vec![60.0f32; ncols];
    let mut rowh = vec![30.0f32; grid.len()];
    let first = |b: &Block| b.node.1.center().1 - b.bbox.y;
    for (r, row) in grid.iter().enumerate() {
        line[r] = row.iter().flatten().map(first).fold(0.0, f32::max);
        for (c, b) in row.iter().enumerate() {
            if let Some(b) = b {
                colw[c] = colw[c].max(b.bbox.w + 2.0 * pad);
                rowh[r] = rowh[r].max(line[r] - first(b) + b.bbox.h + 2.0 * pad);
            }
        }
    }
    let gaps = |n: usize| CELL_GAP * n.saturating_sub(1) as f32;
    let title = kind != LayoutKind::MatrixColumns;
    // Ein breiter Titel verteilt seinen Platz auf alle Spalten, bei Spalten auf alle Zeilen
    let (list, want) = if title { (&mut colw, rw + 2.0 * pad) } else { (&mut rowh, rh + 2.0 * pad) };
    let more = want - list.iter().sum::<f32>() - gaps(list.len());
    let n = list.len().max(1) as f32;
    list.iter_mut().for_each(|v| *v += more.max(0.0) / n);
    let (tw, th) = (colw.iter().sum::<f32>() + gaps(ncols), rowh.iter().sum::<f32>() + gaps(rowh.len()));
    let head = if title { Rect { x: 0.0, y: 0.0, w: tw.max(want), h: rh + 2.0 * pad } } else { Rect { x: 0.0, y: 0.0, w: rw + 2.0 * pad, h: th.max(want) } };
    let mut out = Block::new(root, Rect { x: head.center().0 - rw / 2.0, y: head.center().1 - rh / 2.0, w: rw, h: rh }, Dir::Right, 0);
    let mut panels = vec![Panel { id: root, rect: head, tone: Tone::Soft, ring: None }];
    let (left, mut y) = if title { (0.0, head.h + CELL_GAP) } else { (head.w + CELL_GAP, 0.0) };
    for (r, row) in grid.into_iter().enumerate() {
        let mut x = left;
        let mut row = row.into_iter();
        for (c, w) in colw.iter().enumerate() {
            let rect = Rect { x, y, w: *w, h: rowh[r] };
            let id = if across { kids[r] } else { kids[c] };
            let head = if across { c == 0 } else { r == 0 };
            let b = row.next().flatten();
            panels.push(Panel { id, rect, tone: if head { Tone::Strong } else if b.is_some() { Tone::Soft } else { Tone::Faint }, ring: None });
            if let Some(mut b) = b {
                // Spaltenköpfe mittig über ihrer Spalte, alles andere links ausgerichtet
                let inset = if head && !across { (w - b.bbox.w) / 2.0 } else { pad };
                let (dx, dy) = (x + inset - b.bbox.x, y + pad + line[r] - b.node.1.center().1);
                b.shift(dx, dy);
                out.absorb(b);
            }
            x += w + CELL_GAP;
        }
        y += rowh[r] + CELL_GAP;
    }
    out.bbox = panels.iter().fold(out.bbox, |b, p| union(b, p.rect));
    // Zusammenfassungen der Hauptäste: neben ihrer Zeile bzw. unter ihrer Spalte
    outer_summaries(cx, &mut out, kids, if across { Outer::Right } else { Outer::Below });
    // Mitte des zentralen Themas in den Ursprung wie bei den anderen Anordnungen
    let (cx0, cy0) = out.node.1.center();
    out.shift(-cx0, -cy0);
    for p in &mut panels {
        p.rect.x -= cx0;
        p.rect.y -= cy0;
    }
    (out, panels)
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
    let items = b.flat().items;
    let mut ext: std::collections::HashMap<NodeId, Rect> = items.iter().map(|i| (i.0, i.1)).collect();
    for i in items.iter().rev() {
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
