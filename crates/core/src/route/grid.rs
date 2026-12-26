//! Raster und Hindernisse für die Linienführung.

use super::*;

/// Raster über Hindernissen (Punkte und Linienstücke), damit die Prüfung auch bei
/// tausenden Punkten schnell bleibt.
/// Innerhalb eines bekannten Bereichs liegen die Zellen dicht in einer Tabelle, jede als Kette
/// von Einträgen in zwei flachen Listen (kein eigener Speicher je Zelle); außerhalb hilft eine
/// Streutabelle. Die Reihenfolge der Einträge einer Zelle spielt für die Prüfungen keine Rolle.
pub(super) struct Grid {
    /// Kehrwert der Zellgröße (Multiplizieren statt Teilen)
    pub(super) inv: f32,
    /// erste Zelle und Größe des dichten Bereichs (in Zellen)
    pub(super) origin: (i32, i32),
    pub(super) cols: i32,
    pub(super) rows: i32,
    /// erster Eintrag je Zelle (`NONE` = leer)
    pub(super) head: Vec<u32>,
    /// je Eintrag: Wert und nächster Eintrag derselben Zelle
    pub(super) entries: Vec<(u32, u32)>,
    /// nur mit [`Grid::insert_grouped`]: je Eintrag der nächste derselben Zelle aus einer anderen Gruppe
    pub(super) skips: Vec<u32>,
    pub(super) cells: HashMap<(i32, i32), Vec<u32>, BuildCellHash>,
}

pub(super) const NONE: u32 = u32::MAX;

/// Einträge einer Zelle.
pub(super) enum CellIter<'a> {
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
pub(super) struct BuildCellHash;

#[derive(Default)]
pub(super) struct CellHash(u64);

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
pub(super) struct FastHash(pub(super) u64);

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
pub(super) fn floor_i32(v: f32) -> i32 {
    let t = v as i32;
    if (t as f32) > v {
        t.saturating_sub(1)
    } else {
        t
    }
}

impl Grid {
    /// Raster mit dichter Tabelle über `area` (Zellen außerhalb in der Streutabelle).
    pub(super) fn new(cell: f32, area: Rect) -> Self {
        let inv = 1.0 / cell;
        let k = |v: f32| floor_i32(v * inv);
        let (x0, y0, x1, y1) = (k(area.x), k(area.y), k(area.right()), k(area.bottom()));
        let (cols, rows) = (x1 as i64 - x0 as i64 + 1, y1 as i64 - y0 as i64 + 1);
        // nur sinnvolle Größen dicht anlegen (NaN, riesige Bereiche: alles in die Streutabelle)
        let dense = area.w.is_finite() && area.h.is_finite() && cols > 0 && rows > 0 && cols * rows <= 1 << 20;
        let (cols, rows) = if dense { (cols as i32, rows as i32) } else { (0, 0) };
        Self { inv, origin: (x0, y0), cols, rows, head: vec![NONE; (cols * rows) as usize], entries: Vec::new(), skips: Vec::new(), cells: HashMap::with_hasher(BuildCellHash) }
    }
    pub(super) fn slot(&self, gx: i32, gy: i32) -> Option<usize> {
        let (dx, dy) = (gx.wrapping_sub(self.origin.0), gy.wrapping_sub(self.origin.1));
        (dx >= 0 && dy >= 0 && dx < self.cols && dy < self.rows).then(|| (dy * self.cols + dx) as usize)
    }
    pub(super) fn cell(&self, gx: i32, gy: i32) -> CellIter<'_> {
        match self.slot(gx, gy) {
            Some(i) => CellIter::Chain(&self.entries, self.head[i]),
            None => CellIter::Slice(self.cells.get(&(gx, gy)).map_or(&[][..], Vec::as_slice).iter()),
        }
    }
    pub(super) fn key(&self, x: f32, y: f32) -> (i32, i32) {
        (floor_i32(x * self.inv), floor_i32(y * self.inv))
    }
    // Auch eine einzige Zeile oder Spalte kann Milliarden Zellen umfassen.
    pub(super) fn bounded((x0, y0): (i32, i32), (x1, y1): (i32, i32)) -> bool {
        (u64::from(x0.abs_diff(x1)) + 1).saturating_mul(u64::from(y0.abs_diff(y1)) + 1) <= 4096
    }
    pub(super) fn insert(&mut self, r: Rect, v: u32) {
        self.put(r, v, None::<fn(u32) -> bool>);
    }
    /// Wie `insert`; `same` sagt, ob ein früherer Eintrag zur selben Gruppe gehört. [`Grid::each_other`]
    /// überspringt eine Gruppe dann als Ganzes: Unter einem Punkt mit Tausenden Unterpunkten laufen
    /// deren Linien alle durch dieselben Zellen.
    pub(super) fn insert_grouped(&mut self, r: Rect, v: u32, same: impl Fn(u32) -> bool) {
        self.put(r, v, Some(same));
    }
    /// Einträge einer Zelle ohne die Gruppe, zu der `skip` gehört.
    pub(super) fn each_other<'a>(&'a self, gx: i32, gy: i32, skip: impl Fn(u32) -> bool + 'a) -> impl Iterator<Item = u32> + 'a {
        let (mut at, mut rest) = match self.cell(gx, gy) {
            CellIter::Chain(_, at) => (at, [].iter()),
            CellIter::Slice(it) => (NONE, it),
        };
        std::iter::from_fn(move || {
            while let Some(&(v, next)) = self.entries.get(at as usize) {
                if skip(v) {
                    at = self.skips[at as usize];
                } else {
                    at = next;
                    return Some(v);
                }
            }
            rest.find(|&&v| !skip(v)).copied()
        })
    }
    fn put(&mut self, r: Rect, v: u32, same: Option<impl Fn(u32) -> bool>) {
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
                        let head = self.head[i];
                        if let Some(same) = &same {
                            let joined = self.entries.get(head as usize).is_some_and(|e| same(e.0));
                            self.skips.push(if joined { self.skips[head as usize] } else { head });
                        }
                        self.entries.push((v, head));
                        self.head[i] = (self.entries.len() - 1) as u32;
                    }
                    None => self.cells.entry((gx, gy)).or_default().push(v),
                }
            }
        }
    }
}

pub(super) fn seg_rect(a: P, b: P) -> Rect {
    Rect { x: a.0.min(b.0), y: a.1.min(b.1), w: (a.0 - b.0).abs(), h: (a.1 - b.1).abs() }
}

pub(super) fn cross(a: P, b: P, c: P, d: P) -> bool {
    let o = |p: P, q: P, r: P| (q.0 - p.0) * (r.1 - p.1) - (q.1 - p.1) * (r.0 - p.0);
    let (d1, d2, d3, d4) = (o(c, d, a), o(c, d, b), o(a, b, c), o(a, b, d));
    ((d1 > 0.0) != (d2 > 0.0)) && ((d3 > 0.0) != (d4 > 0.0)) && d1 != 0.0 && d2 != 0.0 && d3 != 0.0 && d4 != 0.0
}

pub(super) const SAMPLES: usize = 14;

pub(super) const PAD: f32 = 8.0;

/// Zellgröße des Rasters der Linienstücke (Stücke sind kurz, das Raster daher feiner als das der Punkte)
pub(super) const SEG_CELL: f32 = 40.0;

/// Hindernisse für die Linienführung: alle Punkte und alle Linienstücke der Standardkurven.
pub(crate) struct Obstacles {
    pub(super) rects: Vec<(NodeId, Rect)>,
    pub(super) rect_grid: Grid,
    /// (Elternpunkt, Kind, Anfang, Ende) je Linienstück
    pub(super) segs: Vec<(NodeId, NodeId, P, P)>,
    pub(super) seg_grid: Grid,
}

impl Obstacles {
    pub(super) fn new(placed: &[&Placed]) -> Self {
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

    pub(super) fn add_curve(&mut self, parent: NodeId, child: NodeId, c: &Curve) {
        let pts = sample(c, SAMPLES);
        for w in pts.windows(2) {
            let segs = &self.segs;
            self.seg_grid.insert_grouped(seg_rect(w[0], w[1]), segs.len() as u32, |other| segs[other as usize].0 == parent);
            self.segs.push((parent, child, w[0], w[1]));
        }
    }

    /// Kosten einer Kurve: Punkte, die sie durchquert, und Linien, die sie kreuzt.
    pub(super) fn cost(&self, c: &Curve, parent: NodeId, child: NodeId, map: &Map) -> f32 {
        self.cost_below(c, parent, child, map, f32::INFINITY)
    }

    /// Wie `cost`, hört aber auf, sobald `limit` erreicht ist (die Form verliert dann ohnehin).
    pub(super) fn cost_below(&self, c: &Curve, parent: NodeId, child: NodeId, map: &Map, limit: f32) -> f32 {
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
                    for si in self.seg_grid.each_other(gx, gy, |si| self.segs[si as usize].0 == parent) {
                        let (sp, sc, c0, c1) = self.segs[si as usize];
                        // Linien desselben Elternpunkts beginnen gemeinsam und fehlen hier; Kette Eltern–Kind berührt sich am Punkt
                        if sc == child || sc == parent || sp == child || !cross(a, b, c0, c1) || hit_segs.contains(&si) {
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
pub(super) fn near(r: Rect, p: P, d: f32) -> bool {
    let dx = (r.x - p.0).max(p.0 - r.right()).max(0.0);
    let dy = (r.y - p.1).max(p.1 - r.bottom()).max(0.0);
    dx * dx + dy * dy <= d * d
}

pub(super) fn shrink(r: Rect, d: f32) -> Rect {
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
pub(super) fn seg_hits_rect(a: P, b: P, r: Rect) -> bool {
    if r.contains(a.0, a.1) || r.contains(b.0, b.1) {
        return true;
    }
    if a.0.max(b.0) < r.x || a.0.min(b.0) > r.right() || a.1.max(b.1) < r.y || a.1.min(b.1) > r.bottom() {
        return false;
    }
    let (x0, y0, x1, y1) = (r.x, r.y, r.right(), r.bottom());
    cross(a, b, (x0, y0), (x1, y0)) || cross(a, b, (x1, y0), (x1, y1)) || cross(a, b, (x1, y1), (x0, y1)) || cross(a, b, (x0, y1), (x0, y0))
}
