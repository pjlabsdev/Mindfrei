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
    /// Platz der Sprechblase, beim Anordnen freigehalten
    pub callout: Option<Rect>,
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
    /// Zelle, Ring oder Kreis (Tabelle, Sonnendiagramm, Kreise): ohne Ast, wie ein Unterpunkt gezeichnet
    Cell,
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
    /// Achsen (Zeitachse in Zeilen, Zeilen, senkrechte Zeitachse) als Linienzüge
    pub axes: Vec<Vec<(f32, f32)>>,
    /// eigene Kantenführung zu einem Punkt (Linienzug vom Elternpunkt zum Punkt)
    pub links: Vec<(NodeId, Vec<(f32, f32)>)>,
    /// Weg jedes Asts zum Elternpunkt (Index wie `placed`), ausweichend oder von Hand gebogen
    pub curves: Vec<Option<crate::route::Path>>,
    /// Weg jeder Beziehung (Index wie `map.arrows`)
    pub arrow_paths: Vec<Option<crate::route::Path>>,
}

impl Layout {
    /// Weg des Asts zu `id` (Weltkoordinaten).
    pub fn path(&self, id: NodeId) -> Option<&crate::route::Path> {
        self.index.get(id).copied().flatten().and_then(|i| self.curves.get(i)).and_then(Option::as_ref)
    }

    /// Ziehpunkte des Asts zu `id` als eine Kurve (Anfang, erster und letzter Ziehpunkt, Ende).
    pub fn curve(&self, id: NodeId) -> Option<crate::route::Curve> {
        self.path(id).and_then(crate::route::handle_of)
    }

    /// Eigene Kantenführung zu `id`, falls die Anordnung eine vorgibt.
    pub fn link(&self, id: NodeId) -> Option<&[(f32, f32)]> {
        self.links.iter().find(|(i, _)| *i == id).map(|(_, p)| p.as_slice())
    }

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
            if map.nodes[c].free.is_some() && map.nodes[c].parent == Some(map.root) {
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
/// Abstand der Sprechblase vom Punkt (Platz für die Spitze) und Zeilenhöhe darin
pub const CALLOUT_GAP: f32 = 16.0;
pub const CALLOUT_LINE: f32 = 17.0;

/// Breite eines Textes in der Schrift der Sprechblasen (12,5 px).
pub type TextWidth<'a> = dyn Fn(&str) -> f32 + 'a;

/// Schätzung ohne Schriftmaße (Kommandozeile): etwas breiter als die mitgelieferten Schriften.
pub fn estimate_text_width(s: &str) -> f32 {
    s.chars().count() as f32 * 7.4
}

fn overlaps(a: &Rect, b: &Rect) -> bool {
    a.x < b.right() && b.x < a.right() && a.y < b.bottom() && b.y < a.bottom()
}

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
    callouts: Vec<(NodeId, Rect)>,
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
        for c in &mut self.callouts {
            c.1.x += dx;
            c.1.y += dy;
        }
        self.bbox.x += dx;
        self.bbox.y += dy;
    }
    fn absorb(&mut self, other: Block) {
        self.bbox = union(self.bbox, other.bbox);
        self.items.extend(other.items);
        self.summaries.extend(other.summaries);
        self.callouts.extend(other.callouts);
    }
    fn new(id: NodeId, node: Rect, dir: Dir, depth: usize) -> Block {
        Block { items: vec![(id, node, dir, depth)], summaries: Vec::new(), callouts: Vec::new(), bbox: node }
    }
    /// Sprechblase festlegen und ihren Platz zum Block nehmen.
    fn put_callout(&mut self, id: NodeId, r: Rect) {
        self.bbox = union(self.bbox, r);
        self.callouts.push((id, r));
    }
}

struct Ctx<'a> {
    map: &'a Map,
    measure: &'a Measure<'a>,
    text_w: &'a TextWidth<'a>,
    root_depth: usize,
}

impl Ctx<'_> {
    fn kids(&self, id: NodeId) -> Vec<NodeId> {
        if self.map.nodes[id].folded {
            Vec::new()
        } else {
            self.map.nodes[id].children.iter().copied().filter(|&c| id != self.map.root || self.map.nodes[c].free.is_none()).collect()
        }
    }
    fn depth(&self, id: NodeId) -> usize {
        self.map.depth(id).saturating_sub(self.root_depth)
    }
    fn size(&self, id: NodeId) -> (f32, f32) {
        (self.measure)(id, self.depth(id))
    }
    /// Größe der Sprechblase (Schrift 12,5 px, Innenabstand wie beim Zeichnen).
    fn callout_size(&self, id: NodeId) -> Option<(f32, f32)> {
        let t = self.map.nodes[id].callout.as_deref()?;
        let w = t.lines().map(|l| (self.text_w)(l)).fold(40.0f32, f32::max) + 20.0;
        Some((w, t.lines().count().max(1) as f32 * CALLOUT_LINE + 12.0))
    }

    /// Sprechblase eines Punkts in einem Block, der in Richtung `dir` wächst. `kids` ist der Platz
    /// der Unterpunkte, ihrer Sprechblasen und Zusammenfassungen: die Blase weicht ihnen aus.
    fn callout_rect(&self, id: NodeId, node: Rect, dir: Dir, kids: &[Rect]) -> Option<Rect> {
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
            Dir::Free | Dir::Spine | Dir::Cell => Rect { x: 0.0, y: -h / 2.0, w, h },
        };
        let mut b = Block::new(id, node, dir, d);
        let kids = self.kids(id);
        if kids.is_empty() {
            if let Some(r) = self.callout_rect(id, node, dir, &[]) {
                b.put_callout(id, r);
            }
            return b;
        }
        let blocks: Vec<Block> = kids.iter().map(|&c| crate::model::deep(|| self.block(c, dir))).collect();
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
                    // Sprechblasen über (bzw. unter) dem Unterpunkt brauchen Platz zwischen den Ebenen
                    let dy = if dir == Dir::Down { y - k.bbox.y } else { y - k.bbox.bottom() };
                    k.shift(dx, dy);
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
            Dir::Free | Dir::Spine | Dir::Cell => {}
        }
        let taken: Vec<Rect> = b.items.iter().skip(1).map(|it| it.1).chain(b.summaries.iter().map(|s| s.label)).chain(b.callouts.iter().map(|c| c.1)).collect();
        if let Some(r) = self.callout_rect(id, node, dir, &taken) {
            b.put_callout(id, r);
        }
        b
    }
}

/// Hauptast auf einer Achse mit seiner Liste darunter (darüber); Hauptast links bei `x`.
fn spine_column(cx: &Ctx, c: NodeId, x: f32, off: f32, below: bool) -> Block {
    let (w, h) = cx.size(c);
    let node = Rect { x, y: off - h / 2.0, w, h };
    let mut b = Block { items: vec![(c, node, Dir::Spine, 1)], summaries: Vec::new(), callouts: Vec::new(), bbox: node };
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
    b
}

/// Spiegelt eine fertige Anordnung waagrecht (`mx`) und/oder senkrecht (`my`) an der Mitte.
fn mirror_all(b: &mut Block, axes: &mut Lines, links: &mut Links, mx: bool, my: bool) {
    let fr = |r: Rect| Rect { x: if mx { -r.right() } else { r.x }, y: if my { -r.bottom() } else { r.y }, w: r.w, h: r.h };
    let fp = |(x, y): (f32, f32)| (if mx { -x } else { x }, if my { -y } else { y });
    let fd = |d: Dir| match d {
        Dir::Right if mx => Dir::Left,
        Dir::Left if mx => Dir::Right,
        Dir::Down if my => Dir::Up,
        Dir::Up if my => Dir::Down,
        Dir::List if my => Dir::ListUp,
        Dir::ListUp if my => Dir::List,
        d => d,
    };
    for it in &mut b.items {
        it.1 = fr(it.1);
        it.2 = fd(it.2);
    }
    for s in &mut b.summaries {
        s.label = fr(s.label);
        let across = matches!(s.dir, Dir::Right | Dir::Left | Dir::List | Dir::ListUp);
        let (flip_span, flip_at) = if across { (my, mx) } else { (mx, my) };
        if flip_span {
            s.span = (-s.span.1, -s.span.0);
        }
        if flip_at {
            s.at = -s.at;
        }
        // Klammer neben einer Liste zeigt nach der Spiegelung nach links
        s.dir = if mx && matches!(s.dir, Dir::List | Dir::ListUp) { Dir::Left } else { fd(s.dir) };
    }
    for c in &mut b.callouts {
        c.1 = fr(c.1);
    }
    b.bbox = fr(b.bbox);
    for a in axes.iter_mut() {
        a.iter_mut().for_each(|p| *p = fp(*p));
    }
    for (_, a) in links.iter_mut() {
        a.iter_mut().for_each(|p| *p = fp(*p));
    }
}

/// Sichtbarer Teilbaum in Vorordnung: (Punkt, Ebene, Elternpunkt).
fn preorder(cx: &Ctx, root: NodeId) -> Vec<(NodeId, usize, Option<NodeId>)> {
    let mut out = Vec::new();
    let mut stack = vec![(root, 0usize, None)];
    while let Some((id, d, par)) = stack.pop() {
        out.push((id, d, par));
        for k in cx.kids(id).into_iter().rev() {
            stack.push((k, d + 1, Some(id)));
        }
    }
    out
}

/// Anzahl der Blätter je Punkt (Gewicht für Kreisausschnitte), Index wie `order`.
fn leaf_weights(order: &[(NodeId, usize, Option<NodeId>)]) -> std::collections::HashMap<NodeId, f32> {
    let mut w: std::collections::HashMap<NodeId, f32> = std::collections::HashMap::new();
    for &(id, _, par) in order.iter().rev() {
        let own = *w.entry(id).or_insert(0.0);
        let own = own.max(1.0);
        w.insert(id, own);
        if let Some(p) = par {
            *w.entry(p).or_insert(0.0) += own;
        }
    }
    w
}

fn circle(cx: f32, cy: f32, r: f32) -> Vec<(f32, f32)> {
    (0..=72).map(|i| i as f32 / 72.0 * std::f32::consts::TAU).map(|a| (cx + r * a.cos(), cy + r * a.sin())).collect()
}

/// Sonnendiagramm: Mitte im Kreis, jede Ebene ein Ring, Ausschnitte nach Zahl der Blätter.
fn sunburst(cx: &Ctx, root: NodeId, all: &mut Block, axes: &mut Lines) {
    use std::f32::consts::{FRAC_PI_2, TAU};
    let order = preorder(cx, root);
    let weight = leaf_weights(&order);
    let size = |id: NodeId, d: usize| (cx.measure)(id, d);
    let max_d = order.iter().map(|o| o.1).max().unwrap_or(0);
    // Winkel je Punkt
    let mut span: std::collections::HashMap<NodeId, (f32, f32)> = std::collections::HashMap::new();
    span.insert(root, (-FRAC_PI_2, TAU - FRAC_PI_2));
    let mut next: std::collections::HashMap<NodeId, f32> = std::collections::HashMap::new();
    for &(id, _, par) in &order {
        let Some(p) = par else { continue };
        let (p0, p1) = span[&p];
        let wp = weight[&p].max(1.0);
        let start = *next.get(&p).unwrap_or(&p0);
        let a1 = start + (p1 - p0) * weight[&id] / wp;
        next.insert(p, a1);
        span.insert(id, (start, a1));
    }
    let (rw, rh) = size(root, 0);
    let mut radius = vec![(rw * rw + rh * rh).sqrt() / 2.0 + 14.0];
    for d in 1..=max_d {
        let inner = radius[d - 1];
        let ring = order.iter().filter(|o| o.1 == d).map(|o| { let (w, h) = size(o.0, d); w.max(h) }).fold(0.0f32, f32::max) + 24.0;
        // Mitte des Rings so weit außen, dass jeder Punkt in seinen Ausschnitt passt
        let mut mid = inner + ring / 2.0;
        for o in order.iter().filter(|o| o.1 == d) {
            let (a0, a1) = span[&o.0];
            let (w, _) = size(o.0, d);
            mid = mid.max(((w + 10.0) / (a1 - a0).max(1e-3)).min(inner + ring / 2.0 + 1500.0));
        }
        radius.push(mid + ring / 2.0);
    }
    *all = Block::new(root, Rect { x: -rw / 2.0, y: -rh / 2.0, w: rw, h: rh }, Dir::Right, 0);
    for &(id, d, par) in &order {
        if par.is_none() {
            continue;
        }
        let (a0, a1) = span[&id];
        let mid = (radius[d - 1] + radius[d]) / 2.0;
        let a = (a0 + a1) / 2.0;
        let (w, h) = size(id, d);
        let node = Rect { x: mid * a.cos() - w / 2.0, y: mid * a.sin() - h / 2.0, w, h };
        all.absorb(Block::new(id, node, Dir::Cell, d));
        // Grenze des Ausschnitts (nur wo nicht der ganze Kreis belegt ist)
        if (a1 - a0) < TAU - 1e-3 {
            let (r0, r1) = (radius[d - 1], radius[d]);
            axes.push(vec![(r0 * a0.cos(), r0 * a0.sin()), (r1 * a0.cos(), r1 * a0.sin())]);
        }
    }
    for &r in &radius {
        if max_d > 0 {
            axes.push(circle(0.0, 0.0, r));
        }
    }
}

/// Kreise: jeder Punkt mit Unterpunkten ist ein Kreis, Titel oben, Unterpunkte als Kreise darin.
fn circle_packing(cx: &Ctx, root: NodeId, all: &mut Block, axes: &mut Lines) {
    let order = preorder(cx, root);
    let size = |id: NodeId, d: usize| (cx.measure)(id, d);
    let mut kids: std::collections::HashMap<NodeId, Vec<NodeId>> = std::collections::HashMap::new();
    for &(id, _, par) in &order {
        if let Some(p) = par {
            kids.entry(p).or_default().push(id);
        }
    }
    const GAP: f32 = 8.0;
    // Halbmesser je Punkt und Lage der Unterpunkte relativ zur Mitte (von den Blättern her)
    let mut rad: std::collections::HashMap<NodeId, f32> = std::collections::HashMap::new();
    let mut offs: std::collections::HashMap<NodeId, (f32, f32)> = std::collections::HashMap::new();
    let mut label_y: std::collections::HashMap<NodeId, f32> = std::collections::HashMap::new();
    for &(id, d, _) in order.iter().rev() {
        let (w, h) = size(id, d);
        let Some(ks) = kids.get(&id) else {
            rad.insert(id, (w * w + h * h).sqrt() / 2.0 + GAP);
            continue;
        };
        // Unterpunkte zeilenweise, jede Zeile so hoch wie ihr größter Kreis
        let area: f32 = ks.iter().map(|k| (2.0 * rad[k] + GAP).powi(2)).sum();
        let target = (area.sqrt() * 1.5).max(ks.iter().map(|k| 2.0 * rad[k] + GAP).fold(0.0, f32::max));
        let mut rows: Vec<(Vec<NodeId>, f32, f32)> = vec![(Vec::new(), 0.0, 0.0)];
        for &k in ks {
            let dk = 2.0 * rad[&k] + GAP;
            let last = rows.len() - 1;
            if rows[last].1 + dk > target * 1.05 && !rows[last].0.is_empty() {
                rows.push((Vec::new(), 0.0, 0.0));
            }
            let r = rows.last_mut().unwrap_or_else(|| unreachable!());
            r.0.push(k);
            r.1 += dk;
            r.2 = r.2.max(dk);
        }
        let gh: f32 = rows.iter().map(|r| r.2).sum();
        let ch = h + 6.0 + gh;
        let top = -ch / 2.0;
        let mut y = top + h + 6.0;
        let mut far = ((w / 2.0).powi(2) + top.powi(2)).sqrt();
        for (row, rw_, rh_) in &rows {
            let mut x = -rw_ / 2.0;
            for &k in row {
                let dk = 2.0 * rad[&k] + GAP;
                let c = (x + dk / 2.0, y + rh_ / 2.0);
                offs.insert(k, c);
                far = far.max((c.0 * c.0 + c.1 * c.1).sqrt() + rad[&k]);
                x += dk;
            }
            y += rh_;
        }
        label_y.insert(id, top);
        rad.insert(id, far + GAP);
    }
    let mut center: std::collections::HashMap<NodeId, (f32, f32)> = std::collections::HashMap::new();
    center.insert(root, (0.0, 0.0));
    let mut first = true;
    for &(id, d, par) in &order {
        if let Some(p) = par {
            let (px, py) = center[&p];
            let (ox, oy) = offs.get(&id).copied().unwrap_or((0.0, 0.0));
            center.insert(id, (px + ox, py + oy));
        }
        let (x, y) = center[&id];
        let (w, h) = size(id, d);
        let node = match label_y.get(&id) {
            Some(t) => Rect { x: x - w / 2.0, y: y + t, w, h },
            None => Rect { x: x - w / 2.0, y: y - h / 2.0, w, h },
        };
        let r = rad[&id];
        if d > 0 || kids.contains_key(&id) {
            axes.push(circle(x, y, r));
        }
        let b = Block::new(id, node, if d == 0 { Dir::Right } else { Dir::Cell }, d);
        if first {
            *all = b;
            all.bbox = Rect { x: x - r, y: y - r, w: 2.0 * r, h: 2.0 * r };
            first = false;
        } else {
            all.absorb(b);
        }
    }
}

/// Blasen: Unterpunkte rundum, jede Ebene weiter außen, gerade Linien von Mitte zu Mitte.
fn bubble(cx: &Ctx, root: NodeId, all: &mut Block, links: &mut Links) {
    use std::f32::consts::{FRAC_PI_2, TAU};
    let order = preorder(cx, root);
    let weight = leaf_weights(&order);
    let size = |id: NodeId, d: usize| (cx.measure)(id, d);
    let max_d = order.iter().map(|o| o.1).max().unwrap_or(0);
    let mut span: std::collections::HashMap<NodeId, (f32, f32)> = std::collections::HashMap::new();
    span.insert(root, (-FRAC_PI_2, TAU - FRAC_PI_2));
    let mut next: std::collections::HashMap<NodeId, f32> = std::collections::HashMap::new();
    for &(id, _, par) in &order {
        let Some(p) = par else { continue };
        let (p0, p1) = span[&p];
        let start = *next.get(&p).unwrap_or(&p0);
        let a1 = start + (p1 - p0) * weight[&id] / weight[&p].max(1.0);
        next.insert(p, a1);
        span.insert(id, (start, a1));
    }
    let (rw, rh) = size(root, 0);
    let mut radius = vec![0.0f32];
    let mut prev = rw.max(rh) / 2.0;
    for d in 1..=max_d {
        let at_d: Vec<_> = order.iter().filter(|o| o.1 == d).collect();
        let big = at_d.iter().map(|o| { let (w, h) = size(o.0, d); w.max(h) }).fold(0.0f32, f32::max);
        let mut r = radius[d - 1] + prev + big / 2.0 + 40.0 * cx.map.style.spacing.clamp(0.4, 3.0);
        for o in &at_d {
            let (a0, a1) = span[&o.0];
            let (w, h) = size(o.0, d);
            r = r.max(((w.max(h) + 12.0) / (a1 - a0).max(1e-3)).min(radius[d - 1] + 2500.0));
        }
        radius.push(r);
        prev = big / 2.0;
    }
    *all = Block::new(root, Rect { x: -rw / 2.0, y: -rh / 2.0, w: rw, h: rh }, Dir::Right, 0);
    let mut center: std::collections::HashMap<NodeId, (f32, f32)> = std::collections::HashMap::new();
    center.insert(root, (0.0, 0.0));
    for &(id, d, par) in &order {
        let Some(p) = par else { continue };
        let (a0, a1) = span[&id];
        let a = if order.iter().filter(|o| o.2 == Some(p)).count() == 1 && d > 1 { (span[&p].0 + span[&p].1) / 2.0 } else { (a0 + a1) / 2.0 };
        let (x, y) = (radius[d] * a.cos(), radius[d] * a.sin());
        center.insert(id, (x, y));
        let (w, h) = size(id, d);
        all.absorb(Block::new(id, Rect { x: x - w / 2.0, y: y - h / 2.0, w, h }, Dir::Free, d));
        links.push((id, vec![center[&p], (x, y)]));
    }
}

/// Zerlegt einen Block aus mehreren Hauptästen wieder in je einen Block pro Hauptast.
fn split_by_branch(side: Block, group: &[NodeId]) -> Vec<Block> {
    let mut out: Vec<Block> = Vec::new();
    let mut cur: Option<Block> = None;
    for it in side.items {
        if group.contains(&it.0) {
            if let Some(b) = cur.take() {
                out.push(b);
            }
            cur = Some(Block { bbox: it.1, items: vec![it], summaries: Vec::new(), callouts: Vec::new() });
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
    out
}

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
    let (all, axes, links) = arrange(&cx, root, kind, root_rect);
    compute_rest(&cx, root, kind, root_rect, all, axes, links)
}

type Lines = Vec<Vec<(f32, f32)>>;
type Links = Vec<(NodeId, Vec<(f32, f32)>)>;

/// Ordnet die Mitte und ihre Äste je nach Anordnung an (ohne freie Themen und Verschiebungen).
fn arrange(cx: &Ctx, root: NodeId, kind: LayoutKind, root_rect: Rect) -> (Block, Lines, Links) {
    let map = cx.map;
    let (rw, rh) = (root_rect.w, root_rect.h);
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
        LayoutKind::Timeline | LayoutKind::TimelineBelow | LayoutKind::Fishbone | LayoutKind::FishboneLeft => {
            // Achse durch die Mitte; Hauptäste nebeneinander, Unterpunkte abwechselnd unten/oben
            let fish = matches!(kind, LayoutKind::Fishbone | LayoutKind::FishboneLeft);
            let leftward = kind == LayoutKind::Fishbone;
            let sign = if leftward { -1.0 } else { 1.0 };
            let mut cursor = if leftward { -rw / 2.0 - 60.0 } else { rw / 2.0 + 60.0 };
            for (i, &c) in kids.iter().enumerate() {
                let below = i % 2 == 0 || kind == LayoutKind::TimelineBelow;
                let (w, h) = cx.size(c);
                // Fischgräte: Hauptast versetzt über/unter der Achse; Zeitachse: auf der Achse
                let off = if fish { if below { 46.0 + h / 2.0 } else { -46.0 - h / 2.0 } } else { 0.0 };
                let node_x = if leftward { cursor - w } else { cursor };
                let mut b = spine_column(cx, c, node_x, off, below);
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
            let cols: Vec<Block> = kids.iter().map(|&c| spine_column(cx, c, 0.0, 0.0, true)).collect();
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
        LayoutKind::OutlineLeft | LayoutKind::OutlineUp | LayoutKind::OutlineUpLeft | LayoutKind::TimelineLeft | LayoutKind::TimelineVerticalUp => {
            // gespiegelte Spielart einer anderen Anordnung
            let (base, mx, my) = kind.mirror().unwrap_or((LayoutKind::Outline, false, false));
            let (b, ax, ln) = arrange(cx, root, base, root_rect);
            all = b;
            axes = ax;
            links = ln;
            if mx {
                // Listen hängen sonst am linken Rand des Elternpunkts: Linienzug vorgeben
                let at: std::collections::HashMap<NodeId, Rect> = all.items.iter().map(|it| (it.0, it.1)).collect();
                for it in &all.items {
                    if !matches!(it.2, Dir::List | Dir::ListUp) || links.iter().any(|l| l.0 == it.0) {
                        continue;
                    }
                    let Some(pr) = map.nodes[it.0].parent.and_then(|p| at.get(&p)) else { continue };
                    let py = if it.2 == Dir::List { pr.bottom() } else { pr.y };
                    let cy = it.1.center().1;
                    links.push((it.0, vec![(pr.x + 12.0, py), (pr.x + 12.0, cy), (it.1.x, cy)]));
                }
            }
            mirror_all(&mut all, &mut axes, &mut links, mx, my);
            if base == LayoutKind::Timeline {
                // Achse von der Mitte bis hinter den letzten Hauptast
                let end = all.items.iter().filter(|it| it.2 == Dir::Spine).map(|it| it.1.x).fold(-rw / 2.0, f32::min);
                if end < -rw / 2.0 {
                    axes.push(vec![(-rw / 2.0, 0.0), (end - 30.0, 0.0)]);
                }
            }
        }
        LayoutKind::Matrix => {
            // Titel links über alle Zeilen; je Hauptast eine Zeile, seine Unterpunkte als Zellen daneben
            const P: f32 = 12.0;
            let rows: Vec<(NodeId, Vec<Block>)> = kids
                .iter()
                .map(|&c| {
                    let cells = cx
                        .kids(c)
                        .into_iter()
                        .map(|k| {
                            let mut b = cx.block(k, Dir::List);
                            b.items[0].2 = Dir::Cell;
                            b
                        })
                        .collect();
                    (c, cells)
                })
                .collect();
            let ncols = rows.iter().map(|r| r.1.len()).max().unwrap_or(0);
            let mut colw = vec![0.0f32; ncols + 1];
            let mut rowh = Vec::with_capacity(rows.len());
            for (c, cells) in &rows {
                let (w, h) = cx.size(*c);
                colw[0] = colw[0].max(w + 2.0 * P);
                let mut rh_ = h + 2.0 * P;
                for (j, b) in cells.iter().enumerate() {
                    colw[j + 1] = colw[j + 1].max(b.bbox.w + 2.0 * P);
                    rh_ = rh_.max(b.bbox.h + 2.0 * P);
                }
                rowh.push(rh_);
            }
            let total_h = rowh.iter().sum::<f32>().max(rh + 2.0 * P);
            let left = -rw / 2.0 - P;
            let top = -total_h / 2.0;
            let x1 = rw / 2.0 + P;
            let right = x1 + colw.iter().sum::<f32>();
            let mut y = top;
            for ((c, cells), h) in rows.into_iter().zip(rowh) {
                let (w, nh) = cx.size(c);
                let node = Rect { x: x1 + P, y: y + (h - nh) / 2.0, w, h: nh };
                all.absorb(Block::new(c, node, Dir::Cell, 1));
                let mut x = x1 + colw[0];
                for (j, mut b) in cells.into_iter().enumerate() {
                    let dx = x + P - b.bbox.x;
                    let dy = y + P - b.bbox.y;
                    b.shift(dx, dy);
                    all.absorb(b);
                    x += colw[j + 1];
                }
                y += h;
                if y < top + total_h - 0.5 {
                    axes.push(vec![(x1, y), (right, y)]);
                }
            }
            axes.push(vec![(left, top), (right, top), (right, top + total_h), (left, top + total_h), (left, top)]);
            let mut x = x1;
            for w in &colw {
                axes.push(vec![(x, top), (x, top + total_h)]);
                x += w;
            }
            axes.pop();
        }
        LayoutKind::TreeTable => {
            // Titel oben über alle Spalten; je Hauptast eine Spalte, seine Unterpunkte als Zeilen darunter
            const P: f32 = 12.0;
            let cols: Vec<(NodeId, Vec<Block>)> = kids
                .iter()
                .map(|&c| {
                    let cells = cx
                        .kids(c)
                        .into_iter()
                        .map(|k| {
                            let mut b = cx.block(k, Dir::List);
                            b.items[0].2 = Dir::Cell;
                            b
                        })
                        .collect();
                    (c, cells)
                })
                .collect();
            let nrows = cols.iter().map(|r| r.1.len()).max().unwrap_or(0);
            let mut rowh = vec![0.0f32; nrows + 1];
            let mut colw = Vec::with_capacity(cols.len());
            for (c, cells) in &cols {
                let (w, h) = cx.size(*c);
                rowh[0] = rowh[0].max(h + 2.0 * P);
                let mut cw = w + 2.0 * P;
                for (j, b) in cells.iter().enumerate() {
                    rowh[j + 1] = rowh[j + 1].max(b.bbox.h + 2.0 * P);
                    cw = cw.max(b.bbox.w + 2.0 * P);
                }
                colw.push(cw);
            }
            let sum: f32 = colw.iter().sum();
            if !colw.is_empty() && sum < rw + 2.0 * P {
                let extra = (rw + 2.0 * P - sum) / colw.len() as f32;
                colw.iter_mut().for_each(|w| *w += extra);
            }
            let total_w = colw.iter().sum::<f32>().max(rw + 2.0 * P);
            let left = -total_w / 2.0;
            let top = -rh / 2.0 - P;
            let y1 = rh / 2.0 + P;
            let bottom = if cols.is_empty() { y1 } else { y1 + rowh.iter().sum::<f32>() };
            let mut x = left;
            for ((c, cells), w) in cols.into_iter().zip(colw) {
                let (nw, nh) = cx.size(c);
                let node = Rect { x: x + (w - nw) / 2.0, y: y1 + (rowh[0] - nh) / 2.0, w: nw, h: nh };
                all.absorb(Block::new(c, node, Dir::Cell, 1));
                let mut y = y1 + rowh[0];
                for (j, mut b) in cells.into_iter().enumerate() {
                    let dx = x + P - b.bbox.x;
                    let dy = y + P - b.bbox.y;
                    b.shift(dx, dy);
                    all.absorb(b);
                    y += rowh[j + 1];
                }
                x += w;
                if x < left + total_w - 0.5 {
                    axes.push(vec![(x, y1), (x, bottom)]);
                }
            }
            axes.push(vec![(left, top), (left + total_w, top), (left + total_w, bottom), (left, bottom), (left, top)]);
            if bottom > y1 {
                let mut y = y1;
                for h in &rowh {
                    axes.push(vec![(left, y), (left + total_w, y)]);
                    y += h;
                }
            }
        }
        LayoutKind::Sunburst => sunburst(cx, root, &mut all, &mut axes),
        LayoutKind::CirclePacking => circle_packing(cx, root, &mut all, &mut axes),
        LayoutKind::Bubble => bubble(cx, root, &mut all, &mut links),
    }

    (all, axes, links)
}

fn compute_rest(cx: &Ctx, root: NodeId, kind: LayoutKind, root_rect: Rect, mut all: Block, axes: Lines, mut links: Links) -> Layout {
    let map = cx.map;
    // Sprechblase am zentralen Thema: darüber, notfalls über allen Ästen
    let taken: Vec<Rect> = all.items.iter().skip(1).map(|it| it.1).chain(all.summaries.iter().map(|s| s.label)).chain(all.callouts.iter().map(|c| c.1)).collect();
    if let Some(r) = cx.callout_rect(root, root_rect, Dir::Right, &taken) {
        all.put_callout(root, r);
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
            if let Some(c) = p.callout.as_mut() {
                c.x += dx;
                c.y += dy;
            }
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
    }
    for a in &axes {
        for &(x, y) in a {
            bounds = union(bounds, Rect { x, y, w: 0.0, h: 0.0 });
        }
    }
    let mut l = Layout { placed, index, bounds, kind, root, summaries, axes, links, curves: Vec::new(), arrow_paths: Vec::new() };
    (l.curves, l.arrow_paths) = crate::route::route_all(&l, map);
    // umgeleitete Äste können über die Punkte hinausragen
    for c in l.curves.iter().flatten().filter(|p| p.len() > 1).flatten() {
        for (x, y) in crate::route::sample(c, 12) {
            l.bounds = union(l.bounds, Rect { x, y, w: 0.0, h: 0.0 });
        }
    }
    l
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

    fn assert_no_overlap(l: &Layout, what: &str) {
        for (i, a) in l.placed.iter().enumerate() {
            for b in &l.placed[i + 1..] {
                let overlap = a.rect.x < b.rect.right() - 0.5 && b.rect.x < a.rect.right() - 0.5 && a.rect.y < b.rect.bottom() - 0.5 && b.rect.y < a.rect.bottom() - 0.5;
                assert!(!overlap, "{what}: {} überlappt {}", a.id, b.id);
            }
        }
    }

    #[test]
    fn all_layouts_without_overlap_for_uneven_maps() {
        for n in [0usize, 1, 2, 3, 5, 7, 9, 13] {
            let mut m = Map::new("Mitte");
            for i in 0..n {
                let b = m.add_child(m.root, &format!("Hauptast {i}"));
                for j in 0..(i * 3 % 7) {
                    let c = m.add_child(b, &format!("Punkt {i}.{j} mit längerem Text"));
                    if j % 2 == 0 {
                        for k in 0..3 {
                            m.add_child(c, &format!("Tiefer {k}"));
                        }
                    }
                }
                if i % 3 == 1 {
                    m.nodes[b].summary = Some("Zusammenfassung".into());
                }
                if i % 2 == 1 {
                    m.nodes[b].side = Side::Left;
                }
            }
            let meas = |id: NodeId, d: usize| (if d == 0 { 150.0 } else { 70.0 + (id % 5) as f32 * 17.0 }, if id.is_multiple_of(4) { 40.0 } else { 22.0 });
            for kind in LayoutKind::ALL {
                let l = compute(&m, kind, &meas);
                assert_eq!(l.placed.len(), m.count(), "{kind:?}");
                assert_no_overlap(&l, &format!("{kind:?} mit {n} Hauptästen"));
                for p in &l.placed {
                    assert!(p.rect.x.is_finite() && p.rect.y.is_finite(), "{kind:?}");
                }
                // jeder Hauptast mit eigener Kantenführung endet an seinem Punkt
                for (id, pts) in &l.links {
                    let r = l.get(*id).unwrap().rect;
                    let (x, y) = *pts.last().unwrap();
                    assert!(x >= r.x - 1.0 && x <= r.right() + 1.0 && y >= r.y - 1.0 && y <= r.bottom() + 1.0, "{kind:?}: Kante zu {id} endet daneben");
                }
            }
        }
    }

    #[test]
    fn layout_ids_roundtrip() {
        for kind in LayoutKind::ALL {
            assert_eq!(LayoutKind::parse(kind.id()), Some(kind));
            assert_eq!(LayoutKind::parse(kind.label()), Some(kind));
        }
        assert_eq!(LayoutKind::ALL.len(), 32);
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
