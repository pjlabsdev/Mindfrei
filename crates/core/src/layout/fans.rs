//! Fächer um die Mitte: Mindmap, Klammern, Rund, Vier Ecken, Organigramm und Baum.

use super::*;

fn spacing() -> f32 {
    SPACING.with(|s| s.get())
}

/// Hauptäste der Reihe nach auf zwei Seiten (erste Hälfte rechts bzw. unten).
pub(super) fn halves(kids: &[NodeId]) -> (&[NodeId], &[NodeId]) {
    kids.split_at(kids.len().div_ceil(2))
}

/// Hauptäste im Uhrzeigersinn: rechts von oben nach unten, links von unten nach oben.
pub(super) fn around(kids: &[NodeId]) -> (Vec<NodeId>, Vec<NodeId>) {
    let (r, l) = halves(kids);
    (r.to_vec(), l.iter().rev().copied().collect())
}

/// Entfernung der äußersten Punkte eines Fächers von der Mitte.
fn reach_y(fan: &[Block]) -> f32 {
    fan.iter().map(|b| b.items[0].1.center().1.abs()).fold(0.0, f32::max)
}

/// Fächer nach rechts (`dir` = Right) oder links, senkrecht schon an seinem Platz.
fn fan(cx: &Ctx, ids: &[NodeId], dir: Dir) -> Vec<Block> {
    cx.pile(cx.siblings(ids, dir), g(&SIBLING_GAP, 0), 0.0)
}

fn signed(dir: Dir, v: f32) -> f32 {
    if dir == Dir::Left { -v } else { v }
}

/// Hauptäste rechts und links der Mitte. Hohe Fächer stehen weiter außen, damit ihre Äste nicht
/// steil werden; beide Seiten halten denselben Abstand.
pub(super) fn sides(cx: &Ctx, right: &[NodeId], left: &[NodeId], rw: f32, all: &mut Block) {
    let fans = [(Dir::Right, fan(cx, right, Dir::Right), right), (Dir::Left, fan(cx, left, Dir::Left), left)];
    let high = fans.iter().map(|f| reach_y(&f.1)).fold(0.0, f32::max);
    let gap = g(&LEVEL_GAP, 0) + (high * 0.14).min(64.0) * spacing();
    for (dir, blocks, ids) in fans {
        let x = signed(dir, rw / 2.0 + gap + cx.frame_room(ids));
        for mut b in blocks {
            b.shift(x, 0.0);
            all.absorb(b);
        }
    }
}

/// Hauptäste auf einem Oval um die Mitte: auf ihrer Höhe weit außen, oben und unten nah daran.
pub(super) fn arcs(cx: &Ctx, right: &[NodeId], left: &[NodeId], rw: f32, all: &mut Block) {
    let fans = [(Dir::Right, fan(cx, right, Dir::Right), right), (Dir::Left, fan(cx, left, Dir::Left), left)];
    // ein gemeinsames Oval für beide Seiten
    let high = fans.iter().map(|f| reach_y(&f.1)).fold(0.0, f32::max) * 1.12 + 30.0;
    let bulge = (high * 0.55).min(170.0) * spacing();
    for (dir, blocks, ids) in fans {
        let base = rw / 2.0 + 44.0 * spacing() + cx.frame_room(ids);
        for mut b in blocks {
            let t = b.items[0].1.center().1 / high;
            b.shift(signed(dir, base + bulge * (1.0 - t * t).max(0.0).sqrt()), 0.0);
            all.absorb(b);
        }
    }
}

/// Hauptäste im Uhrzeigersinn in die vier Ecken: rechts oben, rechts unten, links unten, links oben.
pub(super) fn corners(cx: &Ctx, kids: &[NodeId], (rw, rh): (f32, f32), all: &mut Block) {
    // Äste, die nicht aufgehen, kommen zuerst in gegenüberliegende Ecken
    let more = |k: usize| kids.len() / 4 + usize::from(kids.len() % 4 > k);
    let sizes = [more(0), more(2), more(1), more(3)];
    let gap = g(&SIBLING_GAP, 0);
    let x = rw / 2.0 + g(&LEVEL_GAP, 0) * 0.75 + cx.frame_room(kids);
    let mut rest = kids;
    for (q, n) in sizes.into_iter().enumerate() {
        let (own, after) = rest.split_at(n.min(rest.len()));
        rest = after;
        let (dir, up) = (if q < 2 { Dir::Right } else { Dir::Left }, q == 0 || q == 3);
        let mut ids = own.to_vec();
        // von der Mitte nach außen
        if up == (q < 2) {
            ids.reverse();
        }
        let mut cursor = rh / 2.0 + gap;
        for mut b in cx.siblings(&ids, dir) {
            let dy = if up { -cursor - b.bbox.bottom() } else { cursor - b.bbox.y };
            cursor += b.bbox.h + gap;
            b.shift(signed(dir, x), dy);
            all.absorb(b);
        }
    }
}

/// Hauptäste in einer Reihe unter und über der Mitte. Breite Reihen stehen weiter weg, damit
/// ihre Äste weich auslaufen.
pub(super) fn stories(cx: &Ctx, down: &[NodeId], up: &[NodeId], rh: f32, all: &mut Block) {
    let rows = [(Dir::Down, line_up(cx.siblings(down, Dir::Down), g(&SIBLING_GAP, 0))), (Dir::Up, line_up(cx.siblings(up, Dir::Up), g(&SIBLING_GAP, 0)))];
    put_rows(rows, rh, all);
}

fn put_rows<const N: usize>(rows: [(Dir, Vec<Block>); N], rh: f32, all: &mut Block) {
    let wide = rows.iter().flat_map(|r| &r.1).map(|b| b.items[0].1.center().0.abs()).fold(0.0, f32::max);
    let gap = (56.0 + (wide * 0.07).min(56.0)) * spacing();
    for (dir, blocks) in rows {
        let up = dir == Dir::Up;
        // Hauptäste in einer Reihe, auch wenn einer eine Umrandung oder Sprechblase hat
        let dy = level_shift(&blocks, if up { -rh / 2.0 - gap } else { rh / 2.0 + gap }, up);
        for mut b in blocks {
            b.shift(0.0, dy);
            all.absorb(b);
        }
    }
}

/// Hauptäste in einer Reihe unter (über) der Mitte, darunter (darüber) eingerückte Listen.
pub(super) fn trees(cx: &Ctx, kids: &[NodeId], up: bool, rh: f32, all: &mut Block) {
    let (list, dir) = if up { (Dir::ListUp, Dir::Up) } else { (Dir::List, Dir::Down) };
    let mut blocks = cx.siblings(kids, list);
    for b in &mut blocks {
        b.items[0].2 = dir;
    }
    put_rows([(dir, line_up(blocks, 36.0 * spacing()))], rh, all);
}
