//! Zeichnung der eigenen Designs: Hintergrund, Linien und Ränder nach der Bildidee
//! (`mindfrei_core::edraw::own`). Alles sind einfache Flächen und Linien des Stifts, damit
//! Bildschirm, SVG, PDF und PNG gleich aussehen.

use super::*;
use mindfrei_core::edraw::own::{Animals, Food, Motif, Office, Plan};

mod backdrop;
mod scenery;
mod lines;
mod nodes;
mod office;
mod plan;
mod food;
mod animals;

/// Fläche eines Punkts, wie das Design sie vorgibt.
pub(super) struct Plate {
    pub r: Rect,
    /// Umriss ohne doppelten Endpunkt
    pub ring: Vec<Pos2>,
    pub convex: bool,
    pub radius: f32,
    pub fill: Option<Color32>,
    pub stroke: Option<(f32, Color32)>,
    pub shape: u8,
    pub depth: usize,
    /// liegt links vom Elternpunkt
    pub left: bool,
}

impl Plate {
    fn is_text(&self) -> bool {
        matches!(self.shape, 5 | 6)
    }

    /// Umriss, verschoben um `d` und um `grow` nach außen vergrößert.
    fn moved(&self, d: egui::Vec2, grow: f32) -> Vec<Pos2> {
        let c = self.r.center();
        let k = vec2(1.0 + 2.0 * grow / self.r.width().max(1.0), 1.0 + 2.0 * grow / self.r.height().max(1.0));
        self.ring.iter().map(|p| c + (*p - c) * k + d).collect()
    }

    fn area(&self, pen: &mut dyn Pen, pts: &[Pos2], c: Color32) {
        if self.convex {
            pen.polygon(pts, c);
        } else {
            pen.fill_shape(pts, c);
        }
    }

    fn fill(&self, pen: &mut dyn Pen) {
        if let Some(f) = self.fill {
            self.area(pen, &self.ring, f);
        }
    }

    fn outline(&self, pen: &mut dyn Pen, w: f32, c: Color32) {
        closed(pen, &self.ring, w, c);
    }

    fn stroke(&self, pen: &mut dyn Pen) {
        if let Some((w, c)) = self.stroke {
            self.outline(pen, w, c);
        }
    }

    /// Punkt auf der Seite, an der die Linie von der Mitte ankommt, um `d` nach innen versetzt.
    fn stem(&self, d: f32) -> Pos2 {
        if self.left { self.r.right_center() - vec2(d, 0.0) } else { self.r.left_center() + vec2(d, 0.0) }
    }

    fn color(&self) -> Option<Color32> {
        self.stroke.map(|s| s.1).or(self.fill)
    }
}

/// Geschlossener Linienzug; der Anfang wird überlappt, damit die Naht keine Kerbe zeigt.
fn closed(pen: &mut dyn Pen, ring: &[Pos2], w: f32, c: Color32) {
    if let [a, b, ..] = ring {
        let mut v = ring.to_vec();
        v.push(*a);
        v.push(a.lerp(*b, 0.5));
        pen.polyline(&v, w, c, false);
    }
}

fn lum(c: Color32) -> f32 {
    (0.299 * c.r() as f32 + 0.587 * c.g() as f32 + 0.114 * c.b() as f32) / 255.0
}

/// Hebt sich die Schrift genug von der Fläche ab?
pub(super) fn readable(ground: Color32, text: Color32) -> bool {
    (lum(ground) - lum(text)).abs() > 0.28
}

/// Fester Zufall: gleiche Zelle, gleiches Bild – auch nach dem Verschieben und im Export.
#[derive(Clone, Copy)]
struct Seed(u32);

impl Seed {
    fn at(x: i32, y: i32) -> Seed {
        let mut h = (x as u32).wrapping_mul(0x9e37_79b1) ^ (y as u32).wrapping_mul(0x85eb_ca77);
        h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
        h = (h ^ (h >> 12)).wrapping_mul(0x297a_2d39);
        Seed(h ^ (h >> 15))
    }
    /// Zahl Nr. `k` dieser Zelle, 0 bis unter 1.
    fn f(self, k: u32) -> f32 {
        let mut h = self.0.wrapping_add(k.wrapping_mul(0x9e37_79b9));
        h = (h ^ (h >> 16)).wrapping_mul(0x7feb_352d);
        h = (h ^ (h >> 15)).wrapping_mul(0x846c_a68b);
        ((h ^ (h >> 16)) >> 8) as f32 / 16_777_216.0
    }
}

/// Zelle eines Hintergrundmusters: linke obere Ecke (Bildschirm), Spalte, Zeile, Zufall.
struct Cell {
    p: Pos2,
    ix: i32,
    iy: i32,
    seed: Seed,
}

impl Scene<'_> {
    /// Bildidee der Map, wenn sie ein eigenes Design hat.
    pub(super) fn motif(&self) -> Option<Motif> {
        mindfrei_core::edraw::own::motif(self.map.style.design?)
    }

    /// Zellen von `step` Welteinheiten über der Fläche, am Weltursprung verankert. Weit
    /// herausgezoomt werden sie größer, damit nie mehr als `max` gezeichnet werden.
    fn cells(&self, area: Rect, step: f32, max: f32) -> (f32, Vec<Cell>) {
        let mut s = step * self.z;
        if !(s.is_finite() && s > 0.0 && area.is_finite() && area.is_positive()) {
            return (1.0, Vec::new());
        }
        while (area.width() / s + 2.0) * (area.height() / s + 2.0) > max {
            s *= 2.0;
        }
        let o = self.s(0.0, 0.0);
        let range = |lo: f32, hi: f32, o: f32| ((lo - o) / s).floor() as i32..=((hi - o) / s).floor() as i32;
        let mut out = Vec::new();
        for iy in range(area.top(), area.bottom(), o.y) {
            for ix in range(area.left(), area.right(), o.x) {
                out.push(Cell { p: o + vec2(ix as f32, iy as f32) * s, ix, iy, seed: Seed::at(ix, iy) });
            }
        }
        (s, out)
    }
}

/// Punkte in gleichen Abständen auf einem Linienzug, je mit Richtung.
fn along(pts: &[Pos2], step: f32) -> Vec<(Pos2, egui::Vec2)> {
    let total: f32 = pts.windows(2).map(|w| w[0].distance(w[1])).sum();
    if !(total.is_finite() && total > 0.1) {
        return Vec::new();
    }
    let n = ((total / step.max(0.5)).round() as usize).clamp(1, 400);
    let gap = total / n as f32;
    let mut out = Vec::with_capacity(n + 1);
    let (mut run, mut k) = (0.0, 0usize);
    for w in pts.windows(2) {
        let len = w[0].distance(w[1]);
        if len < 1e-4 {
            continue;
        }
        let dir = (w[1] - w[0]) / len;
        while k <= n && k as f32 * gap <= run + len + 1e-3 {
            out.push((w[0] + dir * (k as f32 * gap - run).clamp(0.0, len), dir));
            k += 1;
        }
        run += len;
    }
    out
}

fn normal(d: egui::Vec2) -> egui::Vec2 {
    vec2(-d.y, d.x)
}

/// Band, dessen Breite vom Anfang (`w0`) zum Ende (`w1`) abnimmt, in kurzen Vierecken.
fn ribbon(pen: &mut dyn Pen, at: &[(Pos2, egui::Vec2)], w0: f32, w1: f32, c: Color32) {
    let n = at.len().saturating_sub(1).max(1) as f32;
    for (k, w) in at.windows(2).enumerate() {
        let f = |k: f32| w0 + (w1 - w0) * k / n;
        pen.polyline(&[w[0].0, w[1].0], (f(k as f32) + f(k as f32 + 1.0)) / 2.0, c, false);
    }
}

/// Blatt von `a` nach `b` mit der größten Breite `w`.
fn leaf(pen: &mut dyn Pen, a: Pos2, b: Pos2, w: f32, c: Color32) {
    let n = normal(b - a) / (b - a).length().max(0.01) * w;
    let m = a.lerp(b, 0.42);
    let mut pts = bezier_points([a, a.lerp(m, 0.6) + n, m + n, b], 7);
    pts.extend(bezier_points([b, m - n, a.lerp(m, 0.6) - n, a], 7).into_iter().skip(1).take(6));
    pen.polygon(&pts, c);
}

/// Punkte aus eigenen Maßen (x längs `d`, y quer dazu, Einheit `s`) um `c`.
fn put(c: Pos2, d: egui::Vec2, s: f32, pts: &[(f32, f32)]) -> Vec<Pos2> {
    let d = d.normalized();
    pts.iter().map(|(x, y)| c + (d * *x + normal(d) * *y) * s).collect()
}

fn ellipse(c: Pos2, d: egui::Vec2, a: f32, b: f32) -> Vec<Pos2> {
    let (d, n) = (d.normalized() * a, normal(d.normalized()) * b);
    (0..36).map(|k| k as f32 / 36.0 * std::f32::consts::TAU).map(|t| c + d * t.cos() + n * t.sin()).collect()
}

/// Großes Blatt mit glatter Kante.
fn smooth_leaf(pen: &mut dyn Pen, a: Pos2, b: Pos2, w: f32, col: Color32) {
    let n = normal((b - a).normalized()) * w * 1.35;
    let mut v = bezier_points([a, a.lerp(b, 0.2) + n, a.lerp(b, 0.62) + n, b], 18);
    v.extend(bezier_points([b, a.lerp(b, 0.62) - n, a.lerp(b, 0.2) - n, a], 18).into_iter().skip(1).take(17));
    pen.polygon(&v, col);
}

/// Funkelnder Stern mit vier Zacken.
fn sparkle(pen: &mut dyn Pen, c: Pos2, r: f32, col: Color32) {
    let k = r * 0.16;
    // zwei schmale Rauten statt eines nichtkonvexen Sterns
    pen.polygon(&[c - vec2(0.0, r), c + vec2(k, 0.0), c + vec2(0.0, r), c - vec2(k, 0.0)], col);
    pen.polygon(&[c - vec2(r, 0.0), c - vec2(0.0, k), c + vec2(r, 0.0), c + vec2(0.0, k)], col);
}

#[cfg(test)]
mod tests;
