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

/// Deckkraft von Marken, die `gap` Bildpunkte auseinanderliegen. Das Raster steht immer in der
/// eingestellten Weite: Beim Verkleinern wird es nie gröber, sondern verblasst erst, wenn die Marken
/// sonst zu einer Fläche verschwimmen. 1 mm ist bei 100 % noch ganz da, auf Papier auch viel kleiner.
fn fade(kind: GridKind, gap: f32, paper: bool) -> f32 {
    let (gone, full) = if kind == GridKind::Lines { (1.4, 2.8) } else { (2.0, 2.8) };
    let f = if paper { 0.4 } else { 1.0 };
    ((gap - gone * f) / ((full - gone) * f)).clamp(0.0, 1.0)
}

/// Was vom Raster bei der Weite `step` zu sehen ist: jede wievielte Marke (1 = alle, sonst nur die
/// Hauptlinien) und die Farben; None, wenn selbst die Hauptlinien zu dicht liegen.
fn shown(g: &GridSetup, t: &Theme, step: f32, paper: bool) -> Option<(i64, Color32, Color32)> {
    let (fine, strong) = colors(g, t);
    let (f, m) = (fade(g.kind, step, paper), fade(g.kind, step * g.major.max(1) as f32, paper));
    let n = if f > 0.0 { 1 } else { g.major.max(1) as i64 };
    (m > 0.0).then(|| (n, mix(t.background, fine, f), mix(t.background, strong, m)))
}

/// Lage der Marken in `lo..hi` und ob sie Hauptlinien sind.
fn ticks(lo: f32, hi: f32, origin: f32, step: f32, stride: i64, major: u32) -> Vec<(f32, bool)> {
    let gap = step * stride as f32;
    let first = ((lo - origin) / gap).ceil() as i64;
    let last = ((hi - origin) / gap).floor() as i64;
    (first..=last).map(|i| (origin + i as f32 * gap, major > 0 && (i * stride) % major as i64 == 0)).collect()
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
    let Some((n, fine, strong)) = shown(g, t, step, false) else { return };
    let gap = step * n as f32;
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
    // eng gesetzte Kreuze sind von Punkten nicht zu unterscheiden
    let dots = g.kind == GridKind::Dots || gap < 6.0;
    // eng gesetzte Marken sind kleiner, damit Luft dazwischen bleibt
    let wide = step * g.major.max(1) as f32;
    let (small, large) = if dots { (1f32.min(gap * 0.22), 1.6f32.min(wide * 0.13)) } else { (2.5f32.min(gap * 0.3), 4f32.min(wide * 0.3)) };
    if whole && dots {
        let dots = [dot(painter, small, fine), dot(painter, large, strong)];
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
            let (c, r) = if main { (strong, large) } else { (fine, small) };
            if dots {
                painter.circle_filled(pos2(x, y), r, c);
            } else {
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
    let Some((n, fine, strong)) = shown(g, t, step, true) else { return String::new() };
    let mut out = String::new();
    for (main, color) in [(false, fine), (true, strong)] {
        // die feinen Marken laufen durch, die Hauptmarken liegen darüber
        let every = if main { g.major as i64 } else { n };
        if every == 0 || (!main && n > 1) {
            continue;
        }
        let gap = step * every as f32;
        let xs = ticks(0.0, w, origin.x, step, every, g.major);
        let ys = ticks(0.0, h, origin.y, step, every, g.major);
        let (Some(&(x0, _)), Some(&(y0, _))) = (xs.first(), ys.first()) else { continue };
        let (width, r) = match (g.kind, main) {
            (GridKind::Dots, false) => (1.3f32.min(gap * 0.3), 0.005),
            (GridKind::Dots, true) => (2f32.min(gap * 0.3), 0.005),
            (GridKind::Lines, false) => (0.4, 0.0),
            (GridKind::Lines, true) => (0.7, 0.0),
            (GridKind::Crosses, false) => (0.4, 1.8f32.min(gap * 0.3)),
            (GridKind::Crosses, true) => (0.7, 3f32.min(gap * 0.3)),
        };
        // Punkte und Kreuze als gestrichelte Reihen: Millimeterweite bliebe sonst nicht handlich
        let dash = if g.kind == GridKind::Lines { String::new() } else { format!(" stroke-dasharray=\"{:.4} {:.4}\"", 2.0 * r, gap - 2.0 * r) };
        out.push_str(&format!("<g fill=\"none\" stroke=\"{}\" stroke-width=\"{width:.2}\" stroke-linecap=\"round\"{dash}>\n", rgba(color)));
        let (left, top) = if g.kind == GridKind::Lines { (0.0, 0.0) } else { (x0 - r, y0 - r) };
        for (y, _) in &ys {
            out.push_str(&format!("<path d=\"M{left:.3} {y:.2}H{w:.2}\"/>\n"));
        }
        if g.kind != GridKind::Dots {
            for (x, _) in &xs {
                out.push_str(&format!("<path d=\"M{x:.2} {top:.3}V{h:.2}\"/>\n"));
            }
        }
        out.push_str("</g>\n");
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

    /// Von 100 % an steht jedes Raster in der eingestellten Weite; darunter verschwindet es
    /// höchstens, eine andere Weite zeigt es nie.
    #[test]
    fn zoom_never_changes_the_spacing() {
        let t = crate::theme::themes().first().unwrap().clone();
        for kind in [GridKind::Dots, GridKind::Lines, GridKind::Crosses] {
            for step_mm in [1.0, 2.0, 5.0, 10.0, 33.0] {
                for major in [0, 5, 10] {
                    let g = GridSetup { kind, step_mm, major, ..Default::default() };
                    for zoom in 1..=400 {
                        let z = zoom as f32 / 100.0;
                        for paper in [false, true] {
                            let n = shown(&g, &t, g.step() * z, paper).map(|s| s.0);
                            assert!(n.is_none_or(|n| n == 1 || n == major as i64), "{g:?} {zoom} %: {n:?}");
                            assert!(zoom < 100 || n == Some(1), "{g:?} {zoom} %: {n:?}");
                        }
                    }
                }
            }
        }
        assert_eq!(fade(GridKind::Dots, GridSetup::default().step() * 0.15, false), 1.0, "Werkseinstellung bis 15 %");
    }

    /// Gedruckt liegen die Marken in der eingestellten Weite, auch bei 1 mm auf großem Papier.
    #[test]
    fn printed_marks_keep_the_spacing() {
        let mut map = Map::new("Raster");
        let t = Theme { background: Color32::WHITE, text: Color32::BLACK, ..crate::theme::themes().first().unwrap().clone() };
        map.style.grid = true;
        for kind in [GridKind::Dots, GridKind::Lines, GridKind::Crosses] {
            map.style.grid_setup = GridSetup { kind, step_mm: 1.0, print: true, color: Some("#000000".into()), ..Default::default() };
            let step = map.style.grid_setup.step();
            let svg = svg_grid(&map, (3370.0, 2384.0), pos2(0.0, 0.0), 1.0, &t);
            assert!(svg.len() < 200_000, "{kind:?}: {} Zeichen", svg.len());
            // achtfach vergrößerter Ausschnitt weit weg vom Ursprung, Marken entlang einer Zeile
            let (x0, y0) = ((800.0 * step).floor(), 600.0 * step);
            let doc = format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"800\" height=\"8\" viewBox=\"{x0} {} 100 1\">{svg}</svg>", y0 + if kind == GridKind::Lines { 1.0 } else { -0.5 });
            let tree = resvg::usvg::Tree::from_str(&doc, &Default::default()).unwrap();
            let mut img = resvg::tiny_skia::Pixmap::new(800, 8).unwrap();
            resvg::render(&tree, Default::default(), &mut img.as_mut());
            let row: Vec<f32> = (0..800).map(|x| (0..8).map(|y| img.pixel(x, y).map_or(0, |p| p.alpha()) as f32).sum()).collect();
            let at = |x: f32| row.get((x * 8.0).round() as usize).copied().unwrap_or(0.0);
            for i in 801..830 {
                let (on, off) = (at(i as f32 * step - x0), at((i as f32 + 0.5) * step - x0));
                assert!(on > 2.0 * off + 100.0, "{kind:?} Marke {i}: {on} gegen {off}");
            }
        }
    }
}
