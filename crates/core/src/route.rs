//! Linienführung: Äste und Beziehungen als kubische Kurven, die anderen Punkten und Linien
//! ausweichen, und von Hand gebogene Linien (Ziehpunkte relativ zu Anfang und Ende).

use crate::layout::{Dir, Layout, Placed, Rect};
use crate::model::{Map, NodeId, Shape};
use std::collections::HashMap;

pub type P = (f32, f32);
/// Kubische Kurve: Anfang, zwei Ziehpunkte, Ende (Weltkoordinaten).
pub type Curve = [P; 4];
/// Mehrteilige Linie aus kubischen Kurven.
pub use crate::router::Path;
/// Ziehpunkte einer gebogenen Linie, relativ gespeichert.
pub type Bend = [P; 2];

/// Punkt auf der Kurve bei `t` (0..=1).
pub fn at(c: &Curve, t: f32) -> P {
    let u = 1.0 - t;
    let (a, b, cc, d) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
    (a * c[0].0 + b * c[1].0 + cc * c[2].0 + d * c[3].0, a * c[0].1 + b * c[1].1 + cc * c[2].1 + d * c[3].1)
}

/// `n + 1` Punkte entlang der Kurve.
pub fn sample(c: &Curve, n: usize) -> Vec<P> {
    let n = n.max(1);
    (0..=n).map(|i| at(c, i as f32 / n as f32)).collect()
}

/// Ziehpunkte einer Kurve relativ zu ihrem Anfang bzw. Ende (so wie sie gespeichert werden).
pub fn bend_of(c: &Curve) -> [P; 2] {
    [(c[1].0 - c[0].0, c[1].1 - c[0].1), (c[2].0 - c[3].0, c[2].1 - c[3].1)]
}

/// Kurve aus Anfang, Ende und gespeicherten Ziehpunkten.
pub fn with_bend(a: P, b: P, bend: [P; 2]) -> Curve {
    [a, (a.0 + bend[0].0, a.1 + bend[0].1), (b.0 + bend[1].0, b.1 + bend[1].1), b]
}

/// Liegt die Kante am unteren Rand (unterstrichene Punkte) oder in der Mitte?
fn anchor_y(p: &Placed, shape: Shape) -> f32 {
    if p.depth >= 2 && shape == Shape::Underline {
        p.rect.bottom()
    } else {
        p.rect.center().1
    }
}

/// Anschlusspunkte einer Kante (Weltkoordinaten); `None` für freie Themen.
pub fn edge_points(parent: &Placed, child: &Placed, shape: Shape) -> Option<(P, P)> {
    let pr = parent.rect;
    let cr = child.rect;
    Some(match child.dir {
        Dir::Right => ((pr.right(), anchor_y(parent, shape)), (cr.x, anchor_y(child, shape))),
        Dir::Left => ((pr.x, anchor_y(parent, shape)), (cr.right(), anchor_y(child, shape))),
        Dir::Down => ((pr.center().0, pr.bottom()), (cr.center().0, cr.y)),
        Dir::Up => ((pr.center().0, pr.y), (cr.center().0, cr.bottom())),
        Dir::List => ((pr.x + 12.0, pr.bottom()), (cr.x, cr.center().1)),
        Dir::ListUp => ((pr.x + 12.0, pr.y), (cr.x, cr.center().1)),
        Dir::Spine => ((pr.right(), pr.center().1), (cr.x, cr.center().1)),
        Dir::Free => return None,
    })
}

/// Übliche Kurve: waagrecht (bzw. senkrecht) aus dem Elternpunkt, Wendung auf halbem Weg.
fn shaped(a: P, b: P, vertical: bool, t1: f32, t2: f32) -> Curve {
    if vertical {
        let (y1, y2) = (a.1 + (b.1 - a.1) * t1, a.1 + (b.1 - a.1) * t2);
        [a, (a.0, y1), (b.0, y2), b]
    } else {
        let (x1, x2) = (a.0 + (b.0 - a.0) * t1, a.0 + (b.0 - a.0) * t2);
        [a, (x1, a.1), (x2, b.1), b]
    }
}

/// Standardkurve ohne Ausweichen.
pub fn default_curve(a: P, b: P, vertical: bool) -> Curve {
    shaped(a, b, vertical, 0.5, 0.5)
}

/// Raster über Hindernissen (Punkte und Linienstücke), damit die Prüfung auch bei
/// tausenden Punkten schnell bleibt.
/// Innerhalb eines bekannten Bereichs liegen die Zellen dicht in einer Tabelle, jede als Kette
/// von Einträgen in zwei flachen Listen (kein eigener Speicher je Zelle); außerhalb hilft eine
/// Streutabelle. Die Reihenfolge der Einträge einer Zelle spielt für die Prüfungen keine Rolle.
struct Grid {
    /// Kehrwert der Zellgröße (Multiplizieren statt Teilen)
    inv: f32,
    /// erste Zelle und Größe des dichten Bereichs (in Zellen)
    origin: (i32, i32),
    cols: i32,
    rows: i32,
    /// erster Eintrag je Zelle (`NONE` = leer)
    head: Vec<u32>,
    /// je Eintrag: Wert und nächster Eintrag derselben Zelle
    entries: Vec<(u32, u32)>,
    cells: HashMap<(i32, i32), Vec<u32>, BuildCellHash>,
}

const NONE: u32 = u32::MAX;

/// Einträge einer Zelle.
enum CellIter<'a> {
    Chain(&'a [(u32, u32)], u32),
    Slice(std::slice::Iter<'a, u32>),
}

impl Iterator for CellIter<'_> {
    type Item = u32;
    fn next(&mut self) -> Option<u32> {
        match self {
            CellIter::Chain(e, at) => {
                let (v, n) = *e.get(*at as usize)?;
                *at = n;
                Some(v)
            }
            CellIter::Slice(it) => it.next().copied(),
        }
    }
}

/// Schneller Hash für Zellkoordinaten: das Raster wird bei jeder Änderung neu gefüllt und
/// tausendfach abgefragt; der übliche, gegen Angriffe gehärtete Hash kostet dabei spürbar Zeit.
#[derive(Default, Clone, Copy)]
struct BuildCellHash;

#[derive(Default)]
struct CellHash(u64);

impl std::hash::BuildHasher for BuildCellHash {
    type Hasher = CellHash;
    fn build_hasher(&self) -> CellHash {
        CellHash(0)
    }
}

impl std::hash::Hasher for CellHash {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.write_u64(b as u64);
        }
    }
    fn write_i32(&mut self, v: i32) {
        self.write_u64(v as u32 as u64);
    }
    fn write_u64(&mut self, v: u64) {
        // wie FxHash: drehen, mischen, mit einer ungeraden Konstante malnehmen
        self.0 = (self.0.rotate_left(5) ^ v).wrapping_mul(0x51_7c_c1_b7_27_22_0a_95);
    }
}

/// Schneller Hash für Schlüssel aus vielen kleinen Zahlen (wie FxHash, mit Abschlussmischung).
struct FastHash(u64);

impl std::hash::Hasher for FastHash {
    fn finish(&self) -> u64 {
        // Abschlussmischung (wie bei splitmix64), damit nahe Eingaben weit auseinanderliegen
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }
    fn write(&mut self, bytes: &[u8]) {
        for c in bytes.chunks(8) {
            let mut b = [0u8; 8];
            b[..c.len()].copy_from_slice(c);
            self.write_u64(u64::from_le_bytes(b));
        }
    }
    fn write_u8(&mut self, v: u8) {
        self.write_u64(v as u64);
    }
    fn write_u32(&mut self, v: u32) {
        self.write_u64(v as u64);
    }
    fn write_usize(&mut self, v: usize) {
        self.write_u64(v as u64);
    }
    fn write_u64(&mut self, v: u64) {
        self.0 = (self.0.rotate_left(5) ^ v).wrapping_mul(0x51_7c_c1_b7_27_22_0a_95);
    }
}

/// Abrunden ohne Bibliotheksaufruf (auch für negative Werte).
fn floor_i32(v: f32) -> i32 {
    let t = v as i32;
    if (t as f32) > v {
        t.saturating_sub(1)
    } else {
        t
    }
}

impl Grid {
    /// Raster mit dichter Tabelle über `area` (Zellen außerhalb in der Streutabelle).
    fn new(cell: f32, area: Rect) -> Self {
        let inv = 1.0 / cell;
        let k = |v: f32| floor_i32(v * inv);
        let (x0, y0, x1, y1) = (k(area.x), k(area.y), k(area.right()), k(area.bottom()));
        let (cols, rows) = (x1 as i64 - x0 as i64 + 1, y1 as i64 - y0 as i64 + 1);
        // nur sinnvolle Größen dicht anlegen (NaN, riesige Bereiche: alles in die Streutabelle)
        let dense = area.w.is_finite() && area.h.is_finite() && cols > 0 && rows > 0 && cols * rows <= 1 << 20;
        let (cols, rows) = if dense { (cols as i32, rows as i32) } else { (0, 0) };
        Self { inv, origin: (x0, y0), cols, rows, head: vec![NONE; (cols * rows) as usize], entries: Vec::new(), cells: HashMap::with_hasher(BuildCellHash) }
    }
    fn slot(&self, gx: i32, gy: i32) -> Option<usize> {
        let (dx, dy) = (gx.wrapping_sub(self.origin.0), gy.wrapping_sub(self.origin.1));
        (dx >= 0 && dy >= 0 && dx < self.cols && dy < self.rows).then(|| (dy * self.cols + dx) as usize)
    }
    fn cell(&self, gx: i32, gy: i32) -> CellIter<'_> {
        match self.slot(gx, gy) {
            Some(i) => CellIter::Chain(&self.entries, self.head[i]),
            None => CellIter::Slice(self.cells.get(&(gx, gy)).map_or(&[][..], Vec::as_slice).iter()),
        }
    }
    fn key(&self, x: f32, y: f32) -> (i32, i32) {
        (floor_i32(x * self.inv), floor_i32(y * self.inv))
    }
    // Auch eine einzige Zeile oder Spalte kann Milliarden Zellen umfassen.
    fn bounded((x0, y0): (i32, i32), (x1, y1): (i32, i32)) -> bool {
        (u64::from(x0.abs_diff(x1)) + 1).saturating_mul(u64::from(y0.abs_diff(y1)) + 1) <= 4096
    }
    fn insert(&mut self, r: Rect, v: u32) {
        let (x0, y0) = self.key(r.x, r.y);
        let (x1, y1) = self.key(r.right(), r.bottom());
        // riesige Rechtecke (seltene Ausreißer) nicht in tausende Zellen eintragen
        if !Self::bounded((x0, y0), (x1, y1)) {
            return;
        }
        for gx in x0..=x1 {
            for gy in y0..=y1 {
                match self.slot(gx, gy) {
                    Some(i) => {
                        self.entries.push((v, self.head[i]));
                        self.head[i] = (self.entries.len() - 1) as u32;
                    }
                    None => self.cells.entry((gx, gy)).or_default().push(v),
                }
            }
        }
    }
}

fn seg_rect(a: P, b: P) -> Rect {
    Rect { x: a.0.min(b.0), y: a.1.min(b.1), w: (a.0 - b.0).abs(), h: (a.1 - b.1).abs() }
}

fn cross(a: P, b: P, c: P, d: P) -> bool {
    let o = |p: P, q: P, r: P| (q.0 - p.0) * (r.1 - p.1) - (q.1 - p.1) * (r.0 - p.0);
    let (d1, d2, d3, d4) = (o(c, d, a), o(c, d, b), o(a, b, c), o(a, b, d));
    ((d1 > 0.0) != (d2 > 0.0)) && ((d3 > 0.0) != (d4 > 0.0)) && d1 != 0.0 && d2 != 0.0 && d3 != 0.0 && d4 != 0.0
}

const SAMPLES: usize = 14;
const PAD: f32 = 8.0;
/// Zellgröße des Rasters der Linienstücke (Stücke sind kurz, das Raster daher feiner als das der Punkte)
const SEG_CELL: f32 = 40.0;

/// Hindernisse für die Linienführung: alle Punkte und alle Linienstücke der Standardkurven.
pub(crate) struct Obstacles {
    rects: Vec<(NodeId, Rect)>,
    rect_grid: Grid,
    /// (Elternpunkt, Kind, Anfang, Ende) je Linienstück
    segs: Vec<(NodeId, NodeId, P, P)>,
    seg_grid: Grid,
}

impl Obstacles {
    fn new(placed: &[Placed]) -> Self {
        let mut rects = Vec::with_capacity(placed.len());
        // Bereich der Punkte (mit Rand für Linien und Sprechblasen): dort liegt fast alles
        let area = placed.iter().fold(None, |b: Option<Rect>, p| Some(b.map_or(p.rect, |b| crate::layout::union(b, p.rect)))).map_or(Rect { x: 0.0, y: 0.0, w: 0.0, h: 0.0 }, |b| grow(b, 400.0));
        let mut rect_grid = Grid::new(120.0, area);
        for p in placed {
            let r = Rect { x: p.rect.x - PAD, y: p.rect.y - PAD, w: p.rect.w + 2.0 * PAD, h: p.rect.h + 2.0 * PAD };
            rect_grid.insert(r, rects.len() as u32);
            rects.push((p.id, r));
            if let Some(c) = p.callout {
                rect_grid.insert(c, rects.len() as u32);
                rects.push((p.id, c));
            }
        }
        Self { rects, rect_grid, segs: Vec::new(), seg_grid: Grid::new(SEG_CELL, area) }
    }

    fn add_curve(&mut self, parent: NodeId, child: NodeId, c: &Curve) {
        let pts = sample(c, SAMPLES);
        for w in pts.windows(2) {
            self.seg_grid.insert(seg_rect(w[0], w[1]), self.segs.len() as u32);
            self.segs.push((parent, child, w[0], w[1]));
        }
    }

    /// Kosten einer Kurve: Punkte, die sie durchquert, und Linien, die sie kreuzt.
    fn cost(&self, c: &Curve, parent: NodeId, child: NodeId, map: &Map) -> f32 {
        self.cost_below(c, parent, child, map, f32::INFINITY)
    }

    /// Wie `cost`, hört aber auf, sobald `limit` erreicht ist (die Form verliert dann ohnehin).
    fn cost_below(&self, c: &Curve, parent: NodeId, child: NodeId, map: &Map, limit: f32) -> f32 {
        let pts = sample(c, SAMPLES);
        let mut hit_rects: Vec<u32> = Vec::new();
        let mut hit_segs: Vec<u32> = Vec::new();
        let mut cost = 0.0;
        for w in pts.windows(2) {
            let (a, b) = (w[0], w[1]);
            let (k0, k1) = (self.rect_grid.key(a.0.min(b.0), a.1.min(b.1)), self.rect_grid.key(a.0.max(b.0), a.1.max(b.1)));
            // Bei extremen Koordinaten die Standardkurve ohne Umweg beibehalten.
            if !Grid::bounded(k0, k1) {
                return if limit.is_infinite() { 0.0 } else { limit };
            }
            for gx in k0.0..=k1.0 {
                for gy in k0.1..=k1.1 {
                    for ri in self.rect_grid.cell(gx, gy) {
                        let (id, r) = self.rects[ri as usize];
                        if id == parent || id == child || !seg_hits_rect(a, b, r) || hit_rects.contains(&ri) {
                            continue;
                        }
                        // Nachbarpunkte am selben Elternpunkt liegen dicht an der Linie: nur der Punkt
                        // selbst zählt, nicht sein Abstandsrand (sonst gälte fast jede Linie als verdeckt)
                        // Gleiches gilt für Punkte direkt am festen Anfang oder Ende der Linie.
                        if !seg_hits_rect(a, b, shrink(r, PAD)) {
                            let inner = shrink(r, PAD);
                            if map.nodes.get(id).and_then(|n| n.parent) == Some(parent) || near(inner, c[0], 2.0 * PAD) || near(inner, c[3], 2.0 * PAD) {
                                continue;
                            }
                        }
                        hit_rects.push(ri);
                        cost += 5.0;
                        if cost >= limit {
                            return cost;
                        }
                    }
                }
            }
            // Linienstücke im eigenen, feineren Raster (dort liegen viel mehr Einträge je Fläche)
            let (s0, s1) = (self.seg_grid.key(a.0.min(b.0), a.1.min(b.1)), self.seg_grid.key(a.0.max(b.0), a.1.max(b.1)));
            for gx in s0.0..=s1.0 {
                for gy in s0.1..=s1.1 {
                    for si in self.seg_grid.cell(gx, gy) {
                        let (sp, sc, c0, c1) = self.segs[si as usize];
                        // Linien desselben Elternpunkts beginnen gemeinsam; Kette Eltern–Kind berührt sich am Punkt
                        if sp == parent || sc == child || sc == parent || sp == child || !cross(a, b, c0, c1) || hit_segs.contains(&si) {
                            continue;
                        }
                        // Unterpunkte des Kindes hängen am Kind – keine Kreuzung
                        if map.nodes.get(sp).and_then(|n| n.parent) == Some(child) {
                            continue;
                        }
                        hit_segs.push(si);
                        cost += 3.0;
                    }
                }
            }
            if cost >= limit {
                return cost;
            }
        }
        cost
    }
}

/// Liegt `p` höchstens `d` vom Rechteck entfernt?
fn near(r: Rect, p: P, d: f32) -> bool {
    let dx = (r.x - p.0).max(p.0 - r.right()).max(0.0);
    let dy = (r.y - p.1).max(p.1 - r.bottom()).max(0.0);
    dx * dx + dy * dy <= d * d
}

fn shrink(r: Rect, d: f32) -> Rect {
    Rect { x: r.x + d, y: r.y + d, w: (r.w - 2.0 * d).max(0.0), h: (r.h - 2.0 * d).max(0.0) }
}

/// Kreuzen sich die Strecken a–b und c–d? (für die Routing-Engine)
pub(crate) fn seg_cross(a: P, b: P, c: P, d: P) -> bool {
    cross(a, b, c, d)
}

/// Schneidet oder berührt die Strecke a–b das Rechteck? (für die Routing-Engine)
pub(crate) fn seg_hits(a: P, b: P, r: Rect) -> bool {
    seg_hits_rect(a, b, r)
}

/// Schneidet oder berührt die Strecke a–b das Rechteck?
fn seg_hits_rect(a: P, b: P, r: Rect) -> bool {
    if r.contains(a.0, a.1) || r.contains(b.0, b.1) {
        return true;
    }
    if a.0.max(b.0) < r.x || a.0.min(b.0) > r.right() || a.1.max(b.1) < r.y || a.1.min(b.1) > r.bottom() {
        return false;
    }
    let (x0, y0, x1, y1) = (r.x, r.y, r.right(), r.bottom());
    cross(a, b, (x0, y0), (x1, y0)) || cross(a, b, (x1, y0), (x1, y1)) || cross(a, b, (x1, y1), (x0, y1)) || cross(a, b, (x0, y1), (x0, y0))
}

const STEPS: [f32; 7] = [0.5, 0.35, 0.2, 0.06, 0.65, 0.8, 0.94];

fn routable(dir: Dir) -> bool {
    matches!(dir, Dir::Right | Dir::Left | Dir::Down | Dir::Up)
}

thread_local! {
    static MEMO: std::cell::RefCell<Memos> = const { std::cell::RefCell::new(Memos { exact: None, quick: None }) };
    static QUICK: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Schnellmodus für rasche Folgen von Änderungen (Tippen, Ziehen): Linien, deren Umweg erst
/// gesucht werden müsste, behalten vorläufig ihren alten Weg (mitverschoben) bzw. die einfache
/// Form; das Ergebnis heißt dann `provisional`. Gibt den vorigen Stand zurück.
pub fn set_quick(on: bool) -> bool {
    QUICK.with(|q| q.replace(on))
}

/// Letzte genaue Führung und die letzte vorläufige (für gleiche Lage im nächsten Bild).
struct Memos {
    exact: Option<Memo>,
    quick: Option<Memo>,
}

fn paths_of(memo: &Memo) -> (Curves, Paths, bool) {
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
            let memo = route_memo(layout, map, m.exact.as_ref().filter(|memo| memo.sig == sig), key, sig, true);
            let out = paths_of(&memo);
            if memo.provisional {
                m.quick = Some(memo);
            } else {
                (m.exact, m.quick) = (Some(memo), None);
            }
            return out;
        }
        let prev = m.exact.take().filter(|memo| memo.sig == sig);
        let memo = route_memo(layout, map, prev.as_ref(), key, sig, false);
        let out = paths_of(&memo);
        (m.exact, m.quick) = (Some(memo), None);
        out
    })
}

/// Schlüssel der ganzen Lage (`key`) und ihres Aufbaus ohne Maße und Biegungen (`sig`).
fn route_keys(layout: &Layout, map: &Map) -> (u64, u64) {
    use std::hash::{Hash, Hasher};
    // schneller Hash (in jedem Bild über alle Punkte); Kollisionen sind bei 64 Bit praktisch ausgeschlossen
    let mut k = FastHash(0);
    let mut s = FastHash(0);
    (map.style.shape as u8, layout.placed.len(), map.arrows.len()).hash(&mut s);
    for p in &layout.placed {
        let n = &map.nodes[p.id];
        (p.id, n.parent, p.dir as u8, p.depth, layout.link(p.id).is_some()).hash(&mut s);
        [p.rect.x, p.rect.y, p.rect.w, p.rect.h].map(f32::to_bits).hash(&mut k);
        n.bend.map(|b| [b[0].0, b[0].1, b[1].0, b[1].1].map(f32::to_bits)).hash(&mut k);
        p.callout.map(|c| [c.x, c.y, c.w, c.h].map(f32::to_bits)).hash(&mut k);
    }
    for a in &map.arrows {
        (a.from, a.to).hash(&mut s);
        a.bend.map(|b| [b[0].0, b[0].1, b[1].0, b[1].1].map(f32::to_bits)).hash(&mut k);
    }
    let sig = s.finish();
    sig.hash(&mut k);
    (k.finish(), sig)
}

/// Höchstens so viele Äste je Anordnung gehen durch die Wegsuche (der Rest nimmt die beste einfache Kurve).
const ENGINE_BUDGET: usize = 60;
/// Ab so vielen geänderten Stellen lohnt das Abgleichen nicht mehr: alles neu führen.
const MAX_CHANGES: usize = 4000;

fn dir_vec(dir: Dir) -> P {
    match dir {
        Dir::Left => (-1.0, 0.0),
        Dir::Down => (0.0, 1.0),
        Dir::Up => (0.0, -1.0),
        _ => (1.0, 0.0),
    }
}

fn path_cost(obs: &Obstacles, path: &Path, parent: NodeId, child: NodeId, map: &Map) -> f32 {
    path.iter().map(|c| obs.cost(c, parent, child, map)).sum()
}

/// Ergebnis der letzten Führung, je Linie mit dem, wovon sie abhing.
struct Memo {
    key: u64,
    sig: u64,
    /// Rechteck und Sprechblase je Punkt (Index wie `layout.placed`)
    rects: Vec<(Rect, Option<Rect>)>,
    edges: Vec<EdgeMemo>,
    /// Ende-Rechtecke und Biegung je Beziehung
    arrow_in: Vec<Option<(Rect, Rect, Option<Bend>)>>,
    arrows: Paths,
    /// Wege aller Äste (wie `edges[..].path`)
    curves: Curves,
    /// Schnellmodus: mindestens eine Linie nur vorläufig
    provisional: bool,
}

#[derive(Clone, Default)]
struct EdgeMemo {
    /// Elternpunkt, Anfang, Ende, senkrecht
    ends: Option<(NodeId, P, P, bool)>,
    /// übliche oder gebogene Form (Hindernis für die anderen Linien)
    base: Option<Curve>,
    bent: bool,
    /// beste einfache Ausweichform samt Kosten, falls die übliche Form etwas berührt
    simple: Option<(f32, Curve)>,
    /// läuft auch die beste einfache Form durch einen Punkt (Wegsuche erwünscht)?
    wants: bool,
    granted: bool,
    path: Option<std::sync::Arc<Path>>,
}

/// Hülle der Ziehpunkte eines Wegs (die Kurven liegen darin).
fn path_box(path: &Path) -> Option<Rect> {
    let mut it = path.iter().flatten();
    let &(x, y) = it.next()?;
    let (mut x0, mut y0, mut x1, mut y1) = (x, y, x, y);
    for &(x, y) in it {
        (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
    }
    Some(Rect { x: x0, y: y0, w: x1 - x0, h: y1 - y0 })
}

fn grow(r: Rect, d: f32) -> Rect {
    Rect { x: r.x - d, y: r.y - d, w: r.w + 2.0 * d, h: r.h + 2.0 * d }
}

fn overlaps(a: Rect, b: Rect) -> bool {
    a.x <= b.right() && b.x <= a.right() && a.y <= b.bottom() && b.y <= a.bottom()
}

/// Geänderte Stellen mit Raster: „Berührt dieser Bereich etwas Geändertes?“ ohne jede Stelle zu
/// prüfen (beim Tippen ändern sich Tausende Stellen, gefragt wird für jeden Ast).
#[derive(Default)]
struct Changed {
    rects: Vec<Rect>,
    grid: HashMap<(i32, i32), Vec<u32>, BuildCellHash>,
    /// Stellen über sehr viele Zellen: werden einzeln geprüft
    big: Vec<u32>,
}

impl Changed {
    const CELL: f32 = 200.0;

    fn cells(r: Rect) -> ((i32, i32), (i32, i32)) {
        let k = |v: f32| floor_i32(v * (1.0 / Self::CELL));
        ((k(r.x), k(r.y)), (k(r.right()), k(r.bottom())))
    }

    fn len(&self) -> usize {
        self.rects.len()
    }

    fn extend(&mut self, rs: impl IntoIterator<Item = Rect>) {
        for r in rs {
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
    fn hits(&self, area: Rect) -> bool {
        if self.big.iter().any(|&i| overlaps(area, self.rects[i as usize])) {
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
fn edge_area(a: P, b: P, old: Option<&Path>) -> Rect {
    let span = Rect { x: a.0.min(b.0), y: a.1.min(b.1), w: (a.0 - b.0).abs(), h: (a.1 - b.1).abs() };
    let area = grow(span, 160.0 + 0.5 * span.w.max(span.h) + 2.0 * PAD);
    old.and_then(path_box).map_or(area, |o| crate::layout::union(area, grow(o, 2.0 * PAD)))
}

/// Wie `edge_area` für eine Beziehung (Suchbereich der Engine und der Nahbereich des einfachen Bogens).
fn arrow_area(ra: Rect, rb: Rect, old: Option<&Path>) -> Rect {
    let span = crate::layout::union(ra, rb);
    let area = grow(span, 300.0 + 0.9 * span.w.max(span.h) + 2.0 * PAD);
    old.and_then(path_box).map_or(area, |o| crate::layout::union(area, grow(o, 2.0 * PAD)))
}

/// Führt alle Linien; mit `prev` (gleicher Aufbau) nur die, deren Umgebung sich geändert hat.
fn route_memo(layout: &Layout, map: &Map, prev: Option<&Memo>, key: u64, sig: u64, quick: bool) -> Memo {
    let shape = map.style.shape;
    let n = layout.placed.len();
    let rects: Vec<(Rect, Option<Rect>)> = layout.placed.iter().map(|p| (p.rect, p.callout)).collect();
    let mut edges: Vec<EdgeMemo> = vec![EdgeMemo::default(); n];
    for (i, p) in layout.placed.iter().enumerate() {
        if !routable(p.dir) || layout.link(p.id).is_some() {
            continue;
        }
        let Some(par) = map.nodes[p.id].parent else { continue };
        let Some(pp) = layout.get(par) else { continue };
        let Some((a, b)) = edge_points(pp, p, shape) else { continue };
        let vertical = matches!(p.dir, Dir::Down | Dir::Up);
        let bend = map.nodes[p.id].bend;
        edges[i].ends = Some((par, a, b, vertical));
        edges[i].bent = bend.is_some();
        edges[i].base = Some(match bend {
            Some(bend) => with_bend(a, b, bend),
            None => default_curve(a, b, vertical),
        });
    }
    // Was hat sich gegenüber dem letzten Mal geändert? (Rechtecke und Hindernis-Formen, alt und neu)
    let mut changed = Changed::default();
    let mut dirty = vec![true; n];
    // Schnellmodus: Weg des Asts aus dem letzten Mal, um dieses Stück verschoben
    let mut shift: Vec<Option<P>> = vec![None; n];
    let mut provisional = false;
    if let Some(pm) = prev {
        for i in 0..n {
            let ((r0, c0), (r1, c1)) = (pm.rects[i], rects[i]);
            if !same_rect(r0, r1) || c0.map(|c| (c.x, c.y, c.w, c.h)) != c1.map(|c| (c.x, c.y, c.w, c.h)) {
                changed.extend([r0, r1].into_iter().chain(c0).chain(c1).map(|r| grow(r, 2.0 * PAD)));
            }
            let (old, new) = (&pm.edges[i], &edges[i]);
            if old.base != new.base {
                changed.extend([old.base, new.base].into_iter().flatten().filter_map(|c| path_box(&vec![c])).map(|r| grow(r, 1.0)));
            }
            dirty[i] = old.ends != new.ends || old.base != new.base || old.bent != new.bent;
            if changed.len() > MAX_CHANGES {
                break;
            }
        }
        if quick && changed.len() <= MAX_CHANGES {
            provisional = changed.len() > 0 || dirty.iter().any(|&d| d);
            // Schnellmodus: Äste mit unveränderten Enden behalten ihren Weg, verschobene Äste
            // (Enden um dasselbe Stück versetzt, etwa der Teilbaum eines breiter werdenden
            // Punkts) werden mitverschoben – vorläufig, bis Ruhe ist
            for (i, e) in edges.iter().enumerate() {
                let old = &pm.edges[i];
                if !dirty[i] || old.bent != e.bent {
                    continue;
                }
                let (Some((p0, a0, b0, v0)), Some((p1, a1, b1, v1))) = (old.ends, e.ends) else { continue };
                let d = (a1.0 - a0.0, a1.1 - a0.1);
                let moved = |c: Curve| c.map(|p| (p.0 + d.0, p.1 + d.1));
                if p0 == p1 && v0 == v1 && (b1.0 - b0.0, b1.1 - b0.1) == d && old.base.map(moved) == e.base {
                    dirty[i] = false;
                    shift[i] = Some(d);
                }
            }
        } else if changed.len() <= MAX_CHANGES {
            for (i, e) in edges.iter().enumerate() {
                if !dirty[i] {
                    if let Some((_, a, b, _)) = e.ends {
                        dirty[i] = changed.hits(edge_area(a, b, pm.edges[i].path.as_deref()));
                    }
                }
            }
        } else {
            dirty = vec![true; n];
        }
    }
    let prev = prev.filter(|_| changed.len() <= MAX_CHANGES);

    // Hindernisse: alle Punkte und die üblichen bzw. gebogenen Formen aller Äste –
    // nur aufbauen, wenn überhaupt ein Ast neu bewertet wird
    let needs_obs = (0..n).any(|i| dirty[i] && edges[i].ends.is_some() && !edges[i].bent) || (!quick && {
        let mut budget = ENGINE_BUDGET;
        let mut any = false;
        for (i, e) in edges.iter().enumerate() {
            let wants = !dirty[i] && prev.is_none_or(|pm| pm.edges[i].wants);
            let granted = wants && budget > 0;
            budget -= granted as usize;
            any |= granted && prev.is_none_or(|pm| pm.edges[i].granted != granted) && e.ends.is_some();
        }
        any
    });
    let mv = |c: Curve, d: Option<P>| d.map_or(c, |d| c.map(|p| (p.0 + d.0, p.1 + d.1)));
    let mut obs = Obstacles::new(if needs_obs { layout.placed.as_slice() } else { &[] });
    for (i, p) in layout.placed.iter().enumerate().filter(|_| needs_obs) {
        if let (Some(c), Some((par, ..))) = (edges[i].base, edges[i].ends) {
            obs.add_curve(par, p.id, &c);
        }
    }
    // Ausweichformen nach Abweichung von der üblichen Form sortiert (kleine Strafe, damit sie nur bei Nutzen gewählt werden)
    let mut cands: Vec<(f32, f32, f32)> = STEPS.iter().flat_map(|&t1| STEPS.iter().map(move |&t2| (((t1 - 0.5f32).abs() + (t2 - 0.5f32).abs()) * 0.6, t1, t2))).filter(|c| c.0 > 0.0).collect();
    cands.sort_by(|x, y| x.0.total_cmp(&y.0));
    // 1. beste einfache Form je betroffenem Ast
    for (i, p) in layout.placed.iter().enumerate() {
        let e = &mut edges[i];
        let (Some((par, a, b, vertical)), Some(def)) = (e.ends, e.base) else { continue };
        if !dirty[i] {
            if let Some(pm) = prev {
                (e.simple, e.wants) = (pm.edges[i].simple.map(|(k, c)| (k, mv(c, shift[i]))), pm.edges[i].wants);
            }
            continue;
        }
        if e.bent {
            continue;
        }
        let base = obs.cost(&def, par, p.id, map);
        if base <= 0.0 {
            continue;
        }
        let mut best = (base, def);
        for &(pen, t1, t2) in cands.iter() {
            if pen >= best.0 {
                break;
            }
            let c = shaped(a, b, vertical, t1, t2);
            let cost = obs.cost_below(&c, par, p.id, map, best.0 - pen) + pen;
            if cost < best.0 - 0.01 {
                best = (cost, c);
            }
        }
        e.simple = Some(best);
        // läuft auch die beste einfache Kurve noch durch einen Punkt: Weg mit der Engine suchen
        e.wants = best.0 >= 5.0;
    }
    // 2. Wegsuche für die ersten Äste, die sie brauchen (Reihenfolge wie bei voller Führung)
    let mut budget = ENGINE_BUDGET;
    for (i, p) in layout.placed.iter().enumerate() {
        let e = &mut edges[i];
        e.granted = e.wants && budget > 0;
        if e.granted {
            budget -= 1;
        }
        let Some((par, a, b, _)) = e.ends else { continue };
        let granted = e.granted;
        if let Some(pm) = prev.filter(|pm| !dirty[i] && (quick || pm.edges[i].granted == granted)) {
            e.path = match shift[i] {
                None => pm.edges[i].path.clone(),
                Some(_) => pm.edges[i].path.as_ref().map(|p| std::sync::Arc::new(p.iter().map(|&c| mv(c, shift[i])).collect())),
            };
            continue;
        }
        let Some(def) = e.base else { continue };
        e.path = Some(std::sync::Arc::new(match e.simple {
            None => vec![def],
            Some((cost, c)) => {
                let mut chosen = vec![c];
                // Schnellmodus: Wegsuche aufschieben, bis Ruhe ist
                provisional |= e.granted && quick;
                if e.granted && !quick {
                    if let Some(path) = engine_branch(layout, map, &obs, par, p, a, b) {
                        if path_cost(&obs, &path, par, p.id, map) + 0.5 < cost {
                            chosen = path;
                        }
                    }
                }
                chosen
            }
        }));
    }
    // Für die Beziehungen zählen auch die geänderten Wege der Äste
    if let Some(pm) = prev {
        for (old, new) in pm.edges.iter().zip(&edges) {
            if old.path != new.path {
                changed.extend([&old.path, &new.path].into_iter().flatten().filter_map(|p| path_box(p)).map(|r| grow(r, 1.0)));
            }
        }
    }
    let prev = prev.filter(|_| changed.len() <= MAX_CHANGES);
    let (arrow_in, arrows, interim) = route_arrows(layout, map, &edges, prev, &mut changed, quick);
    let curves = std::sync::Arc::new(edges.iter().map(|e| e.path.clone()).collect());
    Memo { key, sig, rects, edges, arrow_in, arrows: std::sync::Arc::new(arrows), curves, provisional: provisional || interim }
}

/// Punkte und Linienstücke rund um einen Bereich für die Engine.
fn scene_near(layout: &Layout, obs: &Obstacles, area: Rect, skip_line: &dyn Fn(NodeId, NodeId) -> bool) -> (Vec<Rect>, Vec<(P, P)>) {
    let inside = |r: &Rect| r.x < area.right() && r.right() > area.x && r.y < area.bottom() && r.bottom() > area.y;
    let mut rects: Vec<Rect> = layout.placed.iter().map(|p| p.rect).filter(inside).collect();
    rects.extend(layout.placed.iter().filter_map(|p| p.callout).filter(inside));
    let lines = obs.segs.iter().filter(|(sp, sc, a, b)| !skip_line(*sp, *sc) && inside(&seg_rect(*a, *b))).map(|&(_, _, a, b)| (a, b)).collect();
    (rects, lines)
}

fn engine_branch(layout: &Layout, map: &Map, obs: &Obstacles, par: NodeId, p: &crate::layout::Placed, a: P, b: P) -> Option<Path> {
    let pr = layout.get(par)?.rect;
    let span = Rect { x: a.0.min(b.0), y: a.1.min(b.1), w: (a.0 - b.0).abs(), h: (a.1 - b.1).abs() };
    let m = 160.0 + 0.5 * span.w.max(span.h);
    let area = Rect { x: span.x - m, y: span.y - m, w: span.w + 2.0 * m, h: span.h + 2.0 * m };
    let child = p.id;
    let (rects, lines) = scene_near(layout, obs, area, &|sp, sc| sp == par || sc == par || sc == child || sp == child || map.nodes.get(sp).and_then(|n| n.parent) == Some(child));
    let d = dir_vec(p.dir);
    crate::router::branch(&crate::router::Scene { rects: &rects, lines: &lines }, a, d, pr, b, d, p.rect)
}

type ArrowIn = Option<(Rect, Rect, Option<Bend>)>;

/// Wege der Beziehungen: von Hand gebogen als eine Kurve, sonst ein einfacher Bogen, wenn er frei
/// ist, und andernfalls ein Weg der Engine um Punkte und Linien herum. Mit `prev` werden nur
/// Beziehungen neu geführt, deren Enden, Biegung oder Umgebung (`changed`) sich geändert haben.
fn route_arrows(layout: &Layout, map: &Map, edges: &[EdgeMemo], prev: Option<&Memo>, changed: &mut Changed, quick: bool) -> (Vec<ArrowIn>, Vec<Option<Path>>, bool) {
    let inputs: Vec<ArrowIn> = map.arrows.iter().map(|a| Some((layout.get(a.from)?.rect, layout.get(a.to)?.rect, a.bend))).collect();
    if map.arrows.is_empty() {
        return (inputs, Vec::new(), false);
    }
    let mut interim = false;
    // alle Astlinien und die Beziehungen davor als Hindernisse (Linienstücke) –
    // erst aufgebaut, wenn eine Beziehung wirklich neu geführt wird
    let build = |out: &[Option<Path>]| {
        let mut obs = Obstacles::new(&layout.placed);
        for (i, p) in layout.placed.iter().enumerate() {
            if let (Some(path), Some(par)) = (&edges[i].path, map.nodes[p.id].parent) {
                for c in path.iter() {
                    obs.add_curve(par, p.id, c);
                }
            }
        }
        for (a, path) in map.arrows.iter().zip(out) {
            for c in path.iter().flatten() {
                obs.add_curve(a.from, a.to, c);
            }
        }
        obs
    };
    let mut obs: Option<Obstacles> = None;
    let mut out = Vec::with_capacity(map.arrows.len());
    for (i, a) in map.arrows.iter().enumerate() {
        let Some((ra, rb, _)) = inputs[i] else {
            out.push(None);
            continue;
        };
        let reuse = prev.and_then(|pm| {
            let (old_in, old) = (pm.arrow_in.get(i)?, pm.arrows.get(i)?);
            let same = old_in.is_some_and(|(oa, ob, obend)| same_rect(oa, ra) && same_rect(ob, rb) && obend == a.bend);
            (same && !changed.hits(arrow_area(ra, rb, old.as_ref()))).then(|| old.clone())
        });
        // Schnellmodus: alten Weg mit den Enden mitziehen statt einen Umweg zu suchen
        // (ohne alten Weg, etwa beim Öffnen: der einfache Bogen)
        let quick_path = || {
            let old = || {
                let pm = prev?;
                let (oa, ob, _) = (*pm.arrow_in.get(i)?)?;
                let old = pm.arrows.get(i)?.as_ref()?;
                Some(stretch(old, (oa, ra), (ob, rb)))
            };
            old().or_else(|| simple_arrow(layout, map, i).map(|c| vec![c]))
        };
        let path = match reuse {
            Some(p) => p,
            None => {
                let p = if a.bend.is_some() {
                    // von Hand gebogen: feste Form, keine Hindernisse nötig
                    simple_arrow(layout, map, i).map(|c| vec![c])
                } else if let Some(p) = quick.then(quick_path).flatten() {
                    interim = true;
                    Some(p)
                } else {
                    let o = obs.get_or_insert_with(|| build(&out));
                    route_arrow(layout, map, o, i)
                };
                if let Some(old) = prev.and_then(|pm| pm.arrows.get(i)) {
                    if *old != p {
                        changed.extend([old, &p].into_iter().flatten().filter_map(path_box).map(|r| grow(r, 1.0)));
                    }
                }
                p
            }
        };
        if let (Some(p), Some(o)) = (&path, obs.as_mut()) {
            for c in p {
                o.add_curve(a.from, a.to, c);
            }
        }
        out.push(path);
    }
    (inputs, out, interim)
}

/// Weg vorläufig mit seinen Enden mitziehen: jeder Ziehpunkt bewegt sich wie die Stelle auf dem
/// alten Rechteck, an der der Weg beginnt bzw. endet – dazwischen anteilig nach der Weglänge.
fn stretch(path: &Path, (oa, na): (Rect, Rect), (ob, nb): (Rect, Rect)) -> Path {
    let follow = |o: Rect, n: Rect, p: P| {
        let u = if o.w > 0.0 { (p.0 - o.x) / o.w } else { 0.5 };
        let v = if o.h > 0.0 { (p.1 - o.y) / o.h } else { 0.5 };
        (n.x + u * n.w - p.0, n.y + v * n.h - p.1)
    };
    let (Some(first), Some(last)) = (path.first(), path.last()) else { return path.clone() };
    let (da, db) = (follow(oa, na, first[0]), follow(ob, nb, last[3]));
    if da == db {
        return path.iter().map(|c| c.map(|p| (p.0 + da.0, p.1 + da.1))).collect();
    }
    let pts: Vec<P> = path.iter().flatten().copied().collect();
    let mut acc = vec![0.0f32; pts.len()];
    for k in 1..pts.len() {
        acc[k] = acc[k - 1] + ((pts[k].0 - pts[k - 1].0).powi(2) + (pts[k].1 - pts[k - 1].1).powi(2)).sqrt();
    }
    let total = acc.last().copied().unwrap_or(0.0).max(1e-3);
    let mut k = 0;
    path.iter()
        .map(|c| {
            c.map(|p| {
                let t = acc[k] / total;
                k += 1;
                (p.0 + da.0 + (db.0 - da.0) * t, p.1 + da.1 + (db.1 - da.1) * t)
            })
        })
        .collect()
}

/// Weg einer Beziehung bei gegebenen Hindernissen (Äste und die Beziehungen davor).
fn route_arrow(layout: &Layout, map: &Map, obs: &Obstacles, i: usize) -> Option<Path> {
    let a = &map.arrows[i];
    let (pa, pb) = (layout.get(a.from)?, layout.get(a.to)?);
    if a.bend.is_some() {
        return simple_arrow(layout, map, i).map(|c| vec![c]);
    }
    let simple = simple_arrow(layout, map, i);
    // Bewertung: Punkte zählen stark, gekreuzte Linien weniger
    let (from, to) = (a.from, a.to);
    let score = |path: &Path| path.iter().map(|c| obs.cost(c, from, to, map)).sum::<f32>();
    let s_cost = simple.map(|c| score(&vec![c])).unwrap_or(f32::INFINITY);
    // der übliche flache Bogen, wenn er frei ist; sonst zählen Berührungen und Schönheit
    let (busy_a, busy_b) = (busy_sides(layout, map, a.from), busy_sides(layout, map, a.to));
    let flat = default_arrow(pa.rect, pb.rect, busy_a, busy_b);
    if s_cost <= 0.0 && simple == Some(flat) {
        return simple.map(|c| vec![c]);
    }
    let span = crate::layout::union(pa.rect, pb.rect);
    let m = 300.0 + 0.6 * span.w.max(span.h);
    let area = Rect { x: span.x - m, y: span.y - m, w: span.w + 2.0 * m, h: span.h + 2.0 * m };
    let (rects, lines) = scene_near(layout, obs, area, &|sp, sc| sp == from || sc == from || sp == to || sc == to);
    let eng = crate::router::connect(&crate::router::Scene { rects: &rects, lines: &lines }, pa.rect, pb.rect, busy_a, busy_b);
    let total = |p: &Path| score(p) * 8.0 + crate::router::ugliness(p);
    // durch einen Punkt hindurch ist immer schlechter als außen herum
    let through = |p: &Path| p.iter().flat_map(|c| sample(c, 60)).filter(|&(x, y)| rects.iter().any(|r| !same_rect(*r, pa.rect) && !same_rect(*r, pb.rect) && r.contains(x, y))).count();
    match (eng, simple) {
        (Some(e), Some(c)) => {
            let c = vec![c];
            let (te, tc) = (through(&e), through(&c));
            Some(if te < tc || (te == tc && total(&e) < total(&c)) { e } else { c })
        }
        (Some(e), None) => Some(e),
        (None, c) => c.map(|c| vec![c]),
    }
}

/// Weg einer Beziehung (Weltkoordinaten), wie ihn die Anordnung berechnet hat.
pub fn arrow_path(layout: &Layout, i: usize) -> Option<&Path> {
    layout.arrow_paths.get(i)?.as_ref()
}

/// Ziehpunkte einer Beziehung als eine Kurve: Anfang, erster und letzter Ziehpunkt, Ende.
pub fn arrow_curve(layout: &Layout, _map: &Map, i: usize) -> Option<Curve> {
    arrow_path(layout, i).and_then(handle_of)
}

/// Eine Kurve aus Anfang und Ende eines mehrteiligen Wegs (für die Ziehpunkte).
pub fn handle_of(p: &Path) -> Option<Curve> {
    let (f, l) = (p.first()?, p.last()?);
    Some([f[0], f[1], l[2], l[3]])
}

fn same_rect(a: Rect, b: Rect) -> bool {
    (a.x - b.x).abs() < 0.01 && (a.y - b.y).abs() < 0.01 && (a.w - b.w).abs() < 0.01 && (a.h - b.h).abs() < 0.01
}

/// Seiten eines Punkts, an denen schon Äste ansetzen (links, rechts, oben, unten) –
/// dort soll keine Beziehung aus- oder eintreten.
pub(crate) fn busy_sides(layout: &Layout, map: &Map, id: NodeId) -> [bool; 4] {
    let mut busy = [false; 4];
    let Some(me) = layout.get(id) else { return busy };
    // eigener Ast vom Elternpunkt
    if map.nodes.get(id).and_then(|n| n.parent).is_some() {
        match me.dir {
            Dir::Right | Dir::List | Dir::ListUp | Dir::Spine => busy[0] = true,
            Dir::Left => busy[1] = true,
            Dir::Down => busy[2] = true,
            Dir::Up => busy[3] = true,
            Dir::Free => {}
        }
    }
    // Äste zu sichtbaren Unterpunkten
    for &c in map.nodes.get(id).map(|n| n.children.as_slice()).unwrap_or(&[]) {
        let Some(pc) = layout.get(c) else { continue };
        match pc.dir {
            Dir::Right | Dir::Spine => busy[1] = true,
            Dir::Left => busy[0] = true,
            Dir::Down | Dir::List => busy[3] = true,
            Dir::Up | Dir::ListUp => busy[2] = true,
            Dir::Free => {}
        }
    }
    busy
}

/// Seiten eines Punkts: Außenrichtung je Seite (links, rechts, oben, unten).
const SIDES: [P; 4] = [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)];

/// Anschlussstelle auf einer Seite von `r` (um `gap` außerhalb): möglichst gegenüber von
/// `toward`, aber nie an einer Ecke – die Linie tritt in der Mitte der Seite senkrecht aus.
fn port(r: Rect, side: P, toward: P, gap: f32) -> P {
    let c = r.center();
    if side.0 != 0.0 {
        let x = if side.0 < 0.0 { r.x - gap } else { r.right() + gap };
        let zone = (r.h * 0.2).min(6.0);
        (x, toward.1.clamp(c.1 - zone, c.1 + zone))
    } else {
        let y = if side.1 < 0.0 { r.y - gap } else { r.bottom() + gap };
        let zone = r.w * 0.25;
        (toward.0.clamp(c.0 - zone, c.0 + zone), y)
    }
}

/// Seite von `r`, auf die `p` zeigt (wie bei einem Strahl aus der Mitte).
fn side_toward(r: Rect, p: P) -> P {
    let c = r.center();
    let (dx, dy) = ((p.0 - c.0) / r.w.max(1.0), (p.1 - c.1) / r.h.max(1.0));
    if dx.abs() >= dy.abs() {
        (dx.signum(), 0.0)
    } else {
        (0.0, dy.signum())
    }
}

/// Bogen zwischen zwei Anschlussstellen: senkrecht aus der Seite heraus und senkrecht in die
/// Zielseite hinein – so laufen Linien ruhig aus einem Punkt und ruhig in die Pfeilspitze.
fn port_arc(s: P, n0: P, e: P, n1: P) -> Curve {
    let dist = ((e.0 - s.0).powi(2) + (e.1 - s.1).powi(2)).sqrt();
    let k = (dist * 0.42).clamp(28.0, 180.0);
    [s, (s.0 + n0.0 * k, s.1 + n0.1 * k), (e.0 + n1.0 * k, e.1 + n1.1 * k), e]
}

/// Alle Seitenpaare als Bögen, mit ihrem Formmaß (kurz, nicht rückwärts aus einer Seite).
fn port_arcs(ra: Rect, rb: Rect, busy_a: [bool; 4], busy_b: [bool; 4], near: &[Rect]) -> Vec<(f32, Curve)> {
    let (ca, cb) = (ra.center(), rb.center());
    // Anschlüsse leicht zur rechten Seite der Laufrichtung: A→B und B→A liegen so nie aufeinander
    let v = (cb.0 - ca.0, cb.1 - ca.1);
    let vl = (v.0 * v.0 + v.1 * v.1).sqrt().max(1.0);
    let side = (-v.1 / vl * 40.0, v.0 / vl * 40.0);
    let mut out: Vec<(bool, f32, Curve)> = Vec::with_capacity(16);
    for (i0, n0) in SIDES.into_iter().enumerate() {
        for (i1, n1) in SIDES.into_iter().enumerate() {
            let s = port(ra, n0, (cb.0 + side.0, cb.1 + side.1), 0.0);
            let e = port(rb, n1, (ca.0 + side.0, ca.1 + side.1), 4.0);
            let d = (e.0 - s.0, e.1 - s.1);
            let c = port_arc(s, n0, e, n1);
            let pts = sample(&c, 24);
            let length: f32 = pts.windows(2).map(|w| ((w[1].0 - w[0].0).powi(2) + (w[1].1 - w[0].1).powi(2)).sqrt()).sum();
            // Seite zeigt vom Gegenüber weg: nur im Notfall
            let back = |n: P, v: P| if n.0 * v.0 + n.1 * v.1 <= 0.0 { 1.0 } else { 0.0 };
            let mut form = length + 600.0 * (back(n0, d) + back(n1, (-d.0, -d.1)));
            // läuft der Bogen durch einen der beiden Punkte selbst, ist er unbrauchbar
            let inner = pts[2..pts.len() - 2].iter().filter(|&&(x, y)| ra.contains(x, y) || rb.contains(x, y)).count();
            form += inner as f32 * 400.0;
            // Seite, an der schon ein Ast hängt: Linie würde auf dem Ast laufen (unten ausgeschlossen)
            let busy = busy_a[i0] || busy_b[i1];
            form += 450.0 * (busy_a[i0] as u8 + busy_b[i1] as u8) as f32;
            // vor der Seite muss Platz sein: das gerade Anlaufstück trifft keinen anderen Punkt
            let stub = |p: P, n: P| (1..=6).any(|k| {
                let q = (p.0 + n.0 * 3.0 * k as f32, p.1 + n.1 * 3.0 * k as f32);
                near.iter().any(|r| r.contains(q.0, q.1))
            });
            form += 2000.0 * (stub(s, n0) as u8 + stub(e, n1) as u8) as f32;
            out.push((busy, form, c));
        }
    }
    // belegte Seiten nur, wenn es gar keine freie Paarung gibt
    if out.iter().any(|o| !o.0) {
        out.retain(|o| !o.0);
    }
    let mut out: Vec<(f32, Curve)> = out.into_iter().map(|(_, f, c)| (f, c)).collect();
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out
}

/// Einfacher Bogen einer Beziehung: eigene Form oder der schönste Bogen zwischen zwei Seiten,
/// der am wenigsten Punkte durchquert.
fn simple_arrow(layout: &Layout, map: &Map, i: usize) -> Option<Curve> {
    let a = map.arrows.get(i)?;
    let pa = layout.get(a.from)?;
    let pb = layout.get(a.to)?;
    let (ca, cb) = (pa.rect.center(), pb.rect.center());
    if let Some(bend) = a.bend {
        // Endpunkte auf der Seite, zu der der Ziehpunkt zeigt – in deren Mitte, nicht an der Ecke
        let c1 = (ca.0 + bend[0].0, ca.1 + bend[0].1);
        let c2 = (cb.0 + bend[1].0, cb.1 + bend[1].1);
        let s = port(pa.rect, side_toward(pa.rect, c1), c1, 0.0);
        let e = port(pb.rect, side_toward(pb.rect, c2), c2, 4.0);
        return Some([s, c1, c2, e]);
    }
    let (busy_a, busy_b) = (busy_sides(layout, map, a.from), busy_sides(layout, map, a.to));
    let (start, end) = (ca, cb);
    // nur Punkte in der Nähe prüfen
    let len = ((end.0 - start.0).powi(2) + (end.1 - start.1).powi(2)).sqrt();
    let reach = len * 0.6 + 200.0;
    let bx = Rect { x: start.0.min(end.0) - reach, y: start.1.min(end.1) - reach, w: (end.0 - start.0).abs() + 2.0 * reach, h: (end.1 - start.1).abs() + 2.0 * reach };
    let near: Vec<Rect> = layout
        .placed
        .iter()
        .filter(|p| p.id != a.from && p.id != a.to && p.rect.x < bx.right() && p.rect.right() > bx.x && p.rect.y < bx.bottom() && p.rect.bottom() > bx.y)
        .map(|p| p.rect)
        .collect();
    // dicht abtasten: auch das kurze Stück vor der Spitze darf durch keinen Punkt laufen
    let arcs = port_arcs(pa.rect, pb.rect, busy_a, busy_b, &near);
    let cost = |c: &Curve| {
        let pts = sample(c, 80);
        // nur Punkte, die die Kurve überhaupt erreichen kann
        let (mut x0, mut y0, mut x1, mut y1) = (f32::INFINITY, f32::INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY);
        for &(x, y) in &pts {
            (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
        }
        let reach: Vec<&Rect> = near.iter().filter(|r| r.x <= x1 && r.right() >= x0 && r.y <= y1 && r.bottom() >= y0).collect();
        pts.iter().filter(|&&(x, y)| reach.iter().any(|r| r.contains(x, y))).count() as f32
    };
    arcs.into_iter().map(|(form, c)| (cost(&c) * 300.0 + form, c)).min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, c)| c)
}

/// Der übliche Bogen einer Beziehung (ohne Ausweichen): kürzestes Seitenpaar.
fn default_arrow(ra: Rect, rb: Rect, busy_a: [bool; 4], busy_b: [bool; 4]) -> Curve {
    port_arcs(ra, rb, busy_a, busy_b, &[])[0].1
}

/// Gespeicherte Ziehpunkte einer Beziehung aus einer Kurve (relativ zu den Punktmitten).
pub fn arrow_bend_of(layout: &Layout, map: &Map, i: usize, c: &Curve) -> Option<[P; 2]> {
    let a = map.arrows.get(i)?;
    let ca = layout.get(a.from)?.rect.center();
    let cb = layout.get(a.to)?.rect.center();
    Some([(c[1].0 - ca.0, c[1].1 - ca.1), (c[2].0 - cb.0, c[2].1 - cb.1)])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extreme_grid_spans_are_bounded_on_both_axes() {
        assert!(Grid::bounded((0, 0), (63, 63)));
        assert!(!Grid::bounded((i32::MIN, 0), (i32::MAX, 0)));
        assert!(!Grid::bounded((0, i32::MIN), (0, i32::MAX)));
        assert!(!Grid::bounded((i32::MIN, i32::MIN), (i32::MAX, i32::MAX)));
        let mut grid = Grid::new(60.0, r(0.0, 0.0, 600.0, 600.0));
        grid.insert(r(-1e15, 0.0, 2e15, 1.0), 0);
        assert!(grid.cells.is_empty() && grid.entries.is_empty());
    }

    fn r(x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect { x, y, w, h }
    }

    /// Wie im Bild aus der Rückmeldung: ein weit nach unten rechts verschobener Unterpunkt
    /// darf mit seinem Ast nicht durch die Geschwister laufen.
    #[test]
    fn moved_child_avoids_siblings() {
        let mut m = Map::new("Mitte");
        m.style.shape = Shape::Underline;
        let hub = m.add_child(m.root, "Loslegen");
        let mut kids = Vec::new();
        for t in ["Tab – Unterpunkt anlegen", "Enter – Nachbarpunkt anlegen", "Lostippen, F2 oder Doppelklick – Text ändern", "Leertaste – ein- und ausklappen", "Entf – Punkt löschen"] {
            kids.push(m.add_child(hub, t));
        }
        let last = *kids.last().unwrap();
        m.nodes[last].offset = Some((130.0, 60.0));
        let widths: Vec<f32> = m.nodes.iter().map(|n| crate::layout::estimate_text_width(&n.text) + 16.0).collect();
        let measure = |id: NodeId, _d: usize| (widths[id], 26.0);
        let l = crate::layout::compute(&m, crate::model::LayoutKind::Logic, &measure);
        let c = l.curve(last).unwrap();
        let pts = sample(&c, 60);
        for &k in &kids[..4] {
            let r = l.get(k).unwrap().rect;
            assert!(!pts.iter().any(|&(x, y)| r.contains(x, y)), "Ast kreuzt „{}“", m.nodes[k].text);
        }
        // ohne Ausweichen läge die Standardkurve durch die Geschwister
        let def = default_curve(c[0], c[3], false);
        assert!(kids[..4].iter().any(|&k| sample(&def, 60).iter().any(|&(x, y)| l.get(k).unwrap().rect.contains(x, y))));
        // von Hand gebogen: genau diese Form
        m.nodes[last].bend = Some([(5.0, 80.0), (-40.0, 0.0)]);
        let l = crate::layout::compute(&m, crate::model::LayoutKind::Logic, &measure);
        let c = l.curve(last).unwrap();
        assert_eq!(bend_of(&c), [(5.0, 80.0), (-40.0, 0.0)]);
    }

    #[test]
    fn many_nodes_route_fast() {
        let mut m = Map::new("R");
        for i in 0..60 {
            let a = m.add_child(m.root, &format!("A{i}"));
            for j in 0..50 {
                let b = m.add_child(a, &format!("B{j}"));
                if j % 7 == 0 {
                    m.nodes[b].offset = Some((40.0, 90.0));
                }
            }
        }
        let measure = |_: NodeId, _d: usize| (80.0, 22.0);
        let t = std::time::Instant::now();
        let l = crate::layout::compute(&m, crate::model::LayoutKind::Mindmap, &measure);
        assert_eq!(l.curves.iter().filter(|c| c.is_some()).count(), 3060);
        let limit = if cfg!(debug_assertions) { 30_000 } else { 3000 };
        assert!(t.elapsed().as_millis() < limit, "{:?}", t.elapsed());
    }

    /// Ein gewöhnlicher Baum hat nichts zum Ausweichen: Nachbarpunkte dicht an der Linie und
    /// Punkte am Linienende sind kein Hindernis (sonst würde jede Linie teuer neu geführt).
    #[test]
    fn plain_tree_keeps_default_curves() {
        let mut m = Map::new("R");
        for i in 0..6 {
            let a = m.add_child(m.root, &format!("A{i}"));
            for j in 0..8 {
                let b = m.add_child(a, &format!("B{j}"));
                for k in 0..6 {
                    m.add_child(b, &format!("C{k}"));
                }
            }
        }
        let measure = |_: NodeId, d: usize| if d < 2 { (90.0, 30.0) } else { (110.0, 20.0) };
        let l = crate::layout::compute(&m, crate::model::LayoutKind::Mindmap, &measure);
        let obs = {
            let mut o = Obstacles::new(&l.placed);
            for (i, p) in l.placed.iter().enumerate() {
                if let (Some(path), Some(par)) = (&l.curves[i], m.nodes[p.id].parent) {
                    for c in path.iter() {
                        o.add_curve(par, p.id, c);
                    }
                }
            }
            o
        };
        let busy = l.placed.iter().enumerate().filter(|(i, p)| match (&l.curves[*i], m.nodes[p.id].parent) {
            (Some(path), Some(par)) => path_cost(&obs, path, par, p.id, &m) > 0.0,
            _ => false,
        });
        assert_eq!(busy.count(), 0);
    }

    /// Beziehung zwischen Unterpunkten zweier Äste läuft um alle Punkte herum.
    /// Nur betroffene Linien neu führen ergibt genau dasselbe wie alles neu führen –
    /// auch wenn das Budget der Wegsuche erschöpft ist und Punkte sich verschieben.
    #[test]
    fn incremental_routing_matches_full() {
        let mut m = Map::new("R");
        let mut leaves = Vec::new();
        for i in 0..8 {
            let a = m.add_child(m.root, &format!("A{i}"));
            for j in 0..14 {
                let b = m.add_child(a, &format!("B{j}"));
                if j % 2 == 0 {
                    m.nodes[b].offset = Some((50.0, 70.0 + j as f32));
                }
                leaves.push(b);
            }
        }
        for k in 0..6 {
            let (f, t) = (leaves[k * 3], leaves[k * 3 + 15]);
            m.arrows.push(crate::model::Arrow { from: f, to: t, label: String::new(), color: None, bend: None, look: None });
        }
        let measure = |_: NodeId, _d: usize| (80.0, 22.0);
        let full = |m: &Map| {
            let l = crate::layout::compute(m, crate::model::LayoutKind::Mindmap, &measure);
            let (key, sig) = route_keys(&l, m);
            let memo = route_memo(&l, m, None, key, sig, false);
            (l, memo)
        };
        let (_, mut memo) = full(&m);
        let wants = memo.edges.iter().filter(|e| e.wants).count();
        assert!(wants > ENGINE_BUDGET, "Budget wird erschöpft: {wants}");
        type Step<'a> = Box<dyn Fn(&mut Map) + 'a>;
        let steps: Vec<Step> = vec![
            Box::new(|m| m.nodes[leaves[5]].bend = Some([(30.0, -40.0), (-20.0, 10.0)])),
            Box::new(|m| m.nodes[leaves[5]].bend = Some([(60.0, -90.0), (-20.0, 40.0)])),
            Box::new(|m| m.nodes[leaves[90]].bend = Some([(10.0, 120.0), (-50.0, -20.0)])),
            Box::new(|m| m.arrows[3].bend = Some([(80.0, -60.0), (-30.0, 50.0)])),
            Box::new(|m| m.arrows[3].bend = Some([(120.0, -20.0), (-30.0, 90.0)])),
            Box::new(|m| m.arrows[1].bend = Some([(-150.0, 40.0), (150.0, -60.0)])),
            Box::new(|m| m.nodes[leaves[9]].bend = Some([(-200.0, 80.0), (100.0, -120.0)])),
            Box::new(|m| m.nodes[leaves[5]].bend = None),
            Box::new(|m| m.nodes[leaves[40]].offset = Some((10.0, 200.0))),
            Box::new(|m| m.nodes[leaves[41]].text = "ein viel längerer Text".into()),
            Box::new(|m| m.arrows[3].bend = None),
            // einen Punkt mitten auf eine Beziehung schieben: sie muss neu ausweichen
            Box::new(|m| {
                let l = crate::layout::compute(m, crate::model::LayoutKind::Mindmap, &measure);
                let Some(path) = arrow_path(&l, 2) else { return };
                let mid = at(&path[path.len() / 2], 0.5);
                let id = leaves[60];
                let Some(p) = l.get(id) else { return };
                let c = p.rect.center();
                let o = m.nodes[id].offset.unwrap_or((0.0, 0.0));
                m.nodes[id].offset = Some((o.0 + mid.0 - c.0, o.1 + mid.1 - c.1));
            }),
        ];
        for (k, step) in steps.iter().enumerate() {
            step(&mut m);
            let (l, want) = full(&m);
            let (key, sig) = route_keys(&l, &m);
            assert_eq!(sig, memo.sig, "Schritt {k}: gleicher Aufbau");
            let got = route_memo(&l, &m, Some(&memo), key, sig, false);
            for (i, (g, w)) in got.edges.iter().zip(&want.edges).enumerate() {
                assert!(g.path == w.path, "Schritt {k}: Ast {i} weicht ab");
            }
            assert!(got.arrows == want.arrows, "Schritt {k}: Beziehungen weichen ab");
            memo = got;
        }
        // Schnellmodus zwischendurch: die genaue Führung danach gleicht der vollen
        for (k, step) in steps.iter().enumerate() {
            step(&mut m);
            set_quick(true);
            let mut l = crate::layout::compute(&m, crate::model::LayoutKind::Mindmap, &measure);
            set_quick(false);
            if l.provisional {
                crate::layout::reroute(&mut l, &m);
            }
            assert!(!l.provisional, "Schritt {k}: genau geführt");
            let (_, want) = full(&m);
            for (i, (g, w)) in l.curves.iter().zip(&want.edges).enumerate() {
                assert!(g.as_deref() == w.path.as_deref(), "Schnell, Schritt {k}: Ast {i} weicht ab");
            }
            assert!(*l.arrow_paths == *want.arrows, "Schnell, Schritt {k}: Beziehungen weichen ab");
        }
    }

    #[test]
    fn relationship_avoids_topics() {
        let mut m = Map::new("Projekt");
        let a = m.add_child(m.root, "Planung");
        let a1 = m.add_child(a, "Ziele festlegen");
        m.add_child(a, "Budget klären");
        let b = m.add_child(m.root, "Umsetzung");
        m.add_child(b, "Tests");
        let b2 = m.add_child(b, "Rückmeldung einholen");
        let c = m.add_child(m.root, "Team");
        m.nodes[c].side = crate::model::Side::Left;
        let c1 = m.add_child(c, "Entwicklung");
        m.arrows.push(crate::model::Arrow { from: b2, to: a1, label: String::new(), color: None, bend: None, look: None });
        m.arrows.push(crate::model::Arrow { from: c1, to: b2, label: String::new(), color: None, bend: None, look: None });
        let widths: Vec<f32> = m.nodes.iter().map(|n| crate::layout::estimate_text_width(&n.text) + 16.0).collect();
        let measure = |id: NodeId, _d: usize| (widths[id], 26.0);
        let l = crate::layout::compute(&m, crate::model::LayoutKind::Mindmap, &measure);
        for (i, ar) in m.arrows.iter().enumerate() {
            let path = arrow_path(&l, i).expect("Weg");
            for p in &l.placed {
                if p.id == ar.from || p.id == ar.to {
                    continue;
                }
                let r = p.rect;
                let hit = path.iter().any(|c| sample(c, 40).iter().any(|&(x, y)| r.contains(x, y)));
                assert!(!hit, "Beziehung {i} läuft durch „{}“", m.nodes[p.id].text);
            }
        }
    }

    #[test]
    fn bend_roundtrip() {
        let c = with_bend((0.0, 0.0), (100.0, 50.0), [(10.0, 5.0), (-20.0, 3.0)]);
        assert_eq!(bend_of(&c), [(10.0, 5.0), (-20.0, 3.0)]);
    }

    #[test]
    fn crossing() {
        assert!(cross((0.0, 0.0), (10.0, 10.0), (0.0, 10.0), (10.0, 0.0)));
        assert!(!cross((0.0, 0.0), (10.0, 0.0), (0.0, 5.0), (10.0, 5.0)));
    }

    #[test]
    fn border() {
        let p = port(r(0.0, 0.0, 100.0, 20.0), (1.0, 0.0), (200.0, 10.0), 4.0);
        assert!((p.0 - 104.0).abs() < 0.01 && (p.1 - 10.0).abs() < 0.01);
    }

    /// Beziehungen treten in der Seitenmitte senkrecht aus und senkrecht wieder ein,
    /// nie an einer Ecke.
    #[test]
    fn arrows_leave_and_enter_square() {
        let (a, b) = (r(0.0, 0.0, 120.0, 30.0), r(400.0, 200.0, 120.0, 30.0));
        let f = [false; 4];
        for c in [default_arrow(a, b, f, f), default_arrow(b, a, f, f), default_arrow(a, r(30.0, 300.0, 80.0, 26.0), f, f)] {
            // Ziehpunkte liegen senkrecht vor den Anschlussstellen
            for (p, q) in [(c[0], c[1]), (c[3], c[2])] {
                assert!((q.0 - p.0).abs() < 0.01 || (q.1 - p.1).abs() < 0.01, "{c:?}");
            }
        }
        // nicht an der Ecke: oben/unten im mittleren Bereich
        // belegte Seite wird gemieden, auch wenn sie die kürzeste wäre
        let c = default_arrow(a, b, [false, true, false, false], f);
        assert!(c[0].0 < 120.0 - 0.01 || c[0].1 < 0.0 || c[0].1 > 30.0, "{c:?}");
        // Hin und zurück liegen nicht aufeinander
        let (ab, ba) = (default_arrow(a, r(400.0, 0.0, 120.0, 30.0), f, f), default_arrow(r(400.0, 0.0, 120.0, 30.0), a, f, f));
        let mid = |c: &Curve| sample(c, 2)[1];
        assert!((mid(&ab).1 - mid(&ba).1).abs() > 6.0, "{ab:?} {ba:?}");
        let c = default_arrow(a, r(0.0, 300.0, 120.0, 30.0), f, f);
        assert!((c[0].0 - 60.0).abs() <= 30.0 && (c[3].0 - 60.0).abs() <= 30.0, "{c:?}");
        assert!(c[0].1 >= 30.0 - 0.01 && c[3].1 <= 300.0, "{c:?}");
    }
}
