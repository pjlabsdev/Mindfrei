//! Zeilen und Raster.

use super::*;

/// Innenabstand einer Kachel und Abstand zwischen den Kacheln
const TILE_PAD: f32 = 16.0;
const TILE_GAP: f32 = 28.0;
const TILE_ROW: f32 = 44.0;

/// Mitte oben links; Hauptäste untereinander, ihre Unterpunkte in gemeinsamen Spalten daneben.
pub(super) fn rows(cx: &Ctx, root: NodeId, kids: &[NodeId], (rw, rh): (f32, f32), out: &mut Extras) -> Block {
    let space = SPACING.with(|s| s.get());
    let mut b = Block::new(root, Rect { x: 0.0, y: 0.0, w: rw, h: rh }, Dir::Right, 0);
    let indent = LIST_INDENT + cx.frame_room(kids);
    let cells: Vec<Vec<Block>> = kids.iter().map(|&c| cx.siblings(&cx.kids(c), Dir::List)).collect();
    // Spalten: so breit wie ihr breitester Punkt
    let mut colw: Vec<f32> = Vec::new();
    for row in &cells {
        for (i, k) in row.iter().enumerate() {
            if i == colw.len() {
                colw.push(0.0);
            }
            colw[i] = colw[i].max(k.bbox.w);
        }
    }
    let heads = kids.iter().map(|&c| cx.size(c).0).fold(0.0, f32::max);
    let left = indent + heads + 40.0 * space;
    let under = cx.map.style.shape == crate::model::Shape::Underline;
    let mut y = rh + 24.0 * space;
    for (&c, cells) in kids.iter().zip(cells) {
        let (w, h) = cx.size(c);
        let node = Rect { x: indent, y: 0.0, w, h };
        let mut row = Block::new(c, node, Dir::List, 1);
        let (mut x, mut end) = (left, node.right());
        let (mut y0, mut y1) = (f32::MAX, f32::MIN);
        for (mut kb, cw) in cells.into_iter().zip(&colw) {
            kb.items[0].2 = Dir::Spine;
            // Unterpunkt steht auf der Achse der Zeile (Unterstrich = Achse), Kästen mittig darauf
            let k = kb.items[0].1;
            let (dx, dy) = (x - kb.bbox.x, node.center().1 - if under { k.bottom() } else { k.center().1 });
            kb.shift(dx, dy);
            x += cw + 28.0 * space;
            end = kb.bbox.right();
            (y0, y1) = (y0.min(kb.bbox.y), y1.max(kb.bbox.bottom()));
            row.absorb(kb);
        }
        // die Achse endet am letzten Punkt, nicht an dessen Liste
        let stop = row.items.iter().filter(|i| i.2 == Dir::Spine).map(|i| i.1.right()).fold(node.right(), f32::max);
        if y1 > y0 {
            if let Some((sw, sh)) = cx.summary_size(c) {
                let at = end + SUMMARY_GAP / 2.0;
                let label = Rect { x: at + SUMMARY_GAP, y: (y0 + y1) / 2.0 - sh / 2.0, w: sw, h: sh };
                row.bbox = union(row.bbox, label);
                row.summaries.push(SummaryBox { id: c, span: (y0, y1), at, dir: Dir::Right, label });
            }
        }
        if let Some((cw, ch)) = cx.callout_size(c) {
            // über der Zeile, damit weder Achse noch Unterpunkte verdeckt werden
            row.put_callout(c, Rect { x: node.x + 10.0, y: row.bbox.y.min(node.y) - CALLOUT_GAP - ch, w: cw, h: ch });
        }
        cx.frame(&mut row, c);
        // Unterpunkte und Umrandungen können über den Hauptast hinausragen
        let dy = y - row.bbox.y;
        row.shift(0.0, dy);
        let mid = node.center().1 + dy;
        if y1 > y0 {
            out.axes.push(vec![(node.right() - rw / 2.0, mid - rh / 2.0), (stop - rw / 2.0, mid - rh / 2.0)]);
        }
        y = row.bbox.bottom() + 24.0 * space;
        b.absorb(row);
    }
    b.shift(-rw / 2.0, -rh / 2.0);
    b
}

/// Spalten des Rasters: etwa quadratisch, aber mit möglichst wenig Lücken in der letzten Zeile.
fn columns(n: usize) -> usize {
    let c = ((n as f32).sqrt().ceil() as usize).max(1);
    (c..=c + 1).min_by_key(|c| (n.div_ceil(*c) * c - n, *c)).unwrap_or(c)
}

/// Hauptäste als Kacheln (mit Liste) in einem Raster unter der Mitte.
pub(super) fn grid(cx: &Ctx, kids: &[NodeId], rh: f32, all: &mut Block, out: &mut Extras) {
    if kids.is_empty() {
        return;
    }
    let space = SPACING.with(|s| s.get());
    let n = columns(kids.len());
    let mut blocks = cx.siblings(kids, Dir::List);
    // Kacheln einer Spalte sind gleich breit, die einer Zeile gleich hoch
    let mut colw = vec![0.0f32; n];
    let mut rowh = vec![0.0f32; kids.len().div_ceil(n)];
    for (i, b) in blocks.iter_mut().enumerate() {
        b.items[0].2 = Dir::Down;
        colw[i % n] = colw[i % n].max(b.bbox.w + 2.0 * TILE_PAD);
        rowh[i / n] = rowh[i / n].max(b.bbox.h + 2.0 * TILE_PAD);
    }
    let (gap, row_gap) = (TILE_GAP * space, TILE_ROW * space);
    let total = colw.iter().sum::<f32>() + gap * (n - 1) as f32;
    let left = -total / 2.0;
    let trunk = left - gap * 0.75;
    let first = rh / 2.0 + row_gap;
    let mut top = first;
    let mut blocks = blocks.into_iter();
    for (r, h) in rowh.iter().enumerate() {
        let mut x = left;
        for (w, mut b) in colw.iter().zip(blocks.by_ref()) {
            let (dx, dy) = (x + TILE_PAD - b.bbox.x, top + TILE_PAD - b.bbox.y);
            b.shift(dx, dy);
            let (id, node) = (b.items[0].0, b.items[0].1);
            let at = node.center().0;
            let (bus, g0) = (top - row_gap / 2.0, first - row_gap / 2.0);
            // spätere Zeilen hängen an einem gemeinsamen Stamm links neben den Kacheln
            let mut pts = vec![(0.0, rh / 2.0), (0.0, g0)];
            if r > 0 {
                pts.extend([(trunk, g0), (trunk, bus)]);
            }
            pts.extend([(at, bus), (at, node.y)]);
            out.links.push((id, pts));
            let tile = Rect { x, y: top, w: *w, h: *h };
            out.panels.push(Panel { id, rect: tile, tone: Tone::Soft, ring: None });
            all.bbox = union(all.bbox, tile);
            all.absorb(b);
            x += w + gap;
        }
        top += h + row_gap;
    }
}
