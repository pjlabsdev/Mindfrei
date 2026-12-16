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
struct Grid {
    /// Kehrwert der Zellgröße (Multiplizieren statt Teilen)
    inv: f32,
    cells: HashMap<(i32, i32), Vec<u32>, BuildCellHash>,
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

/// Abrunden ohne Bibliotheksaufruf (auch für negative Werte).
fn floor_i32(v: f32) -> i32 {
    let t = v as i32;
    if (t as f32) > v {
        t - 1
    } else {
        t
    }
}

impl Grid {
    fn new(cell: f32) -> Self {
        Self { inv: 1.0 / cell, cells: HashMap::with_hasher(BuildCellHash) }
    }
    fn key(&self, x: f32, y: f32) -> (i32, i32) {
        (floor_i32(x * self.inv), floor_i32(y * self.inv))
    }
    fn insert(&mut self, r: Rect, v: u32) {
        let (x0, y0) = self.key(r.x, r.y);
        let (x1, y1) = self.key(r.right(), r.bottom());
        // riesige Rechtecke (seltene Ausreißer) nicht in tausende Zellen eintragen
        if (x1 - x0) as i64 * (y1 - y0) as i64 > 4096 {
            return;
        }
        for gx in x0..=x1 {
            for gy in y0..=y1 {
                self.cells.entry((gx, gy)).or_default().push(v);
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
    fn new(layout: &Layout) -> Self {
        let mut rects = Vec::with_capacity(layout.placed.len());
        let mut rect_grid = Grid::new(120.0);
        for p in &layout.placed {
            let r = Rect { x: p.rect.x - PAD, y: p.rect.y - PAD, w: p.rect.w + 2.0 * PAD, h: p.rect.h + 2.0 * PAD };
            rect_grid.insert(r, rects.len() as u32);
            rects.push((p.id, r));
            if let Some(c) = p.callout {
                rect_grid.insert(c, rects.len() as u32);
                rects.push((p.id, c));
            }
        }
        Self { rects, rect_grid, segs: Vec::new(), seg_grid: Grid::new(SEG_CELL) }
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
            for gx in k0.0..=k1.0 {
                for gy in k0.1..=k1.1 {
                    for &ri in self.rect_grid.cells.get(&(gx, gy)).map_or(&[][..], Vec::as_slice) {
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
                    }
                }
            }
            // Linienstücke im eigenen, feineren Raster (dort liegen viel mehr Einträge je Fläche)
            let (s0, s1) = (self.seg_grid.key(a.0.min(b.0), a.1.min(b.1)), self.seg_grid.key(a.0.max(b.0), a.1.max(b.1)));
            for gx in s0.0..=s1.0 {
                for gy in s0.1..=s1.1 {
                    for &si in self.seg_grid.cells.get(&(gx, gy)).map_or(&[][..], Vec::as_slice) {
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

/// Wege aller Äste (Index wie `layout.placed`) und aller Beziehungen (Index wie `map.arrows`).
/// `None` wo die Anordnung selbst führt (Listen, Achsen, freie Themen) oder ein Ende unsichtbar ist.
/// Von Hand gebogene Linien behalten ihre Form; alle anderen weichen Punkten und Linien aus.
pub fn route_all(layout: &Layout, map: &Map) -> (Vec<Option<Path>>, Vec<Option<Path>>) {
    // Die Oberfläche ordnet in jedem Bild neu an; unveränderte Lage nicht neu führen
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (map.style.shape as u8).hash(&mut h);
    for p in &layout.placed {
        let n = &map.nodes[p.id];
        (p.id, n.parent, p.dir as u8, layout.link(p.id).is_some()).hash(&mut h);
        [p.rect.x, p.rect.y, p.rect.w, p.rect.h].map(f32::to_bits).hash(&mut h);
        n.bend.map(|b| [b[0].0, b[0].1, b[1].0, b[1].1].map(f32::to_bits)).hash(&mut h);
        p.callout.map(|c| [c.x, c.y, c.w, c.h].map(f32::to_bits)).hash(&mut h);
    }
    for a in &map.arrows {
        (a.from, a.to).hash(&mut h);
        a.bend.map(|b| [b[0].0, b[0].1, b[1].0, b[1].1].map(f32::to_bits)).hash(&mut h);
    }
    let key = h.finish();
    type Routes = (Vec<Option<Path>>, Vec<Option<Path>>);
    thread_local!(static CACHE: std::cell::RefCell<Option<(u64, Routes)>> = const { std::cell::RefCell::new(None) });
    if let Some(hit) = CACHE.with(|c| c.borrow().as_ref().filter(|(k, _)| *k == key).map(|(_, v)| v.clone())) {
        return hit;
    }
    let edges = route_uncached(layout, map);
    let arrows = route_arrows(layout, map, &edges);
    let out = (edges, arrows);
    CACHE.with(|c| *c.borrow_mut() = Some((key, out.clone())));
    out
}

/// Höchstens so viele Äste je Anordnung gehen durch die Wegsuche (der Rest nimmt die beste einfache Kurve).
const ENGINE_BUDGET: usize = 60;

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

fn route_uncached(layout: &Layout, map: &Map) -> Vec<Option<Path>> {
    let shape = map.style.shape;
    let mut out: Vec<Option<Path>> = vec![None; layout.placed.len()];
    let mut ends: Vec<Option<(NodeId, P, P, bool)>> = vec![None; layout.placed.len()];
    for (i, p) in layout.placed.iter().enumerate() {
        if !routable(p.dir) || layout.link(p.id).is_some() {
            continue;
        }
        let Some(par) = map.nodes[p.id].parent else { continue };
        let Some(pp) = layout.get(par) else { continue };
        let Some((a, b)) = edge_points(pp, p, shape) else { continue };
        let vertical = matches!(p.dir, Dir::Down | Dir::Up);
        out[i] = Some(vec![match map.nodes[p.id].bend {
            Some(bend) => with_bend(a, b, bend),
            None => default_curve(a, b, vertical),
        }]);
        ends[i] = Some((par, a, b, vertical));
    }
    // Ausweichformen nach Abweichung von der üblichen Form sortiert (kleine Strafe, damit sie nur bei Nutzen gewählt werden)
    let mut cands: Vec<(f32, f32, f32)> = STEPS.iter().flat_map(|&t1| STEPS.iter().map(move |&t2| (((t1 - 0.5f32).abs() + (t2 - 0.5f32).abs()) * 0.6, t1, t2))).filter(|c| c.0 > 0.0).collect();
    cands.sort_by(|x, y| x.0.total_cmp(&y.0));
    let mut obs = Obstacles::new(layout);
    for (i, p) in layout.placed.iter().enumerate() {
        if let (Some(path), Some((par, ..))) = (&out[i], ends[i]) {
            obs.add_curve(par, p.id, &path[0]);
        }
    }
    let mut budget = ENGINE_BUDGET;
    for (i, p) in layout.placed.iter().enumerate() {
        let Some((par, a, b, vertical)) = ends[i] else { continue };
        if map.nodes[p.id].bend.is_some() {
            continue;
        }
        let Some(def) = out[i].as_ref().map(|v| v[0]) else { continue };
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
        let mut chosen = vec![best.1];
        // läuft auch die beste einfache Kurve noch durch einen Punkt: Weg mit der Engine suchen
        if best.0 >= 5.0 && budget > 0 {
            budget -= 1;
            if let Some(path) = engine_branch(layout, map, &obs, par, p, a, b) {
                let cost = path_cost(&obs, &path, par, p.id, map) + 0.5;
                if cost < best.0 {
                    chosen = path;
                }
            }
        }
        out[i] = Some(chosen);
    }
    out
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

/// Wege der Beziehungen: von Hand gebogen als eine Kurve, sonst ein einfacher Bogen, wenn er frei
/// ist, und andernfalls ein Weg der Engine um Punkte und Linien herum.
fn route_arrows(layout: &Layout, map: &Map, edges: &[Option<Path>]) -> Vec<Option<Path>> {
    // alle Astlinien als Hindernisse (Linienstücke)
    let mut obs = Obstacles::new(layout);
    for (i, p) in layout.placed.iter().enumerate() {
        if let (Some(path), Some(par)) = (&edges[i], map.nodes[p.id].parent) {
            for c in path {
                obs.add_curve(par, p.id, c);
            }
        }
    }
    let mut out = Vec::with_capacity(map.arrows.len());
    for (i, a) in map.arrows.iter().enumerate() {
        let (Some(pa), Some(pb)) = (layout.get(a.from), layout.get(a.to)) else {
            out.push(None);
            continue;
        };
        let path = if a.bend.is_some() {
            simple_arrow(layout, map, i).map(|c| vec![c])
        } else {
            let simple = simple_arrow(layout, map, i);
            // Bewertung: Punkte zählen stark, gekreuzte Linien weniger
            let (from, to) = (a.from, a.to);
            let score = |path: &Path| path.iter().map(|c| obs.cost(c, from, to, map)).sum::<f32>();
            let s_cost = simple.map(|c| score(&vec![c])).unwrap_or(f32::INFINITY);
            // der übliche flache Bogen, wenn er frei ist; sonst zählen Berührungen und Schönheit
            let (busy_a, busy_b) = (busy_sides(layout, map, a.from), busy_sides(layout, map, a.to));
            let flat = default_arrow(pa.rect, pb.rect, busy_a, busy_b);
            if s_cost <= 0.0 && simple == Some(flat) {
                simple.map(|c| vec![c])
            } else {
                let span = crate::layout::union(pa.rect, pb.rect);
                let m = 300.0 + 0.6 * span.w.max(span.h);
                let area = Rect { x: span.x - m, y: span.y - m, w: span.w + 2.0 * m, h: span.h + 2.0 * m };
                let (rects, lines) = scene_near(layout, &obs, area, &|sp, sc| sp == from || sc == from || sp == to || sc == to);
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
        };
        if let Some(p) = &path {
            for c in p {
                obs.add_curve(a.from, a.to, c);
            }
        }
        out.push(path);
    }
    out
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
    let cost = |c: &Curve| sample(c, 80).iter().filter(|&&(x, y)| near.iter().any(|r| r.contains(x, y))).count() as f32;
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
            let mut o = Obstacles::new(&l);
            for (i, p) in l.placed.iter().enumerate() {
                if let (Some(path), Some(par)) = (&l.curves[i], m.nodes[p.id].parent) {
                    for c in path {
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
        m.arrows.push(crate::model::Arrow { from: b2, to: a1, label: String::new(), color: None, bend: None });
        m.arrows.push(crate::model::Arrow { from: c1, to: b2, label: String::new(), color: None, bend: None });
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
