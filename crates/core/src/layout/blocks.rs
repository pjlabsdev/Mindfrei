//! Blöcke und der Anordnungs-Zusammenhang für Teilbäume.

use super::*;
use crate::textfmt;

/// Punkt in einem Block: Rechteck, Richtung und Tiefe.
pub(super) type Item = (NodeId, Rect, Dir, usize);

/// Ein fertig angeordneter Teilbaum mit Koordinaten relativ zu seinem Bezugspunkt:
/// Right/Left: Mitte der linken/rechten Kante des Knotens bei (0,0);
/// Down/Up: Mitte der oberen/unteren Kante bei (0,0); List/ListUp: linke obere/untere Ecke bei (0,0).
///
/// Aufgenommene Blöcke bleiben Blöcke mit eigenem Bezug. Einen Teilbaum zu verschieben kostet so
/// nichts; erst `flat` rechnet einmal alle Stellen aus.
pub(super) struct Block {
    pub(super) node: Item,
    /// weitere Punkte (Ringe setzen alle selbst)
    pub(super) items: Vec<Item>,
    pub(super) summaries: Vec<SummaryBox>,
    pub(super) callouts: Vec<(NodeId, Rect)>,
    /// Umrandungen im Block (Punkt samt allem, was dazugehört, mit Rand)
    pub(super) frames: Vec<Rect>,
    pub(super) bbox: Rect,
    /// Aufgenommene Blöcke, um `rest` versetzt
    kids: Vec<Block>,
    rest: (f32, f32),
}

/// Alles aus einem Block an seiner endgültigen Stelle, Eltern vor ihren Unterpunkten.
#[derive(Default)]
pub(super) struct Flat {
    pub(super) items: Vec<Item>,
    pub(super) summaries: Vec<SummaryBox>,
    pub(super) callouts: Vec<(NodeId, Rect)>,
    pub(super) frames: Vec<Rect>,
}

fn moved(r: Rect, d: (f32, f32)) -> Rect {
    Rect { x: r.x + d.0, y: r.y + d.1, ..r }
}

impl Block {
    pub(super) fn shift(&mut self, dx: f32, dy: f32) {
        let d = (dx, dy);
        for it in std::iter::once(&mut self.node).chain(&mut self.items) {
            it.1 = moved(it.1, d);
        }
        self.summaries.iter_mut().for_each(|s| s.shift(d));
        for r in self.callouts.iter_mut().map(|c| &mut c.1).chain(&mut self.frames).chain([&mut self.bbox]) {
            *r = moved(*r, d);
        }
        self.rest = (self.rest.0 + dx, self.rest.1 + dy);
    }
    pub(super) fn absorb(&mut self, mut other: Block) {
        self.bbox = union(self.bbox, other.bbox);
        if self.rest != (0.0, 0.0) {
            other.shift(-self.rest.0, -self.rest.1);
        }
        self.kids.push(other);
    }
    pub(super) fn new(id: NodeId, node: Rect, dir: Dir, depth: usize) -> Block {
        Block { node: (id, node, dir, depth), items: Vec::new(), summaries: Vec::new(), callouts: Vec::new(), frames: Vec::new(), bbox: node, kids: Vec::new(), rest: (0.0, 0.0) }
    }
    /// Enthält der Block mehr als seinen ersten Punkt?
    pub(super) fn has_more(&self) -> bool {
        !self.items.is_empty() || !self.kids.is_empty()
    }
    pub(super) fn flat(&self) -> Flat {
        let mut out = Flat::default();
        self.flatten((0.0, 0.0), &mut out);
        out
    }
    fn flatten(&self, d: (f32, f32), out: &mut Flat) {
        out.items.extend(std::iter::once(&self.node).chain(&self.items).map(|i| (i.0, moved(i.1, d), i.2, i.3)));
        let inner = (d.0 + self.rest.0, d.1 + self.rest.1);
        for k in &self.kids {
            crate::model::deep(|| k.flatten(inner, out));
        }
        out.summaries.extend(self.summaries.iter().map(|s| {
            let mut s = s.clone();
            s.shift(d);
            s
        }));
        out.callouts.extend(self.callouts.iter().map(|c| (c.0, moved(c.1, d))));
        out.frames.extend(self.frames.iter().map(|f| moved(*f, d)));
    }
    /// Belegte Flächen: Punkte (der erste zuerst), Sprechblasen, Zusammenfassungen und Umrandungen.
    pub(super) fn areas(&self) -> Vec<Rect> {
        self.flat().areas()
    }
    /// Sprechblase festlegen und ihren Platz zum Block nehmen.
    pub(super) fn put_callout(&mut self, id: NodeId, r: Rect) {
        self.bbox = union(self.bbox, r);
        self.callouts.push((id, r));
    }
}

impl Flat {
    pub(super) fn areas(&self) -> Vec<Rect> {
        self.items.iter().map(|i| i.1).chain(self.callouts.iter().map(|c| c.1)).chain(self.summaries.iter().map(|s| s.label)).chain(self.frames.iter().copied()).collect()
    }
}

/// Sehr tiefe Maps: die Blöcke der Reihe nach freigeben, nicht ineinander.
impl Drop for Block {
    fn drop(&mut self) {
        let mut left = std::mem::take(&mut self.kids);
        while let Some(mut b) = left.pop() {
            left.append(&mut b.kids);
        }
    }
}

pub(super) struct Ctx<'a> {
    pub(super) map: &'a Map,
    pub(super) kind: LayoutKind,
    pub(super) measure: &'a Measure<'a>,
    pub(super) text_w: &'a TextWidth<'a>,
    /// Tiefe unter der Mitte der Ansicht je Punkt; die Größe wird erst beim ersten Fragen gemessen
    depths: Vec<usize>,
    sizes: Vec<std::cell::Cell<Option<(f32, f32)>>>,
}

impl<'a> Ctx<'a> {
    pub(super) fn new(map: &'a Map, root: NodeId, kind: LayoutKind, measure: &'a Measure<'a>, text_w: &'a TextWidth<'a>) -> Self {
        let mut depths = vec![0; map.nodes.len()];
        let mut stack = vec![root];
        while let Some(id) = stack.pop() {
            for &c in &map.nodes[id].children {
                depths[c] = depths[id] + 1;
                stack.push(c);
            }
        }
        Ctx { map, kind, measure, text_w, depths, sizes: vec![Default::default(); map.nodes.len()] }
    }
}

impl Ctx<'_> {
    /// Hat der Punkt eine Umrandung?
    pub(super) fn framed(&self, id: NodeId) -> bool {
        self.map.nodes[id].boundary.is_some()
    }
    /// Zusätzlicher Abstand zum Elternpunkt, wenn einer der Punkte eine Umrandung hat
    /// (für alle gleich, damit Geschwister in einer Flucht bleiben).
    pub(super) fn frame_room(&self, ids: &[NodeId]) -> f32 {
        if ids.iter().any(|&c| self.framed(c)) { FRAME_PAD } else { 0.0 }
    }
    /// Rand der Umrandung um den fertigen Block von `id` freihalten.
    pub(super) fn frame(&self, b: &mut Block, id: NodeId) {
        if self.framed(id) {
            b.bbox = grow_rect(b.bbox, FRAME_PAD);
            b.frames.push(b.bbox);
        }
    }
    pub(super) fn kids(&self, id: NodeId) -> Vec<NodeId> {
        if self.map.nodes[id].folded {
            Vec::new()
        } else {
            self.map.nodes[id].children.iter().copied().filter(|&c| id != self.map.root || self.map.nodes[c].free.is_none()).collect()
        }
    }
    pub(super) fn depth(&self, id: NodeId) -> usize {
        self.depths[id]
    }
    pub(super) fn size(&self, id: NodeId) -> (f32, f32) {
        self.sizes[id].get().unwrap_or_else(|| {
            let size = (self.measure)(id, self.depth(id));
            self.sizes[id].set(Some(size));
            size
        })
    }
    /// Größe der Sprechblase (Innenabstand wie beim Zeichnen); `text_w` misst in der Standardgröße.
    pub(super) fn callout_size(&self, id: NodeId) -> Option<(f32, f32)> {
        let t = self.map.nodes[id].callout.as_deref()?;
        let k = textfmt::callout(&self.map.nodes[id]).pt(textfmt::CALLOUT_PT) / textfmt::CALLOUT_PT;
        let lines = textfmt::label_lines(t);
        let w = lines.iter().map(|l| (self.text_w)(l) * k).fold(40.0f32, f32::max) + 20.0;
        Some((w, lines.len() as f32 * CALLOUT_LINE * k + 12.0))
    }

    /// Sprechblase eines Punkts in einem Block, der in Richtung `dir` wächst. `kids` ist der Platz
    /// der Unterpunkte, ihrer Sprechblasen und Zusammenfassungen: die Blase weicht ihnen aus.
    pub(super) fn callout_rect(&self, id: NodeId, node: Rect, dir: Dir, kids: &[Rect]) -> Option<Rect> {
        let (w, h) = self.callout_size(id)?;
        let x = if dir == Dir::Left { node.right() - 10.0 - w } else { node.x + 10.0 };
        let above = Rect { x, y: node.y - CALLOUT_GAP - h, w, h };
        let below = Rect { x, y: node.bottom() + CALLOUT_GAP, w, h };
        let side = Rect { x: node.right() + CALLOUT_GAP, y: node.center().1 - h / 2.0, w, h };
        Some(match dir {
            // Organigramm: am Blatt darunter, sonst seitlich (darunter hängen die Unterpunkte)
            Dir::Down if kids.is_empty() => below,
            Dir::Up if kids.is_empty() => above,
            Dir::Down | Dir::Up | Dir::List | Dir::ListUp => side,
            _ => {
                // darüber; liegen dort Unterpunkte, über sie hinweg heben
                let mut r = above;
                for _ in 0..64 {
                    match kids.iter().filter(|k| overlaps(&r, k)).map(|k| k.y).reduce(f32::min) {
                        Some(top) => r.y = top - CALLOUT_GAP - h,
                        None => break,
                    }
                }
                r
            }
        })
    }

    pub(super) fn summary_size(&self, id: NodeId) -> Option<(f32, f32)> {
        let s = self.map.nodes[id].summary.as_ref()?;
        let lines = textfmt::label_lines(s);
        let chars = lines.iter().map(|l| l.chars().count()).max().unwrap_or(1) as f32;
        let k = textfmt::summary(&self.map.nodes[id]).pt(textfmt::SUMMARY_PT) / textfmt::SUMMARY_PT;
        Some((chars * 7.5 * k + 24.0, lines.len() as f32 * SUMMARY_LINE * k + 10.0))
    }

    /// Teilbaum, der in Richtung `dir` wächst (Right, Left, Down, Up, List, ListUp).
    pub(super) fn block(&self, id: NodeId, dir: Dir) -> Block {
        self.block_in(id, dir, &Reach::default())
    }

    /// Geschwister, die in Richtung `dir` wachsen: ihre Unterpunkte beginnen in gemeinsamen Spalten.
    pub(super) fn siblings(&self, ids: &[NodeId], dir: Dir) -> Vec<Block> {
        let reach = if matches!(dir, Dir::Right | Dir::Left) { self.reach(ids) } else { Reach::default() };
        ids.iter().map(|&c| crate::model::deep(|| self.block_in(c, dir, &reach))).collect()
    }

    fn reach(&self, ids: &[NodeId]) -> Reach {
        let mut out = Reach::default();
        for &c in ids {
            let kids = self.kids(c);
            if !kids.is_empty() {
                out.widths.push(self.size(c).0);
                // viele Unterpunkte brauchen Weg, damit ihre Äste weich bleiben
                let fan = kids.len().saturating_sub(3).min(7) as f32 * 4.0;
                out.extra = out.extra.max(fan * SPACING.with(|s| s.get()) + self.frame_room(&kids));
            }
        }
        out
    }

    /// Höhe der Astlinie über (−) bzw. unter (+) der Mitte des Punkts: unterstrichene Punkte
    /// tragen sie am unteren Rand. Klammern setzen immer in der Mitte an.
    pub(super) fn line_off(&self, id: NodeId) -> f32 {
        let under = self.map.style.underlined(self.depth(id));
        if under && !self.kind.brackets() { self.size(id).1 / 2.0 } else { 0.0 }
    }

    /// Hängen die Unterpunkte im Organigramm als Liste statt nebeneinander? So stehen die
    /// letzten Ebenen schmal untereinander, und das Blatt wird nicht unnötig breit.
    fn hangs(&self, d: usize, kids: &[NodeId]) -> bool {
        kids.len() > if d >= 2 { 1 } else { 4 } && d >= 1 && kids.iter().all(|&c| self.kids(c).is_empty())
    }

    fn block_in(&self, id: NodeId, dir: Dir, reach: &Reach) -> Block {
        let (w, h) = self.size(id);
        let d = self.depth(id);
        if matches!(dir, Dir::Down | Dir::Up) && self.hangs(d, &self.kids(id)) {
            let mut b = self.block(id, if dir == Dir::Down { Dir::List } else { Dir::ListUp });
            b.node.2 = dir;
            b.shift(-w / 2.0, 0.0);
            return b;
        }
        let node = match dir {
            Dir::Right => Rect { x: 0.0, y: -h / 2.0, w, h },
            Dir::Left => Rect { x: -w, y: -h / 2.0, w, h },
            Dir::Down => Rect { x: -w / 2.0, y: 0.0, w, h },
            Dir::Up => Rect { x: -w / 2.0, y: -h, w, h },
            Dir::List => Rect { x: 0.0, y: 0.0, w, h },
            Dir::ListUp => Rect { x: 0.0, y: -h, w, h },
            Dir::Free | Dir::Spine => Rect { x: 0.0, y: -h / 2.0, w, h },
        };
        let mut b = Block::new(id, node, dir, d);
        let kids = self.kids(id);
        if kids.is_empty() {
            if let Some(r) = self.callout_rect(id, node, dir, &[]) {
                b.put_callout(id, r);
            }
            self.frame(&mut b, id);
            return b;
        }
        let blocks = self.siblings(&kids, dir);
        let room = self.frame_room(&kids);
        match dir {
            Dir::Right | Dir::Left => {
                let sign = if dir == Dir::Right { 1.0 } else { -1.0 };
                let x = sign * (reach.column(w) + g(&LEVEL_GAP, d) + reach.extra.max(room));
                let mut far = x;
                let (mut y0, mut y1) = (f32::MAX, f32::MIN);
                for mut k in self.pile(blocks, g(&SIBLING_GAP, d + 1), self.line_off(id)) {
                    k.shift(x, 0.0);
                    far = if dir == Dir::Right { far.max(k.bbox.right()) } else { far.min(k.bbox.x) };
                    (y0, y1) = (y0.min(k.bbox.y), y1.max(k.bbox.bottom()));
                    b.absorb(k);
                }
                if let Some((sw, sh)) = self.summary_size(id) {
                    let at = far + sign * SUMMARY_GAP / 2.0;
                    let lx = if dir == Dir::Right { at + SUMMARY_GAP } else { at - SUMMARY_GAP - sw };
                    let label = Rect { x: lx, y: (y0 + y1 - sh) / 2.0, w: sw, h: sh };
                    b.bbox = union(b.bbox, label);
                    b.summaries.push(SummaryBox { id, span: (y0, y1), at, dir, label });
                }
            }
            Dir::Down | Dir::Up => {
                let lg = g(&LEVEL_GAP, d).min(56.0);
                let y = if dir == Dir::Down { h + lg } else { -h - lg };
                let mut far = y;
                let (mut x0, mut x1) = (f32::MAX, f32::MIN);
                // Sprechblasen und Umrandungen brauchen Platz zwischen den Ebenen; alle Geschwister
                // rücken gleich weit, damit sie in einer Reihe bleiben
                let dy = level_shift(&blocks, y, dir == Dir::Up);
                for mut k in line_up(blocks, g(&SIBLING_GAP, d + 1) + 8.0) {
                    k.shift(0.0, dy);
                    far = if dir == Dir::Down { far.max(k.bbox.bottom()) } else { far.min(k.bbox.y) };
                    (x0, x1) = (x0.min(k.bbox.x), x1.max(k.bbox.right()));
                    b.absorb(k);
                }
                if let Some((sw, sh)) = self.summary_size(id) {
                    let at = if dir == Dir::Down { far + SUMMARY_GAP / 2.0 } else { far - SUMMARY_GAP / 2.0 };
                    let ly = if dir == Dir::Down { at + SUMMARY_GAP } else { at - SUMMARY_GAP - sh };
                    let label = Rect { x: (x0 + x1 - sw) / 2.0, y: ly, w: sw, h: sh };
                    b.bbox = union(b.bbox, label);
                    b.summaries.push(SummaryBox { id, span: (x0, x1), at, dir, label });
                }
            }
            Dir::List | Dir::ListUp => {
                let up = dir == Dir::ListUp;
                // Hauptäste einer Gliederung stehen als Gruppen mit mehr Luft
                let gap = if d == 0 { 20.0 * SPACING.with(|s| s.get()) } else { list_gap(false) };
                let mut cursor = if up { -h - gap } else { h + gap };
                let (mut y0, mut y1) = (f32::MAX, f32::MIN);
                let mut right = w;
                for mut k in blocks {
                    // Bezugspunkt eines List-Blocks ist seine obere (ListUp: untere) linke Ecke
                    let dy = if up { cursor - k.bbox.bottom() } else { cursor - k.bbox.y };
                    k.shift(LIST_INDENT + room, dy);
                    y0 = y0.min(k.bbox.y);
                    y1 = y1.max(k.bbox.bottom());
                    right = right.max(k.bbox.right());
                    let gap = if d == 0 { gap } else { list_gap(k.has_more()) };
                    cursor = if up { k.bbox.y - gap } else { k.bbox.bottom() + gap };
                    b.absorb(k);
                }
                if let Some((sw, sh)) = self.summary_size(id) {
                    let at = right + SUMMARY_GAP / 2.0;
                    let label = Rect { x: at + SUMMARY_GAP, y: (y0 + y1) / 2.0 - sh / 2.0, w: sw, h: sh };
                    b.bbox = union(b.bbox, label);
                    b.summaries.push(SummaryBox { id, span: (y0, y1), at, dir: Dir::Right, label });
                }
            }
            Dir::Free | Dir::Spine => {}
        }
        if self.map.nodes[id].callout.is_some() {
            let taken: Vec<Rect> = b.areas().split_off(1);
            if let Some(r) = self.callout_rect(id, node, dir, &taken) {
                b.put_callout(id, r);
            }
        }
        self.frame(&mut b, id);
        b
    }
}

/// Gemeinsame Spalten für die Unterpunkte von Geschwistern.
#[derive(Default)]
pub(super) struct Reach {
    /// Breiten der Geschwister mit Unterpunkten
    widths: Vec<f32>,
    /// zusätzlicher Abstand zur nächsten Ebene
    extra: f32,
}

impl Reach {
    /// So weit reicht die Spalte eines `w` breiten Punkts: bis zum breitesten Geschwister, das
    /// nicht viel breiter ist. Ein einzelner langer Text schiebt so nicht alle anderen hinaus.
    fn column(&self, w: f32) -> f32 {
        self.widths.iter().copied().filter(|v| *v <= w + COLUMN_SLACK).fold(w, f32::max)
    }
}

/// Abstand nach einem Listenpunkt; nach einem mit Unterpunkten etwas mehr.
pub(super) fn list_gap(group: bool) -> f32 {
    (LIST_GAP + if group { 6.0 } else { 0.0 }) * SPACING.with(|s| s.get())
}

impl Ctx<'_> {
    /// Blöcke untereinander. Die Linien des ersten und letzten Punkts liegen gleich weit von
    /// `line`, der Linie des Elternpunkts: ein einzelner oder mittlerer Ast läuft gerade hinaus.
    pub(super) fn pile(&self, mut blocks: Vec<Block>, gap: f32, line: f32) -> Vec<Block> {
        let mut cursor = 0.0;
        let mut ends = (0.0, 0.0);
        for (i, k) in blocks.iter_mut().enumerate() {
            let dy = cursor - k.bbox.y;
            cursor += k.bbox.h + gap;
            k.shift(0.0, dy);
            let at = k.node.1.center().1 + self.line_off(k.node.0);
            ends = (if i == 0 { at } else { ends.0 }, at);
        }
        blocks.iter_mut().for_each(|k| k.shift(0.0, line - (ends.0 + ends.1) / 2.0));
        blocks
    }
}

/// Blöcke nebeneinander, der Elternpunkt (x = 0) mittig zwischen erstem und letztem Punkt.
pub(super) fn line_up(mut blocks: Vec<Block>, gap: f32) -> Vec<Block> {
    let mut cursor = 0.0;
    let mut ends = (0.0, 0.0);
    for (i, k) in blocks.iter_mut().enumerate() {
        let dx = cursor - k.bbox.x;
        cursor += k.bbox.w + gap;
        k.shift(dx, 0.0);
        let at = k.node.1.center().0;
        ends = (if i == 0 { at } else { ends.0 }, at);
    }
    blocks.iter_mut().for_each(|k| k.shift(-(ends.0 + ends.1) / 2.0, 0.0));
    blocks
}

/// Gemeinsamer Versatz einer Reihe von Blöcken: der oberste (nach oben: der unterste) Rand liegt an `y`.
pub(super) fn level_shift(blocks: &[Block], y: f32, up: bool) -> f32 {
    if up {
        y - blocks.iter().map(|k| k.bbox.bottom()).fold(f32::MIN, f32::max)
    } else {
        y - blocks.iter().map(|k| k.bbox.y).fold(f32::MAX, f32::min)
    }
}
