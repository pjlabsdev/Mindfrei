//! Zwischenspeicher der geführten Linien und geänderte Bereiche.

use super::*;
use std::sync::Arc;

pub(super) const STEPS: [f32; 7] = [0.5, 0.35, 0.2, 0.06, 0.65, 0.8, 0.94];

pub(super) fn routable(dir: Dir) -> bool {
    matches!(dir, Dir::Right | Dir::Left | Dir::Down | Dir::Up)
}

thread_local! {
    pub(super) static MEMO: std::cell::RefCell<Memos> = const { std::cell::RefCell::new(Memos { exact: None, quick: None }) };
    pub(super) static QUICK: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Schnellmodus für rasche Folgen von Änderungen (Tippen, Ziehen): Linien, deren Umweg erst
/// gesucht werden müsste, behalten vorläufig ihren alten Weg (mitverschoben) bzw. die einfache
/// Form; das Ergebnis heißt dann `provisional`. Gibt den vorigen Stand zurück.
pub fn set_quick(on: bool) -> bool {
    QUICK.with(|q| q.replace(on))
}

/// Letzte genaue Führung und die letzte vorläufige (für gleiche Lage im nächsten Bild).
pub(super) struct Memos {
    pub(super) exact: Option<Arc<Memo>>,
    pub(super) quick: Option<Arc<Memo>>,
}

pub(super) fn paths_of(memo: &Memo) -> (Curves, Paths, bool) {
    (memo.curves.clone(), memo.arrows.clone(), memo.provisional)
}

/// Wege mehrerer Linien, geteilt zwischen Zwischenspeicher und Anordnung (ohne Kopie je Bild).
pub type Paths = std::sync::Arc<Vec<Option<Path>>>;

/// Wege der Äste, jeder einzeln geteilt (unveränderte Äste werden nicht kopiert).
pub type Curves = std::sync::Arc<Vec<Option<std::sync::Arc<Path>>>>;

/// Wege aller Äste (Index wie `layout.placed`) und aller Beziehungen (Index wie `map.arrows`);
/// zuletzt, ob sie nur vorläufig sind (Schnellmodus, siehe `set_quick`).
/// `None` wo die Anordnung selbst führt (Listen, Achsen, freie Themen) oder ein Ende unsichtbar ist.
/// Von Hand gebogene Linien behalten ihre Form; alle anderen weichen Punkten und Linien aus.
///
/// Die Oberfläche ordnet in jedem Bild neu an. Unveränderte Lage wird nicht neu geführt, und bei
/// kleinen Änderungen (eine Linie biegen, einen Punkt verschieben) werden nur die Linien neu
/// geführt, deren Umgebung sich geändert hat – mit demselben Ergebnis wie eine volle Führung.
/// Vorläufige Ergebnisse dienen nie als Grundlage der genauen Führung: diese vergleicht immer mit
/// der letzten genauen.
pub fn route_all(layout: &Layout, map: &Map) -> (Curves, Paths, bool) {
    crate::watch::step("Linienführung", || routed(layout, map))
}

fn routed(layout: &Layout, map: &Map) -> (Curves, Paths, bool) {
    let (key, sig) = route_keys(layout, map);
    let quick = QUICK.with(std::cell::Cell::get);
    MEMO.with(|m| {
        let mut m = m.borrow_mut();
        if let Some(hit) = m.exact.as_ref().filter(|memo| memo.key == key) {
            return paths_of(hit);
        }
        if quick {
            if let Some(hit) = m.quick.as_ref().filter(|memo| memo.key == key) {
                return paths_of(hit);
            }
            let start = m.exact.as_deref().and_then(|memo| memo.start(layout, map, sig, true));
            let memo = route_memo(layout, map, start.as_ref(), key, sig, true);
            let out = paths_of(&memo);
            if memo.provisional {
                m.quick = Some(Arc::new(memo));
            } else {
                (m.exact, m.quick) = (Some(Arc::new(memo)), None);
            }
            return out;
        }
        let prev = m.exact.take();
        let start = prev.as_deref().and_then(|memo| memo.start(layout, map, sig, false));
        let memo = route_memo(layout, map, start.as_ref(), key, sig, false);
        let out = paths_of(&memo);
        (m.exact, m.quick) = (Some(Arc::new(memo)), None);
        out
    })
}

/// Liegen die genauen Wege für diese Lage schon vor?
pub fn is_exact(layout: &Layout, map: &Map) -> bool {
    let (key, _) = route_keys(layout, map);
    MEMO.with(|m| m.borrow().exact.as_ref().is_some_and(|memo| memo.key == key))
}

/// Vergisst die letzten Wege, etwa nach einem Wechsel der Anordnung: dort passen sie nicht
/// einmal vorläufig.
pub fn forget() {
    MEMO.with(|m| *m.borrow_mut() = Memos { exact: None, quick: None });
}

/// Genaue Führung einer Anordnung, die auf einem anderen Thread rechnen kann. Ausgangspunkt sind
/// die letzten genauen Wege des Threads, der den Auftrag anlegt; das Ergebnis ist dasselbe wie
/// mit `layout::reroute` ohne Schnellmodus.
pub struct Job {
    layout: Layout,
    map: Map,
    prev: Option<Arc<Memo>>,
}

impl Job {
    pub fn new(layout: &Layout, map: &Map) -> Job {
        Job { layout: layout.clone(), map: map.clone(), prev: MEMO.with(|m| m.borrow().exact.clone()) }
    }

    pub fn run(self) -> Routed {
        crate::watch::step("Linienführung", || self.routed())
    }

    fn routed(self) -> Routed {
        let (key, sig) = route_keys(&self.layout, &self.map);
        let start = self.prev.as_deref().and_then(|memo| memo.start(&self.layout, &self.map, sig, false));
        Routed(Arc::new(route_memo(&self.layout, &self.map, start.as_ref(), key, sig, false)))
    }
}

/// Ergebnis eines [`Job`].
pub struct Routed(Arc<Memo>);

impl Routed {
    /// Übernimmt die Wege für diesen Thread. Für die Lage, aus der sie entstanden, liefert
    /// `layout::reroute` sie danach sofort; für jede spätere sind sie der neue Ausgangspunkt.
    pub fn keep(self) {
        MEMO.with(|m| *m.borrow_mut() = Memos { exact: Some(self.0), quick: None });
    }
}

/// Schlüssel der ganzen Lage (`key`) und ihres Aufbaus ohne Maße und Biegungen (`sig`).
pub(super) fn route_keys(layout: &Layout, map: &Map) -> (u64, u64) {
    use std::hash::{Hash, Hasher};
    // schneller Hash (in jedem Bild über alle Punkte); Kollisionen sind bei 64 Bit praktisch ausgeschlossen
    let mut k = FastHash(0);
    let mut s = FastHash(0);
    (map.style.shape as u8, map.style.main_shape.map(|m| m as u8), map.style.design.is_some(), layout.placed.len(), map.arrows.len()).hash(&mut s);
    for p in &layout.placed {
        let n = &map.nodes[p.id];
        (p.id, n.parent, p.dir as u8, p.depth, layout.link(p.id).is_some()).hash(&mut s);
        [p.rect.x, p.rect.y, p.rect.w, p.rect.h].map(f32::to_bits).hash(&mut k);
        n.bend.map(|b| [b[0].0, b[0].1, b[1].0, b[1].1].map(f32::to_bits)).hash(&mut k);
        p.callout.map(|c| [c.x, c.y, c.w, c.h].map(f32::to_bits)).hash(&mut k);
    }
    for f in &layout.frames {
        (f.id, [f.rect.x, f.rect.y, f.rect.w, f.rect.h].map(f32::to_bits)).hash(&mut k);
    }
    for r in extras(layout) {
        [r.x, r.y, r.w, r.h].map(f32::to_bits).hash(&mut k);
    }
    for a in &map.arrows {
        (a.from, a.to).hash(&mut s);
        a.bend.map(|b| [b[0].0, b[0].1, b[1].0, b[1].1].map(f32::to_bits)).hash(&mut k);
        a.look.hash(&mut k);
    }
    let sig = s.finish();
    sig.hash(&mut k);
    (k.finish(), sig)
}

/// Hüllen aller Zusammenfassungen und der Teilstücke eigener Kanten und Achsen.
pub(super) fn extras(layout: &Layout) -> Vec<Rect> {
    let lines = layout.links.iter().map(|l| &l.1).chain(&layout.axes);
    layout.summaries.iter().map(|s| s.label).chain(lines.flat_map(|l| l.windows(2).map(|w| seg_rect(w[0], w[1])))).collect()
}

/// Höchstens so viele Äste je Anordnung gehen durch die Wegsuche (der Rest nimmt die beste einfache Kurve).
pub(super) const ENGINE_BUDGET: usize = 60;

/// Ab so vielen geänderten Stellen lohnt das Abgleichen nicht mehr: alles neu führen.
pub(super) const MAX_CHANGES: usize = 4000;

pub(super) fn dir_vec(dir: Dir) -> P {
    match dir {
        Dir::Left => (-1.0, 0.0),
        Dir::Down => (0.0, 1.0),
        Dir::Up => (0.0, -1.0),
        _ => (1.0, 0.0),
    }
}

pub(super) fn path_cost(obs: &Obstacles, path: &Path, parent: NodeId, child: NodeId, map: &Map) -> f32 {
    path.iter().map(|c| obs.cost(c, parent, child, map)).sum()
}

/// Ergebnis der letzten Führung, je Linie mit dem, wovon sie abhing.
#[derive(Clone)]
pub(super) struct Memo {
    pub(super) key: u64,
    pub(super) sig: u64,
    /// Aufbau, zu dem die Listen unten gehören (siehe [`Memo::start`])
    pub(super) form: Form,
    /// Rechteck und Sprechblase je Punkt (Index wie `layout.placed`)
    pub(super) rects: Vec<(Rect, Option<Rect>)>,
    /// Umrandungen: Beziehungen laufen um fremde herum
    pub(super) frames: Vec<crate::layout::Frame>,
    pub(super) edges: Vec<EdgeMemo>,
    /// Zusammenfassungen, eigene Kanten und Achsen: Hindernisse der Beziehungen
    pub(super) extras: Vec<Rect>,
    /// Ende-Rechtecke und Biegung je Beziehung
    pub(super) arrow_in: Vec<ArrowIn>,
    /// Wege der Beziehungen nach dem ersten Durchgang
    pub(super) rounds: Vec<Vec<Option<Path>>>,
    pub(super) arrows: Paths,
    /// Wege aller Äste (wie `edges[..].path`)
    pub(super) curves: Curves,
    /// Schnellmodus: mindestens eine Linie nur vorläufig
    pub(super) provisional: bool,
}

#[derive(Clone, Default)]
pub(super) struct EdgeMemo {
    /// Elternpunkt, Anfang, Ende, senkrecht
    pub(super) ends: Option<(NodeId, P, P, bool)>,
    /// übliche oder gebogene Form (Hindernis für die anderen Linien)
    pub(super) base: Option<Curve>,
    pub(super) bent: bool,
    /// beste einfache Ausweichform samt Kosten, falls die übliche Form etwas berührt
    pub(super) simple: Option<(f32, Curve)>,
    /// läuft auch die beste einfache Form durch einen Punkt (Wegsuche erwünscht)?
    pub(super) wants: bool,
    pub(super) granted: bool,
    pub(super) path: Option<std::sync::Arc<Path>>,
}

/// Hülle der Ziehpunkte eines Wegs (die Kurven liegen darin).
pub(super) fn path_box(path: &Path) -> Option<Rect> {
    path_box_of(path.iter().flatten())
}

pub(super) fn path_box_of<'a>(mut it: impl Iterator<Item = &'a P>) -> Option<Rect> {
    let &(x, y) = it.next()?;
    let (mut x0, mut y0, mut x1, mut y1) = (x, y, x, y);
    for &(x, y) in it {
        (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
    }
    Some(Rect { x: x0, y: y0, w: x1 - x0, h: y1 - y0 })
}

pub(super) fn grow(r: Rect, d: f32) -> Rect {
    Rect { x: r.x - d, y: r.y - d, w: r.w + 2.0 * d, h: r.h + 2.0 * d }
}

pub(super) fn overlaps(a: Rect, b: Rect) -> bool {
    a.x <= b.right() && b.x <= a.right() && a.y <= b.bottom() && b.y <= a.bottom()
}

/// Geänderte Stellen mit Raster: „Berührt dieser Bereich etwas Geändertes?“ ohne jede Stelle zu
/// prüfen (beim Tippen ändern sich Tausende Stellen, gefragt wird für jeden Ast).
#[derive(Default)]
pub(super) struct Changed {
    pub(super) rects: Vec<Rect>,
    pub(super) grid: HashMap<(i32, i32), Vec<u32>, BuildCellHash>,
    /// Stellen über sehr viele Zellen: werden einzeln geprüft
    pub(super) big: Vec<u32>,
    /// Schnellmodus: Mit der ersten Stelle gilt alles als geändert, statt sie zu sammeln. Die Wege sind
    /// dann ohnehin vorläufig, und mitgezogen ergeben die unberührten genau ihren alten.
    pub(super) quick: bool,
}

impl Changed {
    pub(super) const CELL: f32 = 200.0;

    pub(super) fn cells(r: Rect) -> ((i32, i32), (i32, i32)) {
        let k = |v: f32| floor_i32(v * (1.0 / Self::CELL));
        ((k(r.x), k(r.y)), (k(r.right()), k(r.bottom())))
    }

    pub(super) fn len(&self) -> usize {
        self.rects.len()
    }

    fn everywhere(&self) -> bool {
        self.quick && !self.rects.is_empty()
    }

    pub(super) fn extend(&mut self, rs: impl IntoIterator<Item = Rect>) {
        for r in rs {
            if self.everywhere() {
                return;
            }
            let i = self.rects.len() as u32;
            self.rects.push(r);
            let ((x0, y0), (x1, y1)) = Self::cells(r);
            if (x1 as i64 - x0 as i64 + 1) * (y1 as i64 - y0 as i64 + 1) > 64 {
                self.big.push(i);
                continue;
            }
            for gx in x0..=x1 {
                for gy in y0..=y1 {
                    self.grid.entry((gx, gy)).or_default().push(i);
                }
            }
        }
    }

    /// Überschneidet `area` eine der Stellen? (gleiches Ergebnis wie alle durchzugehen)
    pub(super) fn hits(&self, area: Rect) -> bool {
        if self.everywhere() || self.big.iter().any(|&i| overlaps(area, self.rects[i as usize])) {
            return true;
        }
        let ((x0, y0), (x1, y1)) = Self::cells(area);
        if (x1 as i64 - x0 as i64 + 1) * (y1 as i64 - y0 as i64 + 1) > self.grid.len() as i64 {
            return self.rects.iter().any(|&c| overlaps(area, c));
        }
        (x0..=x1).any(|gx| (y0..=y1).any(|gy| self.grid.get(&(gx, gy)).is_some_and(|v| v.iter().any(|&i| overlaps(area, self.rects[i as usize])))))
    }
}

/// Bereich, in dem sich etwas ändern muss, damit sich der Weg eines Asts ändert:
/// Suchbereich der Engine (enthält alle einfachen Formen) und der bisherige Weg.
pub(super) fn edge_area(a: P, b: P, old: Option<&Path>) -> Rect {
    let span = Rect { x: a.0.min(b.0), y: a.1.min(b.1), w: (a.0 - b.0).abs(), h: (a.1 - b.1).abs() };
    let area = grow(span, 160.0 + 0.5 * span.w.max(span.h) + 2.0 * PAD);
    old.and_then(path_box).map_or(area, |o| crate::layout::union(area, grow(o, 2.0 * PAD)))
}

/// Wie `edge_area` für eine Beziehung (alles, was in die Führung eingeht, liegt darin).
pub(super) fn arrow_area(ra: Rect, rb: Rect, old: Option<&Path>) -> Rect {
    let span = crate::layout::union(ra, rb);
    let area = grow(span, 300.0 + 0.9 * span.w.max(span.h) + 2.0 * PAD);
    old.and_then(path_box).map_or(area, |o| crate::layout::union(area, grow(o, 2.0 * PAD)))
}
