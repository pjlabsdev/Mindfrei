//! Zeichnungen für Auswahlen, die man am Ergebnis erkennt: Seitenränder, Tabellenteile,
//! Ausrichtung, Muster, Ecken des Blatts, Groß-/Kleinschreibung und Bildvorlagen.

use super::*;
use mindfrei_core::imaging;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Glyph {
    Word(&'static str),
    /// Tabelle aus 3 × 4 Zellen, Bit = Zeile · 3 + Spalte hervorgehoben
    Cells(u16),
    /// Blatt mit Rändern links, oben, rechts, unten
    Margins([u8; 4]),
    /// Blatt mit Schriftkopf in einer Ecke
    Corner(bool, bool),
    /// Blatt mit Seitenzahl: oben/unten, Spalte
    Number(bool, u8),
    Align(&'static str),
    Texture(&'static str),
    Picture(usize),
    /// Bild in einer Form (`rect`, `rounded`, `ellipse`)
    Cut(&'static str),
    /// Strichart einer Beziehung
    Dash(&'static str),
    /// Pfeilspitze am Anfang (sonst am Ende)
    Tip(bool),
    /// Pfeil bis an den Anfang bzw. das Ende
    End(bool),
}

pub(super) fn glyph_of(id: &'static str) -> Option<Glyph> {
    let rest = |p: &str| id.strip_prefix(p);
    if let Some(v) = rest("node.case.") {
        return Some(Glyph::Word(match v {
            "sentence" => "Aa.",
            "lower" => "aa",
            "upper" => "AA",
            "title" => "AaBb",
            _ => "aA",
        }));
    }
    if let Some(v) = rest("page.margins.") {
        let m = crate::page::MARGIN_PRESETS.iter().find(|p| p.0 == v)?.2;
        return Some(Glyph::Margins(m.map(|x| (x / 5.0).round() as u8)));
    }
    if let Some(v) = rest("titleBlock.corner.") {
        return Some(Glyph::Corner(v.starts_with('b'), v.ends_with('r')));
    }
    if let Some((v, i)) = rest("page.number.").and_then(|v| v.split_once('.')) {
        return Some(Glyph::Number(v == "bottom", i.parse().ok()?));
    }
    if let Some(v) = rest("node.alignFree.") {
        return Some(Glyph::Align(v));
    }
    if let Some(v) = rest("style.texture.") {
        return Some(Glyph::Texture(v));
    }
    if let Some(v) = rest("image.style.") {
        return imaging::STYLES.iter().position(|s| s.id == v).map(Glyph::Picture);
    }
    if let Some(v) = rest("image.shape.") {
        return Some(Glyph::Cut(v));
    }
    if let Some(v) = rest("arrow.dash.") {
        return Some(Glyph::Dash(v));
    }
    Some(match id {
        "arrow.tip.start" => Glyph::Tip(true),
        "arrow.tip.end" => Glyph::Tip(false),
        "table.option.header" => Glyph::Cells(0b111),
        "table.option.total" => Glyph::Cells(0b111 << 9),
        "table.option.bandRows" => Glyph::Cells(0b111 | (0b111 << 6)),
        "table.option.firstCol" => Glyph::Cells(0b001_001_001_001),
        "table.option.lastCol" => Glyph::Cells(0b100_100_100_100),
        "table.option.bandCols" => Glyph::Cells(0b101_101_101_101),
        "table.selectCell" => Glyph::Cells(1 << 4),
        "table.selectRow" => Glyph::Cells(0b111 << 3),
        "table.selectCol" => Glyph::Cells(0b010_010_010_010),
        "table.selectTable" => Glyph::Cells(0xFFF),
        "node.moveTop" => Glyph::End(true),
        "node.moveBottom" => Glyph::End(false),
        _ => return None,
    })
}

/// `r` ist ein Quadrat; `blue` hebt hervor und ist bei deaktivierten Knöpfen gleich `c`.
pub(super) fn paint_glyph(p: &egui::Painter, r: Rect, g: Glyph, c: Color32, blue: Color32) {
    let u = r.width() / 20.0;
    let at = |x: f32, y: f32| r.min + vec2(x, y) * u;
    let area = |x0: f32, y0: f32, x1: f32, y1: f32| Rect::from_min_max(at(x0, y0), at(x1, y1));
    let line = Stroke::new(1.0, c);
    let sheet = || {
        let s = area(3.5, 1.5, 16.5, 18.5);
        p.rect_stroke(s, 1.0, line, StrokeKind::Inside);
        s
    };
    match g {
        Glyph::Word(t) => {
            let size = if t.chars().count() > 3 { 8.5 } else { 12.5 };
            p.text(r.center(), Align2::CENTER_CENTER, t, FontId::proportional(size * u), c);
        }
        Glyph::Cells(on) => {
            let (w, h) = (17.0 / 3.0, 15.0 / 4.0);
            for i in 0..12u16 {
                let (x, y) = (1.5 + f32::from(i % 3) * w, 2.5 + f32::from(i / 3) * h);
                if on & (1 << i) != 0 {
                    p.rect_filled(area(x, y, x + w, y + h), 0.0, blue);
                }
            }
            let thin = Stroke::new(0.8, c);
            for i in 1..3 {
                let x = 1.5 + i as f32 * w;
                p.line_segment([at(x, 2.5), at(x, 17.5)], thin);
            }
            for i in 1..4 {
                let y = 2.5 + i as f32 * h;
                p.line_segment([at(1.5, y), at(18.5, y)], thin);
            }
            p.rect_stroke(area(1.5, 2.5, 18.5, 17.5), 0.0, line, StrokeKind::Middle);
        }
        Glyph::Margins([l, t, ri, b]) => {
            let s = sheet();
            let m = |v: u8| f32::from(v) * 0.5 * u;
            let q = Rect::from_min_max(s.min + vec2(m(l), m(t)), s.max - vec2(m(ri), m(b)));
            p.rect_filled(q, 0.0, blue.gamma_multiply(0.25));
            p.rect_stroke(q, 0.0, Stroke::new(1.0, blue), StrokeKind::Inside);
        }
        Glyph::Corner(bottom, right) => {
            let s = sheet().shrink(1.8 * u);
            let size = vec2(6.0, 4.0) * u;
            let min = pos2(if right { s.right() - size.x } else { s.left() }, if bottom { s.bottom() - size.y } else { s.top() });
            p.rect_filled(Rect::from_min_size(min, size), 0.0, blue);
        }
        Glyph::Number(bottom, col) => {
            let s = sheet();
            let y = if bottom { s.bottom() - 4.0 * u } else { s.top() + 4.0 * u };
            let x = s.left() + (3.0 + f32::from(col) * 3.5) * u;
            p.text(pos2(x, y), Align2::CENTER_CENTER, "1", FontId::new(7.5 * u, draw::family(true)), blue);
            for i in 0..3 {
                let y = if bottom { 5.0 } else { 9.5 } + i as f32 * 2.5;
                p.line_segment([at(6.0, y), at(14.0, y)], Stroke::new(0.8, c.gamma_multiply(0.6)));
            }
        }
        Glyph::Align(mode) => align(p, r, mode, c, blue),
        Glyph::Texture(id) => texture(p, r, id, c, blue),
        Glyph::Picture(i) => {
            if let Some(s) = imaging::STYLES.get(i) {
                ribbon::style_picture(p, area(1.5, 4.0, 18.5, 16.0), s, c != blue, c);
            }
        }
        Glyph::Cut(shape) => {
            let q = area(1.5, 3.5, 18.5, 16.5);
            p.rect_stroke(q, 0.0, Stroke::new(0.8, c.gamma_multiply(0.45)), StrokeKind::Inside);
            p.add(egui::Shape::line(draw::image_outline(q.shrink(1.5 * u), shape), Stroke::new(1.4, blue)));
        }
        Glyph::Dash(id) => {
            let (dash, gap) = match id {
                "solid" => (17.0, 1.0),
                "dash" => (4.4, 1.9),
                _ => (1.6, 2.25),
            };
            let mut x = 1.5;
            while x < 18.0 {
                p.line_segment([at(x, 10.0), at((x + dash).min(18.5), 10.0)], Stroke::new(1.8 * u, blue));
                x += dash + gap;
            }
        }
        Glyph::Tip(start) => {
            let x = |v: f32| if start { 20.0 - v } else { v };
            p.line_segment([at(x(1.5), 10.0), at(x(13.0), 10.0)], line);
            p.circle_filled(at(x(2.5), 10.0), 1.6 * u, c);
            p.add(egui::Shape::convex_polygon(vec![at(x(18.5), 10.0), at(x(12.0), 6.0), at(x(12.0), 14.0)], blue, Stroke::NONE));
        }
        Glyph::End(up) => {
            let y = |v: f32| if up { v } else { 20.0 - v };
            p.line_segment([at(4.0, y(3.0)), at(16.0, y(3.0))], Stroke::new(1.4, blue));
            p.line_segment([at(10.0, y(6.0)), at(10.0, y(17.5))], line);
            for x in [5.5, 14.5] {
                p.line_segment([at(10.0, y(6.0)), at(x, y(10.5))], line);
            }
        }
    }
}

/// Zwei Balken an einer Hilfslinie bzw. drei gleich verteilte
fn align(p: &egui::Painter, r: Rect, mode: &str, c: Color32, blue: Color32) {
    let u = r.width() / 20.0;
    // waagrecht gerechnet, für oben/mittig/unten gespiegelt
    let flip = matches!(mode, "top" | "middle" | "bottom" | "distributeV");
    let at = |x: f32, y: f32| r.min + if flip { vec2(y, x) } else { vec2(x, y) } * u;
    let bar = |x0: f32, y0: f32, x1: f32, y1: f32| p.rect_stroke(Rect::from_two_pos(at(x0, y0), at(x1, y1)), 1.0, Stroke::new(1.0, c), StrokeKind::Inside);
    if mode.starts_with("distribute") {
        for x in [2.0, 8.0, 14.0] {
            bar(x, 5.0, x + 4.0, 15.0);
        }
        for x in [1.0, 19.0] {
            p.line_segment([at(x, 2.0), at(x, 18.0)], Stroke::new(1.4, blue));
        }
        return;
    }
    let (x, start) = match mode {
        "left" | "top" => (2.0, [2.0, 2.0]),
        "center" | "middle" => (10.0, [3.0, 6.0]),
        _ => (18.0, [4.0, 10.0]),
    };
    for (i, x0) in start.into_iter().enumerate() {
        let y = 4.0 + i as f32 * 7.0;
        bar(x0, y, x0 + if i == 0 { 14.0 } else { 8.0 }, y + 5.0);
    }
    p.line_segment([at(x, 1.0), at(x, 19.0)], Stroke::new(1.4, blue));
}

/// Kachel mit dem Muster der Arbeitsfläche
fn texture(p: &egui::Painter, r: Rect, id: &str, c: Color32, blue: Color32) {
    let u = r.width() / 20.0;
    let q = r.shrink(2.0 * u);
    p.rect_stroke(q, 2.0, Stroke::new(1.0, c), StrokeKind::Inside);
    let p = p.with_clip_rect(p.clip_rect().intersect(q.shrink(1.0)));
    let at = |x: f32, y: f32| q.min + vec2(x, y) * u;
    let thin = Stroke::new(0.9, blue);
    let poly = |pts: &[(f32, f32)]| {
        p.add(egui::Shape::line(pts.iter().map(|&(x, y)| at(x, y)).collect(), thin));
    };
    let steps = [4.0f32, 8.0, 12.0];
    match id {
        "none" => poly(&[(0.0, 16.0), (16.0, 0.0)]),
        "design" => icons::paint(&p, q.shrink(2.0 * u), Icon::Design, c, blue),
        "dots" => {
            for (x, y) in steps.iter().flat_map(|&x| steps.map(|y| (x, y))) {
                p.circle_filled(at(x, y), 0.9 * u, blue);
            }
        }
        "lines" => steps.iter().for_each(|&y| poly(&[(0.0, y), (16.0, y)])),
        "grid" => steps.iter().for_each(|&v| {
            poly(&[(0.0, v), (16.0, v)]);
            poly(&[(v, 0.0), (v, 16.0)]);
        }),
        "paper" => {
            for (x, y) in [(3.0, 5.0), (7.0, 3.0), (12.0, 6.0), (5.0, 10.0), (10.0, 11.0), (13.0, 13.0), (4.0, 13.5)] {
                poly(&[(x, y), (x + 1.6, y - 0.6)]);
            }
        }
        "linen" => (1..8).for_each(|i| {
            let v = i as f32 * 2.0;
            poly(&[(0.0, v), (16.0, v)]);
            if i % 2 == 0 {
                poly(&[(v, 0.0), (v, 16.0)]);
            }
        }),
        "diagonal" => [4.0f32, 10.0, 16.0, 22.0, 28.0].iter().for_each(|&v| poly(&[(0.0, v), (v, 0.0)])),
        "waves" => steps.iter().for_each(|&y| {
            let pts: Vec<_> = (0..=16).map(|i| (i as f32, y + (i as f32 * 0.8).sin() * 1.3)).collect();
            poly(&pts);
        }),
        "herringbone" => [2.0f32, 6.0, 10.0, 14.0].iter().for_each(|&y| poly(&[(0.0, y + 2.0), (4.0, y - 2.0), (8.0, y + 2.0), (12.0, y - 2.0), (16.0, y + 2.0)])),
        "triangles" => [(2.0, 7.0), (9.0, 7.0), (5.5, 14.0)].iter().for_each(|&(x, y): &(f32, f32)| poly(&[(x, y), (x + 5.0, y), (x + 2.5, y - 4.5), (x, y)])),
        _ => [(4.0, 4.0), (12.0, 4.0), (8.0, 8.0), (4.0, 12.0), (12.0, 12.0)].iter().for_each(|&(x, y): &(f32, f32)| {
            poly(&[(x - 1.6, y), (x + 1.6, y)]);
            poly(&[(x, y - 1.6), (x, y + 1.6)]);
        }),
    }
}
