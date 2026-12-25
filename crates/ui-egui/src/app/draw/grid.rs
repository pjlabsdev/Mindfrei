//! Raster der Arbeitsfläche auf dem Bildschirm und – wenn gewünscht – in Druck, PDF und Bildern.

use super::*;
use eframe::egui::Stroke;
use mindfrei_core::grid::{GridKind, GridSetup};

/// Farbe, die sich gerade so vom Papier abhebt: vom Hintergrund zur Schrift, bis der Kontrast nach
/// WCAG `want` erreicht. So ist das Raster auf jedem Papier gleich gut zu sehen, hell wie dunkel.
fn visible(t: &Theme, want: f32) -> Color32 {
    let contrast = |c| mindfrei_core::edraw::mode::contrast(c, t.background);
    let ink = if contrast(t.text) >= want {
        t.text
    } else if contrast(Color32::WHITE) >= contrast(Color32::BLACK) {
        Color32::WHITE
    } else {
        Color32::BLACK
    };
    (1..=50).map(|i| mix(t.background, ink, i as f32 / 50.0)).find(|&c| contrast(c) >= want).unwrap_or(ink)
}

/// Farben der feinen und der kräftigen Rasterlinien.
fn colors(g: &GridSetup, t: &Theme) -> (Color32, Color32) {
    let (fine, strong) = match g.color.as_deref().and_then(parse_hex) {
        // eigene Farbe: ohne Hauptlinien voll, sonst treten die feinen Linien zurück
        Some(c) if g.major > 0 => (mix(t.background, c, 0.45), c),
        Some(c) => (c, c),
        // so zart wie die Gitternetzlinien in Word: gerade zu sehen, ohne von der Map abzulenken.
        // Durchgehende Linien fallen schon blasser auf als einzelne Punkte und Kreuze.
        None if g.kind == GridKind::Lines => (visible(t, 1.2), visible(t, 1.32)),
        None => (visible(t, 1.5), visible(t, 1.9)),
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

/// Dreiecke eines Punkts um den Nullpunkt.
fn dot(painter: &egui::Painter, r: f32, c: Color32) -> egui::Mesh {
    let shape = egui::epaint::ClippedShape::new(Rect::EVERYTHING, egui::Shape::circle_filled(Pos2::ZERO, r, c));
    let mut mesh = egui::Mesh::default();
    for p in painter.ctx().tessellate(vec![shape], painter.ctx().pixels_per_point()) {
        if let egui::epaint::Primitive::Mesh(m) = p.primitive {
            mesh.append(m);
        }
    }
    mesh
}

/// Raster in `area` (Bildschirm); `origin` ist die Mitte der Map, `z` der Zoom. `whole`: Alle Punkte
/// zusammen als fertige Dreiecke; sie gelten nur, solange die Schrifttextur nicht wächst.
pub fn paint_grid(painter: &egui::Painter, area: Rect, origin: Pos2, z: f32, g: &GridSetup, t: &Theme, whole: bool) {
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
    if whole && g.kind == GridKind::Dots {
        let dots = [dot(painter, 1.0, fine), dot(painter, 1.6, strong)];
        let mut all = egui::Mesh::default();
        let most = xs.len() * ys.len();
        all.reserve_vertices(most * dots[0].vertices.len());
        all.reserve_triangles(most * dots[0].indices.len() / 3);
        for &(y, my) in &ys {
            for &(x, mx) in &xs {
                let one = &dots[(mx && my) as usize];
                let first = all.vertices.len() as u32;
                all.indices.extend(one.indices.iter().map(|i| first + i));
                all.vertices.extend(one.vertices.iter().map(|v| egui::epaint::Vertex { pos: v.pos + vec2(x, y), ..*v }));
            }
        }
        painter.add(egui::Shape::mesh(all));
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Auf jedem Papier jedes Designs hebt sich das Raster ab, bleibt aber hinter der Schrift.
    #[test]
    fn grid_is_visible_on_every_paper() {
        let contrast = mindfrei_core::edraw::mode::contrast;
        let papers = ["#ffffff", "#f5f0e8", "#16181f", "#000000", "#808080", "#1f4e79", "#ffe08a"].map(|c| parse_hex(c).unwrap());
        for t in crate::theme::themes() {
            for bg in papers.into_iter().chain([t.background]) {
                let t = Theme { background: bg, ..t.clone() };
                for (kind, want) in [(GridKind::Dots, 1.5), (GridKind::Crosses, 1.5), (GridKind::Lines, 1.2)] {
                    let (fine, strong) = colors(&GridSetup { kind, ..Default::default() }, &t);
                    assert!((want..want + 0.3).contains(&contrast(fine, bg)), "{kind:?} {fine:?} auf {bg:?}");
                    assert!(contrast(strong, bg) > contrast(fine, bg), "{kind:?} auf {bg:?}");
                }
            }
        }
    }
}
