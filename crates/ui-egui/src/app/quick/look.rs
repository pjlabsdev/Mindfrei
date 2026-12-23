//! Symbol jedes Befehls in Symbolleiste, Auswahlfenster und Befehlssuche. Auswahlen aus Galerien
//! zeigen, was sie ergeben (Form, Farben, Anordnung, Symbol); verwandte Befehle teilen sich eine
//! Grundform und unterscheiden sich durch ein Zeichen unten rechts.

use super::*;
use crate::app::chrome::COMMANDS;
use crate::app::draw::{self, EguiPen};
use mindfrei_core::topic_styles;
use std::collections::HashMap;
use std::sync::LazyLock;

/// Wie ein Befehl aussieht; zwei Befehle sehen nie gleich aus (Test `every_command_has_its_own_symbol`).
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Look {
    Icon(Icon, Badge),
    Shape(&'static str),
    TopicIcon(&'static str),
    Clipart(&'static str),
    Layout(LayoutKind),
    Palette(&'static str),
    Design(&'static str),
    Marker(usize),
    Style(usize),
    Border(&'static str),
    /// eigene Zeichnung in [`glyphs`]
    Glyph(Glyph),
}

pub fn look_of(id: &str) -> Look {
    // die Kennung aus der Liste lebt so lange wie das Programm
    let Some(id) = MENUS.iter().map(|m| m.1).chain(COMMANDS.iter().map(|c| c.1)).find(|x| *x == id) else { return Look::Icon(icon_of(id), Badge::None) };
    let rest = |p: &str| id.strip_prefix(p);
    if let Some(s) = rest("node.shape.").filter(|s| draw::shape_outline(s, Rect::from_min_size(Pos2::ZERO, vec2(20.0, 14.0))).is_some()) {
        return Look::Shape(s);
    }
    if let Some(s) = rest("node.icon.") {
        return Look::TopicIcon(s);
    }
    if let Some(s) = rest("node.clipart.") {
        return Look::Clipart(s);
    }
    if let Some(s) = rest("palette.") {
        return Look::Palette(s);
    }
    if let Some(s) = rest("design.") {
        return Look::Design(s);
    }
    if let Some(s) = rest("table.border.") {
        return Look::Border(s);
    }
    if let Some(i) = rest("format.marker.").and_then(|s| s.parse().ok()) {
        return Look::Marker(i);
    }
    if let Some(i) = rest("format.style.").and_then(|s| topic_styles::STYLES.iter().position(|t| t.id == s)) {
        return Look::Style(i);
    }
    if let Some(k) = rest("layout.kind.").or(rest("layout.")).and_then(|s| LayoutKind::ALL.into_iter().find(|k| k.id() == s)) {
        return Look::Layout(k);
    }
    if let Some(g) = glyphs::glyph_of(id) {
        return Look::Glyph(g);
    }
    let (icon, badge) = marks::marked(id);
    Look::Icon(icon, badge)
}

/// Form, Linie, Hintergrund, Mitte und Astfarben je Design
type Scheme = (crate::model::Shape, crate::model::LineStyle, Color32, Color32, Vec<Color32>);

#[cfg(test)]
pub(super) fn design_known(name: &str) -> bool {
    DESIGNS.contains_key(name)
}

static DESIGNS: LazyLock<HashMap<&'static str, Scheme>> = LazyLock::new(|| {
    let themes = crate::theme::themes();
    let theme = |name: &str| themes.iter().find(|t| t.name == name);
    crate::theme::designs().iter().filter_map(|d| theme(d.theme).map(|t| (d.name, (d.shape, d.line, t.background, t.root_fill, t.branches.clone())))).collect()
});

/// Zeichnet das Symbol eines Befehls in `rect`; gleiche Farben für `c` und `accent` = einfarbig.
pub fn paint_command(p: &egui::Painter, rect: Rect, id: &str, c: Color32, accent: Color32) {
    let side = rect.width().min(rect.height());
    let r = Rect::from_center_size(rect.center(), Vec2::splat(side));
    let u = side / 20.0;
    let line = Stroke::new(1.0, c);
    let hex = |v: &str| crate::theme::parse_hex(v).unwrap_or(c);
    match look_of(id) {
        Look::Icon(icon, Badge::None) => icons::paint(p, r, icon, c, accent),
        Look::Icon(icon, b) => {
            icons::paint(p, Rect::from_min_size(r.min, Vec2::splat(14.0 * u)), icon, c, accent);
            marks::badge(p, r, b, c, accent);
        }
        Look::Shape(s) => {
            let q = Rect::from_center_size(r.center(), vec2(17.0, if matches!(s, "circle" | "star" | "heart" | "flower" | "burst" | "octagon") { 16.0 } else { 13.0 }) * u);
            if let Some(pts) = draw::shape_outline(s, q) {
                p.add(egui::Shape::closed_line(pts, line));
            }
            if s == "cylinder" {
                p.add(egui::Shape::line(draw::cylinder_rim(q), line));
            }
        }
        Look::TopicIcon(s) => draw::paint_icon(&mut EguiPen { painter: p }, s, r.center(), 16.0 * u),
        Look::Clipart(s) => draw::clipart(&mut EguiPen { painter: p }, r.shrink(1.0 * u), s, accent, ribbon::UI_DARK.load(std::sync::atomic::Ordering::Relaxed)),
        Look::Layout(k) => layouts::paint_layout(p, r, k, c, if c == accent { c } else { marks::blue(c) }),
        Look::Palette(s) => {
            let acc = mindfrei_core::edraw::palettes().iter().find(|x| x.name == s).map(|x| x.acc);
            swatches(p, r, u, acc);
        }
        Look::Design(s) => {
            let Some((shape, line, bg, root, branches)) = DESIGNS.get(s) else { return };
            // kleine Map auf dem Hintergrund des Designs: Mitte und drei Äste in seinen Farben und Formen
            let at = |x: f32, y: f32| r.min + vec2(x, y) * u;
            p.rect_filled(r, 2.0 * u, *bg);
            p.rect_stroke(r, 2.0 * u, Stroke::new(0.8, c.gamma_multiply(0.35)), StrokeKind::Inside);
            use crate::model::{LineStyle, Shape};
            let round = match shape {
                Shape::Rect => 0.0,
                Shape::Capsule => 1.8 * u,
                _ => 1.0 * u,
            };
            for (i, y) in [4.5f32, 10.0, 15.5].into_iter().enumerate() {
                let col = branches.get(i % branches.len().max(1)).copied().unwrap_or(c);
                let pts = match line {
                    LineStyle::Elbow | LineStyle::RoundElbow => vec![at(8.0, 10.0), at(10.0, 10.0), at(10.0, y), at(12.5, y)],
                    _ => vec![at(8.0, 10.0), at(12.5, y)],
                };
                p.add(egui::Shape::line(pts, Stroke::new(1.0, col)));
                if matches!(shape, Shape::Underline | Shape::Plain) {
                    p.line_segment([at(12.5, y), at(18.5, y)], Stroke::new(1.6 * u, col));
                } else {
                    p.rect_filled(Rect::from_center_size(at(15.5, y), vec2(6.0, 3.6) * u), round, col);
                }
            }
            p.rect_filled(Rect::from_center_size(at(5.3, 10.0), vec2(7.0, 6.0) * u), 1.5 * round, *root);
        }
        Look::Marker(i) => {
            let v = ribbon::MARKERS.get(i).and_then(|m| m.1);
            let q = Rect::from_center_size(r.center(), vec2(17.0, 12.0) * u);
            if let Some(v) = v.filter(|v| !crate::theme::is_no_color(Some(v))) {
                p.rect_filled(q, 3.0 * u, hex(v));
            }
            p.rect_stroke(q, 3.0 * u, line, StrokeKind::Inside);
            if v.is_none() {
                p.text(q.center(), Align2::CENTER_CENTER, "A", FontId::proportional(9.0 * u), c);
            } else if crate::theme::is_no_color(v) {
                p.line_segment([q.left_bottom(), q.right_top()], Stroke::new(1.2, RED));
            }
        }
        Look::Style(i) => {
            let Some(s) = topic_styles::STYLES.get(i) else { return };
            let q = r.shrink2(vec2(1.0, 3.0) * u);
            if let Some(f) = s.fill {
                p.rect_filled(q, 2.0 * u, hex(f));
            }
            if let Some(b) = s.border {
                let b = crate::more::kv(Some(b));
                p.rect_stroke(q, 2.0 * u, Stroke::new(1.0, crate::more::kv_get(&b, "color").map_or(c, hex)), StrokeKind::Inside);
            }
            let ink = s.text.map(hex).or(s.fill.map(|f| draw::on(hex(f)))).unwrap_or(c);
            let f = egui::TextFormat {
                font_id: FontId::new(10.5 * u * s.scale.unwrap_or(1.0).clamp(0.8, 1.25), draw::family(s.bold)),
                color: ink,
                italics: s.italic,
                strikethrough: if s.strike { Stroke::new(1.0, ink) } else { Stroke::NONE },
                ..Default::default()
            };
            let g = p.layout_job(egui::text::LayoutJob::single_section("Aa".into(), f));
            p.galley(r.center() - g.size() / 2.0, g, ink);
        }
        Look::Border(which) => crate::app::table_ui::border_icon(p, r.shrink(3.0 * u), which, c),
        Look::Glyph(g) => glyphs::paint_glyph(p, r, g, c, if c == accent { c } else { marks::blue(c) }),
    }
}

const RED: Color32 = Color32::from_rgb(0xd1, 0x34, 0x38);

pub(super) fn rgb(v: u32) -> Color32 {
    Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

/// Farbschema: sechs seiner Farben als Felder
fn swatches(p: &egui::Painter, r: Rect, u: f32, acc: Option<[u32; 10]>) {
    for (i, v) in acc.iter().flatten().take(6).enumerate() {
        let at = r.min + vec2(1.0 + (i % 3) as f32 * 6.2, 4.0 + (i / 3) as f32 * 6.2) * u;
        p.rect_filled(Rect::from_min_size(at, Vec2::splat(5.4 * u)), 1.0 * u, rgb(*v));
    }
}
