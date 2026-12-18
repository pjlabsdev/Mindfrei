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

mod search;
mod finish;
mod ports;
pub use search::*;
pub(crate) use finish::*;
pub use ports::*;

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

#[cfg(test)]
mod tests;
