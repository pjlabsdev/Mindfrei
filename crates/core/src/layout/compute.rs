//! Berechnung der Anordnung einer ganzen Map.

use super::*;

/// Ordnet die ganze Map an.
pub fn compute(map: &Map, kind: LayoutKind, measure: &Measure) -> Layout {
    compute_from(map, map.root, kind, measure)
}

/// Ordnet den Teilbaum ab `root` an; Sprechblasen mit geschätzter Textbreite.
pub fn compute_from(map: &Map, root: NodeId, kind: LayoutKind, measure: &Measure) -> Layout {
    compute_measured(map, root, kind, measure, &estimate_text_width)
}

/// Ordnet den Teilbaum ab `root` an (Fokusansicht, Präsentation); `text_w` misst Sprechblasentext.
pub fn compute_measured(map: &Map, root: NodeId, kind: LayoutKind, measure: &Measure, text_w: &TextWidth) -> Layout {
    SPACING.with(|s| s.set(map.style.spacing.clamp(0.4, 3.0)));
    let cx = Ctx { map, measure, text_w, root_depth: map.depth(root) };
    let (rw, rh) = cx.size(root);
    let root_rect = Rect { x: -rw / 2.0, y: -rh / 2.0, w: rw, h: rh };
    let mut all = Block::new(root, root_rect, Dir::Right, 0);
    let kids = cx.kids(root);

    // Blöcke links/rechts bzw. oben/unten um die Mitte stapeln
    let stack_side = |group: Vec<NodeId>, dir: Dir, all: &mut Block| {
        if group.is_empty() {
            return;
        }
        let blocks: Vec<Block> = group.iter().map(|&c| cx.block(c, dir)).collect();
        let room = cx.frame_room(&group);
        match dir {
            Dir::Right | Dir::Left => {
                let gap = SIBLING_GAP[0] * map.style.spacing;
                let total: f32 = blocks.iter().map(|k| k.bbox.h).sum::<f32>() + gap * (blocks.len() - 1) as f32;
                let mut cursor = -total / 2.0;
                let x = if dir == Dir::Right { rw / 2.0 + LEVEL_GAP[0] * map.style.spacing + room } else { -rw / 2.0 - LEVEL_GAP[0] * map.style.spacing - room };
                for mut k in blocks {
                    let dy = cursor - k.bbox.y;
                    cursor += k.bbox.h + gap;
                    k.shift(x, dy);
                    all.absorb(k);
                }
            }
            _ => {
                let gap = SIBLING_GAP[0] * map.style.spacing;
                let total: f32 = blocks.iter().map(|k| k.bbox.w).sum::<f32>() + gap * (blocks.len() - 1) as f32;
                let mut cursor = -total / 2.0;
                let y = if dir == Dir::Up { -rh / 2.0 - 60.0 } else { rh / 2.0 + 60.0 };
                // Hauptäste in einer Reihe, auch wenn einer eine Umrandung oder Sprechblase hat
                let dy = level_shift(&blocks, y, dir == Dir::Up);
                for mut k in blocks {
                    let dx = cursor - k.bbox.x;
                    cursor += k.bbox.w + gap;
                    k.shift(dx, dy);
                    all.absorb(k);
                }
            }
        }
    };
    let mut axes: Vec<Vec<(f32, f32)>> = Vec::new();
    let mut links: Vec<(NodeId, Vec<(f32, f32)>)> = Vec::new();
    // Gelenke der Fischgräte; ihre Linien entstehen erst aus den fertigen Lagen
    let mut joints = Joints::new();
    // Hauptäste der Reihe nach auf zwei Seiten (erste Hälfte rechts bzw. unten)
    let halves = |kids: &[NodeId]| -> (Vec<NodeId>, Vec<NodeId>) {
        let n = kids.len().div_ceil(2);
        (kids[..n].to_vec(), kids[n..].to_vec())
    };

    match kind {
        LayoutKind::Mindmap | LayoutKind::Bracket => {
            let r: Vec<_> = kids.iter().copied().filter(|&c| map.nodes[c].side == Side::Right).collect();
            let l: Vec<_> = kids.iter().copied().filter(|&c| map.nodes[c].side == Side::Left).collect();
            stack_side(r, Dir::Right, &mut all);
            stack_side(l, Dir::Left, &mut all);
        }
        LayoutKind::Clockwise => {
            // rechts von oben nach unten, dann links von unten nach oben
            let (r, mut l) = halves(&kids);
            l.reverse();
            stack_side(r, Dir::Right, &mut all);
            stack_side(l, Dir::Left, &mut all);
        }
        LayoutKind::Radial => {
            let (r, mut l) = halves(&kids);
            l.reverse();
            for (group, dir) in [(r, Dir::Right), (l, Dir::Left)] {
                if group.is_empty() {
                    continue;
                }
                let mut side = Block { items: Vec::new(), summaries: Vec::new(), callouts: Vec::new(), frames: Vec::new(), bbox: root_rect };
                stack_side(group.clone(), dir, &mut side);
                // Hauptäste auf einem Bogen: Mitte weit außen, oben und unten nah an der Mitte
                let blocks = split_by_branch(side, &group);
                let half = blocks.iter().map(|b| b.bbox.y.abs().max(b.bbox.bottom().abs())).fold(0.0f32, f32::max) + 40.0;
                for mut b in blocks {
                    let cy = b.items[0].1.center().1;
                    let bulge = (half * half - cy * cy).max(0.0).sqrt() * 0.55;
                    b.shift(if dir == Dir::Right { bulge } else { -bulge }, 0.0);
                    all.absorb(b);
                }
            }
        }
        LayoutKind::UpDown => {
            let (d, u) = halves(&kids);
            stack_side(d, Dir::Down, &mut all);
            stack_side(u, Dir::Up, &mut all);
        }
        LayoutKind::Logic | LayoutKind::BracketRight => stack_side(kids.clone(), Dir::Right, &mut all),
        LayoutKind::Left | LayoutKind::BracketLeft => stack_side(kids.clone(), Dir::Left, &mut all),
        LayoutKind::OrgChart => stack_side(kids.clone(), Dir::Down, &mut all),
        LayoutKind::OrgUp => stack_side(kids.clone(), Dir::Up, &mut all),
        LayoutKind::Outline => {
            // die Mitte oben links, alles darunter als eingerückte Liste
            let mut b = cx.block(root, Dir::List);
            b.items[0].2 = Dir::Right;
            b.shift(-rw / 2.0, -rh / 2.0);
            all = b;
        }
        LayoutKind::Tree | LayoutKind::TreeUp => {
            // Hauptäste in einer Reihe unter (über) der Mitte, darunter (darüber) Listen
            let up = kind == LayoutKind::TreeUp;
            let gap = 36.0;
            let blocks: Vec<Block> = kids
                .iter()
                .map(|&c| {
                    let mut b = cx.block(c, if up { Dir::ListUp } else { Dir::List });
                    b.items[0].2 = if up { Dir::Up } else { Dir::Down };
                    b
                })
                .collect();
            let total: f32 = blocks.iter().map(|k| k.bbox.w).sum::<f32>() + gap * blocks.len().saturating_sub(1) as f32;
            let mut cursor = -total / 2.0;
            let y = if up { -rh / 2.0 - 56.0 } else { rh / 2.0 + 56.0 };
            let dy = level_shift(&blocks, y, up);
            for mut k in blocks {
                let dx = cursor - k.bbox.x;
                cursor += k.bbox.w + gap;
                k.shift(dx, dy);
                all.absorb(k);
            }
        }
        LayoutKind::Fishbone | LayoutKind::FishboneLeft | LayoutKind::FishboneTop | LayoutKind::FishboneBottom => {
            let (spine, at) = fishbone(&cx, &kids, kind, (rw, rh), &mut all);
            if !spine.is_empty() {
                axes.push(spine);
            }
            joints = at;
        }
        LayoutKind::Timeline | LayoutKind::TimelineBelow | LayoutKind::TimelineLeft => {
            // Achse durch die Mitte; Hauptäste nebeneinander, Unterpunkte abwechselnd unten/oben
            let leftward = kind == LayoutKind::TimelineLeft;
            let sign = if leftward { -1.0 } else { 1.0 };
            let mut cursor = sign * (rw / 2.0 + 60.0);
            for (i, &c) in kids.iter().enumerate() {
                let below = i % 2 == 0 || kind == LayoutKind::TimelineBelow;
                let (w, h) = cx.size(c);
                let node = Rect { x: if leftward { cursor - w } else { cursor }, y: -h / 2.0, w, h };
                let mut b = spine_column(&cx, c, node.x, 0.0, below);
                // Sprechblase auf der Seite ohne Unterpunkte
                if let Some((cw, ch)) = cx.callout_size(c) {
                    let y = if below { node.y - CALLOUT_GAP - ch } else { node.bottom() + CALLOUT_GAP };
                    b.put_callout(c, Rect { x: node.x + 10.0, y, w: cw, h: ch });
                }
                cx.frame(&mut b, c);
                // Spalte an der Schreibmarke ausrichten
                let dx = if leftward { cursor - b.bbox.right() } else { cursor - b.bbox.x };
                b.shift(dx, 0.0);
                let width = b.bbox.w;
                all.absorb(b);
                cursor += sign * (width + 34.0);
            }
        }
        LayoutKind::TimelineWave => {
            // Zeitachse in Zeilen zu je vier Hauptästen, abwechselnd nach rechts und nach links
            const PER: usize = 4;
            let cols: Vec<Block> = kids
                .iter()
                .map(|&c| {
                    let mut b = spine_column(&cx, c, 0.0, 0.0, true);
                    if let Some((cw, ch)) = cx.callout_size(c) {
                        let node = b.items[0].1;
                        b.put_callout(c, Rect { x: node.x + 10.0, y: node.y - CALLOUT_GAP - ch, w: cw, h: ch });
                    }
                    cx.frame(&mut b, c);
                    b.shift(-b.bbox.x, 0.0);
                    b
                })
                .collect();
            let colw = cols.iter().map(|b| b.bbox.w).fold(0.0f32, f32::max);
            let x0 = rw / 2.0 + 60.0;
            let step = colw + 34.0;
            let mut axis = vec![(rw / 2.0, 0.0)];
            let mut y = 0.0f32;
            let mut it = cols.into_iter().peekable();
            let mut row = 0usize;
            while it.peek().is_some() {
                let chunk: Vec<Block> = it.by_ref().take(PER).collect();
                let n = chunk.len();
                let mut below = 0.0f32;
                let mut above = 0.0f32;
                for (j, mut b) in chunk.into_iter().enumerate() {
                    let col = if row.is_multiple_of(2) { j } else { PER - 1 - j };
                    b.shift(x0 + col as f32 * step, y);
                    below = below.max(b.bbox.bottom() - y);
                    above = above.max(y - b.bbox.y);
                    all.absorb(b);
                }
                let (first, last) = if row.is_multiple_of(2) { (0, n - 1) } else { (PER - 1, PER - n) };
                let xs = |c: usize| x0 + c as f32 * step;
                if row > 0 {
                    axis.push((xs(first) + if row.is_multiple_of(2) { -20.0 } else { colw + 20.0 }, y));
                }
                let end = if row.is_multiple_of(2) { xs(last) + colw + 20.0 } else { xs(last) - 20.0 };
                axis.push((end, y));
                if it.peek().is_some() {
                    let next_y = y + below + 60.0 + above.max(20.0);
                    let turn = if row.is_multiple_of(2) { xs(PER - 1) + colw + 20.0 } else { x0 - 20.0 };
                    axis.pop();
                    axis.push((turn, y));
                    axis.push((turn, next_y));
                    y = next_y;
                }
                row += 1;
            }
            axes.push(axis);
        }
        LayoutKind::TimelineVertical => {
            // senkrechte Achse unter der Mitte, Hauptäste abwechselnd rechts und links
            let top = rh / 2.0 + 30.0;
            let (mut cur_r, mut cur_l, mut last) = (top, top, top - 34.0);
            let mut bottom = top;
            for (i, &c) in kids.iter().enumerate() {
                let right = i % 2 == 0;
                let dir = if right { Dir::Right } else { Dir::Left };
                let mut b = cx.block(c, dir);
                let ty = (if right { cur_r } else { cur_l }).max(last + 34.0);
                let dy = ty - b.bbox.y;
                let x = 40.0 + cx.frame_room(&kids);
                b.shift(if right { x } else { -x }, dy);
                let node = b.items[0].1;
                last = node.y;
                if right {
                    cur_r = b.bbox.bottom() + 14.0;
                } else {
                    cur_l = b.bbox.bottom() + 14.0;
                }
                bottom = bottom.max(node.center().1);
                let cy = node.center().1;
                links.push((c, vec![(0.0, cy), (if right { node.x } else { node.right() }, cy)]));
                all.absorb(b);
            }
            if !kids.is_empty() {
                axes.push(vec![(0.0, rh / 2.0), (0.0, bottom + 24.0)]);
            }
        }
        LayoutKind::Rows => {
            // Mitte oben links; Hauptäste untereinander, ihre Unterpunkte als Spalten daneben
            let shift_root = (-rw / 2.0, -rh / 2.0);
            let mut b = Block::new(root, Rect { x: 0.0, y: 0.0, w: rw, h: rh }, Dir::Right, 0);
            let indent = LIST_INDENT + cx.frame_room(&kids);
            let mut y = rh + 18.0;
            for &c in &kids {
                let (w, h) = cx.size(c);
                let node = Rect { x: indent, y: 0.0, w, h };
                let mut row = Block::new(c, node, Dir::List, 1);
                let mut x = node.right() + 40.0;
                let (mut y0, mut y1) = (f32::MAX, f32::MIN);
                for k in cx.kids(c) {
                    let mut kb = cx.block(k, Dir::List);
                    kb.items[0].2 = Dir::Spine;
                    // Unterpunkt steht auf der Achse der Zeile (Unterstrich = Achse)
                    let kh = kb.items[0].1.h;
                    let dx = x - kb.bbox.x;
                    kb.shift(dx, node.center().1 - kh);
                    x = kb.bbox.right() + 28.0;
                    (y0, y1) = (y0.min(kb.bbox.y), y1.max(kb.bbox.bottom()));
                    row.absorb(kb);
                }
                let end = x - 28.0;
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
                    let r = Rect { x: node.x + 10.0, y: row.bbox.y.min(node.y) - CALLOUT_GAP - ch, w: cw, h: ch };
                    row.put_callout(c, r);
                }
                cx.frame(&mut row, c);
                // Unterpunkte und Umrandungen können über den Hauptast hinausragen
                let dy = y - row.bbox.y;
                row.shift(0.0, dy);
                let mid = node.center().1 + dy;
                if y1 > y0 {
                    axes.push(vec![(node.right() + shift_root.0, mid + shift_root.1), (end + shift_root.0, mid + shift_root.1)]);
                }
                y = row.bbox.bottom() + 22.0;
                b.absorb(row);
            }
            b.shift(shift_root.0, shift_root.1);
            all = b;
        }
        LayoutKind::Grid => {
            // Hauptäste als Kacheln (mit Liste) in einem Raster unter der Mitte
            let n = kids.len();
            if n > 0 {
                let ncols = (n as f32).sqrt().ceil() as usize;
                let blocks: Vec<Block> = kids
                    .iter()
                    .map(|&c| {
                        let mut b = cx.block(c, Dir::List);
                        b.items[0].2 = Dir::Down;
                        b
                    })
                    .collect();
                let mut colw = vec![0.0f32; ncols];
                let mut rowh = vec![0.0f32; n.div_ceil(ncols)];
                for (i, b) in blocks.iter().enumerate() {
                    colw[i % ncols] = colw[i % ncols].max(b.bbox.w);
                    rowh[i / ncols] = rowh[i / ncols].max(b.bbox.h);
                }
                const CG: f32 = 40.0;
                const RG: f32 = 50.0;
                let total_w = colw.iter().sum::<f32>() + CG * (ncols - 1) as f32;
                let left = -total_w / 2.0;
                let trunk = left - 22.0;
                let mut row_top = vec![rh / 2.0 + RG];
                for h in &rowh {
                    let last = *row_top.last().unwrap_or(&0.0);
                    row_top.push(last + h + RG);
                }
                for (i, mut b) in blocks.into_iter().enumerate() {
                    let (r, c) = (i / ncols, i % ncols);
                    let x = left + colw[..c].iter().sum::<f32>() + CG * c as f32;
                    let top = row_top[r];
                    let dx = x - b.bbox.x;
                    let dy = top - b.bbox.y;
                    b.shift(dx, dy);
                    let node = b.items[0].1;
                    let cxn = node.x + node.w.min(40.0) / 2.0 + 6.0;
                    let bus = top - RG / 2.0;
                    let g0 = row_top[0] - RG / 2.0;
                    let pts = if r == 0 {
                        vec![(0.0, rh / 2.0), (0.0, bus), (cxn, bus), (cxn, node.y)]
                    } else {
                        vec![(0.0, rh / 2.0), (0.0, g0), (trunk, g0), (trunk, bus), (cxn, bus), (cxn, node.y)]
                    };
                    links.push((kids[i], pts));
                    all.absorb(b);
                }
            }
        }
        LayoutKind::Matrix | LayoutKind::MatrixColumns | LayoutKind::TreeTable => {
            let (b, lines) = table_layout(&cx, root, &kids, kind, (rw, rh));
            all = b;
            axes.extend(lines);
        }
        LayoutKind::FourCorners => {
            // Hauptäste reihum in die vier Ecken: rechts oben, rechts unten, links unten, links oben
            let gap = SIBLING_GAP[0] * map.style.spacing;
            let x = rw / 2.0 + LEVEL_GAP[0] * map.style.spacing * 0.6 + cx.frame_room(&kids);
            let mut cursor = [-rh / 2.0 - gap, rh / 2.0 + gap, rh / 2.0 + gap, -rh / 2.0 - gap];
            for (i, &c) in kids.iter().enumerate() {
                let q = i % 4;
                let right = q < 2;
                let up = q == 0 || q == 3;
                let mut b = cx.block(c, if right { Dir::Right } else { Dir::Left });
                let dx = if right { x } else { -x };
                let dy = if up { cursor[q] - b.bbox.bottom() } else { cursor[q] - b.bbox.y };
                b.shift(dx, dy);
                cursor[q] = if up { b.bbox.y - gap } else { b.bbox.bottom() + gap };
                all.absorb(b);
            }
        }
        LayoutKind::Sunburst | LayoutKind::Bubble => {
            let (b, extra_axes) = rings(&cx, root, root_rect, kind == LayoutKind::Sunburst);
            all = b;
            axes.extend(extra_axes);
        }
    }

    // Sprechblase am zentralen Thema: darüber, notfalls über allen Ästen
    let taken: Vec<Rect> = all.areas().split_off(1);
    if let Some(r) = cx.callout_rect(root, root_rect, Dir::Right, &taken) {
        all.put_callout(root, r);
    }

    // Freie Themen: Teilbaum nach rechts, an ihrer gespeicherten Stelle. Liegt er auf schon
    // gesetzten Punkten, weicht er nach unten aus, bis nichts mehr verdeckt wird.
    // Die Umrandung der Mitte umfasst sie nicht und hält sie außen.
    let around = map.nodes[root].boundary.as_ref().and_then(|_| {
        let (placed, _) = place(map.nodes.len(), &all.items, &all.callouts);
        frames(map, root, kind, &placed, &all.summaries).into_iter().find(|f| f.id == root)
    });
    for &c in &map.nodes[root].children {
        if let Some((fx, fy)) = map.nodes[c].free {
            let mut b = cx.block(c, Dir::Right);
            b.items[0].2 = Dir::Free;
            b.shift(fx, fy);
            // Punkte, Sprechblasen, Zusammenfassungen und Umrandungen zählen als belegt
            let taken = all.areas();
            for _ in 0..400 {
                let own = b.areas();
                let hit = own.iter().filter_map(|r| taken.iter().filter(|o| overlaps(&grow_rect(*r, 6.0), o)).map(|o| o.bottom() + 6.0 - r.y).reduce(f32::max)).reduce(f32::max);
                let out = around.iter().flat_map(|f| own.iter().map(|r| f.way_out(&grow_rect(*r, 6.0), false, false))).fold(0.0, f32::max);
                let hit = if out > 0.0 { Some(hit.map_or(out, |h| h.max(out))) } else { hit };
                match hit {
                    Some(dy) => b.shift(0.0, dy.max(12.0)),
                    None => break,
                }
            }
            all.absorb(b);
        }
    }

    finish(map, root, kind, all, axes, links, joints)
}
