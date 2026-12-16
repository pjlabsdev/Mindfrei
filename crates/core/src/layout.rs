//! Berechnet die Positionen aller sichtbaren Knoten in Weltkoordinaten.

use crate::model::{Map, NodeId, Side};

pub use crate::model::LayoutKind;

#[derive(Clone, Copy, Debug, Default)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub fn center(&self) -> (f32, f32) {
        (self.x + self.w / 2.0, self.y + self.h / 2.0)
    }
    pub fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.x && px <= self.x + self.w && py >= self.y && py <= self.y + self.h
    }
    pub fn right(&self) -> f32 {
        self.x + self.w
    }
    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }
}

#[derive(Clone, Debug)]
pub struct Placed {
    pub id: NodeId,
    pub rect: Rect,
    /// Ebene relativ zur Wurzel der Ansicht
    pub depth: usize,
    /// Richtung, in die dieser Punkt an seinem Elternpunkt hängt
    pub dir: Dir,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dir {
    Right,
    Left,
    Down,
    Up,
    /// eingerückte Liste nach unten
    List,
    /// eingerückte Liste nach oben
    ListUp,
    /// freies Thema (ohne Kante zum Elternpunkt)
    Free,
    /// Hauptast auf der Achse (Zeitachse, Fischgräte)
    Spine,
}

/// Platz für eine Zusammenfassung rechts/links neben den Unterpunkten.
#[derive(Clone, Debug)]
pub struct SummaryBox {
    pub id: NodeId,
    /// Spanne der Unterpunkte quer zur Wachstumsrichtung
    pub span: (f32, f32),
    /// Lage der Klammer in Wachstumsrichtung
    pub at: f32,
    pub dir: Dir,
    pub label: Rect,
}

#[derive(Clone)]
pub struct Layout {
    pub placed: Vec<Placed>,
    /// Index in `placed` je NodeId (None = unsichtbar)
    pub index: Vec<Option<usize>>,
    pub bounds: Rect,
    pub kind: LayoutKind,
    pub root: NodeId,
    pub summaries: Vec<SummaryBox>,
}

impl Layout {
    pub fn get(&self, id: NodeId) -> Option<&Placed> {
        self.index.get(id).copied().flatten().map(|i| &self.placed[i])
    }

    pub fn hit(&self, x: f32, y: f32) -> Option<NodeId> {
        self.placed.iter().rev().find(|p| p.rect.contains(x, y)).map(|p| p.id)
    }

    /// Umriss eines sichtbaren Teilbaums.
    pub fn subtree_bounds(&self, map: &Map, id: NodeId) -> Option<Rect> {
        let mut r = self.get(id)?.rect;
        let mut stack = if map.nodes[id].folded { vec![] } else { map.nodes[id].children.clone() };
        while let Some(c) = stack.pop() {
            if map.nodes[c].free.is_some() {
                continue;
            }
            if let Some(p) = self.get(c) {
                r = union(r, p.rect);
                if !map.nodes[c].folded {
                    stack.extend(map.nodes[c].children.iter().copied());
                }
            }
        }
        for s in &self.summaries {
            if s.id == id || map.is_ancestor(id, s.id) {
                r = union(r, s.label);
            }
        }
        Some(r)
    }
}

pub fn union(a: Rect, b: Rect) -> Rect {
    let x0 = a.x.min(b.x);
    let y0 = a.y.min(b.y);
    let x1 = a.right().max(b.right());
    let y1 = a.bottom().max(b.bottom());
    Rect { x: x0, y: y0, w: x1 - x0, h: y1 - y0 }
}

/// Größe eines Knotens (Breite, Höhe) in Welteinheiten, abhängig von der Ebene.
pub type Measure<'a> = dyn Fn(NodeId, usize) -> (f32, f32) + 'a;

const LEVEL_GAP: [f32; 3] = [80.0, 48.0, 36.0];
const SIBLING_GAP: [f32; 3] = [28.0, 10.0, 6.0];
const LIST_INDENT: f32 = 22.0;
const LIST_GAP: f32 = 8.0;
const SUMMARY_GAP: f32 = 18.0;

fn g(arr: &[f32; 3], depth: usize) -> f32 {
    arr[depth.min(2)] * SPACING.with(|s| s.get())
}

thread_local! {
    /// Abstandsfaktor der Map während der Berechnung
    static SPACING: std::cell::Cell<f32> = const { std::cell::Cell::new(1.0) };
}

/// Ein fertig angeordneter Teilbaum mit Koordinaten relativ zu seinem Bezugspunkt:
/// Right/Left: Mitte der linken/rechten Kante des Knotens bei (0,0);
/// Down/Up: Mitte der oberen/unteren Kante bei (0,0); List/ListUp: linke obere/untere Ecke bei (0,0).
struct Block {
    items: Vec<(NodeId, Rect, Dir, usize)>,
    summaries: Vec<SummaryBox>,
    bbox: Rect,
}

impl Block {
    fn shift(&mut self, dx: f32, dy: f32) {
        for it in &mut self.items {
            it.1.x += dx;
            it.1.y += dy;
        }
        for s in &mut self.summaries {
            s.label.x += dx;
            s.label.y += dy;
            match s.dir {
                Dir::Right | Dir::Left | Dir::List | Dir::ListUp => {
                    s.span = (s.span.0 + dy, s.span.1 + dy);
                    s.at += dx;
                }
                _ => {
                    s.span = (s.span.0 + dx, s.span.1 + dx);
                    s.at += dy;
                }
            }
        }
        self.bbox.x += dx;
        self.bbox.y += dy;
    }
    fn absorb(&mut self, other: Block) {
        self.bbox = union(self.bbox, other.bbox);
        self.items.extend(other.items);
        self.summaries.extend(other.summaries);
    }
}

struct Ctx<'a> {
    map: &'a Map,
    measure: &'a Measure<'a>,
    root_depth: usize,
}

impl Ctx<'_> {
    fn kids(&self, id: NodeId) -> Vec<NodeId> {
        if self.map.nodes[id].folded {
            Vec::new()
        } else {
            self.map.nodes[id].children.iter().copied().filter(|&c| self.map.nodes[c].free.is_none()).collect()
        }
    }
    fn depth(&self, id: NodeId) -> usize {
        self.map.depth(id).saturating_sub(self.root_depth)
    }
    fn size(&self, id: NodeId) -> (f32, f32) {
        (self.measure)(id, self.depth(id))
    }
    /// Ungefähre Lage der Sprechblase (wie beim Zeichnen: links bei Dir::Left, unten bei Blättern im Organigramm
    /// und unter der Achse).
    fn callout_rect(&self, id: NodeId, node: Rect, dir: Dir, leaf: bool) -> Option<Rect> {
        let text = self.map.nodes[id].callout.as_deref()?;
        let chars = text.lines().map(|l| l.chars().count()).max().unwrap_or(1) as f32;
        let w = chars * 7.2 + 20.0;
        let h = text.lines().count().max(1) as f32 * 17.0 + 12.0;
        let x = if dir == Dir::Left { node.x + 10.0 - w } else { node.right() - 10.0 };
        let below = match dir {
            Dir::Spine => node.y > 0.0,
            Dir::Down => leaf,
            _ => false,
        };
        let y = if below { node.bottom() + 16.0 } else { node.y - h - 16.0 };
        Some(Rect { x, y, w, h })
    }

    fn summary_size(&self, id: NodeId) -> Option<(f32, f32)> {
        let s = self.map.nodes[id].summary.as_ref()?;
        let chars = s.lines().map(|l| l.chars().count()).max().unwrap_or(1) as f32;
        Some((chars * 7.5 + 24.0, s.lines().count().max(1) as f32 * 18.0 + 10.0))
    }

    /// Teilbaum, der in Richtung `dir` wächst (Right, Left, Down, Up, List, ListUp).
    fn block(&self, id: NodeId, dir: Dir) -> Block {
        let (w, h) = self.size(id);
        let d = self.depth(id);
        let node = match dir {
            Dir::Right => Rect { x: 0.0, y: -h / 2.0, w, h },
            Dir::Left => Rect { x: -w, y: -h / 2.0, w, h },
            Dir::Down => Rect { x: -w / 2.0, y: 0.0, w, h },
            Dir::Up => Rect { x: -w / 2.0, y: -h, w, h },
            Dir::List => Rect { x: 0.0, y: 0.0, w, h },
            Dir::ListUp => Rect { x: 0.0, y: -h, w, h },
            Dir::Free | Dir::Spine => Rect { x: 0.0, y: -h / 2.0, w, h },
        };
        let mut b = Block { items: vec![(id, node, dir, d)], summaries: Vec::new(), bbox: node };
        let kids = self.kids(id);
        // Platz für die Sprechblase freihalten, damit Nachbarpunkte nicht darunter liegen
        if let Some(c) = self.callout_rect(id, node, dir, kids.is_empty()) {
            b.bbox = union(b.bbox, c);
        }
        if kids.is_empty() {
            return b;
        }
        let blocks: Vec<Block> = kids.iter().map(|&c| self.block(c, dir)).collect();
        match dir {
            Dir::Right | Dir::Left => {
                let gap = g(&SIBLING_GAP, d + 1);
                let total: f32 = blocks.iter().map(|k| k.bbox.h).sum::<f32>() + gap * (blocks.len() - 1) as f32;
                let mut cursor = -total / 2.0;
                let x = if dir == Dir::Right { w + g(&LEVEL_GAP, d) } else { -w - g(&LEVEL_GAP, d) };
                let mut far = x;
                for mut k in blocks {
                    let dy = cursor - k.bbox.y;
                    cursor += k.bbox.h + gap;
                    k.shift(x, dy);
                    far = if dir == Dir::Right { far.max(k.bbox.right()) } else { far.min(k.bbox.x) };
                    b.absorb(k);
                }
                if let Some((sw, sh)) = self.summary_size(id) {
                    let at = if dir == Dir::Right { far + SUMMARY_GAP / 2.0 } else { far - SUMMARY_GAP / 2.0 };
                    let lx = if dir == Dir::Right { at + SUMMARY_GAP } else { at - SUMMARY_GAP - sw };
                    let label = Rect { x: lx, y: -sh / 2.0, w: sw, h: sh };
                    b.bbox = union(b.bbox, label);
                    b.summaries.push(SummaryBox { id, span: (-total / 2.0, total / 2.0), at, dir, label });
                }
            }
            Dir::Down | Dir::Up => {
                let gap = g(&SIBLING_GAP, d + 1) + 8.0;
                let total: f32 = blocks.iter().map(|k| k.bbox.w).sum::<f32>() + gap * (blocks.len() - 1) as f32;
                let mut cursor = -total / 2.0;
                let lg = g(&LEVEL_GAP, d).min(56.0);
                let y = if dir == Dir::Down { h + lg } else { -h - lg };
                let mut far = y;
                for mut k in blocks {
                    let dx = cursor - k.bbox.x;
                    cursor += k.bbox.w + gap;
                    k.shift(dx, y);
                    far = if dir == Dir::Down { far.max(k.bbox.bottom()) } else { far.min(k.bbox.y) };
                    b.absorb(k);
                }
                if let Some((sw, sh)) = self.summary_size(id) {
                    let at = if dir == Dir::Down { far + SUMMARY_GAP / 2.0 } else { far - SUMMARY_GAP / 2.0 };
                    let ly = if dir == Dir::Down { at + SUMMARY_GAP } else { at - SUMMARY_GAP - sh };
                    let label = Rect { x: -sw / 2.0, y: ly, w: sw, h: sh };
                    b.bbox = union(b.bbox, label);
                    b.summaries.push(SummaryBox { id, span: (-total / 2.0, total / 2.0), at, dir, label });
                }
            }
            Dir::List | Dir::ListUp => {
                let up = dir == Dir::ListUp;
                let mut cursor = if up { -h - LIST_GAP } else { h + LIST_GAP };
                let (mut y0, mut y1) = (f32::MAX, f32::MIN);
                let mut right = w;
                for mut k in blocks {
                    // Bezugspunkt eines List-Blocks ist seine obere (ListUp: untere) linke Ecke
                    let dy = if up { cursor - k.bbox.bottom() } else { cursor - k.bbox.y };
                    k.shift(LIST_INDENT, dy);
                    y0 = y0.min(k.bbox.y);
                    y1 = y1.max(k.bbox.bottom());
                    right = right.max(k.bbox.right());
                    cursor = if up { k.bbox.y - LIST_GAP } else { k.bbox.bottom() + LIST_GAP };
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
        b
    }
}

/// Ordnet die ganze Map an.
pub fn compute(map: &Map, kind: LayoutKind, measure: &Measure) -> Layout {
    compute_from(map, map.root, kind, measure)
}

/// Ordnet den Teilbaum ab `root` an (Fokusansicht, Präsentation).
pub fn compute_from(map: &Map, root: NodeId, kind: LayoutKind, measure: &Measure) -> Layout {
    SPACING.with(|s| s.set(map.style.spacing.clamp(0.4, 3.0)));
    let cx = Ctx { map, measure, root_depth: map.depth(root) };
    let (rw, rh) = cx.size(root);
    let root_rect = Rect { x: -rw / 2.0, y: -rh / 2.0, w: rw, h: rh };
    let mut all = Block { items: vec![(root, root_rect, Dir::Right, 0)], summaries: Vec::new(), bbox: root_rect };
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
                let y = rh / 2.0 + 60.0;
                for mut k in blocks {
                    let dx = cursor - k.bbox.x;
                    cursor += k.bbox.w + gap;
                    k.shift(dx, y);
                    all.absorb(k);
                }
            }
        }
    };

    match kind {
        LayoutKind::Mindmap => {
            let r: Vec<_> = kids.iter().copied().filter(|&c| map.nodes[c].side == Side::Right).collect();
            let l: Vec<_> = kids.iter().copied().filter(|&c| map.nodes[c].side == Side::Left).collect();
            stack_side(r, Dir::Right, &mut all);
            stack_side(l, Dir::Left, &mut all);
        }
        LayoutKind::Logic => stack_side(kids.clone(), Dir::Right, &mut all),
        LayoutKind::Left => stack_side(kids.clone(), Dir::Left, &mut all),
        LayoutKind::OrgChart => stack_side(kids.clone(), Dir::Down, &mut all),
        LayoutKind::Tree => {
            // Hauptäste in einer Reihe unter der Mitte, darunter Listen
            let gap = 36.0;
            let blocks: Vec<Block> = kids
                .iter()
                .map(|&c| {
                    let mut b = cx.block(c, Dir::List);
                    // Hauptast mittig über seiner Liste ausrichten: Bezug linke obere Ecke
                    b.items[0].2 = Dir::Down;
                    b
                })
                .collect();
            let total: f32 = blocks.iter().map(|k| k.bbox.w).sum::<f32>() + gap * blocks.len().saturating_sub(1) as f32;
            let mut cursor = -total / 2.0;
            let y = rh / 2.0 + 56.0;
            for mut k in blocks {
                let dx = cursor - k.bbox.x;
                cursor += k.bbox.w + gap;
                k.shift(dx, y);
                all.absorb(k);
            }
        }
        LayoutKind::Timeline | LayoutKind::Fishbone => {
            // Achse durch die Mitte; Hauptäste nebeneinander, Unterpunkte abwechselnd unten/oben
            let fish = kind == LayoutKind::Fishbone;
            let sign = if fish { -1.0 } else { 1.0 };
            let mut cursor = if fish { -rw / 2.0 - 60.0 } else { rw / 2.0 + 60.0 };
            for (i, &c) in kids.iter().enumerate() {
                let below = i % 2 == 0;
                let (w, h) = cx.size(c);
                // Fischgräte: Hauptast versetzt über/unter der Achse; Zeitachse: auf der Achse
                let off = if fish { if below { 46.0 + h / 2.0 } else { -46.0 - h / 2.0 } } else { 0.0 };
                let node_x = if fish { cursor - w } else { cursor };
                let node = Rect { x: node_x, y: off - h / 2.0, w, h };
                let mut b = Block { items: vec![(c, node, Dir::Spine, 1)], summaries: Vec::new(), bbox: node };
                if let Some(cr) = cx.callout_rect(c, node, Dir::Spine, cx.kids(c).is_empty()) {
                    b.bbox = union(b.bbox, cr);
                }
                // Unterpunkte als Liste unter (bzw. über) dem Hauptast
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
                let width = b.bbox.w;
                all.absorb(b);
                cursor += sign * (width + 34.0);
            }
        }
    }

    // Freie Themen: Teilbaum nach rechts, an ihrer gespeicherten Stelle
    for &c in &map.nodes[root].children {
        if let Some((fx, fy)) = map.nodes[c].free {
            let mut b = cx.block(c, Dir::Right);
            b.items[0].2 = Dir::Free;
            b.shift(fx, fy);
            all.absorb(b);
        }
    }

    let n = map.nodes.len();
    let mut index = vec![None; n];
    let mut placed = Vec::with_capacity(all.items.len());
    for (id, rect, dir, depth) in all.items {
        index[id] = Some(placed.len());
        placed.push(Placed { id, rect, depth, dir });
    }
    let mut summaries = all.summaries;
    let mut bounds = all.bbox;
    // Frei verschobene Punkte: Teilbaum um die gespeicherte Verschiebung versetzen.
    // Verschachtelte Verschiebungen addieren sich, weil jeder Nachfahre mitwandert.
    if placed.iter().any(|p| p.id != root && map.nodes[p.id].offset.is_some()) {
        let mut acc = vec![(0.0f32, 0.0f32); n];
        // `placed` ist in Vorordnung (Eltern vor Kindern) – Verschiebung von oben nach unten aufsummieren
        for p in &placed {
            let own = if p.id == root { (0.0, 0.0) } else { map.nodes[p.id].offset.unwrap_or((0.0, 0.0)) };
            let inherited = match map.nodes[p.id].parent {
                Some(par) if p.id != root && index[par].is_some() => acc[par],
                _ => (0.0, 0.0),
            };
            acc[p.id] = (inherited.0 + own.0, inherited.1 + own.1);
        }
        for p in placed.iter_mut() {
            let (dx, dy) = acc[p.id];
            p.rect.x += dx;
            p.rect.y += dy;
        }
        for sb in summaries.iter_mut() {
            let (dx, dy) = acc.get(sb.id).copied().unwrap_or((0.0, 0.0));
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
        bounds = placed.iter().fold(placed[0].rect, |b, p| union(b, p.rect));
        for sb in &summaries {
            bounds = union(bounds, sb.label);
        }
    }
    Layout { placed, index, bounds, kind, root, summaries }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offset_moves_subtree() {
        let mut m = sample();
        let a = m.nodes[m.root].children[0];
        let a0 = m.nodes[a].children[0];
        let meas = |id: NodeId, _: usize| (60.0 + id as f32, 20.0);
        let l0 = compute(&m, LayoutKind::Mindmap, &meas);
        m.nodes[a].offset = Some((100.0, 50.0));
        let l1 = compute(&m, LayoutKind::Mindmap, &meas);
        let d = |l: &Layout, id| (l.get(id).unwrap().rect.x, l.get(id).unwrap().rect.y);
        assert_eq!(d(&l1, a), (d(&l0, a).0 + 100.0, d(&l0, a).1 + 50.0));
        assert_eq!(d(&l1, a0), (d(&l0, a0).0 + 100.0, d(&l0, a0).1 + 50.0));
        assert_eq!(d(&l1, m.root), d(&l0, m.root));
    }

    fn sample() -> Map {
        let mut m = Map::new("Root");
        for i in 0..6 {
            let b = m.add_child(m.root, &format!("Ast {i}"));
            for j in 0..3 {
                m.add_child(b, &format!("Punkt {i}.{j}"));
            }
        }
        m
    }

    #[test]
    fn no_overlaps_mindmap() {
        let m = sample();
        for kind in LayoutKind::ALL {
            let l = compute(&m, kind, &|_, d| (if d == 0 { 160.0 } else { 90.0 }, 24.0));
            assert_eq!(l.placed.len(), m.count());
            for a in &l.placed {
                for b in &l.placed {
                    if a.id == b.id {
                        continue;
                    }
                    let overlap = a.rect.x < b.rect.right()
                        && b.rect.x < a.rect.right()
                        && a.rect.y < b.rect.bottom()
                        && b.rect.y < a.rect.bottom();
                    assert!(!overlap, "{kind:?}: {} überlappt {}", a.id, b.id);
                }
            }
        }
    }

    #[test]
    fn folded_hides_children() {
        let mut m = sample();
        let b = m.nodes[m.root].children[0];
        m.nodes[b].folded = true;
        let l = compute(&m, LayoutKind::Mindmap, &|_, _| (80.0, 20.0));
        assert_eq!(l.placed.len(), m.count() - 3);
    }
}
