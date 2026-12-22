//! Raster der Arbeitsfläche auf dem Bildschirm und – wenn gewünscht – in Druck, PDF und Bildern.

use super::*;
use eframe::egui::Stroke;
use mindfrei_core::grid::{GridKind, GridSetup};

/// Farben der feinen und der kräftigen Rasterlinien.
fn colors(g: &GridSetup, t: &Theme) -> (Color32, Color32) {
    let (fine, strong) = match g.color.as_deref().and_then(parse_hex) {
        // eigene Farbe: ohne Hauptlinien voll, sonst treten die feinen Linien zurück
        Some(c) if g.major > 0 => (mix(t.background, c, 0.45), c),
        Some(c) => (c, c),
        None => (t.dots, mix(t.background, t.text, 0.24)),
    };
    let f = g.strength as f32 / 100.0;
    (mix(t.background, fine, f), mix(t.background, strong, f))
}

/// Jeder wievielte Rasterschritt gezeichnet wird, damit zwischen zwei Marken `min` Bildpunkte
/// liegen: erst nur die Hauptlinien, dann immer jede zweite davon.
fn stride(step: f32, major: u32, min: f32) -> i64 {
    let mut f = 1i64;
    if step < min && major > 1 {
        f = major as i64;
    }
    while step * (f as f32) < min && f < 1 << 20 {
        f *= 2;
    }
    f
}

/// Lage der Marken in `lo..hi` und ob sie Hauptlinien sind.
fn ticks(lo: f32, hi: f32, origin: f32, step: f32, stride: i64, major: u32) -> Vec<(f32, bool)> {
    let gap = step * stride as f32;
    let first = ((lo - origin) / gap).ceil() as i64;
    let last = ((hi - origin) / gap).floor() as i64;
    (first..=last).map(|i| (origin + i as f32 * gap, major > 0 && (i * stride) % major as i64 == 0)).collect()
}

/// Kleinster Abstand der Marken in Bildpunkten bzw. pt
fn min_gap(kind: GridKind) -> f32 {
    if kind == GridKind::Lines { 4.0 } else { 8.0 }
}

/// Raster in `area` (Bildschirm); `origin` ist die Mitte der Map, `z` der Zoom.
pub fn paint_grid(painter: &egui::Painter, area: Rect, origin: Pos2, z: f32, g: &GridSetup, t: &Theme) {
    if !area.is_positive() {
        return;
    }
    let step = g.step() * z;
    let n = stride(step, g.major, min_gap(g.kind));
    let (fine, strong) = colors(g, t);
    let xs = ticks(area.left(), area.right(), origin.x, step, n, g.major);
    let ys = ticks(area.top(), area.bottom(), origin.y, step, n, g.major);
    if g.kind == GridKind::Lines {
        // Hauptlinien zuletzt, damit die feinen sie nicht kreuzen
        for main in [false, true] {
            let s = Stroke::new(1.0, if main { strong } else { fine });
            for &(x, _) in xs.iter().filter(|x| x.1 == main) {
                painter.line_segment([pos2(x, area.top()), pos2(x, area.bottom())], s);
            }
            for &(y, _) in ys.iter().filter(|y| y.1 == main) {
                painter.line_segment([pos2(area.left(), y), pos2(area.right(), y)], s);
            }
        }
        return;
    }
    for &(y, my) in &ys {
        for &(x, mx) in &xs {
            let main = mx && my;
            let c = if main { strong } else { fine };
            if g.kind == GridKind::Dots {
                painter.circle_filled(pos2(x, y), if main { 1.6 } else { 1.0 }, c);
            } else {
                let r = if main { 4.0 } else { 2.5 };
                painter.line_segment([pos2(x - r, y), pos2(x + r, y)], Stroke::new(1.0, c));
                painter.line_segment([pos2(x, y - r), pos2(x, y + r)], Stroke::new(1.0, c));
            }
        }
    }
}

/// Raster als SVG für die Fläche `w` × `h`; leer, wenn es nicht mitgedruckt wird.
pub fn svg_grid(map: &Map, (w, h): (f32, f32), origin: Pos2, z: f32, t: &Theme) -> String {
    let g = &map.style.grid_setup;
    if !map.style.grid || !g.print {
        return String::new();
    }
    let step = g.step() * z;
    // auf Papier darf es feiner sein als auf dem Bildschirm, aber nicht beliebig viele Marken
    let area = if g.kind == GridKind::Lines { 0.0 } else { (w * h / 60_000.0).sqrt() };
    let n = stride(step, g.major, if g.kind == GridKind::Lines { 1.0 } else { 4.0f32.max(area) });
    let (fine, strong) = colors(g, t);
    let xs = ticks(0.0, w, origin.x, step, n, g.major);
    let ys = ticks(0.0, h, origin.y, step, n, g.major);
    let mut out = String::new();
    for main in [false, true] {
        let mut d = String::new();
        if g.kind == GridKind::Lines {
            for (x, _) in xs.iter().filter(|x| x.1 == main) {
                d.push_str(&format!("M{x:.2} 0V{h:.2}"));
            }
            for (y, _) in ys.iter().filter(|y| y.1 == main) {
                d.push_str(&format!("M0 {y:.2}H{w:.2}"));
            }
        } else {
            let r = if main { 3.0 } else { 1.8 };
            for &(y, my) in &ys {
                for &(x, _) in xs.iter().filter(|x| (x.1 && my) == main) {
                    if g.kind == GridKind::Dots {
                        d.push_str(&format!("M{x:.2} {y:.2}h.01"));
                    } else {
                        d.push_str(&format!("M{:.2} {y:.2}h{:.2}M{x:.2} {:.2}v{:.2}", x - r, 2.0 * r, y - r, 2.0 * r));
                    }
                }
            }
        }
        if d.is_empty() {
            continue;
        }
        let width = match (g.kind, main) {
            (GridKind::Dots, false) => 1.3,
            (GridKind::Dots, true) => 2.0,
            (_, false) => 0.4,
            (_, true) => 0.7,
        };
        out.push_str(&format!("<path d=\"{d}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{width}\" stroke-linecap=\"round\"/>\n", rgba(if main { strong } else { fine })));
    }
    out
}
