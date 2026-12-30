//! Eigene Routing-Engine für Verbindungslinien.
//!
//! Ablauf je Linie:
//! 1. **Anschlüsse**: je Seite eines Punkts einige Stellen in der Seitenmitte, mit Abstand zu Linien,
//!    die dort schon ansetzen. Seiten mit Ästen kosten einen Aufschlag.
//! 2. **Einfacher Bogen**: ist einer zwischen zwei Seiten frei von Punkten und Linien, reicht er.
//! 3. **Wegsuche**: A* über ein Kostenfeld, von allen Anschlüssen zugleich zu allen Anschlüssen.
//!    Punkte sind fast unbezahlbar (nie ganz gesperrt: so gibt es immer einen Weg), vorhandene
//!    Linien kosten je Kreuzung, dicht daneben herlaufen kostet ebenfalls.
//! 4. **Entspannen**: der gefundene Weg wird zu einem elastischen Band, das sich glatt zieht und
//!    dabei weder in einen Punkt noch über eine Linie rutschen kann (`relax`).
//! 5. **Kurven**: das Band wird durch wenige kubische Kurven ohne Knick ersetzt (`fit`).
//!
//! Alle Vorschläge bekommen dieselbe Note (`rate`); der beste gewinnt.
//! Keine Oberfläche, keine Abhängigkeiten – nur Geometrie.

use crate::layout::Rect;
use crate::route::{Curve, P};
use std::cmp::Ordering;
use std::collections::BinaryHeap;

mod search;
mod index;
mod relax;
mod fit;
mod rate;
mod ports;
mod angular;
pub(crate) use angular::*;
pub(crate) use index::meets;
use index::LineIndex;
pub(crate) use ports::*;
use fit::*;
use rate::*;
use relax::*;
use search::*;

/// Mehrteilige Linie aus kubischen Kurven.
pub type Path = Vec<Curve>;

/// Abstand der Linie zu Punkten (Weltkoordinaten).
const CLEAR: f32 = 7.0;
/// Größte Rastergröße je Achse; größere Bereiche bekommen gröbere Zellen.
const MAX_CELLS: usize = 240;
/// Kleinste Zelle.
const CELL: f32 = 9.0;
/// Aufschläge je Längeneinheit: durch einen Punkt, durch eine fremde Umrandung, dicht an einem
/// Punkt, dicht an einer Linie.
const THROUGH: f32 = 60.0;
const FRAME: f32 = 8.0;
const NEAR_RECT: f32 = 0.7;
const NEAR_LINE: f32 = 1.2;
/// Kosten einer gekreuzten Linie.
const CROSS: f32 = 220.0;

/// Hindernisse und vorhandene Linien für eine Suche.
pub(crate) struct Scene<'a> {
    pub rects: &'a [Rect],
    /// fremde Umrandungen: außen herum, solange es geht
    pub frames: &'a [Rect],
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
    /// Aufschlag je Längeneinheit und Zelle
    cost: Vec<f32>,
    /// Zelle liegt auf einer vorhandenen Linie
    line: Vec<bool>,
}

impl Field {
    fn new(area: Rect, scene: &Scene) -> Self {
        let cell = CELL.max(area.w / MAX_CELLS as f32).max(area.h / MAX_CELLS as f32);
        let w = (area.w / cell).ceil().max(1.0) as usize + 1;
        let h = (area.h / cell).ceil().max(1.0) as usize + 1;
        let mut f = Field { x0: area.x, y0: area.y, cell, w, h, cost: vec![0.0; w * h], line: vec![false; w * h] };
        for &(a, b) in scene.lines {
            f.paint_line(a, b);
        }
        // neben einer Linie: lieber etwas Abstand halten
        for y in 0..h {
            for x in 0..w {
                if f.line[f.idx(x, y)] {
                    for ny in y.saturating_sub(1)..=(y + 1).min(h - 1) {
                        for nx in x.saturating_sub(1)..=(x + 1).min(w - 1) {
                            let i = f.idx(nx, ny);
                            f.cost[i] = NEAR_LINE;
                        }
                    }
                }
            }
        }
        for r in scene.frames {
            f.paint(*r, FRAME);
        }
        for r in scene.rects {
            f.paint(grow(*r, CLEAR + 12.0), NEAR_RECT);
        }
        for r in scene.rects {
            f.paint(grow(*r, CLEAR), THROUGH);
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
                self.cost[i] = self.cost[i].max(v);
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
        let n = ceil(len(sub(b, a)) / (self.cell * 0.3)).clamp(1.0, 4096.0) as usize;
        for k in 0..=n {
            let t = k as f32 / n as f32;
            if let Some((x, y)) = self.cell_of((a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)) {
                let i = self.idx(x, y);
                self.line[i] = true;
            }
        }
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

fn sub(a: P, b: P) -> P {
    (a.0 - b.0, a.1 - b.1)
}

fn add(a: P, b: P) -> P {
    (a.0 + b.0, a.1 + b.1)
}

fn mul(a: P, k: f32) -> P {
    (a.0 * k, a.1 * k)
}

fn dot(a: P, b: P) -> f32 {
    a.0 * b.0 + a.1 * b.1
}

fn len(a: P) -> f32 {
    (a.0 * a.0 + a.1 * a.1).sqrt()
}

fn unit(a: P) -> P {
    let l = len(a);
    if l < 1e-4 { (0.0, 0.0) } else { mul(a, 1.0 / l) }
}

fn seg_dist(p: P, a: P, b: P) -> f32 {
    let ab = sub(b, a);
    let t = (dot(sub(p, a), ab) / dot(ab, ab).max(1e-6)).clamp(0.0, 1.0);
    len(sub(p, add(a, mul(ab, t))))
}

/// Umgebendes Rechteck einiger Punkte.
fn bounds_of(pts: impl IntoIterator<Item = P>) -> Rect {
    let (mut x0, mut y0, mut x1, mut y1) = (f32::INFINITY, f32::INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY);
    for (x, y) in pts {
        (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
    }
    Rect { x: x0, y: y0, w: x1 - x0, h: y1 - y0 }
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

#[cfg(test)]
mod tests;
