//! Zeitachsen: waagrecht, senkrecht und in Zeilen.

use super::*;

/// Überstand der Achse hinter dem letzten Punkt (Platz für die Pfeilspitze)
const AXIS_END: f32 = 34.0;

/// Stellen entlang einer Achse: `low` ist die kleinste erlaubte Stelle je Punkt, `need(j, i)` der
/// Mindestabstand zweier Punkte (j < i). Gleiche Schritte, solange das nicht viel länger wird,
/// sonst so dicht wie möglich.
fn spread(low: &[f32], need: impl Fn(usize, usize) -> f32) -> Vec<f32> {
    let n = low.len();
    let mut tight: Vec<f32> = Vec::with_capacity(n);
    let mut step = 0.0f32;
    for (i, &l) in low.iter().enumerate() {
        let mut at = l;
        for (j, &p) in tight.iter().enumerate() {
            let d = need(j, i);
            at = at.max(p + d);
            step = step.max(d / (i - j) as f32);
        }
        tight.push(at);
    }
    let start = low.iter().enumerate().map(|(i, l)| l - i as f32 * step).fold(f32::MIN, f32::max);
    let (Some(first), Some(last)) = (tight.first(), tight.last()) else { return tight };
    if start + step * (n - 1) as f32 - first <= (last - first) * 1.3 { (0..n).map(|i| start + i as f32 * step).collect() } else { tight }
}

/// Belegte Breite eines Blocks über, auf und unter der Achse (`half`: halbe Höhe der Achspunkte).
fn bands(b: &Block, half: f32) -> [Option<(f32, f32)>; 3] {
    let mut out = [None; 3];
    for r in b.areas().into_iter().chain(b.summaries.iter().map(summary_area)) {
        for (band, on) in out.iter_mut().zip([r.y < -half, r.y < half && r.bottom() > -half, r.bottom() > half]) {
            if on {
                *band = Some(band.map_or((r.x, r.right()), |(a, z): (f32, f32)| (a.min(r.x), z.max(r.right()))));
            }
        }
    }
    out
}

/// Hauptast mit Liste an der Achse, linke Kante bei 0; die Sprechblase auf der Seite ohne Liste.
fn column(cx: &Ctx, c: NodeId, below: bool) -> Block {
    let mut b = spine_column(cx, c, 0.0, 0.0, below);
    if let Some((w, h)) = cx.callout_size(c) {
        let node = b.items[0].1;
        let y = if below { node.y - CALLOUT_GAP - h } else { node.bottom() + CALLOUT_GAP };
        b.put_callout(c, Rect { x: node.x + 10.0, y, w, h });
    }
    cx.frame(&mut b, c);
    b
}

/// Von der Achse gezogene Punkte bleiben mit ihrer Stelle auf der Achse verbunden.
fn tether(cx: &Ctx, b: &Block, out: &mut Extras) {
    let (c, r) = (b.items[0].0, b.items[0].1);
    if cx.map.nodes[c].offset.is_some() {
        out.links.push((c, vec![r.center(), r.center()]));
    }
}

/// Waagrechte Achse durch die Mitte; Hauptäste nebeneinander, Unterpunkte abwechselnd
/// unten und oben (einseitig: alle unten).
pub(super) fn time_across(cx: &Ctx, kids: &[NodeId], kind: LayoutKind, rw: f32, all: &mut Block, out: &mut Extras) {
    if kids.is_empty() {
        return;
    }
    let sign = if kind == LayoutKind::TimelineLeft { -1.0 } else { 1.0 };
    let gap = 34.0 * SPACING.with(|s| s.get());
    let cols: Vec<Block> = kids.iter().enumerate().map(|(i, &c)| column(cx, c, i.is_multiple_of(2) || kind == LayoutKind::TimelineBelow)).collect();
    let half = cols.iter().map(|b| b.items[0].1.h / 2.0).fold(0.0, f32::max);
    let used: Vec<_> = cols.iter().map(|b| bands(b, half)).collect();
    // vom Elternpunkt weg gerechnet; nach links zählt die rechte Kante zuerst
    let start = rw / 2.0 + 56.0 * SPACING.with(|s| s.get());
    let low: Vec<f32> = cols.iter().map(|b| start - if sign > 0.0 { b.bbox.x } else { -b.bbox.right() }).collect();
    let need = |j: usize, i: usize| {
        used[j].iter().zip(&used[i]).filter_map(|(p, q)| (*p).zip(*q)).map(|(p, q)| gap + if sign > 0.0 { p.1 - q.0 } else { q.1 - p.0 }).fold(0.0, f32::max)
    };
    let at = spread(&low, need);
    let mut end = 0.0f32;
    for (mut b, x) in cols.into_iter().zip(at) {
        b.shift(sign * x, 0.0);
        let r = b.frames.last().copied().map_or(b.items[0].1, |f| union(f, b.items[0].1));
        end = if sign > 0.0 { end.max(r.right()) } else { end.min(r.x) };
        tether(cx, &b, out);
        all.absorb(b);
    }
    out.axes.push(vec![(sign * rw / 2.0, 0.0), (end + sign * AXIS_END, 0.0)]);
}

/// So viele Hauptäste stehen in einer Zeile: möglichst volle Zeilen, etwas breiter als hoch.
fn per_row(n: usize) -> usize {
    let ideal = (2.0 * n as f32).sqrt().ceil();
    let cost = |p: usize| (n.div_ceil(p) * p - n) as f32 + (p as f32 - ideal).abs() * 0.5;
    (2..=8).filter(|&p| p < n || n <= 2).min_by(|a, b| cost(*a).total_cmp(&cost(*b))).unwrap_or(2)
}

/// Zeitachse in Zeilen, abwechselnd nach rechts und nach links.
pub(super) fn time_wave(cx: &Ctx, kids: &[NodeId], rw: f32, all: &mut Block, out: &mut Extras) {
    if kids.is_empty() {
        return;
    }
    let space = SPACING.with(|s| s.get());
    let per = per_row(kids.len());
    let cols: Vec<Block> = kids
        .iter()
        .map(|&c| {
            let mut b = column(cx, c, true);
            b.shift(-b.bbox.x, 0.0);
            b
        })
        .collect();
    let colw = cols.iter().map(|b| b.bbox.w).fold(0.0f32, f32::max);
    let x0 = rw / 2.0 + 56.0 * space;
    let step = colw + 34.0 * space;
    // Kehren links und rechts neben den Spalten
    let (west, east) = (x0 - 28.0, x0 + (per - 1) as f32 * step + colw + 28.0);
    let mut axis = vec![(rw / 2.0, 0.0)];
    let mut y = 0.0f32;
    let mut lines: Vec<Vec<Block>> = Vec::new();
    for (i, b) in cols.into_iter().enumerate() {
        if i % per == 0 {
            lines.push(Vec::new());
        }
        if let Some(l) = lines.last_mut() {
            l.push(b);
        }
    }
    // Platz über jeder Zeile für Sprechblasen und Umrandungen, darunter für die Listen
    let above: Vec<f32> = lines.iter().map(|l| l.iter().map(|b| -b.bbox.y).fold(20.0, f32::max)).collect();
    let below: Vec<f32> = lines.iter().map(|l| l.iter().map(|b| b.bbox.bottom()).fold(20.0, f32::max)).collect();
    for (row, line) in lines.into_iter().enumerate() {
        let right = row.is_multiple_of(2);
        let mut end = 0.0;
        for (j, mut b) in line.into_iter().enumerate() {
            let col = if right { j } else { per - 1 - j };
            b.shift(x0 + col as f32 * step, y);
            end = if right { b.items[0].1.right() + AXIS_END } else { b.bbox.x - AXIS_END };
            tether(cx, &b, out);
            all.absorb(b);
        }
        match above.get(row + 1) {
            Some(up) => {
                let turn = if right { east } else { west };
                axis.push((turn, y));
                y += below[row] + 44.0 * space + up;
                axis.push((turn, y));
            }
            None => axis.push((end, y)),
        }
    }
    out.axes.push(axis);
}

/// Senkrechte Achse unter der Mitte, Hauptäste abwechselnd rechts und links.
pub(super) fn time_down(cx: &Ctx, kids: &[NodeId], rh: f32, all: &mut Block, out: &mut Extras) {
    if kids.is_empty() {
        return;
    }
    let space = SPACING.with(|s| s.get());
    let turns: [Vec<NodeId>; 2] = [0, 1].map(|s| kids.iter().copied().skip(s).step_by(2).collect());
    let mut sides = [cx.siblings(&turns[0], Dir::Right).into_iter(), cx.siblings(&turns[1], Dir::Left).into_iter()];
    let blocks: Vec<Block> = (0..kids.len()).filter_map(|i| sides[i % 2].next()).collect();
    let top = rh / 2.0 + 34.0 * space;
    let low: Vec<f32> = blocks.iter().map(|b| top - b.bbox.y).collect();
    let need = |j: usize, i: usize| {
        if (i - j).is_multiple_of(2) {
            blocks[j].bbox.bottom() - blocks[i].bbox.y + 20.0 * space
        } else if i == j + 1 {
            44.0 * space
        } else {
            0.0
        }
    };
    let at = spread(&low, need);
    let x = 44.0 * space + cx.frame_room(kids);
    let mut end = 0.0f32;
    for (i, (mut b, y)) in blocks.into_iter().zip(at).enumerate() {
        let right = i.is_multiple_of(2);
        b.shift(if right { x } else { -x }, y);
        let (c, node) = (b.items[0].0, b.items[0].1);
        end = end.max(node.bottom());
        out.links.push((c, vec![(0.0, y), (if right { node.x } else { node.right() }, y)]));
        all.absorb(b);
    }
    out.axes.push(vec![(0.0, rh / 2.0), (0.0, end + AXIS_END * 0.6)]);
}
