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
    crate::watch::step("Anordnung", || arranged(map, root, kind, measure, text_w))
}

fn arranged(map: &Map, root: NodeId, kind: LayoutKind, measure: &Measure, text_w: &TextWidth) -> Layout {
    SPACING.with(|s| s.set(map.style.spacing.clamp(0.4, 3.0)));
    let cx = Ctx::new(map, root, kind, measure, text_w);
    let (rw, rh) = cx.size(root);
    let root_rect = Rect { x: -rw / 2.0, y: -rh / 2.0, w: rw, h: rh };
    let mut all = Block::new(root, root_rect, Dir::Right, 0);
    let kids = cx.kids(root);

    let mut out = Extras::default();

    match kind {
        LayoutKind::Mindmap | LayoutKind::Bracket => {
            let on = |side: Side| -> Vec<NodeId> { kids.iter().copied().filter(|&c| map.nodes[c].side == side).collect() };
            sides(&cx, &on(Side::Right), &on(Side::Left), rw, &mut all);
        }
        LayoutKind::Clockwise => {
            // rechts von oben nach unten, dann links von unten nach oben
            let (r, l) = around(&kids);
            sides(&cx, &r, &l, rw, &mut all);
        }
        LayoutKind::Radial => {
            let (r, l) = around(&kids);
            arcs(&cx, &r, &l, rw, &mut all);
        }
        LayoutKind::FourCorners => corners(&cx, &kids, (rw, rh), &mut all),
        LayoutKind::Logic | LayoutKind::BracketRight => sides(&cx, &kids, &[], rw, &mut all),
        LayoutKind::Left | LayoutKind::BracketLeft => sides(&cx, &[], &kids, rw, &mut all),
        LayoutKind::UpDown => {
            let (d, u) = halves(&kids);
            stories(&cx, d, u, rh, &mut all);
        }
        LayoutKind::OrgChart => stories(&cx, &kids, &[], rh, &mut all),
        LayoutKind::OrgUp => stories(&cx, &[], &kids, rh, &mut all),
        LayoutKind::Tree => trees(&cx, &kids, false, rh, &mut all),
        LayoutKind::TreeUp => trees(&cx, &kids, true, rh, &mut all),
        LayoutKind::Outline => {
            // die Mitte oben links, alles darunter als eingerückte Liste
            let mut b = cx.block(root, Dir::List);
            b.node.2 = Dir::Right;
            b.shift(-rw / 2.0, -rh / 2.0);
            all = b;
        }
        LayoutKind::Fishbone | LayoutKind::FishboneLeft | LayoutKind::FishboneTop | LayoutKind::FishboneBottom => {
            let (spine, at) = fishbone(&cx, &kids, kind, (rw, rh), &mut all);
            if !spine.is_empty() {
                out.axes.push(spine);
            }
            out.joints = at;
        }
        LayoutKind::Timeline | LayoutKind::TimelineBelow | LayoutKind::TimelineLeft => time_across(&cx, &kids, kind, rw, &mut all, &mut out),
        LayoutKind::TimelineWave => time_wave(&cx, &kids, rw, &mut all, &mut out),
        LayoutKind::TimelineVertical => time_down(&cx, &kids, rh, &mut all, &mut out),
        LayoutKind::Rows => all = rows(&cx, root, &kids, (rw, rh), &mut out),
        LayoutKind::Grid => grid(&cx, &kids, rh, &mut all, &mut out),
        LayoutKind::Matrix | LayoutKind::MatrixColumns | LayoutKind::TreeTable => (all, out.panels) = table_layout(&cx, root, &kids, kind, (rw, rh)),
        LayoutKind::Sunburst | LayoutKind::Bubble => (all, out.panels) = rings(&cx, root, root_rect, kind == LayoutKind::Sunburst),
    }

    // Sprechblase am zentralen Thema: darüber, notfalls über allen Ästen
    if map.nodes[root].callout.is_some() {
        let taken: Vec<Rect> = all.areas().split_off(1);
        if let Some(r) = cx.callout_rect(root, root_rect, Dir::Right, &taken) {
            all.put_callout(root, r);
        }
    }

    // Freie Themen: Teilbaum nach rechts, an ihrer gespeicherten Stelle. Liegt er auf schon
    // gesetzten Punkten, weicht er nach unten aus, bis nichts mehr verdeckt wird.
    // Die Umrandung der Mitte umfasst sie nicht und hält sie außen.
    let around = map.nodes[root].boundary.as_ref().and_then(|_| {
        let all = all.flat();
        let (placed, _) = place(map.nodes.len(), &all.items, &all.callouts);
        frames(map, root, kind, &placed, &all.summaries).into_iter().find(|f| f.id == root)
    });
    for &c in &map.nodes[root].children {
        if let Some((fx, fy)) = map.nodes[c].free {
            let mut b = cx.block(c, Dir::Right);
            b.node.2 = Dir::Free;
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

    finish(map, root, kind, all, out)
}
