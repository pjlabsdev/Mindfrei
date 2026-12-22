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
        match dir {
            Dir::Right | Dir::Left => {
                let gap = SIBLING_GAP[0] * map.style.spacing;
                let total: f32 = blocks.iter().map(|k| k.bbox.h).sum::<f32>() + gap * (blocks.len() - 1) as f32;
                let mut cursor = -total / 2.0;
                let x = if dir == Dir::Right { rw / 2.0 + LEVEL_GAP[0] * map.style.spacing } else { -rw / 2.0 - LEVEL_GAP[0] * map.style.spacing };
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
                for mut k in blocks {
                    let dx = cursor - k.bbox.x;
                    cursor += k.bbox.w + gap;
                    // nach unten: Oberkante an y, nach oben: Unterkante an y
                    let dy = if dir == Dir::Up { y - k.bbox.bottom() } else { y - k.bbox.y };
                    k.shift(dx, dy);
                    all.absorb(k);
                }
            }
        }
    };
    let mut axes: Vec<Vec<(f32, f32)>> = Vec::new();
    let mut links: Vec<(NodeId, Vec<(f32, f32)>)> = Vec::new();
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
                let mut side = Block { items: Vec::new(), summaries: Vec::new(), callouts: Vec::new(), bbox: root_rect };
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
            for mut k in blocks {
                let dx = cursor - k.bbox.x;
                cursor += k.bbox.w + gap;
                let dy = if up { y - k.bbox.bottom() } else { y - k.bbox.y };
                k.shift(dx, dy);
                all.absorb(k);
            }
        }
        LayoutKind::Timeline | LayoutKind::TimelineBelow | LayoutKind::TimelineLeft | LayoutKind::Fishbone | LayoutKind::FishboneLeft => {
            // Achse durch die Mitte; Hauptäste nebeneinander, Unterpunkte abwechselnd unten/oben
            let fish = matches!(kind, LayoutKind::Fishbone | LayoutKind::FishboneLeft);
            let leftward = matches!(kind, LayoutKind::Fishbone | LayoutKind::TimelineLeft);
            let sign = if leftward { -1.0 } else { 1.0 };
            let mut cursor = if leftward { -rw / 2.0 - 60.0 } else { rw / 2.0 + 60.0 };
            for (i, &c) in kids.iter().enumerate() {
                let below = i % 2 == 0 || kind == LayoutKind::TimelineBelow;
                let (w, h) = cx.size(c);
                // Fischgräte: Hauptast versetzt über/unter der Achse; Zeitachse: auf der Achse
                let off = if fish { if below { 46.0 + h / 2.0 } else { -46.0 - h / 2.0 } } else { 0.0 };
                let node_x = if leftward { cursor - w } else { cursor };
                let mut b = spine_column(&cx, c, node_x, off, below);
                let node = Rect { x: node_x, y: off - h / 2.0, w, h };
                // Sprechblase: Zeitachse auf der Seite ohne Unterpunkte, Fischgräte nach links neben dem Hauptast
                if let Some((cw, ch)) = cx.callout_size(c) {
                    let r = if leftward {
                        Rect { x: node.x - cw - CALLOUT_GAP, y: node.center().1 - ch / 2.0, w: cw, h: ch }
                    } else if below {
                        Rect { x: node.x + 10.0, y: node.y - CALLOUT_GAP - ch, w: cw, h: ch }
                    } else {
                        Rect { x: node.x + 10.0, y: node.bottom() + CALLOUT_GAP, w: cw, h: ch }
                    };
                    b.put_callout(c, r);
                }
                // Spalte an der Schreibmarke ausrichten: nach links endet sie am Hauptast
                if leftward {
                    let dx = cursor - b.bbox.right();
                    b.shift(dx, 0.0);
                } else if b.bbox.x < cursor {
                    let dx = cursor - b.bbox.x;
                    b.shift(dx, 0.0);
                }
                let width = b.bbox.w;
                all.absorb(b);
                cursor += sign * (width + 34.0);
            }
        }
        LayoutKind::TimelineWave => {
            // Zeitachse in Zeilen zu je vier Hauptästen, abwechselnd nach rechts und nach links
            const PER: usize = 4;
            let cols: Vec<Block> = kids.iter().map(|&c| spine_column(&cx, c, 0.0, 0.0, true)).collect();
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
                b.shift(if right { 40.0 } else { -40.0 }, dy);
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
            let mut b = Block { items: vec![(root, Rect { x: 0.0, y: 0.0, w: rw, h: rh }, Dir::Right, 0)], summaries: Vec::new(), callouts: Vec::new(), bbox: Rect { x: 0.0, y: 0.0, w: rw, h: rh } };
            let mut y = rh + 18.0;
            for &c in &kids {
                let (w, h) = cx.size(c);
                let node = Rect { x: LIST_INDENT, y, w, h };
                let mut row = Block { items: vec![(c, node, Dir::List, 1)], summaries: Vec::new(), callouts: Vec::new(), bbox: node };
                let mut x = node.right() + 40.0;
                for k in cx.kids(c) {
                    let mut kb = cx.block(k, Dir::List);
                    kb.items[0].2 = Dir::Spine;
                    // Unterpunkt steht auf der Achse der Zeile (Unterstrich = Achse)
                    let kh = kb.items[0].1.h;
                    kb.shift(x, node.center().1 - kh);
                    x = kb.bbox.right() + 28.0;
                    row.absorb(kb);
                }
                if row.items.len() > 1 {
                    axes.push(vec![(node.right() + shift_root.0, node.center().1 + shift_root.1), (x - 28.0 + shift_root.0, node.center().1 + shift_root.1)]);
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
            let x = rw / 2.0 + LEVEL_GAP[0] * map.style.spacing * 0.6;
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
            let (b, extra_axes, extra_links) = rings(&cx, root, root_rect, kind == LayoutKind::Sunburst);
            all = b;
            axes.extend(extra_axes);
            links.extend(extra_links);
        }
    }

    // Sprechblase am zentralen Thema: darüber, notfalls über allen Ästen
    let taken: Vec<Rect> = all.items.iter().skip(1).map(|it| it.1).chain(all.summaries.iter().map(|s| s.label)).chain(all.callouts.iter().map(|c| c.1)).collect();
    if let Some(r) = cx.callout_rect(root, root_rect, Dir::Right, &taken) {
        all.put_callout(root, r);
    }

    // Freie Themen: Teilbaum nach rechts, an ihrer gespeicherten Stelle. Liegt er auf schon
    // gesetzten Punkten, weicht er nach unten aus, bis nichts mehr verdeckt wird.
    for &c in &map.nodes[root].children {
        if let Some((fx, fy)) = map.nodes[c].free {
            let mut b = cx.block(c, Dir::Right);
            b.items[0].2 = Dir::Free;
            b.shift(fx, fy);
            let step = 12.0;
            for _ in 0..400 {
                let hit = b.items.iter().filter_map(|it| all.items.iter().filter(|o| overlaps(&grow_rect(it.1, 6.0), &o.1)).map(|o| o.1.bottom() + 6.0 - it.1.y).reduce(f32::max)).reduce(f32::max);
                match hit {
                    Some(dy) => b.shift(0.0, dy.max(step)),
                    None => break,
                }
            }
            all.absorb(b);
        }
    }

    let n = map.nodes.len();
    let mut index = vec![None; n];
    let mut placed = Vec::with_capacity(all.items.len());
    for (id, rect, dir, depth) in all.items {
        index[id] = Some(placed.len());
        placed.push(Placed { id, rect, depth, dir, callout: None });
    }
    for (id, r) in all.callouts {
        if let Some(p) = index.get(id).copied().flatten().and_then(|i| placed.get_mut(i)) {
            p.callout = Some(r);
        }
    }
    let mut summaries = all.summaries;
    let mut bounds = all.bbox;
    // Frei verschobene Punkte: Teilbaum um die gespeicherte Verschiebung versetzen.
    // Verschachtelte Verschiebungen addieren sich, weil jeder Nachfahre mitwandert.
    let mut offsets: Option<Vec<(f32, f32)>> = None;
    let mut anchor = index[root].and_then(|i| placed.get(i)).map_or((0.0, 0.0), |p| p.rect.center());
    // das zentrale Thema bewegt sich allein: seine Äste erben die Verschiebung nicht
    let center = if root == map.root && kind.center_moves_alone() { map.nodes[root].offset } else { None };
    if center.is_some() || placed.iter().any(|p| p.id != root && map.nodes[p.id].offset.is_some()) {
        let mut acc = vec![(0.0f32, 0.0f32); n];
        // `placed` ist in Vorordnung (Eltern vor Kindern) – Verschiebung von oben nach unten aufsummieren
        for p in &placed {
            let own = if p.id == root { center.unwrap_or_default() } else { map.nodes[p.id].offset.unwrap_or((0.0, 0.0)) };
            let inherited = match map.nodes[p.id].parent {
                Some(par) if p.id != root && par != root && index[par].is_some() => acc[par],
                _ => (0.0, 0.0),
            };
            acc[p.id] = (inherited.0 + own.0, inherited.1 + own.1);
        }
        for p in placed.iter_mut() {
            let (dx, dy) = acc[p.id];
            p.rect.x += dx;
            p.rect.y += dy;
            if let Some(c) = p.callout.as_mut() {
                c.x += dx;
                c.y += dy;
            }
        }
        for sb in summaries.iter_mut() {
            let (dx, dy) = acc.get(sb.id).copied().filter(|_| sb.id != root).unwrap_or((0.0, 0.0));
            sb.label.x += dx;
            sb.label.y += dy;
            match sb.dir {
                Dir::Right | Dir::Left => {
                    sb.span = (sb.span.0 + dy, sb.span.1 + dy);
                    sb.at += dx;
                }
                _ => {
                    sb.span = (sb.span.0 + dx, sb.span.1 + dx);
                    sb.at += dy;
                }
            }
        }
        bounds = placed.iter().fold(placed[0].rect, |b, p| p.callout.map_or(union(b, p.rect), |c| union(union(b, p.rect), c)));
        for sb in &summaries {
            bounds = union(bounds, sb.label);
        }
        offsets = Some(acc);
    }
    for (id, pts) in links.iter_mut() {
        if let (Some(last), Some(&(dx, dy))) = (pts.last_mut(), offsets.as_ref().and_then(|a| a.get(*id))) {
            last.0 += dx;
            last.1 += dy;
        }
        // Linienzug beginnt an der Mitte: der Anfang geht mit, das erste Stück bleibt senkrecht
        if let (Some((dx, dy)), Some(&home)) = (center, pts.first()) {
            pts[0] = (home.0 + dx, home.1 + dy);
            if let Some(q) = pts.get_mut(1).filter(|q| q.0 == home.0) {
                q.0 += dx;
            }
        }
    }
    // Verschiebung der ganzen Map
    let shift = if root == map.root { map.shift() } else { (0.0, 0.0) };
    if shift != (0.0, 0.0) {
        let (dx, dy) = shift;
        let mv = |r: &mut Rect| {
            r.x += dx;
            r.y += dy;
        };
        for p in placed.iter_mut() {
            mv(&mut p.rect);
            p.callout.iter_mut().for_each(mv);
        }
        for sb in summaries.iter_mut() {
            mv(&mut sb.label);
            let (along, across) = if matches!(sb.dir, Dir::Right | Dir::Left) { (dx, dy) } else { (dy, dx) };
            sb.at += along;
            sb.span = (sb.span.0 + across, sb.span.1 + across);
        }
        for q in axes.iter_mut().flatten().chain(links.iter_mut().flat_map(|l| l.1.iter_mut())) {
            *q = (q.0 + dx, q.1 + dy);
        }
        mv(&mut bounds);
        anchor = (anchor.0 + dx, anchor.1 + dy);
    }
    for a in &axes {
        for &(x, y) in a {
            bounds = union(bounds, Rect { x, y, w: 0.0, h: 0.0 });
        }
    }
    let mut l = Layout { placed, index, bounds, kind, root, anchor, summaries, axes, links, curves: Default::default(), arrow_paths: Default::default(), plain_bounds: bounds, provisional: false };
    reroute(&mut l, map);
    l
}
