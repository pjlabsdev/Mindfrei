//! Fischgräte (Ishikawa): gerades Rückgrat, schräge Gräten paarweise an gemeinsamen Gelenken,
//! Ursachen als waagrechte Gräten daran, tiefere Ebenen als kleinere Gräten.
//!
//! Gerechnet wird je Gräte mit zwei Richtungen: `gx` (−1 links, +1 rechts) ist die Seite, zu der
//! die Texte wachsen, `gy` (−1 oben, +1 unten) die Richtung, in die sich die Ursachen stapeln.
//! „weit“ zählt entlang `gx`, „hoch“ entlang `gy`, jeweils ab dem Gelenk.

use super::*;
use crate::model::Shape;

/// Neigung der Gräten: so weit rückt eine Gräte je Einheit Höhe zur Seite
const SLOPE_FLAT: f32 = 0.58;
const SLOPE_TALL: f32 = 0.8;
/// Luft zwischen Gräte und Text, zwischen Ursachen und zwischen zwei Gräten
const TEXT_GAP: f32 = 8.0;
const ROW_GAP: f32 = 8.0;
const RIB_GAP: f32 = 26.0;
/// kürzeste Gräte; bis zu dieser Länge werden alle Gräten gleich lang
const RIB_MIN: f32 = 96.0;
const RIB_EVEN: f32 = 280.0;
/// Abstand der kleinen Gräte vom Text, an dem sie hängt
const STUB: f32 = 8.0;
/// Rückgrat hinter der letzten Gräte (Platz für die Schwanzflosse)
const TAIL: f32 = 64.0;

/// Abstände mit dem Abstandsfaktor der Map
fn row_gap() -> f32 {
    ROW_GAP * SPACING.with(|s| s.get())
}
fn rib_gap() -> f32 {
    RIB_GAP * SPACING.with(|s| s.get())
}
fn rib_min() -> f32 {
    (RIB_MIN * SPACING.with(|s| s.get())).min(RIB_EVEN)
}

/// Gelenk eines Hauptasts auf dem Rückgrat.
pub(super) type Joints = Vec<(NodeId, (f32, f32))>;

#[derive(Clone, Copy)]
struct Grow {
    gx: f32,
    gy: f32,
    k: f32,
}

impl Grow {
    /// Rechteck ab „weit“ `near` und „hoch“ `t`.
    fn rect(self, near: f32, t: f32, w: f32, h: f32) -> Rect {
        Rect { x: if self.gx > 0.0 { near } else { -near - w }, y: if self.gy > 0.0 { t } else { -t - h }, w, h }
    }
    fn near(self, r: &Rect) -> f32 {
        if self.gx > 0.0 { r.x } else { -r.right() }
    }
    fn far(self, r: &Rect) -> f32 {
        if self.gx > 0.0 { r.right() } else { -r.x }
    }
    fn low(self, r: &Rect) -> f32 {
        if self.gy > 0.0 { r.y } else { -r.bottom() }
    }
    fn high(self, r: &Rect) -> f32 {
        if self.gy > 0.0 { r.bottom() } else { -r.y }
    }
    fn side(self) -> Dir {
        if self.gx > 0.0 { Dir::Right } else { Dir::Left }
    }
    /// So weit muss `r` hinausrücken, damit es die Gräte durch (0, 0) nicht berührt.
    fn clear(self, r: &Rect) -> f32 {
        self.k * self.high(r).max(0.0) + TEXT_GAP - self.near(r)
    }
}

/// Höhe der Linie eines Punkts: unterstrichene Punkte liegen auf ihrer Gräte, andere mittig daran.
fn line_y(r: &Rect, depth: usize, shape: Shape) -> f32 {
    if depth >= 2 && shape == Shape::Underline { r.bottom() } else { r.center().1 }
}

/// Waagrechte Gräte eines Punkts mit allem, was daran hängt; sie setzt bei (0, 0) an.
fn bone(cx: &Ctx, id: NodeId, g: Grow) -> Block {
    let (w, h) = cx.size(id);
    let d = cx.depth(id);
    let own = Rect { x: if g.gx > 0.0 { 0.0 } else { -w }, y: 0.0, w, h };
    let own = Rect { y: -line_y(&own, d, cx.map.style.shape), ..own };
    let mut b = Block::new(id, own, g.side(), d);
    let kids = cx.kids(id);
    if !kids.is_empty() {
        let foot = g.far(&own) + STUB;
        let mut t = 4.0;
        let mut twigs: Option<Rect> = None;
        for c in kids {
            let mut kb = crate::model::deep(|| bone(cx, c, g));
            let line = t - g.low(&kb.bbox);
            t = line + g.high(&kb.bbox) + row_gap() * 0.5;
            kb.shift(g.gx * (foot + g.k * line), g.gy * line);
            twigs = Some(twigs.map_or(kb.bbox, |r| union(r, kb.bbox)));
            b.absorb(kb);
        }
        if let Some(r) = twigs {
            put_summary(cx, &mut b, id, r, g);
        }
    }
    if let Some((cw, ch)) = cx.callout_size(id) {
        // über (bzw. unter) dem Text: dort ist frei, die Unterpunkte stehen weiter außen
        let r = g.rect(g.far(&own) - cw, g.high(&own) + CALLOUT_GAP, cw, ch);
        b.put_callout(id, r);
    }
    cx.frame(&mut b, id);
    let push = std::iter::once(b.node.1).chain(b.callouts.iter().rev().take(1).map(|c| c.1)).map(|r| g.clear(&r)).fold(0.0, f32::max);
    let push = if cx.framed(id) { push.max(g.clear(&b.bbox)) } else { push };
    b.shift(g.gx * push, 0.0);
    b
}

/// Klammer mit Beschriftung außen neben den Unterpunkten `kids`.
fn put_summary(cx: &Ctx, b: &mut Block, id: NodeId, kids: Rect, g: Grow) {
    let Some((sw, sh)) = cx.summary_size(id) else { return };
    let at = g.far(&kids) + SUMMARY_GAP / 2.0;
    let near = at + SUMMARY_GAP;
    let label = Rect { x: if g.gx > 0.0 { near } else { -near - sw }, y: kids.center().1 - sh / 2.0, w: sw, h: sh };
    b.bbox = union(b.bbox, label);
    b.summaries.push(SummaryBox { id, span: (kids.y, kids.bottom()), at: g.gx * at, dir: g.side(), label });
}

/// Hauptast als Gräte: Gelenk bei (0, 0), Ursachen entlang der Gräte, der Hauptast an ihrem Ende.
struct Rib {
    id: NodeId,
    g: Grow,
    bones: Vec<Block>,
    /// Länge (Höhe), die die Ursachen mindestens brauchen
    need: f32,
}

impl Rib {
    fn new(cx: &Ctx, id: NodeId, g: Grow) -> Self {
        let bones: Vec<Block> = cx.kids(id).into_iter().map(|c| bone(cx, c, g)).collect();
        let need = Self::foot(cx, id) + bones.iter().map(|b| g.high(&b.bbox) - g.low(&b.bbox) + row_gap()).sum::<f32>();
        Rib { id, g, bones, need }
    }

    fn foot(cx: &Ctx, id: NodeId) -> f32 {
        if cx.framed(id) { 16.0 + FRAME_PAD } else { 16.0 }
    }

    fn build(self, cx: &Ctx, len: f32) -> Block {
        let Rib { id, g, bones, need } = self;
        let len = len.max(need);
        let (w, h) = cx.size(id);
        // Hauptast am Ende der Gräte, mittig davor, aber nie über das Rückgrat hinweg
        let mut near = g.k * len - w / 2.0;
        if g.k == SLOPE_TALL {
            near = near.max(12.0 + if cx.framed(id) { FRAME_PAD } else { 0.0 });
        }
        let head = g.rect(near, len, w, h);
        let mut b = Block::new(id, head, if g.gy > 0.0 { Dir::Down } else { Dir::Up }, cx.depth(id));
        // übrige Länge gleichmäßig zwischen die Ursachen
        let spare = (len - need) / (bones.len() + 1) as f32;
        let mut t = Self::foot(cx, id) + spare;
        let mut kids: Option<Rect> = None;
        for mut kb in bones {
            let line = t - g.low(&kb.bbox);
            t = line + g.high(&kb.bbox) + row_gap() + spare;
            kb.shift(g.gx * g.k * line, g.gy * line);
            kids = Some(kids.map_or(kb.bbox, |r| union(r, kb.bbox)));
            b.absorb(kb);
        }
        if let Some(r) = kids {
            put_summary(cx, &mut b, id, r, g);
        }
        if let Some((cw, ch)) = cx.callout_size(id) {
            b.put_callout(id, g.rect(near + 10.0, len + h + CALLOUT_GAP, cw, ch));
        }
        cx.frame(&mut b, id);
        b
    }
}

/// Umriss entlang der Gräten: je Höhenstreifen, wie weit die bisherigen Gräten reichen.
struct Profile {
    far: Vec<f32>,
    start: f32,
}

impl Profile {
    const STEP: f32 = 6.0;

    fn strips(low: f32, high: f32) -> std::ops::RangeInclusive<usize> {
        let k = |v: f32| (v.max(0.0) / Self::STEP).min(1.0e6) as usize;
        k(low)..=k(high)
    }

    /// Alle Rechtecke eines Blocks; ein Rahmen zählt als Ganzes, dazu die Gräte selbst in Stücken.
    fn rects(b: &Block, framed: bool, g: Grow, len: f32) -> Vec<Rect> {
        let mut out = b.areas();
        if framed {
            out.push(b.bbox);
        }
        let n = (len / Self::STEP).ceil().max(1.0) as usize;
        out.extend((0..n).map(|i| {
            let t = len * i as f32 / n as f32;
            g.rect(g.k * t, t, g.k * len / n as f32, len / n as f32)
        }));
        out
    }

    /// Kleinster Platz des nächsten Gelenks, bei dem `rects` nichts Früheres berührt.
    fn joint(&self, g: Grow, rects: &[Rect]) -> f32 {
        rects.iter().map(|r| {
            let far = Self::strips(g.low(r), g.high(r)).filter_map(|i| self.far.get(i)).copied().fold(self.start, f32::max);
            far - g.near(r)
        }).fold(self.start, f32::max)
    }

    fn add(&mut self, g: Grow, rects: &[Rect], joint: f32) {
        for r in rects {
            let far = joint + g.far(r) + rib_gap();
            for i in Self::strips(g.low(r), g.high(r)) {
                if self.far.len() <= i {
                    self.far.resize(i + 1, self.start);
                }
                self.far[i] = self.far[i].max(far);
            }
        }
    }
}

/// Alle Hauptäste als Gräten; Ergebnis: Rückgrat (vom Schwanz zum Kopf) und Gelenke.
pub(super) fn fishbone(cx: &Ctx, kids: &[NodeId], kind: LayoutKind, (rw, rh): (f32, f32), all: &mut Block) -> (Vec<(f32, f32)>, Joints) {
    let mut joints = Joints::new();
    if kids.is_empty() {
        return (Vec::new(), joints);
    }
    let tall = matches!(kind, LayoutKind::FishboneTop | LayoutKind::FishboneBottom);
    // Richtung vom Kopf zum Schwanz
    let away = if matches!(kind, LayoutKind::Fishbone | LayoutKind::FishboneBottom) { -1.0 } else { 1.0 };
    let grow = |i: usize| {
        // abwechselnd oben und unten bzw. rechts und links vom Rückgrat
        let turn = if i.is_multiple_of(2) != tall { -1.0 } else { 1.0 };
        if tall { Grow { gx: turn, gy: away, k: SLOPE_TALL } } else { Grow { gx: away, gy: turn, k: SLOPE_FLAT } }
    };
    let ribs: Vec<Rib> = kids.iter().enumerate().map(|(i, &c)| Rib::new(cx, c, grow(i))).collect();
    let even = ribs.iter().map(|r| r.need).fold(rib_min(), f32::max).min(RIB_EVEN);
    let edge = if tall { rh } else { rw } / 2.0;
    let mut last = edge;
    let mut sides = [Profile { far: Vec::new(), start: edge + 30.0 }, Profile { far: Vec::new(), start: edge + 30.0 }];
    let mut next = edge + 30.0;
    let mut it = ribs.into_iter();
    while let Some(first) = it.next() {
        let pair: Vec<Rib> = std::iter::once(first).chain(it.next()).collect();
        // senkrecht kostet jede Gräte ihre volle Höhe: kurze Paare bleiben kürzer
        let even = if tall { pair.iter().map(|r| r.need).fold(rib_min().max(even * 0.6), f32::max).min(even) } else { even };
        let built: Vec<(NodeId, Grow, f32, Block)> = pair
            .into_iter()
            .map(|r| {
                let (id, g, len) = (r.id, r.g, even.max(r.need));
                (id, g, len, r.build(cx, even))
            })
            .collect();
        if tall {
            // senkrecht: Paar für Paar untereinander
            let high = built.iter().map(|(_, g, _, b)| g.high(&b.bbox)).fold(0.0, f32::max);
            for (id, _, _, mut b) in built {
                b.shift(0.0, away * next);
                joints.push((id, (0.0, away * next)));
                all.absorb(b);
            }
            last = next;
            next += high + rib_gap();
        } else {
            // waagrecht: so dicht, wie es die schrägen Umrisse erlauben
            let rects: Vec<Vec<Rect>> = built.iter().map(|(id, g, len, b)| Profile::rects(b, cx.framed(*id), *g, *len)).collect();
            let at = built.iter().zip(&rects).enumerate().map(|(s, ((_, g, _, _), r))| sides[s].joint(*g, r)).fold(last + if last > edge { rib_gap() } else { 0.0 }, f32::max);
            for (s, ((id, g, _, mut b), r)) in built.into_iter().zip(&rects).enumerate() {
                sides[s].add(g, r, at);
                b.shift(away * at, 0.0);
                joints.push((id, (away * at, 0.0)));
                all.absorb(b);
            }
            last = at;
        }
    }
    let end = away * (last + TAIL);
    let head = away * edge;
    (if tall { vec![(0.0, end), (0.0, head)] } else { vec![(end, 0.0), (head, 0.0)] }, joints)
}

/// Kantenführung aus den fertigen Lagen: Gräten vom Gelenk zum Hauptast, Ursachen waagrecht bis
/// an ihre Gräte. So bleiben die Linien auch bei frei verschobenen Punkten verbunden.
pub(super) fn fish_links(map: &Map, placed: &[Placed], index: &[Option<usize>], joints: &Joints, tall: bool) -> Vec<(NodeId, Vec<(f32, f32)>)> {
    let shape = map.style.shape;
    let slope = if tall { SLOPE_TALL } else { SLOPE_FLAT };
    let mut out = Vec::with_capacity(placed.len());
    // Anfang und Ende der Gräte je Hauptast
    let mut ribs: std::collections::HashMap<NodeId, [(f32, f32); 2]> = Default::default();
    for &(id, j) in joints {
        let Some(p) = index[id].map(|i| &placed[i]) else { continue };
        let r = p.rect;
        // Gräte trifft die dem Rückgrat zugewandte Kante des Hauptasts
        let y = if r.center().1 > j.1 { r.y } else { r.bottom() };
        let y = if (r.y..=r.bottom()).contains(&j.1) { r.center().1 } else { y };
        let x = if tall { (j.0 + (r.center().0 - j.0).signum() * SLOPE_TALL * (y - j.1).abs()).clamp(r.x + r.w.min(16.0) / 2.0, r.right() - r.w.min(16.0) / 2.0) } else { r.center().0 };
        ribs.insert(id, [j, (x, y)]);
        out.push((id, vec![j, (x, y)]));
    }
    // Unterpunkte freier Themen gehören nicht zur Gräte (`placed`: Eltern vor Kindern)
    let mut inside: std::collections::HashSet<NodeId> = ribs.keys().copied().collect();
    for p in placed {
        if ribs.contains_key(&p.id) || !map.nodes[p.id].parent.is_some_and(|q| inside.contains(&q)) {
            continue;
        }
        inside.insert(p.id);
        let Some(pp) = map.nodes[p.id].parent.and_then(|q| index.get(q).copied().flatten()).map(|i| &placed[i]) else { continue };
        let right = p.dir == Dir::Right;
        let y = line_y(&p.rect, p.depth, shape);
        let end = (if right { p.rect.x } else { p.rect.right() }, y);
        if let Some(&[a, b]) = ribs.get(&pp.id) {
            // Stelle der Gräte auf Höhe der Ursache
            let t = if (b.1 - a.1).abs() > 1.0 { ((y - a.1) / (b.1 - a.1)).clamp(0.0, 1.0) } else { 0.5 };
            out.push((p.id, vec![(a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t), end]));
        } else {
            let py = line_y(&pp.rect, pp.depth, shape);
            let sign = if right { 1.0 } else { -1.0 };
            let edge = if right { pp.rect.right() } else { pp.rect.x };
            let foot = edge + sign * STUB;
            let at = foot + sign * slope * (y - py).abs();
            // verschobener Punkt: nicht über ihn hinaus
            let at = if right { at.min(end.0.max(foot)) } else { at.max(end.0.min(foot)) };
            out.push((p.id, vec![(edge, py), (foot, py), (at, y), end]));
        }
    }
    out
}
