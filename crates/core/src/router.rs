//! Eigene Routing-Engine für Verbindungslinien.
//!
//! Ablauf je Linie:
//! 1. **Kostenfeld**: ein Raster über dem Bereich der Linie. Punkte (mit Abstandsrand) sind gesperrt,
//!    ihr Umfeld kostet etwas mehr (Abstand halten), vorhandene Linien kosten deutlich mehr
//!    (nicht kreuzen, schon gar nicht entlangfahren).
//! 2. **Wegsuche**: A* über acht Richtungen von allen freien Zellen am Rand des Anfangs zu einer
//!    Zelle am Ziel; Richtungswechsel kosten einen Aufschlag, damit Wege ruhig verlaufen.
//! 3. **Abkürzen**: Zwischenpunkte fallen weg, solange die direkte Strecke frei bleibt und nicht
//!    mehr Linien quert als der gefundene Weg (Sichtlinie wie bei „any-angle“-Suche).
//! 4. **Glätten**: Catmull-Rom-Spline durch die übrigen Punkte, als kubische Kurven.
//!    Läuft die weiche Form doch durch einen Punkt, wird sie straffer, zuletzt eckig mit Rundung.
//!
//! Keine Oberfläche, keine Abhängigkeiten – nur Geometrie.

use crate::layout::Rect;
use crate::route::{Curve, P};
use std::cmp::Ordering;
use std::collections::BinaryHeap;

/// Mehrteilige Linie aus kubischen Kurven.
pub type Path = Vec<Curve>;

/// Abstand der Linie zu Punkten (Weltkoordinaten).
const CLEAR: f32 = 7.0;
/// Größte Rastergröße je Achse; größere Bereiche bekommen gröbere Zellen.
const MAX_CELLS: usize = 160;
const BLOCKED: f32 = f32::INFINITY;

/// Hindernisse und vorhandene Linien für eine Suche.
pub struct Scene<'a> {
    pub rects: &'a [Rect],
    /// Linienstücke, die nicht gekreuzt werden sollen
    pub lines: &'a [(P, P)],
}

// Runden ohne Bibliotheksaufruf (das Kostenfeld rundet sehr oft); gleiche Werte wie `f32::round`,
// `floor` und `ceil`, große Zahlen und NaN gehen an die Bibliothek.
const EXACT: f32 = 8_388_608.0;

fn small(x: f32) -> bool {
    x.abs() < EXACT
}

fn round(x: f32) -> f32 {
    if !small(x) {
        return x.round();
    }
    let t = x as i32 as f32;
    let d = x - t;
    if d >= 0.5 {
        t + 1.0
    } else if d <= -0.5 {
        t - 1.0
    } else {
        t
    }
}

fn floor(x: f32) -> f32 {
    if !small(x) {
        return x.floor();
    }
    let t = x as i32 as f32;
    if t > x {
        t - 1.0
    } else {
        t
    }
}

fn ceil(x: f32) -> f32 {
    if !small(x) {
        return x.ceil();
    }
    let t = x as i32 as f32;
    if t < x {
        t + 1.0
    } else {
        t
    }
}

struct Field {
    x0: f32,
    y0: f32,
    cell: f32,
    w: usize,
    h: usize,
    /// Zusatzkosten je Zelle (0 = frei, ∞ = gesperrt)
    cost: Vec<f32>,
    /// Zelle liegt auf einer vorhandenen Linie
    line: Vec<bool>,
    /// die Linienstücke selbst (für genaue Kreuzungsprüfung beim Abkürzen)
    segs: Vec<(P, P)>,
}

impl Field {
    fn new(area: Rect, scene: &Scene, cell_min: f32) -> Self {
        let cell = cell_min.max(area.w / MAX_CELLS as f32).max(area.h / MAX_CELLS as f32);
        let w = (area.w / cell).ceil().max(1.0) as usize + 1;
        let h = (area.h / cell).ceil().max(1.0) as usize + 1;
        let mut f = Field { x0: area.x, y0: area.y, cell, w, h, cost: vec![0.0; w * h], line: vec![false; w * h], segs: Vec::new() };
        for r in scene.rects {
            // gesperrt: Punkt mit Abstandsrand; teurer: ein weiterer Ring drumherum
            f.paint(grow(*r, CLEAR + cell * 0.5), BLOCKED);
            f.paint(grow(*r, CLEAR + cell * 2.5), 1.2);
        }
        for &(a, b) in scene.lines {
            f.paint_line(a, b);
            if a.0.max(b.0) >= area.x && a.0.min(b.0) <= area.right() && a.1.max(b.1) >= area.y && a.1.min(b.1) <= area.bottom() {
                f.segs.push((a, b));
            }
        }
        f
    }

    fn idx(&self, x: usize, y: usize) -> usize {
        y * self.w + x
    }

    fn cell_of(&self, p: P) -> Option<(usize, usize)> {
        let x = round((p.0 - self.x0) / self.cell);
        let y = round((p.1 - self.y0) / self.cell);
        (x >= 0.0 && y >= 0.0 && (x as usize) < self.w && (y as usize) < self.h).then_some((x as usize, y as usize))
    }

    fn center(&self, x: usize, y: usize) -> P {
        (self.x0 + x as f32 * self.cell, self.y0 + y as f32 * self.cell)
    }

    /// Zellen von `lo` bis `hi` auf einer Achse; leer, wenn `.1 < .0`.
    fn range(&self, lo: f32, hi: f32, o: f32, n: usize) -> (usize, usize) {
        let a = ceil((lo - o) / self.cell).max(0.0);
        let b = floor((hi - o) / self.cell);
        if b < 0.0 || a >= n as f32 || b < a {
            return (1, 0);
        }
        (a as usize, (b as usize).min(n - 1))
    }

    fn paint(&mut self, r: Rect, v: f32) {
        let (x0, x1) = self.range(r.x, r.right(), self.x0, self.w);
        let (y0, y1) = self.range(r.y, r.bottom(), self.y0, self.h);
        if x1 < x0 || y1 < y0 {
            return;
        }
        for y in y0..=y1 {
            for x in x0..=x1 {
                let i = self.idx(x, y);
                if v.is_infinite() {
                    self.cost[i] = BLOCKED;
                } else if self.cost[i].is_finite() {
                    self.cost[i] = self.cost[i].max(v);
                }
            }
        }
    }

    fn paint_line(&mut self, a: P, b: P) {
        // ganz außerhalb des Felds (mehr als eine Zelle Abstand): keine Probe kann eine Zelle treffen
        let (lo_x, hi_x) = (self.x0 - self.cell, self.x0 + self.w as f32 * self.cell);
        let (lo_y, hi_y) = (self.y0 - self.cell, self.y0 + self.h as f32 * self.cell);
        if a.0.max(b.0) < lo_x || a.0.min(b.0) > hi_x || a.1.max(b.1) < lo_y || a.1.min(b.1) > hi_y {
            return;
        }
        let len = ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt();
        let n = ceil(len / (self.cell * 0.5)).max(1.0) as usize;
        for k in 0..=n {
            let t = k as f32 / n as f32;
            if let Some((x, y)) = self.cell_of((a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)) {
                let i = self.idx(x, y);
                self.line[i] = true;
            }
        }
    }

    fn free(&self, x: usize, y: usize) -> bool {
        self.cost[self.idx(x, y)].is_finite()
    }

    /// Kosten einer Zelle für die Suche
    fn step_cost(&self, i: usize) -> f32 {
        self.cost[i] + if self.line[i] { 8.0 } else { 0.0 }
    }

    /// Sperren und Linien entlang einer Strecke: (gesperrt?, Zahl der gekreuzten Linien)
    fn along(&self, a: P, b: P) -> (bool, usize) {
        let len = ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt();
        let n = ceil(len / (self.cell * 0.4)).max(1.0) as usize;
        for k in 0..=n {
            let t = k as f32 / n as f32;
            let Some((x, y)) = self.cell_of((a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)) else { return (true, 0) };
            if !self.free(x, y) {
                return (true, 0);
            }
        }
        (false, self.segs.iter().filter(|&&(c, d)| crate::route::seg_cross(a, b, c, d)).count())
    }
}

fn grow(r: Rect, d: f32) -> Rect {
    Rect { x: r.x - d, y: r.y - d, w: r.w + 2.0 * d, h: r.h + 2.0 * d }
}

fn union(a: Rect, b: Rect) -> Rect {
    let x = a.x.min(b.x);
    let y = a.y.min(b.y);
    Rect { x, y, w: a.right().max(b.right()) - x, h: a.bottom().max(b.bottom()) - y }
}

#[derive(PartialEq)]
/// Eintrag der Warteschlange: geschätzte Gesamtkosten, Zustand, Kosten bis hierher beim Eintragen.
struct Open(f32, u32, f32);
impl Eq for Open {}
impl PartialOrd for Open {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}
impl Ord for Open {
    fn cmp(&self, o: &Self) -> Ordering {
        o.0.total_cmp(&self.0).then(o.1.cmp(&self.1))
    }
}

const DIRS: [(i32, i32); 8] = [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)];

/// A* über das Raster. Zustand = Zelle × letzte Richtung, damit Knicke etwas kosten.
fn search(f: &Field, starts: &[(usize, usize, Option<usize>)], goal: &dyn Fn(usize, usize, usize) -> bool, targets: &[P], effort: usize) -> Option<Vec<(usize, usize)>> {
    let n = f.w * f.h * 9;
    let mut g = vec![f32::INFINITY; n];
    let mut prev = vec![u32::MAX; n];
    let mut heap = BinaryHeap::new();
    let state = |x: usize, y: usize, d: usize| (y * f.w + x) * 9 + d;
    // Schätzung je Zelle nur einmal rechnen (jede Zelle wird aus bis zu acht Richtungen erreicht)
    let mut h_memo = vec![f32::NAN; f.w * f.h];
    let mut h = |x: usize, y: usize| {
        let m = &mut h_memo[y * f.w + x];
        if m.is_nan() {
            let c = f.center(x, y);
            // Abstand zum nächsten erlaubten Ziel (bei Beziehungen: die freien Seiten)
            *m = targets.iter().map(|t| ((c.0 - t.0).powi(2) + (c.1 - t.1).powi(2)).sqrt()).fold(f32::INFINITY, f32::min) / f.cell;
        }
        *m
    };
    for &(x, y, d) in starts {
        if !f.free(x, y) {
            continue;
        }
        let s = state(x, y, d.unwrap_or(8));
        g[s] = 0.0;
        heap.push(Open(h(x, y), s as u32, 0.0));
    }
    let mut budget = f.w * f.h * effort;
    while let Some(Open(_, s, gs)) = heap.pop() {
        let s = s as usize;
        let cell = s / 9;
        let d = s % 9;
        let (x, y) = (cell % f.w, cell / f.w);
        if goal(x, y, d) {
            let mut out = vec![(x, y)];
            let mut cur = s;
            while prev[cur] != u32::MAX {
                cur = prev[cur] as usize;
                out.push(((cur / 9) % f.w, (cur / 9) / f.w));
            }
            out.reverse();
            out.dedup();
            return Some(out);
        }
        budget = budget.checked_sub(1)?;
        // veralteter Eintrag (der Zustand wurde seitdem billiger erreicht und schon von dort
        // aus erweitert): erneutes Erweitern änderte nichts
        if gs > g[s] {
            continue;
        }
        for (k, &(dx, dy)) in DIRS.iter().enumerate() {
            let (nx, ny) = (x as i32 + dx, y as i32 + dy);
            if nx < 0 || ny < 0 || nx as usize >= f.w || ny as usize >= f.h {
                continue;
            }
            let (nx, ny) = (nx as usize, ny as usize);
            if !f.free(nx, ny) || (dx != 0 && dy != 0 && (!f.free(nx, y) || !f.free(x, ny))) {
                continue;
            }
            let len = if dx != 0 && dy != 0 { std::f32::consts::SQRT_2 } else { 1.0 };
            let turn = if d == 8 || d == k {
                0.0
            } else {
                let (px, py) = DIRS[d];
                // spitze Wendungen kosten viel mehr als sanfte: ruhige, weite Bögen
                match px * dx + py * dy {
                    d if d > 0 => 0.3,
                    0 => 1.5,
                    _ => 6.0,
                }
            };
            let ni = f.idx(nx, ny);
            let ng = g[s] + len * (1.0 + f.step_cost(ni)) + turn;
            let ns = state(nx, ny, k);
            if ng < g[ns] {
                g[ns] = ng;
                prev[ns] = s as u32;
                heap.push(Open(ng + h(nx, ny), ns as u32, ng));
            }
        }
    }
    None
}

/// Streicht Zwischenpunkte, solange die direkte Strecke frei bleibt und nicht mehr Linien quert.
fn shortcut(f: &Field, pts: &[P]) -> Vec<P> {
    if pts.len() <= 2 {
        return pts.to_vec();
    }
    // Linienzellen entlang des gefundenen Wegs bis zu jedem Punkt
    let mut acc = vec![0usize; pts.len()];
    for i in 1..pts.len() {
        acc[i] = acc[i - 1] + f.along(pts[i - 1], pts[i]).1;
    }
    let mut out = vec![pts[0]];
    let mut i = 0;
    while i < pts.len() - 1 {
        let mut j = pts.len() - 1;
        while j > i + 1 {
            let (blocked, lines) = f.along(pts[i], pts[j]);
            if !blocked && lines <= acc[j] - acc[i] {
                break;
            }
            j -= 1;
        }
        out.push(pts[j]);
        i = j;
    }
    out
}

fn sub(a: P, b: P) -> P {
    (a.0 - b.0, a.1 - b.1)
}
fn add(a: P, b: P) -> P {
    (a.0 + b.0, a.1 + b.1)
}
fn mul(a: P, k: f32) -> P {
    (a.0 * k, a.1 * k)
}
fn len(a: P) -> f32 {
    (a.0 * a.0 + a.1 * a.1).sqrt()
}
fn unit(a: P) -> P {
    let l = len(a);
    if l < 1e-4 { (0.0, 0.0) } else { mul(a, 1.0 / l) }
}

/// Weiche Kurve durch alle Punkte. `tension` 1 = Catmull-Rom, kleiner = straffer.
/// `d0`/`d1`: feste Richtung am Anfang bzw. Ende (Einheitsvektor), sonst frei.
pub fn smooth(pts: &[P], d0: Option<P>, d1: Option<P>, tension: f32, force_inner: bool) -> Path {
    let n = pts.len();
    if n < 2 {
        return Vec::new();
    }
    let tangent = |i: usize| -> P {
        if i == 0 {
            if let Some(d) = d0 {
                return mul(d, len(sub(pts[1], pts[0])));
            }
            return sub(pts[1], pts[0]);
        }
        if i == n - 1 {
            if let Some(d) = d1 {
                return mul(d, len(sub(pts[n - 1], pts[n - 2])));
            }
            return sub(pts[n - 1], pts[n - 2]);
        }
        // Richtung aus den Nachbarn, Länge nach der kürzeren Seite: keine Überschwinger an engen Stellen.
        // Gleich nach dem Anfang bzw. vor dem Ende gilt die feste Richtung.
        let d = match (i, d0.filter(|_| force_inner), d1.filter(|_| force_inner)) {
            (1, Some(d), _) => d,
            (k, _, Some(d)) if k == n - 2 => d,
            _ => unit(sub(pts[i + 1], pts[i - 1])),
        };
        let l = len(sub(pts[i], pts[i - 1])).min(len(sub(pts[i + 1], pts[i])));
        mul(d, l * 2.0)
    };
    (0..n - 1)
        .map(|i| {
            let (a, b) = (pts[i], pts[i + 1]);
            let seg = len(sub(b, a));
            let ta = tangent(i);
            let tb = tangent(i + 1);
            // Tangentenlänge auf das Teilstück begrenzen
            let k = tension / 3.0;
            let ta = mul(unit(ta), (len(ta) * k).min(seg * 0.75));
            let tb = mul(unit(tb), (len(tb) * k).min(seg * 0.75));
            [a, add(a, ta), sub(b, tb), b]
        })
        .collect()
}

/// Wo die Suche endet: an einer festen Stelle oder irgendwo rund um ein Rechteck.
enum Goal {
    /// irgendwo auf der Strecke (nah, fern) – Anlauf vor einem festen Ende
    Ray(P, P),
    /// irgendwo rund um das Rechteck, nur nicht vor den belegten Seiten
    Around(Rect, [bool; 4]),
}

/// Abstand von `p` zur Strecke a–b und der nächste Punkt darauf.
fn seg_near(p: P, a: P, b: P) -> (f32, P) {
    let ab = sub(b, a);
    let l2 = (ab.0 * ab.0 + ab.1 * ab.1).max(1e-6);
    let t = (((p.0 - a.0) * ab.0 + (p.1 - a.1) * ab.1) / l2).clamp(0.0, 1.0);
    let q = add(a, mul(ab, t));
    (len(sub(p, q)), q)
}

/// Sucht einen Weg und gibt die abgekürzten Wegmarken zurück (erste = Startstelle).
fn find_points(scene: &Scene, area: Rect, start: &[P], d0: Option<P>, d1: Option<P>, goal: Goal) -> Option<Vec<P>> {
    let mut f = Field::new(area, scene, 10.0);
    let open = |f: &mut Field, p: P| {
        if let Some((x, y)) = f.cell_of(p) {
            let i = f.idx(x, y);
            f.cost[i] = 0.0;
        }
    };
    let starts: Vec<(usize, usize, Option<usize>)> = start
        .iter()
        .filter_map(|&p| {
            let (x, y) = f.cell_of(p)?;
            // Startzellen innerhalb fremder Punkte bleiben gesperrt; feste Starts werden geöffnet
            if start.len() == 1 {
                let i = f.idx(x, y);
                f.cost[i] = 0.0;
            }
            let d = d0.and_then(|d| DIRS.iter().position(|&(dx, dy)| (dx as f32 - d.0.round()).abs() < 0.5 && (dy as f32 - d.1.round()).abs() < 0.5));
            Some((x, y, d))
        })
        .collect();
    let (target, around, ray) = match goal {
        Goal::Ray(near, far) => {
            // Trichter: rund um das Ende gesperrt außer auf der Anlaufgeraden – so bleibt Platz
            // für einen Bogen, statt im letzten Moment abzuknicken
            const FUNNEL: f32 = 34.0;
            let dir = unit(sub(far, near));
            let (cell, w, h) = (f.cell, f.w, f.h);
            for y in 0..h {
                for x in 0..w {
                    let c = f.center(x, y);
                    if len(sub(c, near)) < FUNNEL && seg_near(c, near, far).0 > cell * 0.6 {
                        let i = f.idx(x, y);
                        f.cost[i] = BLOCKED;
                    }
                }
            }
            let start_on = add(near, mul(dir, FUNNEL));
            open(&mut f, start_on);
            (start_on, None, Some((start_on, far)))
        }
        Goal::Around(r, b) => (r.center(), Some((r, grow(r, CLEAR + f.cell * 1.6), b)), None),
    };
    let gc = f.cell_of(target);
    let (cell, fx0, fy0) = (f.cell, f.x0, f.y0);
    // Ankunft am festen Ziel nur aus der passenden Richtung (gerade oder schräg), sonst Haken am Ende
    let arrive = d1.map(|d| (d.0.round() as i32, d.1.round() as i32));
    let goal_fn = |x: usize, y: usize, dir: usize| -> bool {
        match around {
            Some((to, r, busy)) => {
                let p = (fx0 + x as f32 * cell, fy0 + y as f32 * cell);
                if !r.contains(p.0, p.1) || busy[side_index(to, p)] {
                    return false;
                }
                // Ankunft zur Seite hin (nicht an ihr entlang) und freier Anlauf vor der Spitze
                let q = mid_port(to, attach(to, p, 4.0), 4.0, busy);
                let n = side_normal(to, q);
                let toward = dir == 8 || {
                    let d = DIRS[dir];
                    -(d.0 as f32 * n.0 + d.1 as f32 * n.1) > 0.0
                };
                toward && (1..=8).all(|k| {
                    let t = add(q, mul(n, 3.5 * k as f32));
                    !scene.rects.iter().any(|o| !same(*o, to) && o.contains(t.0, t.1))
                })
            }
            None => {
                let on = match ray {
                    Some((n, fa)) => seg_near((fx0 + x as f32 * cell, fy0 + y as f32 * cell), n, fa).0 <= cell * 0.55,
                    None => gc == Some((x, y)),
                };
                on && arrive.is_none_or(|a| dir == 8 || DIRS[dir] == a)
            }
        }
    };
    let targets: Vec<P> = match around {
        Some((to, r, busy)) => {
            let c = to.center();
            let mids = [(r.x, c.1), (r.right(), c.1), (c.0, r.y), (c.0, r.bottom())];
            let free: Vec<P> = (0..4).filter(|&k| !busy[k]).map(|k| mids[k]).collect();
            if free.is_empty() { vec![target] } else { free }
        }
        None => vec![target],
    };
    // Beziehungen dürfen länger suchen: der Weg zu einer freien Seite führt oft weit herum
    let effort = if around.is_some() { 10 } else { 3 };
    let cells = search(&f, &starts, &goal_fn, &targets, effort)?;
    let mut pts: Vec<P> = cells.iter().map(|&(x, y)| f.center(x, y)).collect();
    // Startzelle auf die genaue Startstelle setzen
    if let Some(first) = pts.first_mut() {
        let c = *first;
        if let Some(&p) = start.iter().min_by(|a, b| len(sub(**a, c)).total_cmp(&len(sub(**b, c)))) {
            *first = p;
        }
    }
    if let (Some((n, fa)), Some(last)) = (ray, pts.last_mut()) {
        *last = seg_near(*last, n, fa).1;
    }
    // feste Ankunftsrichtung: die Zelle davor bleibt, damit der Weg gerade ankommt
    if d1.is_some() && pts.len() > 2 {
        let last = pts.pop()?;
        let approach = pts.pop()?;
        pts.push(approach);
        let mut out = shortcut(&f, &pts);
        // die Zelle davor nur behalten, wenn der Weg sonst von der falschen Seite käme
        let prev = out.len().checked_sub(2).map(|i| out[i]);
        if let (Some(p), Some(d)) = (prev, d1) {
            let v = sub(last, p);
            if v.0 * d.0 + v.1 * d.1 > 0.3 * len(v) {
                out.pop();
            }
        }
        out.push(last);
        return Some(out);
    }
    Some(shortcut(&f, &pts))
}


/// Länge des geraden Endstücks vor einer Pfeilspitze.
const ARROW_LEAD: f32 = 26.0;

/// Glättet die Wegmarken (Catmull-Rom). Berührt ein Teilstück einen Punkt, werden nur dessen
/// Ziehpunkte zu den Enden hin gestrafft (Richtung bleibt, die Linie bleibt also glatt) – so wie
/// Spline-Anpassung zwischen Hindernissen in Diagramm-Werkzeugen arbeitet.
fn finish(all: &[P], d0: Option<P>, d1: Option<P>, rects: &[Rect], lines: &[(P, P)], force_inner: bool) -> Path {
    let grown: Vec<Rect> = rects.iter().map(|r| grow(*r, 2.0)).collect();
    let hit = |c: &Curve| {
        let pts = crate::route::sample(c, 20);
        let bb = bounds_of(&pts);
        // nur Punkte, die die Kurve überhaupt erreichen kann
        grown.iter().filter(|r| r.x <= bb.right() && r.right() >= bb.x && r.y <= bb.bottom() && r.bottom() >= bb.y).any(|r| pts.iter().any(|&(x, y)| r.contains(x, y)))
    };
    // Kreuzungen mit vorhandenen Linien – die Kurve darf keine neuen erzeugen
    let index = LineIndex::new(lines);
    let crossings = |pts: &[P]| index.crossings(pts);
    // Kreuzungen des gefundenen Wegs: für alle Bögen einer Anpassung dieselben, nur einmal zählen
    let poly_memo: std::cell::Cell<(usize, usize, usize)> = std::cell::Cell::new((0, 0, 0));
    let poly_crossings = |poly: &[P]| {
        let key = (poly.as_ptr() as usize, poly.len());
        let (p, l, n) = poly_memo.get();
        if (p, l) == key && l > 0 {
            return n;
        }
        let n = crossings(poly);
        poly_memo.set((key.0, key.1, n));
        n
    };
    // 1. Wahl: wenige weite Bögen, die nur so oft geteilt werden, wie die Hindernisse es verlangen
    let n = all.len();
    if n >= 2 {
        // Anlaufpunkte der Äste nur für die Suche – die Richtungen tragen sie schon
        // (bei Beziehungen sind es die Ring-Stellen rund um Anfang und Ziel)
        let core: Vec<P> = if n >= 4 { [&all[..1], &all[2..n - 2], &all[n - 1..]].concat() } else { all.to_vec() };
        // Kurve bleibt in einem Schlauch um den gefundenen Weg: keine weit ausholenden Bögen
        let near_poly = |c: &Curve, poly: &[P]| {
            let chord = len(sub(poly[poly.len() - 1], poly[0]));
            let tube = (24.0 + chord * 0.12).min(70.0);
            crate::route::sample(c, 20).iter().all(|&q| poly.windows(2).map(|w| seg_dist(q, w[0], w[1])).fold(f32::INFINITY, f32::min) <= tube)
        };
        let ok = |c: &Curve, poly: &[P]| !hit(c) && near_poly(c, poly) && crossings(&crate::route::sample(c, 20)) <= poly_crossings(poly);
        let allowed_total = crossings(all);
        let mut best: Option<(f32, Path)> = None;
        for pts in [&core[..], all] {
            let m = pts.len();
            if m < 2 {
                continue;
            }
            let own0 = unit(sub(pts[1], pts[0]));
            let own1 = unit(sub(pts[m - 1], pts[m - 2]));
            // Richtung an den Enden fest: senkrecht aus der Seite heraus und senkrecht hinein
            let t0s: Vec<P> = vec![d0.unwrap_or(own0)];
            let t1s: Vec<P> = vec![d1.unwrap_or(own1)];
            for &t0 in &t0s {
                for &t1 in &t1s {
                    // Beziehungen: gerades Endstück vor der Pfeilspitze, in das der Bogen ruhig einläuft
                    let b = pts[m - 1];
                    let lead = if force_inner {
                        None
                    } else {
                        [ARROW_LEAD, ARROW_LEAD * 0.6].into_iter().find_map(|l| {
                            let e = sub(b, mul(t1, l));
                            let straight = [e, sub(b, mul(t1, l * 2.0 / 3.0)), sub(b, mul(t1, l / 3.0)), b];
                            (!hit(&straight) && len(sub(e, pts[0])) > l * 1.5).then_some((e, straight))
                        })
                    };
                    let mut body = pts.to_vec();
                    if let Some((e, _)) = lead {
                        body[m - 1] = e;
                    }
                    // neuer Weg: gemerkte Kreuzungszahl gilt nicht mehr (Speicher kann wiederverwendet sein)
                    poly_memo.set((0, 0, 0));
                    if let Some(mut p) = fit(&body, 0, m - 1, t0, t1, &ok, 0) {
                        if let Some((_, straight)) = lead {
                            p.push(straight);
                        }
                        // insgesamt nicht mehr Kreuzungen als der gefundene Weg
                        let sampled: Vec<P> = p.iter().flat_map(|c| crate::route::sample(c, 20)).collect();
                        if crossings(&sampled) > allowed_total {
                            continue;
                        }
                        // knapp an Linienenden vorbeischrammen wirkt wie eine Berührung
                        let graze = lines.iter().flat_map(|&(c, d)| [c, d]).filter(|&q| sampled.windows(2).any(|w| seg_dist(q, w[0], w[1]) < 8.0)).count();
                        let score = ugliness(&p) + graze as f32 * 20.0;
                        if best.as_ref().is_none_or(|(b, _)| score < *b) {
                            best = Some((score, p));
                        }
                    }
                }
            }
        }
        if let Some((_, p)) = best {
            return p;
        }
    }
    // Rückfall: Catmull-Rom durch alle Wegmarken, berührende Teilstücke gestrafft
    let mut path = smooth(all, d0, d1, 1.0, force_inner);
    for c in path.iter_mut() {
        let base = *c;
        let allowed = crossings(&[base[0], base[3]]);
        let bad = |c: &Curve| hit(c) || crossings(&crate::route::sample(c, 16)) > allowed;
        for k in [0.6, 0.3, 0.12, 0.0] {
            if !bad(c) {
                break;
            }
            *c = [base[0], add(base[0], mul(sub(base[1], base[0]), k)), add(base[3], mul(sub(base[2], base[3]), k)), base[3]];
        }
    }
    path
}

/// Umgebendes Rechteck einiger Punkte.
fn bounds_of(pts: &[P]) -> Rect {
    let (mut x0, mut y0, mut x1, mut y1) = (f32::INFINITY, f32::INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY);
    for &(x, y) in pts {
        x0 = x0.min(x);
        y0 = y0.min(y);
        x1 = x1.max(x);
        y1 = y1.max(y);
    }
    Rect { x: x0, y: y0, w: x1 - x0, h: y1 - y0 }
}

/// Raster über den vorhandenen Linienstücken: zählt Kreuzungen, ohne jedes Stück jedes Mal zu prüfen.
/// Gleiches Ergebnis wie der Vergleich mit allen Stücken (jedes Stück zählt je Strecke höchstens einmal).
struct LineIndex<'a> {
    lines: &'a [(P, P)],
    x0: f32,
    y0: f32,
    inv: f32,
    cols: usize,
    rows: usize,
    cells: Vec<Vec<u32>>,
    /// zuletzt gezählte Strecke je Linienstück (gegen doppeltes Zählen über mehrere Zellen)
    seen: std::cell::RefCell<(u32, Vec<u32>)>,
}

impl<'a> LineIndex<'a> {
    const CELLS: usize = 64;

    fn new(lines: &'a [(P, P)]) -> Self {
        let bb = bounds_of(&lines.iter().flat_map(|&(a, b)| [a, b]).collect::<Vec<P>>());
        let size = (bb.w.max(bb.h) / Self::CELLS as f32).max(8.0);
        let ok = lines.len() >= 32 && bb.w.is_finite() && bb.h.is_finite();
        let (cols, rows) = if ok { ((bb.w / size) as usize + 1, (bb.h / size) as usize + 1) } else { (0, 0) };
        let mut index = Self { lines, x0: bb.x, y0: bb.y, inv: 1.0 / size, cols, rows, cells: vec![Vec::new(); cols * rows], seen: Default::default() };
        if ok {
            for (k, &(a, b)) in lines.iter().enumerate() {
                if let Some((c0, c1, r0, r1)) = index.span(a, b) {
                    for r in r0..=r1 {
                        for c in c0..=c1 {
                            index.cells[r * cols + c].push(k as u32);
                        }
                    }
                }
            }
            index.seen.borrow_mut().1 = vec![0; lines.len()];
        }
        index
    }

    /// Zellbereich (Spalten, Zeilen) der Strecke a–b, auf das Raster beschnitten.
    fn span(&self, a: P, b: P) -> Option<(usize, usize, usize, usize)> {
        let key = |v: f32, o: f32| floor((v - o) * self.inv);
        let (c0, c1) = (key(a.0.min(b.0), self.x0), key(a.0.max(b.0), self.x0));
        let (r0, r1) = (key(a.1.min(b.1), self.y0), key(a.1.max(b.1), self.y0));
        let (cols, rows) = (self.cols as f32, self.rows as f32);
        if !(c1 >= 0.0 && r1 >= 0.0 && c0 < cols && r0 < rows) {
            return None;
        }
        let clamp = |v: f32, n: f32| v.clamp(0.0, n - 1.0) as usize;
        Some((clamp(c0, cols), clamp(c1, cols), clamp(r0, rows), clamp(r1, rows)))
    }

    /// Zahl der Kreuzungen der Streckenzüge durch `pts` mit allen Linienstücken.
    fn crossings(&self, pts: &[P]) -> usize {
        if self.cells.is_empty() {
            return pts.windows(2).map(|w| self.lines.iter().filter(|&&(c, d)| crate::route::seg_cross(w[0], w[1], c, d)).count()).sum();
        }
        let mut seen = self.seen.borrow_mut();
        let (stamp, marks) = &mut *seen;
        let mut n = 0;
        for w in pts.windows(2) {
            let Some((c0, c1, r0, r1)) = self.span(w[0], w[1]) else { continue };
            *stamp = stamp.wrapping_add(1);
            if *stamp == 0 {
                marks.iter_mut().for_each(|m| *m = 0);
                *stamp = 1;
            }
            for r in r0..=r1 {
                for c in c0..=c1 {
                    for &k in &self.cells[r * self.cols + c] {
                        let m = &mut marks[k as usize];
                        if *m == *stamp {
                            continue;
                        }
                        *m = *stamp;
                        let (p, q) = self.lines[k as usize];
                        if crate::route::seg_cross(w[0], w[1], p, q) {
                            n += 1;
                        }
                    }
                }
            }
        }
        n
    }
}

/// Kurvenanpassung zwischen den Wegmarken `i` und `j` mit festen Richtungen an beiden Enden:
/// erst ein einziger Bogen; passt er nicht, wird an der Wegmarke geteilt, die am weitesten von der
/// Sehne abliegt, mit glattem Übergang (gleiche Richtung auf beiden Seiten).
fn fit(pts: &[P], i: usize, j: usize, ti: P, tj: P, ok: &dyn Fn(&Curve, &[P]) -> bool, depth: usize) -> Option<Path> {
    let (a, b) = (pts[i], pts[j]);
    let l = len(sub(b, a));
    let poly = &pts[i..=j];
    // alle Bogenweiten (auch ungleich an beiden Enden) prüfen, den ruhigsten freien Bogen nehmen
    const LAMS: [f32; 6] = [0.18, 0.25, 0.33, 0.42, 0.52, 0.65];
    let best = LAMS
        .iter()
        .flat_map(|&p| LAMS.iter().map(move |&q| (p, q)))
        .map(|(p, q)| [a, add(a, mul(ti, l * p)), sub(b, mul(tj, l * q)), b])
        .filter(|c| ok(c, poly))
        .map(|c| (ugliness(&vec![c]), c))
        .min_by(|x, y| x.0.total_cmp(&y.0));
    if let Some((_, c)) = best {
        return Some(vec![c]);
    }
    if j <= i + 1 || depth > 8 {
        return None;
    }
    // Teilungspunkt: am weitesten von der Sehne entfernt
    let k = (i + 1..j).max_by(|&x, &y| seg_dist(pts[x], a, b).total_cmp(&seg_dist(pts[y], a, b)))?;
    let tk = unit(sub(pts[k + 1], pts[k - 1]));
    let mut left = fit(pts, i, k, ti, tk, ok, depth + 1)?;
    let right = fit(pts, k, j, tk, tj, ok, depth + 1)?;
    left.extend(right);
    Some(left)
}

/// Wie unruhig eine Linie wirkt: Summe der Richtungsänderungen (scharfe Knicke zählen
/// überproportional), dazu etwas Länge und je Teilstück ein Aufschlag.
pub(crate) fn ugliness(p: &Path) -> f32 {
    let pts: Vec<P> = p.iter().enumerate().flat_map(|(k, c)| crate::route::sample(c, 16).into_iter().skip(usize::from(k > 0))).collect();
    let mut turn = 0.0;
    let mut length = 0.0;
    for w in pts.windows(3) {
        let (u, v) = (sub(w[1], w[0]), sub(w[2], w[1]));
        let (lu, lv) = (len(u), len(v));
        length += lu;
        if lu < 1e-3 || lv < 1e-3 {
            continue;
        }
        let cos = ((u.0 * v.0 + u.1 * v.1) / (lu * lv)).clamp(-1.0, 1.0);
        let a = cos.acos();
        // Krümmung je Länge: enge Bögen auf kurzer Strecke sind Haken
        turn += a * a / (lu.min(lv) / 10.0).max(0.2);
    }
    turn * 20.0 + length * 0.12 + p.len() as f32 * 2.0
}

fn seg_dist(p: P, a: P, b: P) -> f32 {
    seg_near(p, a, b).0
}

/// Seite von `r`, an der `p` liegt: 0 links, 1 rechts, 2 oben, 3 unten.
fn side_index(r: Rect, p: P) -> usize {
    let c = r.center();
    // außerhalb: Seite nach der Lage zur Mitte; innen: nächster Rand
    let (dx, dy) = ((p.0 - c.0) / r.w.max(1.0), (p.1 - c.1) / r.h.max(1.0));
    if !r.contains(p.0, p.1) {
        return if dx.abs() >= dy.abs() { if dx < 0.0 { 0 } else { 1 } } else if dy < 0.0 { 2 } else { 3 };
    }
    let d = [(p.0 - r.x).abs(), (r.right() - p.0).abs(), (p.1 - r.y).abs(), (r.bottom() - p.1).abs()];
    (0..4).min_by(|&a, &b| d[a].total_cmp(&d[b])).unwrap_or(0)
}

const NORMALS: [P; 4] = [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)];

/// Richtung senkrecht aus der Seite von `r`, an der `p` liegt (Anschluss wie an einem Port).
fn side_normal(r: Rect, p: P) -> P {
    NORMALS[side_index(r, p)]
}

fn same(a: Rect, b: Rect) -> bool {
    (a.x - b.x).abs() < 0.01 && (a.y - b.y).abs() < 0.01 && (a.w - b.w).abs() < 0.01 && (a.h - b.h).abs() < 0.01
}

/// Schnittpunkt der Linie von der Mitte von `r` nach `toward` mit dem (leicht erweiterten) Rand.
pub fn border_point(r: Rect, toward: P, gap: f32) -> P {
    let c = r.center();
    let (dx, dy) = (toward.0 - c.0, toward.1 - c.1);
    if dx.abs() < 1e-3 && dy.abs() < 1e-3 {
        return c;
    }
    let sx = if dx.abs() > 1e-3 { (r.w / 2.0 + gap) / dx.abs() } else { f32::INFINITY };
    let sy = if dy.abs() > 1e-3 { (r.h / 2.0 + gap) / dy.abs() } else { f32::INFINITY };
    let s = sx.min(sy);
    (c.0 + dx * s, c.1 + dy * s)
}

/// Nächster Punkt am (um `gap` erweiterten) Rand von `r` zu `p` – dort setzt die Linie an,
/// ohne quer über den Punkt oder seine Nachbarn zu laufen.
fn attach(r: Rect, p: P, gap: f32) -> P {
    let g = grow(r, gap);
    if !g.contains(p.0, p.1) {
        return (p.0.clamp(g.x, g.right()), p.1.clamp(g.y, g.bottom()));
    }
    border_point(r, p, gap)
}

/// Stelle `p` am Rand von `r` in den mittleren Teil ihrer Seite rücken (keine Ecken).
fn mid_port(r: Rect, p: P, gap: f32, busy: [bool; 4]) -> P {
    let mut k = side_index(r, p);
    if busy[k] {
        // nächste freie Seite (zuerst die quer liegenden)
        let order: [usize; 3] = if k < 2 { [2, 3, 1 - k] } else { [0, 1, 5 - k] };
        if let Some(&f) = order.iter().find(|&&o| !busy[o]) {
            k = f;
        }
    }
    let n = NORMALS[k];
    let c = r.center();
    if n.0 != 0.0 {
        let zone = (r.h * 0.2).min(6.0);
        (if n.0 < 0.0 { r.x - gap } else { r.right() + gap }, p.1.clamp(c.1 - zone, c.1 + zone))
    } else {
        let zone = r.w * 0.25;
        (p.0.clamp(c.0 - zone, c.0 + zone), if n.1 < 0.0 { r.y - gap } else { r.bottom() + gap })
    }
}

/// Linie zwischen zwei Punkten (Beziehung): beginnt an einer freien Stelle rund um `from`,
/// endet am Rand von `to`, weicht allen `scene.rects` aus und meidet `scene.lines`.
/// `from` und `to` dürfen in `scene.rects` stehen.
pub fn connect(scene: &Scene, from: Rect, to: Rect, busy_from: [bool; 4], busy_to: [bool; 4]) -> Option<Path> {
    let others: Vec<Rect> = scene.rects.iter().copied().filter(|r| !same(*r, from) && !same(*r, to)).collect();
    let mut rects = others.clone();
    rects.push(from);
    rects.push(to);
    let sc = Scene { rects: &rects, lines: scene.lines };
    let span = union(from, to);
    let margin = 100.0 + 0.25 * span.w.max(span.h);
    // Startstellen: ein Ring rund um den Anfangspunkt
    let ring = grow(from, CLEAR + 10.0);
    let mut start = Vec::new();
    // nur der mittlere Teil jeder Seite: Linien treten nicht an Ecken aus
    for k in 3..=9 {
        let t = k as f32 / 12.0;
        // Seiten, an denen Äste hängen, bleiben frei
        let side = [(ring.x, ring.y + ring.h * t), (ring.right(), ring.y + ring.h * t), (ring.x + ring.w * t, ring.y), (ring.x + ring.w * t, ring.bottom())];
        start.extend((0..4).filter(|&k| !busy_from[k]).map(|k| side[k]));
    }
    for grow_by in [margin, margin * 3.0] {
        let Some(pts) = find_points(&sc, grow(span, grow_by), &start, None, None, Goal::Around(to, busy_to)) else { continue };
        // Anschluss am Anfang zur gewählten Startstelle (auch wenn sie schon am Ziel liegt)
        let Some(&p0) = pts.first() else { continue };
        let mut all = vec![mid_port(from, attach(from, p0, 2.0), 2.0, busy_from)];
        all.extend(pts.iter().copied());
        let last = *all.last()?;
        all.push(mid_port(to, attach(to, last, 4.0), 4.0, busy_to));
        all.dedup_by(|a, b| len(sub(*a, *b)) < 1.0);
        // Wegmarken dicht am Rand machen Knicke: weglassen, wenn die Strecke ohne sie frei bleibt
        let free = |a: P, b: P| !others.iter().any(|r| crate::route::seg_hits(a, b, grow(*r, CLEAR))) && !scene.lines.iter().any(|&(c, d)| crate::route::seg_cross(a, b, c, d));
        if all.len() > 3 && free(all[0], all[2]) {
            all.remove(1);
        }
        let n = all.len();
        if n > 3 && free(all[n - 3], all[n - 1]) {
            all.remove(n - 2);
        }
        // Anschluss senkrecht aus der Seite des Anfangs und senkrecht in die Seite des Ziels
        let (first, last) = (all[0], *all.last()?);
        let d0 = side_normal(from, first);
        let n1 = side_normal(to, last);
        return Some(finish(&all, Some(d0), Some(mul(n1, -1.0)), &others, scene.lines, false));
    }
    None
}

/// Ast vom festen Anfang `a` (Richtung `da`) zum festen Ende `b` (Ankunftsrichtung `db`),
/// wenn eine einfache Kurve nicht ohne Berührung auskommt. `parent`/`child` dürfen in
/// `scene.rects` stehen.
pub fn branch(scene: &Scene, a: P, da: P, parent: Rect, b: P, db: P, child: Rect) -> Option<Path> {
    let others: Vec<Rect> = scene.rects.iter().copied().filter(|r| !same(*r, parent) && !same(*r, child)).collect();
    let mut rects = others.clone();
    rects.push(parent);
    rects.push(child);
    let sc = Scene { rects: &rects, lines: scene.lines };
    let s = add(a, mul(da, CLEAR + 12.0));
    // Anlauf am Ende: irgendwo auf der Geraden vor dem Ende, damit die Linie ohne Haken ankommt
    let e = sub(b, mul(db, CLEAR + 12.0));
    let e_far = sub(b, mul(db, CLEAR + 160.0));
    let span = union(Rect { x: a.0.min(b.0), y: a.1.min(b.1), w: (a.0 - b.0).abs(), h: (a.1 - b.1).abs() }, union(parent, child));
    let margin = 60.0 + 0.25 * span.w.max(span.h);
    // Äste: ein Versuch; findet sich kein Weg, bleibt die beste einfache Kurve
    for grow_by in [margin] {
        let Some(pts) = find_points(&sc, grow(span, grow_by), &[s], Some(da), Some(db), Goal::Ray(e, e_far)) else { continue };
        let mut all = vec![a];
        all.extend(pts);
        all.push(b);
        all.dedup_by(|x, y| len(sub(*x, *y)) < 1.0);
        return Some(finish(&all, Some(da), Some(db), &others, scene.lines, true));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect { x, y, w, h }
    }

    fn hits(p: &Path, rs: &[Rect]) -> bool {
        p.iter().any(|c| crate::route::sample(c, 30).iter().any(|&(x, y)| rs.iter().any(|q| q.contains(x, y))))
    }

    #[test]
    fn goes_around_a_wall() {
        let from = r(0.0, 0.0, 60.0, 30.0);
        let to = r(400.0, 0.0, 60.0, 30.0);
        let wall = r(180.0, -150.0, 40.0, 330.0);
        let scene = Scene { rects: &[from, to, wall], lines: &[] };
        let p = connect(&scene, from, to, [false; 4], [false; 4]).expect("Weg");
        assert!(!hits(&p, &[wall]), "{p:?}");
        let end = p.last().unwrap()[3];
        let near = grow(to, 6.0).contains(end.0, end.1) && !to.contains(end.0, end.1);
        assert!(near, "endet am Rand des Ziels: {end:?}");
    }

    #[test]
    fn avoids_crossing_when_cheap() {
        let from = r(0.0, 0.0, 60.0, 30.0);
        let to = r(300.0, 0.0, 60.0, 30.0);
        // kurze Linie quer zwischen beiden, Umweg ist billig
        let lines = [((180.0, -30.0), (180.0, 60.0))];
        let scene = Scene { rects: &[from, to], lines: &lines };
        let p = connect(&scene, from, to, [false; 4], [false; 4]).unwrap();
        let crosses = p.iter().any(|c| crate::route::sample(c, 40).windows(2).any(|w| (w[0].0 - 180.0) * (w[1].0 - 180.0) <= 0.0 && w[0].1 > -30.0 && w[0].1 < 60.0));
        assert!(!crosses, "{p:?}");
    }

    /// Fälle aus der Prüfung: Glättung darf keine neue Kreuzung erzeugen; nahe Punkte
    /// schließen an der gewählten Startstelle an, nicht quer durch das Ziel.
    #[test]
    fn smoothing_keeps_crossings_and_near_ports() {
        let cr = |p: &Path, a: P, b: P| p.iter().any(|c| crate::route::sample(c, 40).windows(2).any(|w| crate::route::seg_cross(w[0], w[1], a, b)));
        let (from, to) = (r(0.0, 0.0, 80.0, 30.0), r(500.0, 0.0, 80.0, 30.0));
        let wall = r(220.0, -170.0, 40.0, 370.0);
        let seg = ((150.0, -89.0), (110.0, 42.0));
        let p = connect(&Scene { rects: &[from, to, wall], lines: &[seg] }, from, to, [false; 4], [false; 4]).unwrap();
        assert!(!cr(&p, seg.0, seg.1), "{p:?}");
        let (from, to) = (r(0.0, 0.0, 80.0, 30.0), r(-90.0, -5.0, 80.0, 30.0));
        let p = connect(&Scene { rects: &[from, to], lines: &[((-5.0, 10.0), (-5.0, 15.0))] }, from, to, [false; 4], [false; 4]).unwrap();
        let inner = grow(to, -1.0);
        assert!(!hits(&p, &[inner]), "{p:?}");
    }

    #[test]
    fn branch_keeps_ends_and_directions() {
        let parent = r(0.0, 0.0, 80.0, 30.0);
        let child = r(300.0, 200.0, 80.0, 30.0);
        let block = r(150.0, 60.0, 260.0, 100.0);
        let scene = Scene { rects: &[parent, child, block], lines: &[] };
        let a = (80.0, 15.0);
        let b = (300.0, 215.0);
        let p = branch(&scene, a, (1.0, 0.0), parent, b, (1.0, 0.0), child).unwrap();
        assert_eq!(p[0][0], a);
        assert_eq!(p.last().unwrap()[3], b);
        assert!(!hits(&p, &[block]), "{p:?}");
        // waagrecht aus dem Elternpunkt
        assert!((p[0][1].1 - a.1).abs() < 0.01);
    }
}
