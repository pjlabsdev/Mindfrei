//! Zeichenkern der Map: dieselbe Routine zeichnet auf den Bildschirm (egui) und in SVG
//! (daraus PNG und PDF), damit Export und Ansicht gleich aussehen.

use crate::layout::{self, Dir, Layout, LayoutKind, Placed};
use crate::model::{LineStyle, Map, NodeId, Shape, TASK_END, TASK_OWNER, TASK_PROGRESS, TASK_START};
use crate::theme::{parse_hex, Theme};
use egui::{pos2, vec2, Align2, Color32, Pos2, Rect};
use std::collections::HashSet;

// ---------- Stift ----------

pub trait Pen {
    fn bezier(&mut self, p: [Pos2; 4], w: f32, c: Color32, dashed: bool);
    fn polyline(&mut self, pts: &[Pos2], w: f32, c: Color32, dashed: bool);
    fn rect(&mut self, r: Rect, radius: f32, fill: Color32, stroke: Option<(f32, Color32)>);
    fn circle(&mut self, c: Pos2, r: f32, fill: Color32, stroke: Option<(f32, Color32)>);
    fn polygon(&mut self, pts: &[Pos2], fill: Color32);
    /// Beliebige (auch nichtkonvexe) geschlossene Fläche füllen; Standard: als Polygon
    fn fill_shape(&mut self, pts: &[Pos2], fill: Color32) {
        self.polygon(pts, fill);
    }
    fn text(&mut self, p: Pos2, anchor: Align2, s: &str, size: f32, bold: bool, c: Color32);
    /// Text mit Kursivschrift (Standard: wie `text`)
    fn text_italic(&mut self, p: Pos2, anchor: Align2, s: &str, size: f32, bold: bool, c: Color32) {
        self.text(p, anchor, s, size, bold, c);
    }
    /// Bild (Schlüssel = Pfad) in ein Rechteck
    fn image(&mut self, _r: Rect, _key: &str) {}
}

/// Bildquelle für den Zeichenkern: Größe in Pixeln und Textur für egui.
pub trait Images {
    fn size(&self, key: &str) -> Option<(f32, f32)>;
    fn texture(&self, _key: &str) -> Option<egui::TextureId> {
        None
    }
    /// Rohdaten (PNG/JPEG) für SVG
    fn bytes(&self, _key: &str) -> Option<(Vec<u8>, &'static str)> {
        None
    }
}

pub struct NoImages;
impl Images for NoImages {
    fn size(&self, _key: &str) -> Option<(f32, f32)> {
        None
    }
}

thread_local! {
    /// Schrift des Punkts, der gerade gemessen oder gezeichnet wird (None = Standard)
    static CUR_FONT: std::cell::Cell<Option<&'static str>> = const { std::cell::Cell::new(None) };
}

/// Schrift eines Punkts: eigene, sonst die der Map.
pub fn node_font_family(map: &Map, id: NodeId) -> Option<&'static str> {
    let n = &map.nodes[id];
    n.font.as_deref().or(map.style.font.as_deref()).and_then(crate::fonts::canonical).filter(|f| *f != crate::fonts::DEFAULT)
}

/// Führt `f` mit der Schrift des Punkts aus (für Messen und Zeichnen).
pub fn with_node_font<R>(map: &Map, id: NodeId, f: impl FnOnce() -> R) -> R {
    let prev = CUR_FONT.with(|c| c.replace(node_font_family(map, id)));
    let r = f();
    CUR_FONT.with(|c| c.set(prev));
    r
}

pub fn current_font() -> Option<&'static str> {
    CUR_FONT.with(|c| c.get())
}

/// Schriftfamilie der Map: Schrift des Punkts oder Fira Sans (nie die Oberflächenschrift, damit Bildschirm und Export gleich sind).
pub fn family(bold: bool) -> egui::FontFamily {
    egui::FontFamily::Name(crate::fonts::family_name(current_font().unwrap_or(crate::fonts::DEFAULT), bold).into())
}

/// Gemessene Textbreiten der Map-Schriften. Beim Tippen in großen Maps wird jedes Bild neu
/// angeordnet; ohne diesen Speicher ginge jede Zeile jedes Punkts erneut durch die Textsatz-Engine.
/// Schrift, fett, Größe (Bits)
type WidthKey = (Option<&'static str>, bool, u32);

#[derive(Default)]
pub struct WidthCache {
    ppp: std::cell::Cell<f32>,
    widths: std::cell::RefCell<std::collections::HashMap<WidthKey, std::collections::HashMap<String, f32>>>,
}

impl WidthCache {
    /// Breite von `s` in der aktuellen Schrift des Punkts (siehe `with_node_font`).
    pub fn width(&self, painter: &egui::Painter, s: &str, size: f32, bold: bool) -> f32 {
        self.width_in(painter, current_font(), s, size, bold)
    }

    /// Breite von `s` in der Map-Schrift `font` (`None` = Fira Sans).
    pub fn width_in(&self, painter: &egui::Painter, font: Option<&'static str>, s: &str, size: f32, bold: bool) -> f32 {
        let ppp = painter.ctx().pixels_per_point();
        let mut all = self.widths.borrow_mut();
        if self.ppp.get() != ppp {
            self.ppp.set(ppp);
            all.clear();
        }
        let known = all.entry((font, bold, size.to_bits())).or_default();
        if let Some(&w) = known.get(s) {
            return w;
        }
        let family = egui::FontFamily::Name(crate::fonts::family_name(font.unwrap_or(crate::fonts::DEFAULT), bold).into());
        let w = painter.layout_no_wrap(s.to_string(), egui::FontId::new(size, family), Color32::WHITE).size().x;
        if known.len() > 50_000 {
            known.clear();
        }
        known.insert(s.to_string(), w);
        w
    }

    /// Nach einem Schriftwechsel alles neu messen.
    pub fn clear(&self) {
        self.widths.borrow_mut().clear();
    }
}

/// Fette Oberflächenschrift (Menüband, Titelleiste, Dialoge).
pub fn ui_bold() -> egui::FontFamily {
    egui::FontFamily::Name("bold".into())
}

pub struct EguiPen<'a> {
    pub painter: &'a egui::Painter,
}

pub struct EguiImagePen<'a> {
    pub painter: &'a egui::Painter,
    pub images: &'a dyn Images,
}

fn bezier_points(p: [Pos2; 4], n: usize) -> Vec<Pos2> {
    (0..=n)
        .map(|i| {
            let t = i as f32 / n as f32;
            let u = 1.0 - t;
            let v = p[0].to_vec2() * (u * u * u) + p[1].to_vec2() * (3.0 * u * u * t) + p[2].to_vec2() * (3.0 * u * t * t) + p[3].to_vec2() * (t * t * t);
            v.to_pos2()
        })
        .collect()
}

impl Pen for EguiPen<'_> {
    fn bezier(&mut self, p: [Pos2; 4], w: f32, c: Color32, dashed: bool) {
        if dashed {
            let pts = bezier_points(p, 32);
            self.polyline(&pts, w, c, true);
        } else {
            self.painter.add(egui::epaint::CubicBezierShape::from_points_stroke(p, false, Color32::TRANSPARENT, egui::Stroke::new(w, c)));
        }
    }
    fn polyline(&mut self, pts: &[Pos2], w: f32, c: Color32, dashed: bool) {
        if dashed {
            self.painter.extend(egui::Shape::dashed_line(pts, egui::Stroke::new(w, c), 6.0 * w.max(1.0), 4.0 * w.max(1.0)));
        } else {
            self.painter.add(egui::Shape::line(pts.to_vec(), egui::Stroke::new(w, c)));
        }
    }
    fn rect(&mut self, r: Rect, radius: f32, fill: Color32, stroke: Option<(f32, Color32)>) {
        let cr = egui::CornerRadius::same(radius.clamp(0.0, 255.0) as u8);
        if fill != Color32::TRANSPARENT {
            self.painter.rect_filled(r, cr, fill);
        }
        if let Some((w, c)) = stroke {
            self.painter.rect_stroke(r, cr, egui::Stroke::new(w, c), egui::StrokeKind::Inside);
        }
    }
    fn circle(&mut self, c: Pos2, r: f32, fill: Color32, stroke: Option<(f32, Color32)>) {
        if fill != Color32::TRANSPARENT {
            self.painter.circle_filled(c, r, fill);
        }
        if let Some((w, col)) = stroke {
            self.painter.circle_stroke(c, r, egui::Stroke::new(w, col));
        }
    }
    fn polygon(&mut self, pts: &[Pos2], fill: Color32) {
        self.painter.add(egui::Shape::convex_polygon(pts.to_vec(), fill, egui::Stroke::NONE));
    }
    fn fill_shape(&mut self, pts: &[Pos2], fill: Color32) {
        let mut mesh = egui::Mesh::default();
        for p in pts {
            mesh.colored_vertex(*p, fill);
        }
        for [a, b, c] in triangulate(pts) {
            mesh.add_triangle(a as u32, b as u32, c as u32);
        }
        self.painter.add(egui::Shape::mesh(mesh));
    }
    fn text(&mut self, p: Pos2, anchor: Align2, s: &str, size: f32, bold: bool, c: Color32) {
        self.painter.text(p, anchor, s, egui::FontId::new(size, family(bold)), c);
    }
    fn text_italic(&mut self, p: Pos2, anchor: Align2, s: &str, size: f32, bold: bool, c: Color32) {
        egui_italic(self.painter, p, anchor, s, size, bold, c);
    }
}

fn egui_italic(painter: &egui::Painter, p: Pos2, anchor: Align2, s: &str, size: f32, bold: bool, c: Color32) {
    let mut job = egui::text::LayoutJob::default();
    job.append(s, 0.0, egui::TextFormat { font_id: egui::FontId::new(size, family(bold)), color: c, italics: true, ..Default::default() });
    let g = painter.layout_job(job);
    let r = anchor.anchor_size(p, g.size());
    painter.galley(r.min, g, c);
}

/// Unter dieser Schriftgröße (Punkte am Bildschirm) ist Text nicht mehr lesbar.
pub const TEXT_BAR_BELOW: f32 = 4.0;

/// Stark verkleinerte Map: unlesbaren Text als schmalen Balken andeuten statt Buchstaben zu setzen.
/// Spart bei großen Maps den Großteil der Zeichenzeit und sieht gleich aus.
fn text_bar(painter: &egui::Painter, p: Pos2, anchor: Align2, s: &str, size: f32, c: Color32) -> bool {
    if size >= TEXT_BAR_BELOW || s.contains('\n') {
        return false;
    }
    let n = s.chars().count();
    if n == 0 {
        return true;
    }
    let r = anchor.anchor_size(p, vec2(n as f32 * size * 0.52, size * 1.2));
    let bar = Rect::from_center_size(r.center(), vec2(r.width(), size * 0.55));
    painter.rect_filled(bar, size * 0.2, c.gamma_multiply(0.55));
    true
}

/// Wie EguiPen, kann aber Bilder zeichnen.
impl Pen for EguiImagePen<'_> {
    fn bezier(&mut self, p: [Pos2; 4], w: f32, c: Color32, dashed: bool) {
        EguiPen { painter: self.painter }.bezier(p, w, c, dashed)
    }
    fn polyline(&mut self, pts: &[Pos2], w: f32, c: Color32, dashed: bool) {
        EguiPen { painter: self.painter }.polyline(pts, w, c, dashed)
    }
    fn rect(&mut self, r: Rect, radius: f32, fill: Color32, stroke: Option<(f32, Color32)>) {
        EguiPen { painter: self.painter }.rect(r, radius, fill, stroke)
    }
    fn circle(&mut self, c: Pos2, r: f32, fill: Color32, stroke: Option<(f32, Color32)>) {
        EguiPen { painter: self.painter }.circle(c, r, fill, stroke)
    }
    fn polygon(&mut self, pts: &[Pos2], fill: Color32) {
        EguiPen { painter: self.painter }.polygon(pts, fill)
    }
    fn fill_shape(&mut self, pts: &[Pos2], fill: Color32) {
        EguiPen { painter: self.painter }.fill_shape(pts, fill)
    }
    fn text(&mut self, p: Pos2, anchor: Align2, s: &str, size: f32, bold: bool, c: Color32) {
        if !text_bar(self.painter, p, anchor, s, size, c) {
            self.painter.text(p, anchor, s, egui::FontId::new(size, family(bold)), c);
        }
    }
    fn text_italic(&mut self, p: Pos2, anchor: Align2, s: &str, size: f32, bold: bool, c: Color32) {
        if !text_bar(self.painter, p, anchor, s, size, c) {
            egui_italic(self.painter, p, anchor, s, size, bold, c);
        }
    }
    fn image(&mut self, r: Rect, key: &str) {
        if let Some(t) = self.images.texture(key) {
            self.painter.image(t, r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        } else {
            self.painter.rect_stroke(r, 3.0, egui::Stroke::new(1.0, Color32::GRAY), egui::StrokeKind::Inside);
        }
    }
}

fn fnv(s: &str) -> u64 {
    s.bytes().fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3))
}

/// Schreibt SVG-Elemente.
pub struct SvgPen<'a> {
    pub out: String,
    pub images: &'a dyn Images,
}

fn base64(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::with_capacity(data.len().div_ceil(3) * 4);
    for c in data.chunks(3) {
        let b = [c[0], *c.get(1).unwrap_or(&0), *c.get(2).unwrap_or(&0)];
        let n = ((b[0] as u32) << 16) | ((b[1] as u32) << 8) | b[2] as u32;
        for i in 0..4 {
            if i <= c.len() {
                s.push(T[((n >> (18 - 6 * i)) & 63) as usize] as char);
            } else {
                s.push('=');
            }
        }
    }
    s
}

fn rgba(c: Color32) -> String {
    let a = c.a() as f32 / 255.0;
    let (r, g, b) = if c.a() > 0 && c.a() < 255 {
        // egui speichert vormultipliziert
        ((c.r() as f32 / a) as u8, (c.g() as f32 / a) as u8, (c.b() as f32 / a) as u8)
    } else {
        (c.r(), c.g(), c.b())
    };
    if c.a() == 255 {
        format!("#{r:02x}{g:02x}{b:02x}")
    } else {
        format!("rgba({r},{g},{b},{a:.3})")
    }
}

fn esc(s: &str) -> String {
    crate::mm::escape(s)
}

/// Lesbare Schriftfarbe auf einer Füllung (dunkel auf hell, weiß auf dunkel).
pub fn on(fill: Color32) -> Color32 {
    let l = 0.299 * fill.r() as f32 + 0.587 * fill.g() as f32 + 0.114 * fill.b() as f32;
    if l > 160.0 { Color32::from_rgb(0x24, 0x24, 0x24) } else { Color32::WHITE }
}

impl Pen for SvgPen<'_> {
    fn bezier(&mut self, p: [Pos2; 4], w: f32, c: Color32, dashed: bool) {
        let dash = if dashed { format!(" stroke-dasharray=\"{} {}\"", 6.0 * w, 4.0 * w) } else { String::new() };
        self.out.push_str(&format!(
            "<path d=\"M{:.1} {:.1} C{:.1} {:.1} {:.1} {:.1} {:.1} {:.1}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{w:.2}\" stroke-linecap=\"round\"{dash}/>\n",
            p[0].x, p[0].y, p[1].x, p[1].y, p[2].x, p[2].y, p[3].x, p[3].y, rgba(c)
        ));
    }
    fn polyline(&mut self, pts: &[Pos2], w: f32, c: Color32, dashed: bool) {
        let dash = if dashed { format!(" stroke-dasharray=\"{} {}\"", 6.0 * w, 4.0 * w) } else { String::new() };
        let d: Vec<String> = pts.iter().map(|p| format!("{:.1},{:.1}", p.x, p.y)).collect();
        self.out.push_str(&format!(
            "<polyline points=\"{}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{w:.2}\" stroke-linecap=\"round\" stroke-linejoin=\"round\"{dash}/>\n",
            d.join(" "),
            rgba(c)
        ));
    }
    fn rect(&mut self, r: Rect, radius: f32, fill: Color32, stroke: Option<(f32, Color32)>) {
        let f = if fill == Color32::TRANSPARENT { "none".into() } else { rgba(fill) };
        let st = stroke.map(|(w, c)| format!(" stroke=\"{}\" stroke-width=\"{w:.2}\"", rgba(c))).unwrap_or_default();
        self.out.push_str(&format!(
            "<rect x=\"{:.1}\" y=\"{:.1}\" width=\"{:.1}\" height=\"{:.1}\" rx=\"{radius:.1}\" fill=\"{f}\"{st}/>\n",
            r.min.x,
            r.min.y,
            r.width(),
            r.height()
        ));
    }
    fn circle(&mut self, c: Pos2, r: f32, fill: Color32, stroke: Option<(f32, Color32)>) {
        let f = if fill == Color32::TRANSPARENT { "none".into() } else { rgba(fill) };
        let st = stroke.map(|(w, col)| format!(" stroke=\"{}\" stroke-width=\"{w:.2}\"", rgba(col))).unwrap_or_default();
        self.out.push_str(&format!("<circle cx=\"{:.1}\" cy=\"{:.1}\" r=\"{r:.1}\" fill=\"{f}\"{st}/>\n", c.x, c.y));
    }
    fn polygon(&mut self, pts: &[Pos2], fill: Color32) {
        let d: Vec<String> = pts.iter().map(|p| format!("{:.1},{:.1}", p.x, p.y)).collect();
        self.out.push_str(&format!("<polygon points=\"{}\" fill=\"{}\"/>\n", d.join(" "), rgba(fill)));
    }
    fn text(&mut self, p: Pos2, anchor: Align2, s: &str, size: f32, bold: bool, c: Color32) {
        let ta = match anchor.x() {
            egui::Align::Min => "start",
            egui::Align::Center => "middle",
            egui::Align::Max => "end",
        };
        // Grundlinie aus der oberen Kante bzw. Mitte ableiten
        let y = match anchor.y() {
            egui::Align::Min => p.y + size * 0.93,
            egui::Align::Center => p.y + size * 0.36,
            egui::Align::Max => p.y - size * 0.22,
        };
        self.out.push_str(&format!(
            "<text x=\"{:.1}\" y=\"{y:.1}\" font-family=\"{}\" font-size=\"{size:.1}\" font-weight=\"{}\" fill=\"{}\" text-anchor=\"{ta}\">{}</text>\n",
            p.x,
            current_font().unwrap_or(crate::fonts::DEFAULT),
            if bold { 600 } else { 400 },
            rgba(c),
            esc(s)
        ));
    }
    fn text_italic(&mut self, p: Pos2, anchor: Align2, s: &str, size: f32, bold: bool, c: Color32) {
        let before = self.out.len();
        self.text(p, anchor, s, size, bold, c);
        let tail = self.out.split_off(before).replacen("<text ", "<text font-style=\"italic\" ", 1);
        self.out.push_str(&tail);
    }
    fn image(&mut self, r: Rect, key: &str) {
        if let Some((bytes, mime)) = self.images.bytes(key) {
            self.out.push_str(&format!(
                "<image x=\"{:.1}\" y=\"{:.1}\" width=\"{:.1}\" height=\"{:.1}\" href=\"data:{mime};base64,{}\"/>\n",
                r.min.x,
                r.min.y,
                r.width(),
                r.height(),
                base64(&bytes)
            ));
        }
    }
}

// ---------- Maße ----------

pub fn font_size(depth: usize) -> f32 {
    crate::model::base_font_size(depth)
}

pub fn padding(depth: usize, shape: Shape) -> egui::Vec2 {
    match depth {
        0 => vec2(24.0, 13.0),
        1 => vec2(16.0, 9.0),
        _ if matches!(shape, Shape::Underline | Shape::Plain) => vec2(6.0, 4.0),
        _ if shape == Shape::Capsule => vec2(14.0, 6.0),
        _ => vec2(10.0, 6.0),
    }
}

/// Innenrand nach der Form einer Designvorlage.
fn design_padding(shape: u8, depth: usize) -> egui::Vec2 {
    let base = match depth {
        0 => vec2(24.0, 13.0),
        1 => vec2(16.0, 9.0),
        _ => vec2(10.0, 6.0),
    };
    match shape {
        5 | 6 => vec2(6.0, if depth == 0 { 8.0 } else { 4.0 }),
        11 => vec2(base.x + 4.0, base.y),
        3 | 4 | 13 => vec2(base.x * 1.5, base.y * 1.5),
        7..=10 => vec2(base.x * 1.6, base.y * 1.2),
        _ => base,
    }
}

pub const WRAP: [f32; 3] = [260.0, 230.0, 300.0];

/// Umbruchbreite eines Punkts: eigene Textbreite oder die der Ebene.
pub fn wrap_width(map: &Map, id: NodeId, depth: usize) -> f32 {
    map.nodes[id].prop_f32(crate::model::P_WIDTH).map_or(WRAP[depth.min(2)], |w| (w - 2.0 * node_pad(map, id, depth).x).max(16.0))
}

/// Innenrand eines Punkts: eigener Wert oder der von Ebene und Form.
pub fn node_pad(map: &Map, id: NodeId, depth: usize) -> egui::Vec2 {
    match map.nodes[id].prop_f32(crate::model::P_PADDING) {
        Some(p) => vec2(p, (p * 0.6).max(2.0)),
        None => match design_of(map) {
            Some((d, _)) => design_padding(d.level(depth, map.nodes[id].free.is_some()).shape, depth),
            None => padding(depth, map.style.shape),
        },
    }
}

/// Strichart „dashed“/„dotted“ einer Eigenschaft.
fn dashed_prop(v: &[(String, String)]) -> bool {
    matches!(crate::more::kv_get(v, "dash"), Some("dashed" | "dotted"))
}

/// Umriss einer eigenen Form (geschlossen, im Uhrzeigersinn).
pub fn shape_outline(kind: &str, r: Rect) -> Option<Vec<Pos2>> {
    let c = r.center();
    let (hw, hh) = (r.width() / 2.0, r.height() / 2.0);
    Some(match kind {
        "ellipse" => (0..48).map(|k| {
            let a = k as f32 / 48.0 * std::f32::consts::TAU;
            pos2(c.x + hw * a.cos(), c.y + hh * a.sin())
        }).collect(),
        "diamond" => vec![pos2(c.x, r.top()), pos2(r.right(), c.y), pos2(c.x, r.bottom()), pos2(r.left(), c.y)],
        "hexagon" => {
            let k = (hh * 0.6).min(hw * 0.4);
            vec![pos2(r.left() + k, r.top()), pos2(r.right() - k, r.top()), pos2(r.right(), c.y), pos2(r.right() - k, r.bottom()), pos2(r.left() + k, r.bottom()), pos2(r.left(), c.y)]
        }
        "cloud" => (0..96).map(|k| {
            let a = k as f32 / 96.0 * std::f32::consts::TAU;
            // Bögen: der Radius schwankt zwölfmal um den Umfang
            let bump = 1.0 + 0.09 * (a * 12.0).sin().abs();
            pos2(c.x + hw * bump * a.cos() * 0.92, c.y + hh * bump * a.sin() * 0.92)
        }).collect(),
        "parallelogram" => {
            let k = (hh * 0.6).min(hw * 0.3);
            vec![pos2(r.left() + k, r.top()), pos2(r.right(), r.top()), pos2(r.right() - k, r.bottom()), pos2(r.left(), r.bottom())]
        }
        "octagon" => {
            let k = (hh * 0.55).min(hw * 0.3);
            vec![
                pos2(r.left() + k, r.top()),
                pos2(r.right() - k, r.top()),
                pos2(r.right(), r.top() + k),
                pos2(r.right(), r.bottom() - k),
                pos2(r.right() - k, r.bottom()),
                pos2(r.left() + k, r.bottom()),
                pos2(r.left(), r.bottom() - k),
                pos2(r.left(), r.top() + k),
            ]
        }
        "arrow" => {
            let k = hh.min(hw * 0.3);
            vec![r.left_top(), pos2(r.right() - k, r.top()), pos2(r.right(), c.y), pos2(r.right() - k, r.bottom()), r.left_bottom()]
        }
        "speech" => {
            // Sprechblase: Körper oben, Spitze unten links
            let tail = r.height() * 0.26;
            let body = Rect::from_min_max(r.min, pos2(r.right(), r.bottom() - tail));
            let rad = (body.height() * 0.3).min(10.0 * (r.height() / 40.0).max(0.5));
            let mut pts = Vec::with_capacity(48);
            let corners = [(body.right() - rad, body.top() + rad, -90.0f32), (body.right() - rad, body.bottom() - rad, 0.0), (body.left() + rad, body.bottom() - rad, 90.0), (body.left() + rad, body.top() + rad, 180.0)];
            for (i, (cx, cy, a0)) in corners.into_iter().enumerate() {
                if i == 2 {
                    // Unterkante: vor der linken unteren Ecke die Spitze einfügen
                    let x0 = body.left() + body.width() * 0.34;
                    pts.push(pos2(x0, body.bottom()));
                    pts.push(pos2(body.left() + body.width() * 0.12, r.bottom()));
                    pts.push(pos2(body.left() + body.width() * 0.2, body.bottom()));
                }
                for k in 0..=6 {
                    let a = (a0 + 90.0 * k as f32 / 6.0).to_radians();
                    pts.push(pos2(cx + rad * a.cos(), cy + rad * a.sin()));
                }
            }
            pts
        }
        "cylinder" => {
            let e = (r.height() * 0.16).min(hw * 0.5);
            let mut pts = Vec::with_capacity(52);
            // oberer Rand (hintere Hälfte der Ellipse), rechte Seite, Boden, linke Seite
            for k in 0..=24 {
                let a = std::f32::consts::PI + std::f32::consts::PI * k as f32 / 24.0;
                pts.push(pos2(c.x + hw * a.cos(), r.top() + e + e * a.sin()));
            }
            for k in 0..=24 {
                let a = std::f32::consts::PI * k as f32 / 24.0;
                pts.push(pos2(c.x + hw * a.cos(), r.bottom() - e + e * a.sin()));
            }
            pts
        }
        "wave" => {
            // Zettel mit welliger Unterkante
            let a = r.height() * 0.08;
            let mut pts = vec![r.left_top(), r.right_top()];
            for k in 0..=32 {
                let t = 1.0 - k as f32 / 32.0;
                pts.push(pos2(r.left() + r.width() * t, r.bottom() - a - a * (t * std::f32::consts::TAU).sin()));
            }
            pts
        }
        _ => return None,
    })
}

/// Linienzug mit abgerundeten Ecken (Radius höchstens die halbe Länge der anliegenden Stücke).
pub fn round_corners(pts: &[Pos2], radius: f32) -> Vec<Pos2> {
    if pts.len() < 3 {
        return pts.to_vec();
    }
    let mut out = vec![pts[0]];
    for k in 1..pts.len() - 1 {
        let (p, q, n) = (pts[k - 1], pts[k], pts[k + 1]);
        let rad = radius.min(p.distance(q) / 2.0).min(q.distance(n) / 2.0);
        if rad < 0.5 {
            out.push(q);
            continue;
        }
        let a = q + (p - q).normalized() * rad;
        let b = q + (n - q).normalized() * rad;
        for i in 0..=6 {
            let t = i as f32 / 6.0;
            // quadratische Bézierkurve mit der Ecke als Stützpunkt
            let u = 1.0 - t;
            out.push(pos2(u * u * a.x + 2.0 * u * t * q.x + t * t * b.x, u * u * a.y + 2.0 * u * t * q.y + t * t * b.y));
        }
    }
    out.push(pts[pts.len() - 1]);
    out
}

/// Rand der Deckfläche eines Zylinders (vordere Hälfte der oberen Ellipse).
pub fn cylinder_rim(r: Rect) -> Vec<Pos2> {
    let e = (r.height() * 0.16).min(r.width() * 0.25);
    (0..=24)
        .map(|k| {
            let a = std::f32::consts::PI * k as f32 / 24.0;
            pos2(r.center().x + r.width() / 2.0 * a.cos(), r.top() + e + e * a.sin())
        })
        .collect()
}

/// Innenfläche einer eigenen Form, in der Text, Bild und Symbole stehen.
pub fn shape_inner(kind: Option<&str>, r: Rect) -> Rect {
    match kind {
        Some("diamond") => Rect::from_center_size(r.center(), vec2(r.width() / 1.5, r.height() / 1.6)),
        Some("ellipse" | "cloud") => Rect::from_center_size(r.center(), vec2(r.width() / 1.2, r.height() / 1.3)),
        Some("hexagon") => Rect::from_center_size(r.center(), vec2((r.width() - r.height() * 0.8).max(8.0), r.height())),
        Some("parallelogram") => Rect::from_center_size(r.center(), vec2((r.width() - r.height() * 0.6).max(8.0), r.height())),
        Some("octagon") => Rect::from_center_size(r.center(), vec2(r.width() / 1.15, r.height() / 1.1)),
        Some("arrow") => Rect::from_min_size(r.min, vec2((r.width() - r.height() * 0.6).max(8.0), r.height())),
        Some("speech") => Rect::from_min_size(r.min, vec2(r.width(), r.height() / 1.35)),
        Some("cylinder") => Rect::from_min_max(pos2(r.left(), r.top() + r.height() * 0.29), r.max),
        Some("wave") => Rect::from_min_size(r.min, vec2(r.width(), r.height() / 1.25)),
        _ => r,
    }
}

/// Außenmaß einer eigenen Form um einen Inhalt der Größe `w` × `h`.
pub fn shape_outer(kind: Option<&str>, w: f32, h: f32) -> (f32, f32) {
    match kind {
        Some("diamond") => (w * 1.5, h * 1.6),
        Some("ellipse" | "cloud") => (w * 1.2, h * 1.3),
        Some("hexagon") => (w + h * 0.8, h),
        Some("parallelogram") => (w + h * 0.6, h),
        Some("octagon") => (w * 1.15, h * 1.1),
        Some("arrow") => (w + h * 0.6, h),
        Some("speech") => (w, h * 1.35),
        Some("cylinder") => (w, h / 0.71),
        Some("wave") => (w, h * 1.25),
        _ => (w, h),
    }
}

/// Rechter Winkel mit runden Ecken von `a` nach `b` (Knick bei 40 % des Wegs).
fn round_elbow(a: Pos2, b: Pos2, vertical: bool, radius: f32) -> Vec<Pos2> {
    // in waagrechter Lage rechnen, senkrecht durch Tausch der Achsen
    let (a2, b2) = if vertical { (pos2(a.y, a.x), pos2(b.y, b.x)) } else { (a, b) };
    let mx = a2.x + (b2.x - a2.x) * 0.4;
    let dy = b2.y - a2.y;
    let k = radius.min(dy.abs() / 2.0).min((mx - a2.x).abs()).min((b2.x - mx).abs());
    let sx = (b2.x - a2.x).signum();
    let sy = dy.signum();
    let mut pts = vec![a2];
    if k > 0.5 {
        let arc = |c: Pos2, from: f32, to: f32, pts: &mut Vec<Pos2>| {
            for j in 0..=6 {
                let t = from + (to - from) * j as f32 / 6.0;
                pts.push(pos2(c.x + k * t.cos(), c.y + k * t.sin()));
            }
        };
        use std::f32::consts::FRAC_PI_2;
        // erste Ecke: waagrecht hinein, senkrecht hinaus
        let c1 = pos2(mx - sx * k, a2.y + sy * k);
        let (f1, t1) = (-sy * FRAC_PI_2, if sx > 0.0 { 0.0 } else { std::f32::consts::PI });
        arc(c1, f1, if sx > 0.0 { t1 } else { if sy > 0.0 { -std::f32::consts::PI } else { std::f32::consts::PI } }, &mut pts);
        // zweite Ecke: senkrecht hinein, waagrecht hinaus
        let c2 = pos2(mx + sx * k, b2.y - sy * k);
        let f2 = if sx > 0.0 { std::f32::consts::PI } else { 0.0 };
        let t2 = sy * FRAC_PI_2;
        let f2 = if sx > 0.0 && sy < 0.0 { -std::f32::consts::PI } else { f2 };
        arc(c2, f2, t2, &mut pts);
    } else {
        pts.push(pos2(mx, a2.y));
        pts.push(pos2(mx, b2.y));
    }
    pts.push(b2);
    if vertical {
        pts.iter().map(|q| pos2(q.y, q.x)).collect()
    } else {
        pts
    }
}

/// Umriss eines Rechtecks mit runden Ecken als geschlossener Linienzug.
pub fn rounded_ring(r: Rect, radius: f32) -> Vec<Pos2> {
    let k = radius.min(r.width() / 2.0).min(r.height() / 2.0).max(0.0);
    let mut pts = Vec::new();
    let corners = [(r.right() - k, r.top() + k, -90.0f32), (r.right() - k, r.bottom() - k, 0.0), (r.left() + k, r.bottom() - k, 90.0), (r.left() + k, r.top() + k, 180.0)];
    for (cx, cy, a0) in corners {
        for j in 0..=6 {
            let a = (a0 + 15.0 * j as f32).to_radians();
            pts.push(pos2(cx + k * a.cos(), cy + k * a.sin()));
        }
    }
    pts.push(pts[0]);
    pts
}

/// Ist der Umriss konvex (darf mit einem Polygon gefüllt werden)?
fn convex(kind: &str) -> bool {
    !matches!(kind, "cloud" | "speech" | "wave")
}

/// Zerlegt ein einfaches Polygon in Dreiecke (Ohrenschneiden); liefert Indizes in `pts`.
pub fn triangulate(pts: &[Pos2]) -> Vec<[usize; 3]> {
    let n = pts.len();
    if n < 3 {
        return Vec::new();
    }
    let area: f32 = (0..n).map(|i| { let (a, b) = (pts[i], pts[(i + 1) % n]); a.x * b.y - b.x * a.y }).sum();
    let sign = if area >= 0.0 { 1.0 } else { -1.0 };
    let cross = |a: Pos2, b: Pos2, c: Pos2| ((b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x)) * sign;
    let mut idx: Vec<usize> = (0..n).collect();
    let mut out = Vec::with_capacity(n - 2);
    let mut guard = 0;
    while idx.len() > 3 && guard < n * n {
        guard += 1;
        let m = idx.len();
        let mut cut = None;
        for k in 0..m {
            let (ia, ib, ic) = (idx[(k + m - 1) % m], idx[k], idx[(k + 1) % m]);
            let (a, b, c) = (pts[ia], pts[ib], pts[ic]);
            if cross(a, b, c) <= 1e-6 {
                continue;
            }
            let ear = idx.iter().all(|&j| {
                if j == ia || j == ib || j == ic {
                    return true;
                }
                let p = pts[j];
                !(cross(a, b, p) > 0.0 && cross(b, c, p) > 0.0 && cross(c, a, p) > 0.0)
            });
            if ear {
                cut = Some(k);
                out.push([ia, ib, ic]);
                break;
            }
        }
        match cut {
            Some(k) => {
                idx.remove(k);
            }
            // entartet (z. B. doppelte Punkte): Rest als Fächer
            None => break,
        }
    }
    for k in 1..idx.len().saturating_sub(1) {
        out.push([idx[0], idx[k], idx[k + 1]]);
    }
    out
}
const ICON: f32 = 17.0;
const ROW2: f32 = 19.0;

/// Schriftgröße eines Punkts (Ebene × eigener Faktor).
pub fn node_font(map: &Map, id: NodeId, depth: usize) -> f32 {
    font_size(depth) * map.nodes[id].font_scale.unwrap_or(1.0)
}

/// Größe eines Cliparts im Punkt.
pub const CLIP: f32 = 56.0;
const TABLE_FS: f32 = 12.5;
const TABLE_ROW: f32 = 21.0;

/// Gesetzte Formel eines Punkts (Größe etwas über der Schrift des Punkts).
pub fn formula_box(map: &Map, id: NodeId, depth: usize, text_w: &dyn Fn(&str, f32, bool) -> f32) -> Option<crate::formula::Boxed> {
    let tex = map.nodes[id].formula.as_deref()?;
    let m = crate::formula::parse(tex).unwrap_or_else(|_| crate::formula::Math::Text(tex.to_string(), false));
    let fs = node_font(map, id, depth).max(13.0) * 1.1;
    Some(crate::formula::layout(&m, fs, &|s, size, _| text_w(s, size, false)))
}

/// Spaltenbreiten und Gesamtgröße einer Tabelle im Punkt (mit fester Breite, verbundenen Zellen).
pub fn table_box(map: &Map, id: NodeId, text_w: &dyn Fn(&str, f32, bool) -> f32) -> Option<(Vec<f32>, f32, f32)> {
    let t = map.nodes[id].table.as_ref()?;
    let cols = t.first().map(Vec::len).unwrap_or(0);
    if cols == 0 {
        return None;
    }
    let fmt = mindfrei_core::table::fmt_of(&map.nodes[id]);
    let mut w = vec![28.0f32; cols];
    let mut wide = Vec::new();
    for (ri, r) in t.iter().enumerate() {
        for (c, cell) in r.iter().enumerate().take(cols) {
            match fmt.span(ri, c) {
                Some((_, 1)) => w[c] = w[c].max(text_w(cell, TABLE_FS, ri == 0) + 14.0),
                Some((_, n)) => wide.push((c, n.min(cols - c), text_w(cell, TABLE_FS, ri == 0) + 14.0)),
                None => {}
            }
        }
    }
    // verbundene Zellen über mehrere Spalten: fehlende Breite gleichmäßig verteilen
    for (c, n, need) in wide {
        let have: f32 = w[c..c + n].iter().sum();
        if need > have {
            for x in &mut w[c..c + n] {
                *x += (need - have) / n as f32;
            }
        }
    }
    for (c, x) in w.iter_mut().enumerate() {
        if let Some(fw) = fmt.width(c) {
            *x = fw;
        }
    }
    let total = w.iter().sum();
    Some((w, total, t.len() as f32 * TABLE_ROW))
}

/// Bildgröße im Punkt (höchstens 180 × 140).
pub fn image_box(map: &Map, id: NodeId, images: &dyn Images) -> Option<(f32, f32)> {
    let key = map.nodes[id].image.as_deref()?;
    let k = mindfrei_core::imaging::scale(&map.nodes[id]);
    if key.starts_with("clip:") {
        return Some((CLIP * k, CLIP * k));
    }
    let (w, h) = images.size(key).unwrap_or((120.0, 80.0));
    let s = (180.0 * k / w.max(1.0)).min(140.0 * k / h.max(1.0)).min(k.max(1.0));
    Some((w * s, h * s))
}

pub fn is_bold(map: &Map, id: NodeId, depth: usize) -> bool {
    // Designs wie in EdrawMind setzen keine fette Schrift
    (depth <= 1 && map.style.design.is_none()) || map.nodes[id].bold
}

/// Text, wie er im Punkt steht (mit Nummer, wenn eingeschaltet).
pub fn display_text(map: &Map, id: NodeId) -> String {
    display_text_of(map, id, &map.nodes[id].text)
}

/// Wie `display_text`, aber mit einem anderen Text (z. B. dem gerade getippten).
pub fn display_text_of(map: &Map, id: NodeId, t: &str) -> String {
    if map.style.numbering {
        if let Some(n) = map.number(id) {
            return format!("{n}  {t}");
        }
    }
    t.to_string()
}

/// Symbole eines Punkts, einschließlich Fortschritt aus der Aufgabe.
pub fn icons_of(map: &Map, id: NodeId) -> Vec<String> {
    let n = &map.nodes[id];
    let mut v = n.icons.clone();
    if let Some(p) = n.attr(TASK_PROGRESS).and_then(|p| p.trim_end_matches('%').trim().parse::<u32>().ok()) {
        if !v.iter().any(|i| i.ends_with('%')) {
            v.push(format!("{}%", (p.min(100) / 25) * 25));
        }
    }
    v
}

pub fn task_line(map: &Map, id: NodeId) -> Option<String> {
    let n = &map.nodes[id];
    let mut parts = Vec::new();
    if let Some(o) = n.attr(TASK_OWNER) {
        parts.push(o.to_string());
    }
    match (n.attr(TASK_START), n.attr(TASK_END)) {
        (Some(a), Some(b)) => parts.push(format!("{} – {}", short_date(a), short_date(b))),
        (Some(a), None) => parts.push(crate::i18n::trf("ab {}", &[&short_date(a)])),
        (None, Some(b)) => parts.push(crate::i18n::trf("bis {}", &[&short_date(b)])),
        _ => {}
    }
    if let Some(p) = n.attr(TASK_PROGRESS) {
        parts.push(format!("{} %", p.trim_end_matches('%').trim()));
    }
    (!parts.is_empty()).then(|| parts.join("  ·  "))
}

/// Datum als „TT.MM.“; akzeptiert JJJJ-MM-TT und TT.MM.JJJJ.
pub fn parse_date(s: &str) -> Option<(i32, u32, u32)> {
    let s = s.trim();
    let (y, m, d): (i32, u32, u32) = if let Some((y, rest)) = s.split_once('-') {
        let (m, d) = rest.split_once('-')?;
        (y.parse().ok()?, m.parse().ok()?, d.parse().ok()?)
    } else {
        let mut it = s.split('.').filter(|x| !x.is_empty());
        let d = it.next()?.parse().ok()?;
        let m = it.next()?.parse().ok()?;
        let y = it.next()?.parse().ok()?;
        (y, m, d)
    };
    // nur plausible Daten – Tippfehler wie „20226“ sollen die Gantt-Ansicht nicht sprengen
    let days = match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 => 29,
        2 => 28,
        _ => return None,
    };
    ((1900..=2200).contains(&y) && (1..=days).contains(&d)).then_some((y, m, d))
}

pub fn day_number(y: i32, m: u32, d: u32) -> i64 {
    // Tage seit 1970-01-01 (proleptischer gregorianischer Kalender)
    let y = if m <= 2 { y - 1 } else { y } as i64;
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (m as i64 + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

fn short_date(s: &str) -> String {
    parse_date(s).map(|(_, m, d)| format!("{d:02}.{m:02}.")).unwrap_or_else(|| s.to_string())
}

/// Breite der zweiten Zeile (Tags und Aufgabe).
fn row2_width(map: &Map, id: NodeId, text_w: &dyn Fn(&str, f32, bool) -> f32) -> f32 {
    let n = &map.nodes[id];
    let mut w = 0.0;
    for t in n.tags() {
        w += text_w(&t, 11.0, false) + 14.0;
    }
    if let Some(tl) = task_line(map, id) {
        w += text_w(&tl, 11.5, false) + 4.0;
    }
    w
}

/// Größe eines Punkts. `lines` sind die umbrochenen Zeilen des angezeigten Texts.
pub fn measure(map: &Map, id: NodeId, depth: usize, lines: &[String], text_w: &dyn Fn(&str, f32, bool) -> f32, images: &dyn Images) -> (f32, f32) {
    with_node_font(map, id, || measure_inner(map, id, depth, lines, text_w, images))
}

fn measure_inner(map: &Map, id: NodeId, depth: usize, lines: &[String], text_w: &dyn Fn(&str, f32, bool) -> f32, images: &dyn Images) -> (f32, f32) {
    let n = &map.nodes[id];
    let fs = node_font(map, id, depth);
    let bold = is_bold(map, id, depth);
    let tw = lines.iter().map(|l| text_w(l, fs, bold)).fold(0.0f32, f32::max);
    let pad = node_pad(map, id, depth);
    let icons = icons_of(map, id).len() as f32 * ICON;
    let markers = markers_w(n);
    let r2 = row2_width(map, id, text_w);
    let img = image_box(map, id, images);
    let fb = formula_box(map, id, depth, text_w);
    let tb = table_box(map, id, text_w);
    // Bild links oder rechts neben dem Text statt darüber/darunter
    let side_img = img.filter(|_| matches!(mindfrei_core::imaging::position(n), "left" | "right"));
    let img = if side_img.is_some() { None } else { img };
    let w = (icons + tw + markers)
        .max(r2)
        .max(img.map(|i| i.0).unwrap_or(0.0))
        .max(fb.as_ref().map(|b| b.w).unwrap_or(0.0))
        .max(tb.as_ref().map(|t| t.1).unwrap_or(0.0))
        .max(if depth == 0 { 80.0 } else { 24.0 });
    let text_h = if n.text.trim().is_empty() && (fb.is_some() || tb.is_some() || img.is_some() || side_img.is_some()) { 0.0 } else { lines.len().max(1) as f32 * fs * 1.3 * mindfrei_core::look::line_spacing(n) };
    let h = text_h
        + if r2 > 0.0 { ROW2 } else { 0.0 }
        + img.map(|i| i.1 + 6.0).unwrap_or(0.0)
        + fb.as_ref().map(|b| b.asc + b.desc + 6.0).unwrap_or(0.0)
        + tb.as_ref().map(|t| t.2 + 6.0).unwrap_or(0.0);
    let (w, h) = match side_img {
        Some((iw, ih)) => (w + iw + 8.0, h.max(ih)),
        None => (w, h),
    };
    let w = w + 2.0 * pad.x;
    let h = h + 2.0 * pad.y;
    // eigene Breite/Mindesthöhe; Formen wie Raute und Ellipse brauchen Platz um den Text
    let w = n.prop_f32(crate::model::P_WIDTH).map_or(w, |fw| w.max(fw));
    let h = n.prop_f32(crate::model::P_HEIGHT).map_or(h, |fh| h.max(fh));
    shape_outer(node_shape(map, n), w, h)
}

/// Eigene Form eines Punkts; in der Blasen-Anordnung sind alle Punkte ohne eigene Form Ellipsen.
pub fn node_shape<'a>(map: &Map, n: &'a crate::model::Node) -> Option<&'a str> {
    n.prop(crate::model::P_SHAPE).or(if map.style.layout == LayoutKind::Bubble { Some("ellipse") } else { None })
}

fn markers_w(n: &crate::model::Node) -> f32 {
    (if n.note.is_empty() { 0.0 } else { 14.0 })
        + if n.link.is_some() { 14.0 } else { 0.0 }
        + if n.comments().is_empty() { 0.0 } else { 15.0 }
        + if n.prop(crate::model::P_ATTACH).is_some() { 13.0 } else { 0.0 }
        + if n.locked() { 13.0 } else { 0.0 }
        + if n.prop(crate::model::P_REMIND).is_some() { 13.0 } else { 0.0 }
}

// ---------- Farben ----------

/// Gespeicherte Astfarbe eines Punkts: eigene Farbe (ab Ebene 1) oder die seines Hauptasts.
fn branch_raw(map: &Map, id: NodeId) -> Option<&str> {
    if map.depth(id) >= 1 {
        if let Some(c) = map.nodes[id].color.as_deref() {
            return Some(c);
        }
    }
    map.nodes[map.branch_of(id)?].color.as_deref()
}

/// Hat der Ast „Keine Farbe“? Dann neutrale Linien und Hauptthemen ohne Füllung.
pub fn branch_uncolored(map: &Map, id: NodeId) -> bool {
    crate::theme::is_no_color(branch_raw(map, id))
}

pub fn branch_color(map: &Map, t: &Theme, id: NodeId) -> Color32 {
    match branch_raw(map, id) {
        Some(c) if crate::theme::is_no_color(Some(c)) => return mix(t.muted, t.text, 0.3),
        Some(c) => {
            if let Some(c) = parse_hex(c) {
                return c;
            }
        }
        None => {}
    }
    let Some(b) = map.branch_of(id) else { return t.root_fill };
    if !map.style.rainbow {
        return t.branches[0];
    }
    let idx = map.nodes[map.root].children.iter().position(|&c| c == b).unwrap_or(0);
    t.branches[idx % t.branches.len()]
}

/// Designvorlage wie in EdrawMind samt Farbschema, wenn die Map eine hat.
pub fn design_of(map: &Map) -> Option<(&'static mindfrei_core::edraw::D, &'static mindfrei_core::edraw::Pal)> {
    let d = mindfrei_core::edraw::design(map.style.design?)?;
    let pal = map.style.palette.and_then(mindfrei_core::edraw::palette).or_else(|| mindfrei_core::edraw::palette(d.palette))?;
    Some((d, pal))
}

/// Farbe eines Designs für einen Punkt: Akzentfarben wechseln je Hauptast (Regenbogen),
/// eine eigene Astfarbe ersetzt sie.
pub fn design_paint(map: &Map, id: NodeId, paint: mindfrei_core::edraw::P) -> Option<Color32> {
    let (d, pal) = design_of(map)?;
    if paint.is_accent() && map.depth(id) >= 1 {
        if let Some(c) = branch_raw(map, id) {
            if crate::theme::is_no_color(Some(c)) {
                return None;
            }
            if let Some(c) = parse_hex(c) {
                return Some(c);
            }
        }
    }
    let b = map.branch_of(id).and_then(|b| map.nodes[map.root].children.iter().position(|&c| c == b)).unwrap_or(0);
    // die Mitte behält ihre Farben, nur die Äste wechseln im Regenbogen
    let rainbow = if map.depth(id) >= 1 { d.shift(b) } else { d.rainbow.then_some(mindfrei_core::edraw::ROOT) };
    paint.resolve(pal, rainbow, d.cycle)
}

pub fn mix(a: Color32, b: Color32, f: f32) -> Color32 {
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * f).round() as u8;
    Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}

// ---------- Kanten ----------

pub use crate::route::edge_points;

/// Punkt auf halber Länge eines mehrteiligen Wegs.
pub fn path_middle(path: &[[Pos2; 4]]) -> Pos2 {
    let pts: Vec<Pos2> = path.iter().flat_map(|c| bezier_points(*c, 16)).collect();
    let total: f32 = pts.windows(2).map(|w| w[0].distance(w[1])).sum();
    let mut acc = 0.0;
    for w in pts.windows(2) {
        let d = w[0].distance(w[1]);
        if acc + d >= total / 2.0 && d > 0.0 {
            return w[0] + (w[1] - w[0]) * ((total / 2.0 - acc) / d);
        }
        acc += d;
    }
    pts.first().copied().unwrap_or(Pos2::ZERO)
}

/// Griff an einer ausgewählten Beziehung: Beschriftung, Anfang, Ende oder Mittelstück.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArrowPart {
    Label,
    From,
    To,
    Mid,
}

/// Was ein Ziehpunkt biegt: den Ast zu einem Punkt oder eine Beziehung.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BendTarget {
    Node(NodeId),
    Arrow(usize),
}

// ---------- Symbole ----------

/// Bildet Punkte des 16er-Rasters, um `deg` Grad im Uhrzeigersinn um die Mitte gedreht, auf `c` ab.
fn rotator(c: Pos2, s: f32, deg: f32) -> impl Fn(f32, f32) -> Pos2 {
    let (sn, cs) = deg.to_radians().sin_cos();
    move |x: f32, y: f32| {
        let (dx, dy) = ((x - 8.0) * s / 16.0, (y - 8.0) * s / 16.0);
        pos2(c.x + dx * cs - dy * sn, c.y + dx * sn + dy * cs)
    }
}

/// Zacken eines fünfzackigen Sterns (außen, innen im Wechsel), Spitze oben.
fn star_points(c: Pos2, r: f32) -> Vec<Pos2> {
    (0..10)
        .map(|k| {
            let a = -std::f32::consts::FRAC_PI_2 + std::f32::consts::TAU * k as f32 / 10.0;
            let rr = if k % 2 == 0 { r } else { r * 0.45 };
            pos2(c.x + rr * a.cos(), c.y + rr * a.sin() + r * 0.08)
        })
        .collect()
}

/// Konvexe Teilstücke eines Sterns: das innere Fünfeck und die fünf Zacken.
fn star_pieces(c: Pos2, r: f32) -> Vec<Vec<Pos2>> {
    let p = star_points(c, r);
    let mut v = vec![(0..5).map(|k| p[2 * k + 1]).collect::<Vec<_>>()];
    for k in 0..5 {
        v.push(vec![p[(2 * k + 9) % 10], p[2 * k], p[2 * k + 1]]);
    }
    v
}

/// Schneidet ein konvexes Vieleck an der Senkrechten `x = xmax` ab (behält die linke Seite).
fn clip_left(pts: &[Pos2], xmax: f32) -> Vec<Pos2> {
    let mut out = Vec::new();
    for i in 0..pts.len() {
        let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
        if a.x <= xmax {
            out.push(a);
        }
        if (a.x <= xmax) != (b.x <= xmax) {
            let t = (xmax - a.x) / (b.x - a.x);
            out.push(pos2(xmax, a.y + (b.y - a.y) * t));
        }
    }
    out
}

const PRIO: [u32; 10] = [0xE5484D, 0xF2811D, 0xF2C230, 0x2BA471, 0x2F7DD1, 0x8E6BD8, 0x16A3A3, 0x8D6E4C, 0x6B7785, 0x2E3440];

/// Farben der Beteiligten (Person 1 bis 7).
const AVATAR: [u32; 7] = [0xE5484D, 0x2F7DD1, 0x2BA471, 0xF2811D, 0x8E6BD8, 0x16A3A3, 0xD6477F];

fn hex(v: u32) -> Color32 {
    Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

thread_local! {
    /// Lage der gezeichneten Symbole (Bildschirm) im letzten Bild der Arbeitsfläche, für Klicks
    static ICON_HITS: std::cell::RefCell<Vec<(Rect, NodeId, String)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Welches Symbol liegt unter dem Zeiger (aus dem letzten Bild)?
pub fn icon_hit(pos: Pos2) -> Option<(NodeId, String)> {
    ICON_HITS.with(|h| h.borrow().iter().find(|(r, _, _)| r.contains(pos)).map(|(_, id, n)| (*id, n.clone())))
}

/// Zeichnet ein Symbol mittig auf `c` mit Durchmesser `s`.
pub fn paint_icon(pen: &mut dyn Pen, name: &str, c: Pos2, s: f32) {
    let r = s / 2.0;
    let white = Color32::WHITE;
    let pt = |x: f32, y: f32| pos2(c.x + (x - 8.0) * s / 16.0, c.y + (y - 8.0) * s / 16.0);
    let w = (s / 16.0 * 1.4).max(1.0);
    match name {
        n if n.starts_with("full-") => {
            let i: usize = n[5..].parse().unwrap_or(1);
            pen.circle(c, r, hex(PRIO[(i.max(1) - 1) % PRIO.len()]), None);
            pen.text(c, Align2::CENTER_CENTER, &i.to_string(), if i >= 10 { s * 0.55 } else { s * 0.68 }, true, white);
        }
        "todo-open" | "todo-done" => {
            let b = Rect::from_center_size(c, vec2(s * 0.8, s * 0.8));
            if name == "todo-done" {
                pen.rect(b, s * 0.14, hex(0x2BA471), None);
                pen.polyline(&[pt(4.6, 8.3), pt(7.0, 10.8), pt(11.6, 5.6)], w * 1.3, white, false);
            } else {
                pen.rect(b, s * 0.14, white, Some((w, hex(0x8A94A6))));
            }
        }
        n if n.starts_with("month-") || n.starts_with("day-") => {
            let k: usize = n.rsplit('-').next().and_then(|x| x.parse().ok()).unwrap_or(1);
            let month = n.starts_with("month-");
            let label = if month {
                const M: [&str; 12] = ["Jan", "Feb", "Mär", "Apr", "Mai", "Jun", "Jul", "Aug", "Sep", "Okt", "Nov", "Dez"];
                crate::i18n::trc("Monat", M[(k.max(1) - 1) % 12])
            } else {
                const D: [&str; 7] = ["Mo", "Di", "Mi", "Do", "Fr", "Sa", "So"];
                crate::i18n::trc("Wochentag", D[(k.max(1) - 1) % 7])
            };
            let col = if month { hex(0x2BA471) } else if k >= 6 { hex(0xE5484D) } else { hex(0xF2811D) };
            let b = Rect::from_center_size(c, vec2(s, s));
            pen.rect(b, s * 0.2, col, None);
            pen.rect(Rect::from_min_size(b.min, vec2(s, s * 0.18)), s * 0.1, mix(col, Color32::BLACK, 0.2), None);
            let fs = if label.chars().count() > 2 { s * 0.4 } else { s * 0.5 };
            pen.text(pos2(c.x, c.y + s * 0.07), Align2::CENTER_CENTER, label, fs, true, white);
        }
        n if n.starts_with("avatar-") => {
            let k: usize = n[7..].parse().unwrap_or(1);
            pen.circle(c, r, hex(AVATAR[(k.max(1) - 1) % AVATAR.len()]), None);
            pen.circle(pt(8.0, 6.0), s * 0.17, white, None);
            let body: Vec<Pos2> = (0..=12).map(|i| {
                let a = std::f32::consts::PI + std::f32::consts::PI * i as f32 / 12.0;
                pt(8.0 + 4.6 * a.cos(), 13.4 + 4.0 * a.sin())
            }).collect();
            pen.polygon(&body, white);
        }
        n if n.ends_with('%') => {
            let p: f32 = n.trim_end_matches('%').parse().unwrap_or(0.0);
            let col = hex(0x2BA471);
            pen.circle(c, r, white, Some((w, col)));
            if p >= 100.0 {
                pen.circle(c, r - w, col, None);
                pen.polyline(&[pt(4.5, 8.5), pt(7.0, 11.0), pt(11.5, 5.5)], w * 1.2, white, false);
            } else if p > 0.0 {
                let a1 = std::f32::consts::TAU * p / 100.0;
                let mut pts = vec![c];
                let steps = (p / 5.0).max(2.0) as usize;
                for k in 0..=steps {
                    let a = -std::f32::consts::FRAC_PI_2 + a1 * k as f32 / steps as f32;
                    pts.push(pos2(c.x + (r - w * 1.5) * a.cos(), c.y + (r - w * 1.5) * a.sin()));
                }
                // konvexe Teilstücke zeichnen
                for k in 1..pts.len() - 1 {
                    pen.polygon(&[c, pts[k], pts[k + 1]], col);
                }
            }
        }
        n if n.starts_with("flag") => {
            let col = match n {
                "flag-orange" => hex(0xF2811D),
                "flag-yellow" => hex(0xE8B923),
                "flag-green" => hex(0x2BA471),
                "flag-blue" => hex(0x2F7DD1),
                "flag-pink" => hex(0xE0569B),
                "flag-purple" => hex(0x8E6BD8),
                "flag-black" => hex(0x333333),
                _ => hex(0xE5484D),
            };
            pen.polyline(&[pt(4.0, 15.0), pt(4.0, 2.0)], w, hex(0x555555), false);
            pen.polygon(&[pt(4.0, 2.5), pt(13.5, 5.5), pt(4.0, 9.0)], col);
        }
        n if n.starts_with("arrow-") => {
            let gray = n.starts_with("arrow-gray-");
            let dir = n.trim_start_matches("arrow-gray-").trim_start_matches("arrow-");
            let (deg, col) = match dir {
                "up" => (0.0, 0x2BA471),
                "up-right" => (45.0, 0x8DBF3F),
                "right" => (90.0, 0xE8B923),
                "down-right" => (135.0, 0xF2811D),
                _ => (180.0, 0xE5484D),
            };
            let col = if gray { hex(0x7D8790) } else { hex(col) };
            let rot = rotator(c, s, deg);
            pen.polygon(&[rot(8.0, 1.0), rot(14.5, 8.0), rot(1.5, 8.0)], col);
            pen.polygon(&[rot(5.6, 7.5), rot(10.4, 7.5), rot(10.4, 15.0), rot(5.6, 15.0)], col);
        }
        "trend-up" => pen.polygon(&[pt(8.0, 2.5), pt(14.5, 13.0), pt(1.5, 13.0)], hex(0x2BA471)),
        "trend-down" => pen.polygon(&[pt(1.5, 3.0), pt(14.5, 3.0), pt(8.0, 13.5)], hex(0xE5484D)),
        "trend-flat" => pen.rect(Rect::from_min_max(pt(2.0, 6.0), pt(14.0, 10.0)), 1.0, hex(0xE8B923), None),
        n if n.starts_with("light-") || n.starts_with("dot-") => {
            let col = match n {
                "light-green" => 0x2BA471,
                "light-yellow" => 0xF2C230,
                "light-red" | "dot-red" => 0xE5484D,
                "dot-pink" => 0xF0959A,
                "dot-gray" => 0x9AA3AD,
                _ => 0x2E2E2E,
            };
            // Punkte etwas kleiner als Ampellichter, damit beide Sätze unterscheidbar bleiben
            pen.circle(c, if n.starts_with("dot-") { r * 0.84 } else { r * 0.94 }, hex(col), None);
        }
        n if n.starts_with("lamp-") => {
            let col = match n {
                "lamp-green" => 0x2BA471,
                "lamp-yellow" => 0xF2C230,
                _ => 0xE5484D,
            };
            pen.circle(c, r, hex(0x2E2E2E), None);
            pen.circle(c, r * 0.68, hex(col), None);
        }
        "sign-green" => pen.circle(c, r, hex(0x2BA471), None),
        "sign-yellow" => pen.polygon(&[pt(8.0, 1.5), pt(15.0, 14.0), pt(1.0, 14.0)], hex(0xF2C230)),
        "sign-red" => pen.polygon(&[pt(8.0, 0.8), pt(15.2, 8.0), pt(8.0, 15.2), pt(0.8, 8.0)], hex(0xE5484D)),
        "circle-exclaim" | "info" => {
            let (col, ch) = if name == "info" { (0x2F7DD1, "i") } else { (0xE8A317, "!") };
            pen.circle(c, r, hex(col), None);
            pen.text(c, Align2::CENTER_CENTER, ch, s * 0.72, true, white);
        }
        "mark-check" => pen.polyline(&[pt(2.0, 8.5), pt(6.0, 12.8), pt(14.0, 3.2)], w * 2.0, hex(0x2BA471), false),
        "mark-cross" => {
            pen.polyline(&[pt(3.0, 3.0), pt(13.0, 13.0)], w * 2.0, hex(0xE5484D), false);
            pen.polyline(&[pt(13.0, 3.0), pt(3.0, 13.0)], w * 2.0, hex(0xE5484D), false);
        }
        "mark-exclaim" => {
            let col = hex(0xE8A317);
            pen.polygon(&[pt(6.2, 1.0), pt(9.8, 1.0), pt(9.0, 10.5), pt(7.0, 10.5)], col);
            pen.circle(pt(8.0, 13.6), s * 0.12, col, None);
        }
        "star-empty" | "star-half" | "star-full" => {
            let gold = hex(0xF2B01E);
            let pts = star_points(c, r);
            if name != "star-empty" {
                for piece in star_pieces(c, r) {
                    let piece = if name == "star-half" { clip_left(&piece, c.x) } else { piece };
                    if piece.len() >= 3 {
                        pen.polygon(&piece, gold);
                    }
                }
            }
            let mut ring = pts.clone();
            ring.push(pts[0]);
            pen.polyline(&ring, w * 0.8, gold, false);
        }
        n if n.starts_with("star-") => {
            let col = match n {
                "star-red" => 0xE5484D,
                "star-orange" => 0xF2811D,
                "star-green" => 0x2BA471,
                "star-blue" => 0x2F7DD1,
                _ => 0x8E6BD8,
            };
            for piece in star_pieces(c, r) {
                pen.polygon(&piece, hex(col));
            }
        }
        n if n.starts_with("bars-") => {
            let k: usize = n[5..].parse().unwrap_or(0);
            for i in 0..4 {
                let x = 1.5 + i as f32 * 3.6;
                let top = 11.0 - i as f32 * 3.0;
                let col = if i < k { hex(0x2F7DD1) } else { hex(0xC5CCD4) };
                pen.rect(Rect::from_min_max(pt(x, top), pt(x + 2.6, 15.0)), 0.5, col, None);
            }
        }
        n if n.starts_with("quarter-") => {
            let k: usize = n[8..].parse().unwrap_or(0);
            let dark = hex(0x3F4A55);
            pen.circle(c, r, white, Some((w, dark)));
            if k >= 4 {
                pen.circle(c, r, dark, None);
            } else {
                // je Viertel ein konvexes Tortenstück
                let rr = r - w * 0.5;
                for q in 0..k {
                    let mut wedge = vec![c];
                    for j in 0..=6 {
                        let a = -std::f32::consts::FRAC_PI_2 + std::f32::consts::FRAC_PI_2 * (q as f32 + j as f32 / 6.0);
                        wedge.push(pos2(c.x + rr * a.cos(), c.y + rr * a.sin()));
                    }
                    pen.polygon(&wedge, dark);
                }
            }
        }
        n if n.starts_with("boxes-") => {
            let k: usize = n[6..].parse().unwrap_or(0);
            for (i, (x, y)) in [(1.5, 1.5), (8.5, 1.5), (1.5, 8.5), (8.5, 8.5)].into_iter().enumerate() {
                let r = Rect::from_min_max(pt(x, y), pt(x + 6.0, y + 6.0));
                if i < k {
                    pen.rect(r, 1.0, hex(0x2F7DD1), None);
                } else {
                    pen.rect(r, 1.0, white, Some((w * 0.7, hex(0x9AA3AD))));
                }
            }
        }
        "heart" => {
            let col = hex(0xE5484D);
            pen.circle(pt(5.0, 5.8), s * 0.24, col, None);
            pen.circle(pt(11.0, 5.8), s * 0.24, col, None);
            pen.polygon(&[pt(1.35, 7.0), pt(14.65, 7.0), pt(8.0, 14.5)], col);
        }
        "lightning" => {
            let col = hex(0xF2A81D);
            pen.polygon(&[pt(10.5, 0.8), pt(3.0, 9.2), pt(9.2, 9.2)], col);
            pen.polygon(&[pt(6.8, 6.8), pt(13.0, 6.8), pt(5.5, 15.2)], col);
        }
        "thumb-up" | "thumb-down" => {
            let (col, deg) = if name == "thumb-up" { (0x2BA471, 0.0) } else { (0xE5484D, 180.0) };
            let rot = rotator(c, s, deg);
            let col = hex(col);
            pen.polygon(&[rot(1.5, 7.5), rot(4.5, 7.5), rot(4.5, 15.0), rot(1.5, 15.0)], col);
            pen.polygon(&[rot(5.5, 7.5), rot(8.0, 1.2), rot(10.0, 1.8), rot(9.5, 7.0)], col);
            pen.polygon(&[rot(5.5, 7.0), rot(14.0, 7.0), rot(13.0, 15.0), rot(5.5, 15.0)], col);
        }
        "smiley-laugh" | "smiley-surprise" | "smiley-angry" => {
            let col = match name {
                "smiley-laugh" => hex(0x2BA471),
                "smiley-surprise" => hex(0x2F7DD1),
                _ => hex(0xD9480F),
            };
            pen.circle(c, r, col, None);
            pen.circle(pt(5.8, 6.0), s * 0.07, white, None);
            pen.circle(pt(10.2, 6.0), s * 0.07, white, None);
            match name {
                "smiley-laugh" => {
                    let mut m = vec![pt(4.0, 8.8)];
                    for j in 0..=8 {
                        let a = std::f32::consts::PI * j as f32 / 8.0;
                        m.push(pt(8.0 + 4.0 * a.cos(), 8.8 + 3.6 * a.sin()));
                    }
                    pen.polygon(&m, white);
                }
                "smiley-surprise" => pen.circle(pt(8.0, 11.0), s * 0.14, white, None),
                _ => {
                    pen.polyline(&[pt(3.8, 3.6), pt(7.0, 5.0)], w, white, false);
                    pen.polyline(&[pt(12.2, 3.6), pt(9.0, 5.0)], w, white, false);
                    pen.polyline(&[pt(5.0, 12.0), pt(8.0, 10.0), pt(11.0, 12.0)], w, white, false);
                }
            }
        }
        "female1" => {
            pen.circle(pt(8.0, 4.6), s * 0.19, hex(0xE0569B), None);
            pen.polygon(&[pt(8.0, 7.5), pt(13.5, 15.0), pt(2.5, 15.0)], hex(0xE0569B));
        }
        "group" => {
            let back = hex(0x8AA9CC);
            pen.circle(pt(4.0, 4.5), s * 0.15, back, None);
            pen.circle(pt(12.0, 4.5), s * 0.15, back, None);
            pen.polygon(&[pt(0.5, 12.0), pt(1.5, 7.8), pt(6.5, 7.8), pt(7.5, 12.0)], back);
            pen.polygon(&[pt(8.5, 12.0), pt(9.5, 7.8), pt(14.5, 7.8), pt(15.5, 12.0)], back);
            pen.circle(pt(8.0, 6.6), s * 0.18, hex(0x2F7DD1), None);
            pen.polygon(&[pt(3.5, 15.5), pt(5.0, 10.5), pt(11.0, 10.5), pt(12.5, 15.5)], hex(0x2F7DD1));
        }
        "phone" => {
            let col = hex(0x5A6B7D);
            pen.rect(Rect::from_min_max(pt(4.0, 1.0), pt(12.0, 15.0)), s * 0.1, col, None);
            pen.rect(Rect::from_min_max(pt(5.3, 2.8), pt(10.7, 11.5)), 0.5, white, None);
            pen.circle(pt(8.0, 13.2), s * 0.06, white, None);
        }
        "home" => {
            let col = hex(0xD9480F);
            pen.polygon(&[pt(8.0, 1.0), pt(15.5, 8.0), pt(0.5, 8.0)], col);
            pen.rect(Rect::from_min_max(pt(2.8, 7.5), pt(13.2, 15.0)), 0.5, hex(0x5A6B7D), None);
            pen.rect(Rect::from_min_max(pt(6.6, 10.0), pt(9.4, 15.0)), 0.5, white, None);
        }
        "pencil" => {
            let rot = rotator(c, s, 45.0);
            pen.polygon(&[rot(5.8, 4.0), rot(10.2, 4.0), rot(10.2, 12.0), rot(5.8, 12.0)], hex(0xF2B01E));
            pen.polygon(&[rot(5.8, 1.0), rot(10.2, 1.0), rot(10.2, 3.6), rot(5.8, 3.6)], hex(0xE0569B));
            pen.polygon(&[rot(5.8, 12.0), rot(10.2, 12.0), rot(8.0, 15.8)], hex(0x5A4632));
        }
        "password" => {
            let col = hex(0xC99A1A);
            pen.circle(pt(4.8, 8.0), s * 0.23, col, None);
            pen.circle(pt(4.8, 8.0), s * 0.09, white, None);
            pen.rect(Rect::from_min_max(pt(7.5, 7.0), pt(15.0, 9.0)), 0.3, col, None);
            pen.rect(Rect::from_min_max(pt(11.0, 9.0), pt(12.5, 12.0)), 0.3, col, None);
            pen.rect(Rect::from_min_max(pt(13.5, 9.0), pt(15.0, 11.0)), 0.3, col, None);
        }
        "encrypted" => {
            let dark = hex(0x5A6B7D);
            let mut arc = Vec::new();
            for j in 0..=10 {
                let a = std::f32::consts::PI + std::f32::consts::PI * j as f32 / 10.0;
                arc.push(pt(8.0 + 3.6 * a.cos(), 6.8 + 4.6 * a.sin()));
            }
            arc.insert(0, pt(4.4, 7.5));
            arc.push(pt(11.6, 7.5));
            pen.polyline(&arc, w * 1.3, dark, false);
            pen.rect(Rect::from_min_max(pt(2.0, 7.0), pt(14.0, 15.0)), s * 0.08, hex(0xF2B01E), None);
            pen.circle(pt(8.0, 10.4), s * 0.08, dark, None);
            pen.rect(Rect::from_min_max(pt(7.4, 10.4), pt(8.6, 13.0)), 0.2, dark, None);
        }
        "money" => {
            let col = hex(0x2BA471);
            pen.rect(Rect::from_min_max(pt(0.5, 3.5), pt(15.5, 12.5)), s * 0.06, col, None);
            pen.circle(c, s * 0.17, white, None);
            pen.circle(c, s * 0.09, col, None);
        }
        "bell" => {
            let col = hex(0xF2B01E);
            pen.circle(pt(8.0, 6.5), s * 0.28, col, None);
            pen.polygon(&[pt(3.5, 6.5), pt(12.5, 6.5), pt(14.0, 12.5), pt(2.0, 12.5)], col);
            pen.circle(pt(8.0, 14.0), s * 0.11, hex(0x8A6A10), None);
        }
        "pin" => {
            let col = hex(0xE5484D);
            pen.polygon(&[pt(3.2, 7.0), pt(12.8, 7.0), pt(8.0, 15.5)], col);
            pen.circle(pt(8.0, 6.0), s * 0.31, col, None);
            pen.circle(pt(8.0, 6.0), s * 0.12, white, None);
        }
        "target" => {
            let col = hex(0xE5484D);
            pen.circle(c, r, col, None);
            pen.circle(c, r * 0.68, white, None);
            pen.circle(c, r * 0.4, col, None);
        }
        "trophy" => {
            let col = hex(0xF2B01E);
            pen.circle(pt(3.2, 5.0), s * 0.15, Color32::TRANSPARENT, Some((w, col)));
            pen.circle(pt(12.8, 5.0), s * 0.15, Color32::TRANSPARENT, Some((w, col)));
            pen.polygon(&[pt(3.5, 1.5), pt(12.5, 1.5), pt(11.0, 8.5), pt(5.0, 8.5)], col);
            pen.circle(pt(8.0, 7.5), s * 0.19, col, None);
            pen.rect(Rect::from_min_max(pt(7.0, 9.0), pt(9.0, 12.5)), 0.2, col, None);
            pen.rect(Rect::from_min_max(pt(4.0, 12.5), pt(12.0, 15.0)), 0.8, hex(0x8A6A10), None);
        }
        "launch" => {
            let rot = rotator(c, s, 45.0);
            pen.polygon(&[rot(6.0, 10.5), rot(3.0, 14.0), rot(6.0, 14.0)], hex(0xE5484D));
            pen.polygon(&[rot(10.0, 10.5), rot(13.0, 14.0), rot(10.0, 14.0)], hex(0xE5484D));
            pen.polygon(&[rot(6.5, 13.5), rot(9.5, 13.5), rot(8.0, 16.0)], hex(0xF2811D));
            pen.polygon(&[rot(6.0, 4.5), rot(10.0, 4.5), rot(10.0, 13.5), rot(6.0, 13.5)], hex(0x9AA3AD));
            pen.polygon(&[rot(8.0, 0.0), rot(10.0, 4.6), rot(6.0, 4.6)], hex(0xE5484D));
            pen.circle(rot(8.0, 7.5), s * 0.09, hex(0x2F7DD1), None);
        }
        n if n.starts_with("ind-") => paint_industry(pen, n, c, s),
        n if n.starts_with("safe-") => paint_safety(pen, n, c, s),
        "yes" => {
            pen.circle(c, r, hex(0xE5484D), None);
            pen.text(c, Align2::CENTER_CENTER, "!", s * 0.75, true, white);
        }
        "help" => {
            pen.circle(c, r, hex(0x2F7DD1), None);
            pen.text(c, Align2::CENTER_CENTER, "?", s * 0.72, true, white);
        }
        "idea" => {
            pen.circle(pt(8.0, 6.5), r * 0.72, hex(0xF2C230), None);
            pen.rect(Rect::from_min_max(pt(6.0, 11.0), pt(10.0, 14.5)), 1.0, hex(0x8A8A8A), None);
        }
        "button_ok" => {
            pen.circle(c, r, hex(0x2BA471), None);
            pen.polyline(&[pt(4.5, 8.5), pt(7.0, 11.0), pt(11.5, 5.5)], w * 1.3, white, false);
        }
        "button_cancel" => {
            pen.circle(c, r, hex(0xE5484D), None);
            pen.polyline(&[pt(5.0, 5.0), pt(11.0, 11.0)], w * 1.3, white, false);
            pen.polyline(&[pt(11.0, 5.0), pt(5.0, 11.0)], w * 1.3, white, false);
        }
        "messagebox_warning" => {
            pen.polygon(&[pt(8.0, 1.5), pt(15.0, 14.5), pt(1.0, 14.5)], hex(0xF2C230));
            pen.text(pt(8.0, 9.8), Align2::CENTER_CENTER, "!", s * 0.6, true, hex(0x333333));
        }
        "stop-sign" => {
            let pts: Vec<Pos2> = (0..8)
                .map(|k| {
                    let a = std::f32::consts::TAU * (k as f32 + 0.5) / 8.0;
                    pos2(c.x + r * a.cos(), c.y + r * a.sin())
                })
                .collect();
            pen.polygon(&pts, hex(0xD63B3B));
            pen.polyline(&[pt(4.5, 8.0), pt(11.5, 8.0)], w * 1.4, white, false);
        }
        "bookmark" => {
            for piece in star_pieces(c, r) {
                pen.polygon(&piece, hex(0xF2C230));
            }
        }
        "smiley-good" | "smiley-neutral" | "smily_bad" => {
            let col = match name {
                "smiley-good" => hex(0x2BA471),
                "smiley-neutral" => hex(0xE8B923),
                _ => hex(0xE5484D),
            };
            pen.circle(c, r, col, None);
            pen.circle(pt(5.8, 6.3), s * 0.07, white, None);
            pen.circle(pt(10.2, 6.3), s * 0.07, white, None);
            let mouth = match name {
                "smiley-good" => vec![pt(5.0, 9.5), pt(8.0, 11.8), pt(11.0, 9.5)],
                "smiley-neutral" => vec![pt(5.0, 10.5), pt(11.0, 10.5)],
                _ => vec![pt(5.0, 11.5), pt(8.0, 9.5), pt(11.0, 11.5)],
            };
            pen.polyline(&mouth, w, white, false);
        }
        "calendar" => {
            pen.rect(Rect::from_min_max(pt(2.0, 3.0), pt(14.0, 14.5)), 1.5, white, Some((w, hex(0x5A6B7D))));
            pen.rect(Rect::from_min_max(pt(2.0, 3.0), pt(14.0, 6.5)), 1.5, hex(0xE5484D), None);
        }
        "clock" => {
            pen.circle(c, r, white, Some((w, hex(0x5A6B7D))));
            pen.polyline(&[pt(8.0, 4.0), pt(8.0, 8.0), pt(11.0, 10.0)], w, hex(0x5A6B7D), false);
        }
        "male1" => {
            pen.circle(pt(8.0, 5.0), s * 0.19, hex(0x2F7DD1), None);
            pen.polygon(&[pt(3.0, 15.0), pt(4.5, 10.0), pt(11.5, 10.0), pt(13.0, 15.0)], hex(0x2F7DD1));
        }
        "attach" => {
            pen.polyline(&[pt(10.5, 4.0), pt(10.5, 11.5), pt(8.0, 14.0), pt(5.5, 11.5), pt(5.5, 3.5), pt(7.5, 1.5), pt(9.0, 3.0), pt(9.0, 11.0)], w, hex(0x5A6B7D), false);
        }
        "Mail" => {
            pen.rect(Rect::from_min_max(pt(1.5, 4.0), pt(14.5, 13.0)), 1.0, white, Some((w, hex(0x2F7DD1))));
            pen.polyline(&[pt(1.5, 4.5), pt(8.0, 9.5), pt(14.5, 4.5)], w, hex(0x2F7DD1), false);
        }
        "list" => {
            for y in [4.0, 8.0, 12.0] {
                pen.circle(pt(3.0, y), s * 0.07, hex(0x5A6B7D), None);
                pen.polyline(&[pt(5.5, y), pt(14.0, y)], w, hex(0x5A6B7D), false);
            }
        }
        _ => {
            pen.circle(c, r * 0.8, Color32::TRANSPARENT, Some((w, hex(0x8A8A8A))));
        }
    }
}

/// Flamme auf dem 16er-Raster um (`x`, `y`) mit Größe `k` (1 = ganze Fläche).
fn flame(pen: &mut dyn Pen, pt: &dyn Fn(f32, f32) -> Pos2, x: f32, y: f32, k: f32, s: f32, col: Color32) {
    pen.circle(pt(x, y + 2.0 * k), s / 16.0 * 3.0 * k, col, None);
    pen.polygon(&[pt(x - 2.9 * k, y + 1.6 * k), pt(x + 0.6 * k, y - 5.0 * k), pt(x + 2.9 * k, y + 1.6 * k)], col);
    // seitliche Zunge, damit die Flamme nicht wie ein Tropfen aussieht
    pen.polygon(&[pt(x - 3.0 * k, y + 2.4 * k), pt(x - 3.4 * k, y - 2.6 * k), pt(x - 0.8 * k, y + 0.4 * k)], col);
    pen.polygon(&[pt(x + 1.2 * k, y + 0.6 * k), pt(x + 3.6 * k, y - 1.8 * k), pt(x + 3.0 * k, y + 2.4 * k)], col);
}

/// Kleine Person (Kopf und Körper) mit Mitte bei (`x`, `y`).
fn person(pen: &mut dyn Pen, pt: &dyn Fn(f32, f32) -> Pos2, x: f32, y: f32, s: f32, col: Color32) {
    pen.circle(pt(x, y - 3.0), s * 0.11, col, None);
    pen.polygon(&[pt(x - 2.6, y + 4.0), pt(x - 1.8, y - 0.8), pt(x + 1.8, y - 0.8), pt(x + 2.6, y + 4.0)], col);
}

/// Symbole der Gruppe „Industrie“.
fn paint_industry(pen: &mut dyn Pen, name: &str, c: Pos2, s: f32) {
    let r = s / 2.0;
    let white = Color32::WHITE;
    let pt = |x: f32, y: f32| pos2(c.x + (x - 8.0) * s / 16.0, c.y + (y - 8.0) * s / 16.0);
    let w = (s / 16.0 * 1.4).max(1.0);
    let steel = hex(0x5A6B7D);
    let orange = hex(0xF2811D);
    match name {
        "ind-gear" => {
            for k in 0..8 {
                let rot = rotator(c, s, k as f32 * 45.0);
                pen.polygon(&[rot(6.6, 0.4), rot(9.4, 0.4), rot(9.8, 4.0), rot(6.2, 4.0)], steel);
            }
            pen.circle(c, r * 0.72, steel, None);
            pen.circle(c, r * 0.3, white, None);
        }
        "ind-factory" => {
            let col = hex(0x6B7785);
            pen.rect(Rect::from_min_max(pt(11.0, 1.0), pt(13.5, 8.0)), 0.3, col, None);
            for x in [0.5, 5.0] {
                pen.polygon(&[pt(x, 9.0), pt(x, 5.0), pt(x + 4.5, 9.0)], col);
            }
            pen.rect(Rect::from_min_max(pt(0.5, 8.5), pt(15.5, 15.0)), 0.3, col, None);
            for x in [2.0, 6.0, 10.0] {
                pen.rect(Rect::from_min_max(pt(x, 10.5), pt(x + 2.0, 12.5)), 0.2, hex(0xF2C230), None);
            }
        }
        "ind-wrench" => {
            let rot = rotator(c, s, 45.0);
            pen.polygon(&[rot(6.8, 6.0), rot(9.2, 6.0), rot(9.2, 15.5), rot(6.8, 15.5)], steel);
            pen.circle(rot(8.0, 4.2), s * 0.24, steel, None);
            pen.polygon(&[rot(6.6, 0.0), rot(9.4, 0.0), rot(9.4, 4.0), rot(6.6, 4.0)], white);
        }
        "ind-hammer" => {
            let rot = rotator(c, s, 45.0);
            pen.polygon(&[rot(7.0, 5.0), rot(9.0, 5.0), rot(9.0, 15.8), rot(7.0, 15.8)], hex(0x9C6B3C));
            pen.polygon(&[rot(3.0, 1.2), rot(13.0, 1.2), rot(13.0, 5.6), rot(3.0, 5.6)], steel);
        }
        "ind-robot" => {
            pen.rect(Rect::from_min_max(pt(1.5, 13.0), pt(8.5, 15.5)), 0.5, steel, None);
            pen.polyline(&[pt(5.0, 13.0), pt(4.0, 6.0), pt(11.5, 3.5)], w * 2.0, orange, false);
            pen.circle(pt(4.0, 6.0), s * 0.12, steel, None);
            pen.circle(pt(5.0, 13.0), s * 0.12, steel, None);
            pen.polyline(&[pt(12.0, 2.0), pt(12.0, 3.6), pt(14.5, 3.6)], w, steel, false);
            pen.polyline(&[pt(12.0, 5.2), pt(12.0, 3.6)], w, steel, false);
        }
        "ind-conveyor" => {
            pen.rect(Rect::from_min_max(pt(0.5, 9.5), pt(15.5, 14.5)), s * 0.15, steel, None);
            for x in [3.0, 8.0, 13.0] {
                pen.circle(pt(x, 12.0), s * 0.1, white, None);
            }
            pen.rect(Rect::from_min_max(pt(5.0, 3.5), pt(11.0, 9.0)), 0.5, hex(0xC8964E), None);
        }
        "ind-forklift" => {
            let col = hex(0xF2B01E);
            pen.polyline(&[pt(1.5, 1.0), pt(1.5, 13.5), pt(0.0, 13.5)], w, steel, false);
            pen.polyline(&[pt(1.5, 13.5), pt(-0.2, 13.5)], w, steel, false);
            pen.rect(Rect::from_min_max(pt(3.0, 7.0), pt(14.5, 12.5)), 0.8, col, None);
            pen.polyline(&[pt(6.0, 7.0), pt(7.5, 2.0), pt(12.0, 2.0), pt(12.0, 7.0)], w, steel, false);
            pen.circle(pt(5.5, 13.0), s * 0.15, hex(0x2E2E2E), None);
            pen.circle(pt(12.0, 13.0), s * 0.15, hex(0x2E2E2E), None);
        }
        "ind-truck" => {
            pen.rect(Rect::from_min_max(pt(0.5, 3.0), pt(10.5, 12.0)), 0.5, hex(0x2F7DD1), None);
            pen.polygon(&[pt(11.0, 6.0), pt(13.5, 6.0), pt(15.5, 9.0), pt(15.5, 12.0), pt(11.0, 12.0)], hex(0x5A6B7D));
            pen.circle(pt(4.0, 12.8), s * 0.14, hex(0x2E2E2E), None);
            pen.circle(pt(12.8, 12.8), s * 0.14, hex(0x2E2E2E), None);
        }
        "ind-package" => {
            let col = hex(0xC8964E);
            pen.rect(Rect::from_min_max(pt(1.5, 2.5), pt(14.5, 14.5)), 0.8, col, None);
            pen.rect(Rect::from_min_max(pt(6.5, 2.5), pt(9.5, 7.0)), 0.2, hex(0xF5E6C8), None);
            pen.polyline(&[pt(1.5, 5.5), pt(14.5, 5.5)], w * 0.6, hex(0x9C6B3C), false);
        }
        "ind-crane" => {
            let col = hex(0xF2B01E);
            pen.polyline(&[pt(4.0, 15.5), pt(4.0, 1.5)], w * 1.8, col, false);
            pen.polyline(&[pt(0.5, 2.5), pt(15.0, 2.5)], w * 1.5, col, false);
            pen.polyline(&[pt(4.0, 6.0), pt(1.0, 2.5)], w, col, false);
            pen.polyline(&[pt(12.5, 2.5), pt(12.5, 9.0)], w * 0.7, steel, false);
            pen.rect(Rect::from_min_max(pt(10.5, 9.0), pt(14.5, 12.0)), 0.3, steel, None);
            pen.rect(Rect::from_min_max(pt(1.5, 14.0), pt(6.5, 15.5)), 0.3, steel, None);
        }
        "ind-valve" => {
            let col = hex(0xE5484D);
            pen.rect(Rect::from_min_max(pt(0.5, 8.5), pt(15.5, 12.5)), 0.3, steel, None);
            pen.polygon(&[pt(3.0, 6.5), pt(8.0, 10.5), pt(3.0, 14.5)], col);
            pen.polygon(&[pt(13.0, 6.5), pt(13.0, 14.5), pt(8.0, 10.5)], col);
            pen.polyline(&[pt(8.0, 10.5), pt(8.0, 3.0)], w, steel, false);
            pen.rect(Rect::from_min_max(pt(4.5, 1.5), pt(11.5, 3.5)), 0.8, col, None);
        }
        "ind-gauge" => {
            pen.circle(c, r, white, Some((w, steel)));
            for k in 0..5 {
                let a = std::f32::consts::PI * (0.75 + 0.375 * k as f32);
                let p0 = pos2(c.x + r * 0.62 * a.cos(), c.y + r * 0.62 * a.sin());
                let p1 = pos2(c.x + r * 0.82 * a.cos(), c.y + r * 0.82 * a.sin());
                pen.polyline(&[p0, p1], w * 0.6, steel, false);
            }
            pen.polyline(&[c, pt(12.0, 4.5)], w * 1.1, hex(0xE5484D), false);
            pen.circle(c, s * 0.08, steel, None);
        }
        "ind-thermometer" => {
            pen.rect(Rect::from_min_max(pt(6.2, 0.8), pt(9.8, 11.0)), s * 0.11, white, Some((w * 0.8, steel)));
            pen.rect(Rect::from_min_max(pt(7.2, 5.0), pt(8.8, 11.5)), 0.2, hex(0xE5484D), None);
            pen.circle(pt(8.0, 12.6), s * 0.18, hex(0xE5484D), None);
        }
        "ind-oil" => {
            let col = hex(0x3A3A3A);
            pen.circle(pt(8.0, 10.2), s * 0.3, col, None);
            pen.polygon(&[pt(3.6, 9.0), pt(8.0, 0.8), pt(12.4, 9.0)], col);
            pen.circle(pt(6.3, 10.5), s * 0.07, white, None);
        }
        "ind-plug" => {
            pen.polyline(&[pt(4.0, 1.0), pt(4.0, 4.5)], w * 1.2, steel, false);
            pen.polyline(&[pt(12.0, 1.0), pt(12.0, 4.5)], w * 1.2, steel, false);
            pen.rect(Rect::from_min_max(pt(1.5, 4.5), pt(14.5, 10.5)), s * 0.12, hex(0x2E2E2E), None);
            pen.rect(Rect::from_min_max(pt(6.5, 10.5), pt(9.5, 15.5)), 0.3, hex(0x2E2E2E), None);
        }
        "ind-battery" => {
            pen.rect(Rect::from_min_max(pt(0.5, 4.0), pt(14.0, 12.0)), 1.0, white, Some((w, steel)));
            pen.rect(Rect::from_min_max(pt(14.0, 6.2), pt(15.6, 9.8)), 0.3, steel, None);
            pen.rect(Rect::from_min_max(pt(2.3, 5.8), pt(9.5, 10.2)), 0.3, hex(0x2BA471), None);
        }
        "ind-sensor" => {
            let col = hex(0x2F7DD1);
            pen.circle(pt(8.0, 12.5), s * 0.12, col, None);
            for rr in [4.0, 7.0] {
                let arc: Vec<Pos2> = (0..=8)
                    .map(|j| {
                        let a = std::f32::consts::PI * (1.25 + 0.5 * j as f32 / 8.0);
                        pt(8.0 + rr * a.cos(), 12.5 + rr * a.sin())
                    })
                    .collect();
                pen.polyline(&arc, w * 1.2, col, false);
            }
        }
        "ind-magnet" => {
            let col = hex(0xE5484D);
            let arc: Vec<Pos2> = (0..=10)
                .map(|j| {
                    let a = std::f32::consts::PI * j as f32 / 10.0;
                    pt(8.0 + 4.5 * a.cos(), 7.5 + 4.5 * a.sin())
                })
                .collect();
            pen.polyline(&arc, w * 2.6, col, false);
            pen.rect(Rect::from_min_max(pt(1.6, 1.0), pt(5.4, 7.5)), 0.2, col, None);
            pen.rect(Rect::from_min_max(pt(10.6, 1.0), pt(14.4, 7.5)), 0.2, col, None);
            pen.rect(Rect::from_min_max(pt(1.6, 1.0), pt(5.4, 3.5)), 0.2, hex(0xC5CCD4), None);
            pen.rect(Rect::from_min_max(pt(10.6, 1.0), pt(14.4, 3.5)), 0.2, hex(0xC5CCD4), None);
        }
        "ind-lab" => {
            pen.rect(Rect::from_min_max(pt(6.3, 0.8), pt(9.7, 6.0)), 0.2, hex(0x9AA3AD), None);
            pen.polygon(&[pt(6.3, 5.5), pt(9.7, 5.5), pt(15.0, 15.0), pt(1.0, 15.0)], hex(0x9AA3AD));
            pen.polygon(&[pt(3.9, 10.0), pt(12.1, 10.0), pt(14.0, 14.2), pt(2.0, 14.2)], hex(0x2BA471));
        }
        "ind-recycle" => {
            let col = hex(0x2BA471);
            for k in 0..3 {
                let a0 = -std::f32::consts::FRAC_PI_2 + std::f32::consts::TAU * k as f32 / 3.0 + 0.35;
                let arc: Vec<Pos2> = (0..=6)
                    .map(|j| {
                        let a = a0 + 1.35 * j as f32 / 6.0;
                        pos2(c.x + r * 0.7 * a.cos(), c.y + r * 0.7 * a.sin())
                    })
                    .collect();
                pen.polyline(&arc, w * 1.3, col, false);
                let a = a0 + 1.35;
                let tip = pos2(c.x + r * 0.7 * (a + 0.45).cos(), c.y + r * 0.7 * (a + 0.45).sin());
                let o = pos2(c.x + r * 0.98 * a.cos(), c.y + r * 0.98 * a.sin());
                let i = pos2(c.x + r * 0.42 * a.cos(), c.y + r * 0.42 * a.sin());
                pen.polygon(&[o, tip, i], col);
            }
        }
        "ind-quality" => {
            let col = hex(0x2F7DD1);
            let pts: Vec<Pos2> = (0..24)
                .map(|k| {
                    let a = std::f32::consts::TAU * k as f32 / 24.0;
                    let rr = if k % 2 == 0 { r } else { r * 0.84 };
                    pos2(c.x + rr * a.cos(), c.y + rr * a.sin())
                })
                .collect();
            for k in 0..24 {
                pen.polygon(&[c, pts[k], pts[(k + 1) % 24]], col);
            }
            pen.polyline(&[pt(4.8, 8.3), pt(7.2, 10.8), pt(11.4, 5.4)], w * 1.3, white, false);
        }
        _ => {
            // ind-chart
            pen.polyline(&[pt(1.0, 1.0), pt(1.0, 15.0), pt(15.0, 15.0)], w, steel, false);
            for (i, h) in [5.0, 9.0, 7.0, 12.0].into_iter().enumerate() {
                let x = 3.0 + i as f32 * 3.0;
                pen.rect(Rect::from_min_max(pt(x, 14.0 - h), pt(x + 2.0, 14.0)), 0.2, hex(0x2F7DD1), None);
            }
        }
    }
}

/// Symbole der Gruppe „Sicherheit“: Warn-, Gebots-, Verbots- und Rettungszeichen in eigener Zeichnung.
fn paint_safety(pen: &mut dyn Pen, name: &str, c: Pos2, s: f32) {
    let r = s / 2.0;
    let white = Color32::WHITE;
    let dark = hex(0x222222);
    let pt = |x: f32, y: f32| pos2(c.x + (x - 8.0) * s / 16.0, c.y + (y - 8.0) * s / 16.0);
    let w = (s / 16.0 * 1.4).max(1.0);
    if name.starts_with("safe-no-") {
        // Verbot: weißer Kreis, roter Ring, Bild darunter, Schrägstrich darüber
        pen.circle(c, r, white, None);
        match name {
            "safe-no-entry" => person(pen, &pt, 8.0, 8.6, s, dark),
            "safe-no-fire" => flame(pen, &pt, 8.0, 8.4, 0.95, s, dark),
            _ => {
                pen.rect(Rect::from_min_max(pt(2.5, 9.0), pt(11.5, 11.0)), 0.2, dark, None);
                pen.rect(Rect::from_min_max(pt(12.0, 9.0), pt(13.5, 11.0)), 0.2, dark, None);
                pen.polyline(&[pt(12.8, 7.5), pt(12.0, 5.5), pt(13.2, 3.5)], w * 0.7, dark, false);
            }
        }
        let red = hex(0xD7262B);
        pen.circle(c, r - w * 0.9, Color32::TRANSPARENT, Some((w * 1.8, red)));
        pen.polyline(&[pt(3.0, 3.0), pt(13.0, 13.0)], w * 1.8, red, false);
        return;
    }
    match name {
        "safe-electric" | "safe-fire" | "safe-toxic" | "safe-hot" | "safe-radiation" => {
            pen.polygon(&[pt(8.0, 0.6), pt(15.8, 14.6), pt(0.2, 14.6)], dark);
            pen.polygon(&[pt(8.0, 2.9), pt(14.0, 13.5), pt(2.0, 13.5)], hex(0xF5C400));
            match name {
                "safe-electric" => {
                    pen.polygon(&[pt(9.0, 5.0), pt(5.8, 10.2), pt(8.6, 10.2)], dark);
                    pen.polygon(&[pt(7.4, 8.8), pt(10.2, 8.8), pt(7.0, 13.0)], dark);
                }
                "safe-fire" => flame(pen, &pt, 8.0, 9.3, 0.62, s, dark),
                "safe-toxic" => {
                    pen.circle(pt(8.0, 8.4), s * 0.15, dark, None);
                    pen.rect(Rect::from_min_max(pt(6.8, 9.0), pt(9.2, 10.6)), 0.2, dark, None);
                    pen.circle(pt(7.2, 8.2), s * 0.045, white, None);
                    pen.circle(pt(8.8, 8.2), s * 0.045, white, None);
                    pen.polyline(&[pt(5.0, 10.4), pt(11.0, 12.6)], w * 0.7, dark, false);
                    pen.polyline(&[pt(11.0, 10.4), pt(5.0, 12.6)], w * 0.7, dark, false);
                }
                "safe-hot" => {
                    for x in [6.0, 8.0, 10.0] {
                        pen.polyline(&[pt(x, 11.0), pt(x - 0.7, 9.8), pt(x + 0.3, 8.6), pt(x - 0.5, 7.2)], w * 0.6, dark, false);
                    }
                    pen.rect(Rect::from_min_max(pt(4.6, 11.6), pt(11.4, 12.6)), 0.2, dark, None);
                }
                _ => {
                    let m = pt(8.0, 9.6);
                    pen.circle(m, s * 0.06, dark, None);
                    for k in 0..3 {
                        let a0 = -std::f32::consts::FRAC_PI_2 + std::f32::consts::TAU * k as f32 / 3.0 - 0.5;
                        let mut wedge = Vec::new();
                        for j in 0..=4 {
                            let a = a0 + 1.0 * j as f32 / 4.0;
                            wedge.push(pos2(m.x + s * 0.09 * a.cos(), m.y + s * 0.09 * a.sin()));
                        }
                        for j in (0..=4).rev() {
                            let a = a0 + 1.0 * j as f32 / 4.0;
                            wedge.push(pos2(m.x + s * 0.24 * a.cos(), m.y + s * 0.24 * a.sin()));
                        }
                        // konvexe Teilstücke (Ringsegment in vier Vierecke)
                        for j in 0..4 {
                            pen.polygon(&[wedge[j], wedge[j + 1], wedge[8 - j], wedge[9 - j]], dark);
                        }
                    }
                }
            }
        }
        "safe-helmet" | "safe-goggles" | "safe-gloves" | "safe-ear" => {
            pen.circle(c, r, hex(0x1E5BB8), None);
            match name {
                "safe-helmet" => {
                    let mut dome: Vec<Pos2> = (0..=10)
                        .map(|j| {
                            let a = std::f32::consts::PI + std::f32::consts::PI * j as f32 / 10.0;
                            pt(8.0 + 4.6 * a.cos(), 9.5 + 4.6 * a.sin())
                        })
                        .collect();
                    dome.push(pt(12.6, 9.5));
                    pen.polygon(&dome, white);
                    pen.rect(Rect::from_min_max(pt(2.5, 9.6), pt(13.5, 11.2)), 0.5, white, None);
                }
                "safe-goggles" => {
                    pen.polyline(&[pt(2.0, 7.0), pt(14.0, 7.0)], w * 0.8, white, false);
                    pen.circle(pt(5.3, 8.6), s * 0.17, white, None);
                    pen.circle(pt(10.7, 8.6), s * 0.17, white, None);
                    pen.circle(pt(5.3, 8.6), s * 0.08, hex(0x1E5BB8), None);
                    pen.circle(pt(10.7, 8.6), s * 0.08, hex(0x1E5BB8), None);
                }
                "safe-gloves" => {
                    pen.rect(Rect::from_min_max(pt(5.0, 7.0), pt(10.8, 13.5)), 1.0, white, None);
                    for x in [5.0, 6.5, 8.0, 9.5] {
                        pen.rect(Rect::from_min_max(pt(x, 3.0), pt(x + 1.3, 7.5)), 0.6, white, None);
                    }
                    pen.polygon(&[pt(10.5, 9.5), pt(12.8, 6.6), pt(13.6, 7.4), pt(10.8, 11.5)], white);
                }
                _ => {
                    let arc: Vec<Pos2> = (0..=10)
                        .map(|j| {
                            let a = std::f32::consts::PI + std::f32::consts::PI * j as f32 / 10.0;
                            pt(8.0 + 4.0 * a.cos(), 8.5 + 4.5 * a.sin())
                        })
                        .collect();
                    pen.polyline(&arc, w, white, false);
                    pen.rect(Rect::from_min_max(pt(2.3, 7.5), pt(5.3, 12.5)), 1.0, white, None);
                    pen.rect(Rect::from_min_max(pt(10.7, 7.5), pt(13.7, 12.5)), 1.0, white, None);
                }
            }
        }
        "safe-first-aid" | "safe-exit" => {
            pen.rect(Rect::from_min_max(pt(0.5, 0.5), pt(15.5, 15.5)), s * 0.08, hex(0x0E8A4A), None);
            if name == "safe-first-aid" {
                pen.rect(Rect::from_min_max(pt(6.3, 3.0), pt(9.7, 13.0)), 0.2, white, None);
                pen.rect(Rect::from_min_max(pt(3.0, 6.3), pt(13.0, 9.7)), 0.2, white, None);
            } else {
                pen.rect(Rect::from_min_max(pt(9.5, 2.5), pt(13.5, 13.5)), 0.2, white, None);
                pen.rect(Rect::from_min_max(pt(2.5, 7.0), pt(6.5, 9.0)), 0.2, white, None);
                pen.polygon(&[pt(6.0, 5.0), pt(9.0, 8.0), pt(6.0, 11.0)], white);
            }
        }
        "safe-fire-extinguisher" => {
            pen.rect(Rect::from_min_max(pt(0.5, 0.5), pt(15.5, 15.5)), s * 0.08, hex(0xD7262B), None);
            pen.rect(Rect::from_min_max(pt(5.5, 5.0), pt(10.5, 14.0)), 1.5, white, None);
            pen.rect(Rect::from_min_max(pt(7.2, 2.8), pt(8.8, 5.0)), 0.2, white, None);
            pen.polyline(&[pt(8.8, 3.4), pt(12.0, 3.4), pt(13.0, 6.0)], w * 0.8, white, false);
        }
        _ => {
            // safe-stop: Not-Halt
            pen.circle(c, r, hex(0xF5C400), None);
            pen.circle(c, r * 0.68, hex(0xD7262B), None);
            pen.circle(c, r * 0.4, hex(0xA81B1F), None);
        }
    }
}

// ---------- Szene ----------

pub struct Scene<'a> {
    pub map: &'a Map,
    pub layout: &'a Layout,
    pub theme: &'a Theme,
    /// Umbrochene Zeilen des angezeigten Texts
    pub lines: &'a dyn Fn(NodeId) -> Vec<String>,
    pub text_w: &'a dyn Fn(&str, f32, bool) -> f32,
    pub z: f32,
    pub origin: Pos2,
    pub selected: Option<NodeId>,
    /// weitere markierte Punkte (Mehrfachauswahl)
    pub multi: &'a HashSet<NodeId>,
    pub images: &'a dyn Images,
    /// nur Punkte in diesem Bereich zeichnen (Bildschirm)
    pub clip: Option<Rect>,
    pub hits: &'a HashSet<NodeId>,
    pub sel_arrow: Option<usize>,
    pub hover: Option<Pos2>,
    /// Bedienelemente (Auswahl, Einklappknöpfe) zeichnen – nicht beim Export
    pub ui: bool,
}

impl Scene<'_> {
    pub fn s(&self, x: f32, y: f32) -> Pos2 {
        self.origin + vec2(x, y) * self.z
    }
    pub fn r(&self, r: &layout::Rect) -> Rect {
        Rect::from_min_size(self.s(r.x, r.y), vec2(r.w, r.h) * self.z)
    }
    fn line_color(&self, id: NodeId) -> Color32 {
        if let Some((d, _)) = design_of(self.map) {
            return design_paint(self.map, id, d.edge(self.map.depth(id)).col).unwrap_or(Color32::TRANSPARENT);
        }
        if self.map.style.colored_lines {
            branch_color(self.map, self.theme, id)
        } else {
            mix(self.theme.muted, self.theme.background, 0.35)
        }
    }

    pub fn draw(&self, pen: &mut dyn Pen) {
        if self.ui {
            ICON_HITS.with(|h| h.borrow_mut().clear());
        }
        if self.map.style.hand_drawn {
            let fill = self.map.style.sketch_fill.as_deref().filter(|f| *f != "solid");
            let ink = (fill.is_some() && !self.theme.dark).then_some(self.theme.text);
            let mut sk = SketchPen { inner: pen, fill, bg: self.theme.background, ink };
            self.draw_all(&mut sk);
        } else {
            self.draw_all(pen);
        }
    }

    /// Hintergrundbild und -muster der Map.
    fn backdrop(&self, pen: &mut dyn Pen) {
        let z = self.z;
        let area = self.clip.unwrap_or_else(|| self.r(&self.layout.bounds).expand(60.0 * z));
        if let Some(key) = self.map.nodes[self.map.root].prop(crate::model::P_BG_IMAGE) {
            // Bild deckt die Fläche, Seitenverhältnis bleibt
            if let Some((iw, ih)) = self.images.size(key).filter(|s| s.0 > 0.0 && s.1 > 0.0) {
                let s = (area.width() / iw).max(area.height() / ih);
                pen.image(Rect::from_center_size(area.center(), vec2(iw, ih) * s), key);
            }
        }
        if let Some(to) = self.map.style.gradient.as_deref().and_then(parse_hex) {
            // Verlauf von oben (Hintergrund) nach unten (gewählte Farbe), in Bändern
            let from = self.map.style.background.as_deref().and_then(parse_hex).unwrap_or(self.theme.background);
            let n = 48;
            for k in 0..n {
                let t = k as f32 / (n - 1) as f32;
                let y0 = area.top() + area.height() * k as f32 / n as f32;
                let band = Rect::from_min_max(pos2(area.left(), y0), pos2(area.right(), y0 + area.height() / n as f32 + 1.0));
                pen.rect(band, 0.0, mix(from, to, t), None);
            }
        }
        let Some(tex) = self.map.style.texture.as_deref() else { return };
        let c = self.theme.text.gamma_multiply(if self.theme.dark { 0.10 } else { 0.07 });
        let step = (18.0 * z).max(10.0);
        let max_lines = 1500.0;
        let (nx, ny) = (area.width() / step, area.height() / step);
        if nx > max_lines || ny > max_lines {
            return;
        }
        // am Weltursprung verankert, damit das Muster beim Verschieben mitwandert
        let o = self.s(0.0, 0.0);
        let first = |lo: f32, o: f32| o + ((lo - o) / step).floor() * step;
        let (x0, y0) = (first(area.left(), o.x), first(area.top(), o.y));
        match tex {
            "dots" | "paper" => {
                let mut y = y0;
                let mut k = 0usize;
                while y < area.bottom() {
                    let mut x = x0;
                    while x < area.right() {
                        if tex == "dots" {
                            pen.circle(pos2(x, y), 1.1 * z.sqrt(), c, None);
                        } else if nx * ny < 40000.0 {
                            let p = wobble(pos2(x, y), k, step * 0.5);
                            pen.circle(p, 0.7 * z.sqrt(), c, None);
                        }
                        x += step;
                        k += 1;
                    }
                    y += step;
                }
            }
            _ => {
                let w = 0.8 * z.sqrt();
                if matches!(tex, "lines" | "grid" | "linen") {
                    let sy = if tex == "linen" { step / 3.0 } else { step };
                    let mut y = first(area.top(), o.y);
                    while y < area.bottom() {
                        pen.polyline(&[pos2(area.left(), y), pos2(area.right(), y)], w, if tex == "linen" { c.gamma_multiply(0.5) } else { c }, false);
                        y += sy;
                    }
                }
                if matches!(tex, "grid" | "linen") {
                    let sx = if tex == "linen" { step / 3.0 } else { step };
                    let mut x = first(area.left(), o.x);
                    while x < area.right() {
                        pen.polyline(&[pos2(x, area.top()), pos2(x, area.bottom())], w, if tex == "linen" { c.gamma_multiply(0.5) } else { c }, false);
                        x += sx;
                    }
                }
                if tex == "diagonal" {
                    let mut x = x0 - area.height();
                    while x < area.right() {
                        pen.polyline(&[pos2(x, area.bottom()), pos2(x + area.height(), area.top())], w, c, false);
                        x += step;
                    }
                }
                if matches!(tex, "waves" | "herringbone" | "triangles" | "crosses") && nx * ny < 60000.0 {
                    let mut y = y0;
                    let mut row = 0usize;
                    while y < area.bottom() {
                        let mut x = x0 - step;
                        match tex {
                            // Wellenlinien quer über die Fläche
                            "waves" => {
                                let pts: Vec<Pos2> = (0..=((area.width() + 2.0 * step) / (step / 4.0)) as usize)
                                    .map(|k| {
                                        let px = x + k as f32 * step / 4.0;
                                        pos2(px, y + ((px - o.x) / step * std::f32::consts::PI).sin() * step * 0.18)
                                    })
                                    .collect();
                                pen.polyline(&pts, w, c, false);
                            }
                            _ => {
                                while x < area.right() + step {
                                    match tex {
                                        // Fischgrät: kurze Schrägstriche, Zeile für Zeile gespiegelt
                                        "herringbone" => {
                                            let d = if row.is_multiple_of(2) { step * 0.45 } else { -step * 0.45 };
                                            pen.polyline(&[pos2(x, y + step * 0.45), pos2(x + d.abs(), y + step * 0.45 - d)], w, c, false);
                                        }
                                        "triangles" => {
                                            let off = if row.is_multiple_of(2) { 0.0 } else { step / 2.0 };
                                            let (a, b, t) = (pos2(x + off, y + step * 0.8), pos2(x + off + step * 0.5, y + step * 0.8), pos2(x + off + step * 0.25, y + step * 0.35));
                                            pen.polyline(&[a, b, t, a], w, c, false);
                                        }
                                        _ => {
                                            let m = pos2(x + step / 2.0, y + step / 2.0);
                                            let r = step * 0.14;
                                            pen.polyline(&[m - vec2(r, 0.0), m + vec2(r, 0.0)], w, c, false);
                                            pen.polyline(&[m - vec2(0.0, r), m + vec2(0.0, r)], w, c, false);
                                        }
                                    }
                                    x += step;
                                }
                            }
                        }
                        y += step;
                        row += 1;
                    }
                }
            }
        }
    }

    fn draw_all(&self, pen: &mut dyn Pen) {
        self.backdrop(pen);
        self.watermark(pen);
        self.boundaries(pen);
        self.edges(pen);
        self.summaries(pen);
        for p in &self.layout.placed {
            if let Some(c) = self.clip {
                // Sprechblasen ragen nach oben hinaus
                let extra = if self.map.nodes[p.id].callout.is_some() { 160.0 * self.z } else { 20.0 };
                if !c.expand(extra).intersects(self.r(&p.rect)) {
                    continue;
                }
            }
            self.node(pen, p);
        }
        for p in &self.layout.placed {
            if self.map.nodes[p.id].callout.is_some() {
                self.callout(pen, p);
            }
        }
        self.arrows(pen);
        if self.ui {
            self.bend_handles(pen);
        }
    }

    fn boundaries(&self, pen: &mut dyn Pen) {
        for p in &self.layout.placed {
            let Some(c) = self.map.nodes[p.id].boundary.as_deref() else { continue };
            let own = parse_hex(c);
            let Some(b) = self.layout.subtree_bounds(self.map, p.id) else { continue };
            let r = self.r(&b).expand(10.0 * self.z);
            // Umrandung nach dem Design (Füllung, Farbe, Strich wie in EdrawMind)
            if let Some((d, _)) = design_of(self.map) {
                let bx = d.boundary;
                let line = own.or_else(|| design_paint(self.map, p.id, bx.line)).unwrap_or(self.theme.branches[1]);
                // EdrawMind legt die Füllung der Umrandung durchscheinend über die Fläche
                let fill = if own.is_some() { Some(line.gamma_multiply(0.16)) } else { design_paint(self.map, p.id, bx.fill).map(|c| c.gamma_multiply(0.3)) };
                let radius = bx.round.max(4.0) * self.z;
                if let Some(f) = fill {
                    pen.rect(r, radius, f, None);
                }
                pen.polyline(&rounded_ring(r, radius), bx.lw.max(1.0) * self.z.sqrt(), line, bx.dash);
                continue;
            }
            let col = own.unwrap_or(self.theme.branches[1]);
            pen.rect(r, 12.0 * self.z, col.gamma_multiply(0.16), Some((1.4 * self.z.sqrt(), col)));
        }
    }

    fn edges(&self, pen: &mut dyn Pen) {
        let z = self.z;
        let style = self.map.style.line;
        let kind = self.layout.kind;
        // Achse der Fischgräte (Kopf rechts bzw. links)
        if matches!(kind, LayoutKind::Fishbone | LayoutKind::FishboneLeft) {
            if let Some(rp) = self.layout.get(self.layout.root) {
                let y = rp.rect.center().1;
                let spines = self.layout.placed.iter().filter(|p| p.dir == Dir::Spine);
                if kind == LayoutKind::Fishbone {
                    let min_x = spines.map(|p| p.rect.x).fold(rp.rect.x, f32::min);
                    pen.polyline(&[self.s(min_x - 30.0, y), self.s(rp.rect.x, y)], 4.0 * z.sqrt(), self.theme.root_fill, false);
                    pen.polygon(&[self.s(rp.rect.x + 2.0, y), self.s(rp.rect.x - 12.0, y - 7.0), self.s(rp.rect.x - 12.0, y + 7.0)], self.theme.root_fill);
                } else {
                    let max_x = spines.map(|p| p.rect.right()).fold(rp.rect.right(), f32::max);
                    pen.polyline(&[self.s(rp.rect.right(), y), self.s(max_x + 30.0, y)], 4.0 * z.sqrt(), self.theme.root_fill, false);
                    let r = rp.rect.right();
                    pen.polygon(&[self.s(r - 2.0, y), self.s(r + 12.0, y - 7.0), self.s(r + 12.0, y + 7.0)], self.theme.root_fill);
                }
            }
        }
        // Achsen der Anordnung (Zeitachse in Zeilen, senkrechte Zeitachse, Zeilen)
        for (i, axis) in self.layout.axes.iter().enumerate() {
            let pts: Vec<Pos2> = axis.iter().map(|&(x, y)| self.s(x, y)).collect();
            if kind.plain_axes() {
                // Gitter und Ringe: feine Linien ohne Pfeil
                pen.polyline(&pts, 1.2 * z.sqrt(), self.theme.root_fill.gamma_multiply(0.45), false);
                continue;
            }
            let main = !matches!(kind, LayoutKind::Rows);
            let col = if main { self.theme.root_fill } else { self.line_color(self.map.nodes[self.layout.root].children.get(i).copied().unwrap_or(self.layout.root)) };
            pen.polyline(&pts, if main { 3.0 } else { 2.0 } * z.sqrt(), col, false);
            if main && kind != LayoutKind::Rows {
                if let [.., a, b] = pts.as_slice() {
                    // Pfeilspitze am Ende der Achse
                    let d = (*b - *a).normalized() * 11.0 * z;
                    let n = egui::vec2(-d.y, d.x) * 0.6;
                    pen.polygon(&[*b + d * 0.3, *b - d + n, *b - d - n], col);
                }
            }
        }
        let brackets = kind.brackets();
        if brackets {
            self.brackets(pen);
        }
        for p in &self.layout.placed {
            let Some(par) = self.map.nodes[p.id].parent else { continue };
            let Some(pp) = self.layout.get(par) else { continue };
            // außerhalb des sichtbaren Bereichs: nicht zeichnen (die Linie liegt in der Hülle
            // beider Punkte und ihres Wegs; Gräten und Zeitachsen reichen weiter und bleiben)
            if let (Some(clip), false) = (self.clip, p.dir == Dir::Spine) {
                let mut b = crate::layout::union(p.rect, pp.rect);
                let pts = self.layout.path(p.id).into_iter().flatten().flatten().chain(self.layout.link(p.id).into_iter().flatten());
                for &(x, y) in pts {
                    b = crate::layout::union(b, crate::layout::Rect { x, y, w: 0.0, h: 0.0 });
                }
                if !clip.expand(20.0).intersects(self.r(&b)) {
                    continue;
                }
            }
            let col = self.line_color(p.id);
            let lp = crate::more::kv(self.map.nodes[p.id].prop(crate::model::P_LINE));
            let dashed = dashed_prop(&lp);
            let des = design_of(self.map).map(|(d, _)| d.edge(p.depth));
            let w = crate::more::kv_get(&lp, "width").and_then(|v| v.parse::<f32>().ok()).or(des.map(|e| e.w.max(0.5))).unwrap_or(match p.depth {
                1 => 4.0,
                2 => 2.2,
                _ => 1.4,
            }) * z.sqrt();
            let style = des.map_or(style, mindfrei_core::edraw::line_style);
            let arrow = crate::more::kv_get(&lp, "arrow") == Some("true");
            let head = |pen: &mut dyn Pen, from: Pos2, to: Pos2| {
                if arrow && (to - from).length() > 0.5 {
                    let d = (to - from).normalized() * (7.0 + w) * z.sqrt();
                    let nrm = egui::vec2(-d.y, d.x) * 0.55;
                    pen.polygon(&[to, to - d + nrm, to - d - nrm], col);
                }
            };
            if let Some(pts) = self.layout.link(p.id) {
                let pts: Vec<Pos2> = pts.iter().map(|&(x, y)| self.s(x, y)).collect();
                pen.polyline(&pts, w.min(3.0 * z.sqrt()), col, dashed);
                if let [.., a, b] = pts.as_slice() {
                    head(pen, *a, *b);
                }
                continue;
            }
            if brackets && matches!(p.dir, Dir::Right | Dir::Left) {
                continue;
            }
            if p.dir == Dir::Spine {
                match kind {
                    LayoutKind::Fishbone | LayoutKind::FishboneLeft => {
                        // Gräte schräg von der Achse zum Hauptast
                        let y = pp.rect.center().1;
                        let below = p.rect.center().1 > y;
                        let ex = if kind == LayoutKind::Fishbone { p.rect.right() - 10.0 } else { p.rect.x + 10.0 };
                        let end = if below { (ex, p.rect.y) } else { (ex, p.rect.bottom()) };
                        let start = (if kind == LayoutKind::Fishbone { end.0 + 34.0 } else { end.0 - 34.0 }, y);
                        pen.polyline(&[self.s(start.0, start.1), self.s(end.0, end.1)], w, col, false);
                    }
                    LayoutKind::Timeline | LayoutKind::TimelineBelow => {
                        // Zeitachse: waagrechte Linie; Pfeil am Ende
                        let a = (pp.rect.right(), pp.rect.center().1);
                        let b = (p.rect.x, p.rect.center().1);
                        let prev = self.layout.placed.iter().filter(|q| q.dir == Dir::Spine && q.rect.x < p.rect.x).map(|q| q.rect.right()).fold(a.0, f32::max);
                        pen.polyline(&[self.s(prev, a.1), self.s(b.0, b.1)], 3.0 * z.sqrt(), self.theme.root_fill, false);
                    }
                    LayoutKind::TimelineLeft => {
                        // Zeitachse nach links: Linie vom nächsten Punkt rechts davon
                        let a = (pp.rect.x, pp.rect.center().1);
                        let next = self.layout.placed.iter().filter(|q| q.dir == Dir::Spine && q.rect.x > p.rect.x).map(|q| q.rect.x).fold(a.0, f32::min);
                        pen.polyline(&[self.s(next, a.1), self.s(p.rect.right(), p.rect.center().1)], 3.0 * z.sqrt(), self.theme.root_fill, false);
                    }
                    // sonst trägt eine Achse den Punkt
                    _ => {}
                }
                continue;
            }
            let bent = self.map.nodes[p.id].bend.is_some();
            let path: Option<Vec<[Pos2; 4]>> = self.layout.path(p.id).map(|v| v.iter().map(|c| c.map(|(x, y)| self.s(x, y))).collect());
            let curve = self.layout.curve(p.id);
            let Some((a, b)) = edge_points(pp, p, self.map.style.shape) else { continue };
            let (a, b) = (self.s(a.0, a.1), self.s(b.0, b.1));
            let curve = curve.map(|c| c.map(|(x, y)| self.s(x, y)));
            match p.dir {
                Dir::List | Dir::ListUp => {
                    pen.polyline(&[a, pos2(a.x, b.y), b], w.min(2.0 * z.sqrt()), col, dashed);
                    head(pen, pos2(a.x, b.y), b);
                }
                _ => {
                    let vertical = matches!(p.dir, Dir::Down | Dir::Up);
                    let curve = curve.unwrap_or_else(|| {
                        if vertical {
                            let my = (a.y + b.y) / 2.0;
                            [a, pos2(a.x, my), pos2(b.x, my), b]
                        } else {
                            let mx = (a.x + b.x) / 2.0;
                            [a, pos2(mx, a.y), pos2(mx, b.y), b]
                        }
                    });
                    // Linienführung der Designvorlage (wie EdrawMind), solange kein Umweg nötig ist
                    if let Some(e) = des.filter(|e| !e.taper && !bent && path.as_ref().is_none_or(|v| v.len() < 2)) {
                        use mindfrei_core::edraw::Conn;
                        let pts: Option<Vec<Pos2>> = match mindfrei_core::edraw::conn(e) {
                            Conn::Straight => Some(vec![a, b]),
                            Conn::Angled => Some(if vertical {
                                vec![a, pos2(b.x, a.y + (b.y - a.y) * 0.7), b]
                            } else {
                                vec![a, pos2(a.x + (b.x - a.x) * 0.7, b.y), b]
                            }),
                            Conn::Round => Some(round_elbow(a, b, vertical, 24.0 * z)),
                            Conn::Elbow | Conn::Curve => None,
                        };
                        if let Some(pts) = pts {
                            pen.polyline(&pts, w, col, dashed);
                            head(pen, pts[pts.len() - 2], b);
                            continue;
                        }
                    }
                    match style {
                        // von Hand gebogene Äste sind immer Kurven
                        // Gerade bzw. Winkel, solange kein Umweg nötig ist
                        LineStyle::Straight if !bent && path.as_ref().is_none_or(|v| v.len() < 2) => {
                            pen.polyline(&[a, b], w, col, dashed);
                            head(pen, a, b);
                        }
                        LineStyle::Elbow if !bent && path.as_ref().is_none_or(|v| v.len() < 2) => {
                            // Knick dort, wo die ausweichende Kurve wendet
                            let pts = if vertical {
                                let my = (curve[1].y + curve[2].y) / 2.0;
                                vec![a, pos2(a.x, my), pos2(b.x, my), b]
                            } else {
                                let mx = (curve[1].x + curve[2].x) / 2.0;
                                let mx = if (mx - (a.x + b.x) / 2.0).abs() < 0.5 { a.x + (b.x - a.x) * 0.4 } else { mx };
                                vec![a, pos2(mx, a.y), pos2(mx, b.y), b]
                            };
                            pen.polyline(&pts, w, col, dashed);
                            head(pen, pts[2], b);
                        }
                        LineStyle::RoundElbow if !bent && path.as_ref().is_none_or(|v| v.len() < 2) => {
                            let pts = if vertical {
                                let my = (a.y + b.y) / 2.0;
                                vec![a, pos2(a.x, my), pos2(b.x, my), b]
                            } else {
                                let mx = a.x + (b.x - a.x) * 0.4;
                                vec![a, pos2(mx, a.y), pos2(mx, b.y), b]
                            };
                            let pts = round_corners(&pts, 10.0 * z);
                            pen.polyline(&pts, w, col, dashed);
                            if let Some(&q) = pts.get(pts.len().saturating_sub(2)) {
                                head(pen, q, b);
                            }
                        }
                        LineStyle::Arc if !bent && path.as_ref().is_none_or(|v| v.len() < 2) => {
                            let k = if vertical { pos2(b.x, a.y) } else { pos2(a.x, b.y) };
                            let c = [a, a + (k - a) * 0.85, b + (k - b) * 0.85, b];
                            pen.bezier(c, w, col, dashed);
                            head(pen, c[2], b);
                        }
                        _ => {
                            let path = path.filter(|v| v.len() > 1).unwrap_or_else(|| vec![curve]);
                            if let Some(last) = path.last() {
                                head(pen, last[2], last[3]);
                            }
                            if style == LineStyle::Taper && p.depth <= 2 && !dashed {
                                let sample: Vec<Pos2> = path.iter().enumerate().flat_map(|(k, c)| bezier_points(*c, 18).into_iter().skip(usize::from(k > 0))).collect();
                                for k in 0..sample.len() - 1 {
                                    let f = 1.0 - k as f32 / sample.len() as f32;
                                    // Designs von EdrawMind beginnen deutlich breiter
                                    let grow = if des.is_some() { 3.2 } else { 1.6 };
                                    pen.polyline(&[sample[k], sample[k + 1]], (w * (0.45 + grow * f)).max(1.0), col, false);
                                }
                            } else {
                                for c in path {
                                    pen.bezier(c, w, col, dashed);
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    /// Ziehpunkte zum Biegen: an der Linie des ausgewählten Punkts bzw. der ausgewählten Beziehung.
    pub fn handle_curve(&self) -> Option<(BendTarget, [Pos2; 4])> {
        if let Some(i) = self.sel_arrow {
            return self.arrow_curve(i).map(|c| (BendTarget::Arrow(i), c));
        }
        let id = self.selected?;
        if !self.multi.is_empty() {
            return None;
        }
        let p = self.layout.get(id)?;
        if !matches!(p.dir, Dir::Right | Dir::Left | Dir::Down | Dir::Up) || (self.layout.kind.brackets() && matches!(p.dir, Dir::Right | Dir::Left)) {
            return None;
        }
        let c = self.layout.curve(id)?;
        Some((BendTarget::Node(id), c.map(|(x, y)| self.s(x, y))))
    }

    /// Linienzug der ausgewählten Beziehung auf dem Bildschirm.
    pub fn sel_arrow_points(&self) -> Option<Vec<Pos2>> {
        let i = self.sel_arrow?;
        let path = self.arrow_path(i)?;
        Some(arrow_points(&path, &mindfrei_core::look::ArrowLook::of(self.map.arrows.get(i)?), self.z))
    }

    /// Griffe der ausgewählten Beziehung (Bildschirm): Anfang und Ende zum Umhängen, Beschriftung
    /// zum Verschieben entlang der Linie, bei gewinkelter Form das Mittelstück.
    pub fn arrow_parts(&self) -> Vec<(ArrowPart, Pos2)> {
        let (Some(i), Some(pts)) = (self.sel_arrow, self.sel_arrow_points()) else { return Vec::new() };
        let (Some(&first), Some(&end)) = (pts.first(), pts.last()) else { return Vec::new() };
        let lk = mindfrei_core::look::ArrowLook::of(&self.map.arrows[i]);
        let mut out = vec![(ArrowPart::From, first), (ArrowPart::To, end)];
        if !self.map.arrows[i].label.is_empty() {
            out.push((ArrowPart::Label, polyline_at(&pts, lk.label_at)));
        }
        if lk.shape == mindfrei_core::look::LineShape::Elbow && pts.len() == 4 {
            out.push((ArrowPart::Mid, pos2(pts[1].x, (pts[1].y + pts[2].y) / 2.0)));
        }
        out
    }

    fn bend_handles(&self, pen: &mut dyn Pen) {
        for (part, p) in self.arrow_parts() {
            let col = self.theme.select;
            match part {
                ArrowPart::From | ArrowPart::To => pen.rect(Rect::from_center_size(p, vec2(9.0, 9.0)), 1.5, self.theme.background, Some((1.8, col))),
                ArrowPart::Label => pen.circle(p + vec2(0.0, -14.0 * self.z), 3.5, col, None),
                ArrowPart::Mid => pen.rect(Rect::from_center_size(p, vec2(7.0, 14.0)), 3.0, self.theme.background, Some((1.8, col))),
            }
        }
        if self.sel_arrow.is_some_and(|i| self.map.arrows.get(i).is_some_and(|a| mindfrei_core::look::ArrowLook::of(a).shape != mindfrei_core::look::LineShape::Curve)) {
            return;
        }
        let Some((_, c)) = self.handle_curve() else { return };
        let col = self.theme.select;
        for (end, h) in [(c[0], c[1]), (c[3], c[2])] {
            pen.polyline(&[end, h], 1.0, col.gamma_multiply(0.6), true);
            pen.circle(h, 5.0, self.theme.background, Some((1.8, col)));
        }
    }

    /// Klammerdiagramm: eine geschweifte Klammer je Elternpunkt und Seite statt einzelner Linien.
    fn brackets(&self, pen: &mut dyn Pen) {
        let z = self.z;
        for pp in &self.layout.placed {
            let n = &self.map.nodes[pp.id];
            if n.folded {
                continue;
            }
            for side in [Dir::Right, Dir::Left] {
                let kids: Vec<&Placed> = n.children.iter().filter_map(|&c| self.layout.get(c)).filter(|c| c.dir == side && self.layout.link(c.id).is_none()).collect();
                let Some(first) = kids.first() else { continue };
                let col = self.line_color(first.id);
                let w = if pp.depth == 0 { 2.6 } else { 1.6 } * z.sqrt();
                let k = if side == Dir::Right { 1.0 } else { -1.0 };
                let px = if side == Dir::Right { pp.rect.right() } else { pp.rect.x };
                let near = |c: &Placed| if side == Dir::Right { c.rect.x } else { c.rect.right() };
                let cx = kids.iter().map(|c| near(c)).fold(if side == Dir::Right { f32::MAX } else { f32::MIN }, |a, b| if side == Dir::Right { a.min(b) } else { a.max(b) });
                let at = px + (cx - px) * 0.45;
                let py = pp.rect.center().1;
                let y0 = kids.iter().map(|c| c.rect.center().1).fold(f32::MAX, f32::min);
                let y1 = kids.iter().map(|c| c.rect.center().1).fold(f32::MIN, f32::max);
                if y1 - y0 < 16.0 {
                    let c = kids[0];
                    pen.polyline(&[self.s(px, py), self.s(near(c), c.rect.center().1)], w, col, false);
                    continue;
                }
                let mid = py.clamp(y0 + 8.0, y1 - 8.0);
                let r = 6.0 * k;
                let pts = [
                    self.s(at + r, y0),
                    self.s(at, y0 + 6.0),
                    self.s(at, mid - 6.0),
                    self.s(at - r, mid),
                    self.s(at, mid + 6.0),
                    self.s(at, y1 - 6.0),
                    self.s(at + r, y1),
                ];
                pen.polyline(&pts, w, col, false);
                pen.polyline(&[self.s(px, py), self.s(at - r, mid)], w, col, false);
            }
        }
    }

    fn summaries(&self, pen: &mut dyn Pen) {
        let z = self.z;
        for sm in &self.layout.summaries {
            let des = design_of(self.map).map(|(d, _)| d);
            let col = des.and_then(|d| design_paint(self.map, sm.id, d.sum_line.line)).unwrap_or_else(|| self.line_color(sm.id));
            let (s0, s1) = sm.span;
            let mid = (s0 + s1) / 2.0;
            let w = des.map_or(1.6, |d| d.sum_line.lw.clamp(1.0, 4.0)) * z.sqrt();
            let horizontal = matches!(sm.dir, Dir::Right | Dir::Left);
            let k = if matches!(sm.dir, Dir::Left | Dir::Up) { -1.0 } else { 1.0 };
            let at = sm.at;
            let pts: Vec<Pos2> = if horizontal {
                vec![
                    self.s(at, s0),
                    self.s(at + 6.0 * k, s0 + 4.0),
                    self.s(at + 6.0 * k, mid - 6.0),
                    self.s(at + 12.0 * k, mid),
                    self.s(at + 6.0 * k, mid + 6.0),
                    self.s(at + 6.0 * k, s1 - 4.0),
                    self.s(at, s1),
                ]
            } else {
                vec![
                    self.s(s0, at),
                    self.s(s0 + 4.0, at + 6.0 * k),
                    self.s(mid - 6.0, at + 6.0 * k),
                    self.s(mid, at + 12.0 * k),
                    self.s(mid + 6.0, at + 6.0 * k),
                    self.s(s1 - 4.0, at + 6.0 * k),
                    self.s(s1, at),
                ]
            };
            pen.polyline(&pts, w, col, false);
            let r = self.r(&sm.label);
            // Thema der Zusammenfassung nach dem Design
            let tcol = match des {
                Some(d) => {
                    let lk = d.sum_topic;
                    let fill = design_paint(self.map, sm.id, lk.fill);
                    let line = design_paint(self.map, sm.id, lk.line).filter(|_| lk.lw > 0.0);
                    let radius = match lk.shape {
                        11 => r.height() / 2.0,
                        2 | 5 | 6 => 0.0,
                        _ => (lk.round * z).min(r.height() / 2.0),
                    };
                    match lk.shape {
                        5 => {
                            if let Some(f) = fill {
                                pen.rect(r, 2.0 * z, f, None);
                            }
                            if let Some(c) = line.or(fill) {
                                pen.polyline(&[r.left_bottom(), r.right_bottom()], lk.lw.max(1.0) * z.sqrt(), c, false);
                            }
                        }
                        6 => {
                            if let Some(f) = fill {
                                pen.rect(r, radius, f, None);
                            }
                        }
                        _ => pen.rect(r, radius, fill.unwrap_or(Color32::TRANSPARENT), line.map(|c| (lk.lw.min(3.0) * z.sqrt(), c))),
                    }
                    design_paint(self.map, sm.id, lk.text).map(|c| c.to_opaque()).unwrap_or_else(|| fill.map_or(self.theme.text, on))
                }
                None => {
                    pen.rect(r, 6.0 * z, self.theme.background, Some((1.4 * z.sqrt(), col)));
                    self.theme.text
                }
            };
            let text = self.map.nodes[sm.id].summary.clone().unwrap_or_default();
            let mut y = r.top() + 5.0 * z;
            for l in text.lines() {
                pen.text(pos2(r.center().x, y), Align2::CENTER_TOP, l, 13.0 * z, true, tcol);
                y += 18.0 * z;
            }
        }
    }

    fn node(&self, pen: &mut dyn Pen, p: &Placed) {
        with_node_font(self.map, p.id, || self.node_inner(pen, p))
    }

    /// Punkt nach der Designvorlage zeichnen (Form, Füllung, Rand je Ebene wie in EdrawMind);
    /// gibt die Textfarbe zurück. None = die Map hat kein solches Design.
    fn design_node(&self, pen: &mut dyn Pen, p: &Placed, r: Rect, bg: Option<Color32>, no_fill: bool) -> Option<Color32> {
        let (d, _) = design_of(self.map)?;
        let map = self.map;
        let z = self.z;
        let lk = d.level(p.depth, p.dir == Dir::Free);
        let paint = |x| design_paint(map, p.id, x);
        let fill = if no_fill { None } else { bg.or_else(|| paint(lk.fill)) };
        let fill2 = if bg.is_some() || no_fill { None } else { paint(lk.fill2) };
        // Handzeichnung: helle Grundfläche, darauf Kritzelstriche in der Füllfarbe
        let fill_text = fill;
        let scribble = if lk.hand && bg.is_none() && !matches!(lk.shape, 5 | 6) { fill } else { None };
        let fill = match scribble {
            Some(f) => Some(mix(f, self.theme.background, 0.35)),
            None => fill,
        };
        let line = paint(lk.line).filter(|_| lk.lw > 0.0);
        let lw = lk.lw * z.sqrt();
        let stroke = line.map(|c| (lw, c));
        let radius = match lk.shape {
            1 => (lk.round * z).min(r.height() / 2.0),
            2 => 0.0,
            11 => r.height() / 2.0,
            24 => r.height() * 0.4,
            _ => 4.0 * z,
        };
        let outline: Option<Vec<Pos2>> = match lk.shape {
            3 | 4 => shape_outline("ellipse", r),
            7 => shape_outline("diamond", r),
            9 => shape_outline("hexagon", r),
            13 => shape_outline("cloud", r),
            8 => {
                let k = (r.height() * 0.3).min(r.width() * 0.2);
                Some(vec![pos2(r.left() + k, r.top()), r.right_top(), pos2(r.right() - k, r.bottom()), r.left_bottom()])
            }
            10 => {
                let k = (r.height() * 0.28).min(r.width() * 0.2);
                Some(vec![
                    pos2(r.left() + k, r.top()),
                    pos2(r.right() - k, r.top()),
                    pos2(r.right(), r.top() + k),
                    pos2(r.right(), r.bottom() - k),
                    pos2(r.right() - k, r.bottom()),
                    pos2(r.left() + k, r.bottom()),
                    pos2(r.left(), r.bottom() - k),
                    pos2(r.left(), r.top() + k),
                ])
            }
            _ => None,
        };
        if lk.shadow && fill.is_some() {
            let sh = Color32::from_black_alpha(if self.theme.dark { 90 } else { 34 });
            match &outline {
                Some(pts) => pen.polygon(&pts.iter().map(|q| *q + vec2(0.0, 2.0 * z)).collect::<Vec<_>>(), sh),
                None => pen.rect(r.translate(vec2(0.0, 2.0 * z)).expand(1.0 * z), radius, sh, None),
            }
        }
        match (&outline, lk.shape) {
            (Some(pts), k) => {
                if let Some(f) = fill {
                    if convex(if k == 13 { "cloud" } else { "ellipse" }) {
                        pen.polygon(pts, f);
                    } else {
                        pen.rect(r.shrink(r.height() * 0.12), r.height() / 2.0, f, None);
                    }
                }
                if let Some((w, c)) = stroke {
                    let mut ring = pts.clone();
                    ring.push(pts[0]);
                    pen.polyline(&ring, w, c, false);
                }
            }
            (None, 5) => {
                if let Some(f) = fill {
                    pen.rect(r, 3.0 * z, f, None);
                }
                if let Some((w, c)) = stroke {
                    pen.polyline(&[r.left_bottom(), r.right_bottom()], w, c, false);
                }
            }
            (None, 6) => {
                if let Some(f) = fill {
                    pen.rect(r, radius, f, None);
                }
            }
            _ => match (fill, fill2) {
                (Some(a), Some(b)) => {
                    // Verlauf von links nach rechts (wie die Vorlagen von EdrawMind)
                    pen.rect(r, radius, b, None);
                    pen.rect(Rect::from_min_max(r.min, pos2(r.center().x + radius, r.max.y)), radius, a, None);
                    let (x0, x1) = (r.left() + radius, r.right() - radius);
                    let steps = 24;
                    for k in 0..steps {
                        let f0 = k as f32 / steps as f32;
                        let f1 = (k + 1) as f32 / steps as f32;
                        let band = Rect::from_min_max(pos2(x0 + (x1 - x0) * f0, r.top()), pos2(x0 + (x1 - x0) * f1 + 0.6, r.bottom()));
                        pen.rect(band, 0.0, mix(a, b, (f0 + f1) / 2.0), None);
                    }
                    if let Some(s) = stroke {
                        pen.rect(r, radius, Color32::TRANSPARENT, Some(s));
                    }
                }
                _ => pen.rect(r, radius, fill.unwrap_or(Color32::TRANSPARENT), stroke),
            },
        }
        if let Some(f) = scribble {
            // Zickzack von links nach rechts, innerhalb der Form
            // schräge Striche hin und her wie mit dem Filzstift, innerhalb der Form
            let q = r.shrink2(vec2(r.height() * 0.22, r.height() * 0.16));
            let step = (q.height() / 4.0).max(2.0 * z);
            let slant = q.height() * 0.45;
            let n = (((q.width() - slant) / step) as usize).max(2);
            let pts: Vec<Pos2> = (0..=n).map(|k| {
                let x = q.left() + (q.width() - slant) * k as f32 / n as f32;
                if k % 2 == 0 { pos2(x, q.bottom()) } else { pos2(x + slant, q.top()) }
            }).collect();
            pen.polyline(&pts, step * 0.8, f, false);
        }
        let plain = if map.nodes[p.id].link.is_some() { self.theme.link } else { self.theme.text };
        Some(match fill_text {
            Some(f) if bg.is_some() => on(f),
            f => paint(lk.text).map(|c| c.to_opaque()).unwrap_or_else(|| f.map_or(plain, on)),
        })
    }

    fn node_inner(&self, pen: &mut dyn Pen, p: &Placed) {
        let map = self.map;
        let t = self.theme;
        let z = self.z;
        let n = &map.nodes[p.id];
        let r = self.r(&p.rect);
        let col = branch_color(map, t, p.id);
        let d = p.depth;
        let bold = is_bold(map, p.id, d);
        let fs = node_font(map, p.id, d);
        let shape = map.style.shape;
        let free = p.dir == Dir::Free;

        if self.hits.contains(&p.id) {
            pen.rect(r.expand(4.0 * z), 8.0 * z, t.search.gamma_multiply(0.7), None);
        }
        // „Keine Farbe“: keine Füllung, nur der Umriss bleibt sichtbar
        let no_fill = crate::theme::is_no_color(n.background.as_deref());
        let bg = if no_fill { None } else { n.background.as_deref().and_then(parse_hex) };
        let plain_text = if n.link.is_some() { t.link } else { t.text };
        let own_shape = node_shape(self.map, n);
        let outline = own_shape.and_then(|k| shape_outline(k, r));
        let corner = if d == 0 { (r.height() / 2.0).min(120.0) } else if own_shape == Some("sticky") { 2.0 * z } else { 8.0 * z };
        if n.prop(crate::model::P_SHADOW) == Some("true") {
            let sh = Color32::from_black_alpha(if t.dark { 90 } else { 45 });
            let off = vec2(3.0, 4.0) * z;
            match (&outline, own_shape) {
                (Some(pts), Some(k)) if convex(k) => pen.polygon(&pts.iter().map(|q| *q + off).collect::<Vec<_>>(), sh),
                (Some(_), _) => pen.rect(r.translate(off).shrink(4.0 * z), r.height() / 2.0, sh, None),
                _ => pen.rect(r.translate(off), corner, sh, None),
            }
        }
        let own = own_shape.filter(|_| d > 0 || outline.is_some()).map(|k| {
            // eigene Form: Füllung wie Hauptthemen (bzw. Hintergrundfarbe), Rand in Astfarbe
            let fill = if no_fill { Color32::TRANSPARENT } else { bg.unwrap_or(if d <= 1 || free { col } else { mix(t.background, col, if t.dark { 0.22 } else { 0.12 }) }) };
            let lw = 1.6 * z.sqrt();
            match (&outline, k) {
                (Some(pts), k) => {
                    if convex(k) {
                        pen.polygon(pts, fill);
                    } else if k == "cloud" {
                        pen.rect(r.shrink(r.height() * 0.12), r.height() / 2.0, fill, None);
                    } else if fill.a() > 0 {
                        pen.fill_shape(pts, fill);
                    }
                    let mut ring = pts.clone();
                    ring.push(pts[0]);
                    pen.polyline(&ring, lw, col, false);
                    if k == "cylinder" {
                        pen.polyline(&cylinder_rim(r), lw, col, false);
                    }
                }
                (None, "underline") => pen.polyline(&[r.left_bottom(), r.right_bottom()], 2.0 * z.sqrt(), col, false),
                (None, "plain") => {}
                (None, "capsule") => pen.rect(r, r.height() / 2.0, fill, Some((lw, col))),
                (None, "rect") => pen.rect(r, 1.5 * z, fill, Some((lw, col))),
                (None, "sticky") => {
                    pen.rect(r, 2.0 * z, fill, None);
                    let f = 14.0 * z;
                    pen.polygon(&[r.right_bottom() - vec2(f, 0.0), r.right_bottom() - vec2(0.0, f), r.right_bottom() - vec2(f, f)], mix(fill, Color32::BLACK, 0.18));
                }
                _ => pen.rect(r, 7.0 * z, fill, Some((lw, col))),
            }
            if fill.a() == 0 { plain_text } else { on(fill) }
        });
        let text_col = if let Some(c) = own {
            c
        } else if let Some(c) = self.design_node(pen, p, r, bg, no_fill) {
            c
        } else if d == 0 {
            let radius = (r.height() / 2.0).min(120.0);
            if no_fill {
                pen.rect(r, radius, Color32::TRANSPARENT, Some((2.0 * z.sqrt(), t.root_fill)));
                plain_text
            } else {
                let fill = bg.unwrap_or(t.root_fill);
                pen.rect(r, radius, fill, None);
                if bg.is_some() { on(fill) } else { t.root_text }
            }
        } else if d == 1 || free {
            if no_fill || (bg.is_none() && branch_uncolored(map, p.id)) {
                pen.rect(r, 9.0 * z, Color32::TRANSPARENT, Some((1.6 * z.sqrt(), col)));
                plain_text
            } else {
                let fill = bg.unwrap_or(col);
                pen.rect(r, 9.0 * z, fill, None);
                if bg.is_none() {
                    pen.polyline(&[r.left_bottom() + vec2(6.0 * z, 1.5 * z), r.right_bottom() + vec2(-6.0 * z, 1.5 * z)], 2.0 * z, col.gamma_multiply(0.45), false);
                }
                on(fill)
            }
        } else {
            let tint = mix(t.background, col, if t.dark { 0.22 } else { 0.12 });
            let fill = if no_fill { Color32::TRANSPARENT } else { bg.unwrap_or(tint) };
            let lw = (if d == 2 { 2.0 } else { 1.4 }) * z.sqrt();
            match shape {
                Shape::Underline => {
                    if let Some(b) = bg {
                        pen.rect(r, 4.0 * z, b, None);
                    }
                    pen.polyline(&[r.left_bottom(), r.right_bottom()], (if d == 2 { 2.2 } else { 1.4 }) * z.sqrt(), col, false);
                }
                Shape::Rounded => pen.rect(r, 7.0 * z, fill, Some((lw, col))),
                Shape::Rect => pen.rect(r, 1.5 * z, fill, Some((lw, col))),
                Shape::Capsule => pen.rect(r, r.height() / 2.0, fill, Some((lw, col))),
                Shape::Plain => {
                    if let Some(b) = bg {
                        pen.rect(r, 4.0 * z, b, None);
                    }
                }
            }
            if let Some(b) = bg {
                on(b)
            } else {
                plain_text
            }
        };

        // Verlauf und Muster über der Füllung
        let fillp = crate::more::kv(n.prop(crate::model::P_FILL));
        if !fillp.is_empty() {
            let inner = r.shrink(corner.min(r.height() / 2.0) * 0.35);
            let to = crate::more::kv_get(&fillp, "to").and_then(parse_hex).unwrap_or(Color32::WHITE);
            match crate::more::kv_get(&fillp, "gradient") {
                Some("vertical") | Some("horizontal") => {
                    let vert = crate::more::kv_get(&fillp, "gradient") == Some("vertical");
                    let steps = 16;
                    for k in 0..steps {
                        let f0 = k as f32 / steps as f32;
                        let f1 = (k + 1) as f32 / steps as f32;
                        let band = if vert {
                            Rect::from_min_max(pos2(inner.left(), inner.top() + inner.height() * f0), pos2(inner.right(), inner.top() + inner.height() * f1 + 0.5))
                        } else {
                            Rect::from_min_max(pos2(inner.left() + inner.width() * f0, inner.top()), pos2(inner.left() + inner.width() * f1 + 0.5, inner.bottom()))
                        };
                        pen.rect(band, 0.0, to.gamma_multiply(f0 * 0.9), None);
                    }
                }
                Some("radial") => {
                    for k in 0..10 {
                        let f = 1.0 - k as f32 / 10.0;
                        let rr = Rect::from_center_size(inner.center(), inner.size() * f);
                        pen.rect(rr, rr.height() / 2.0, to.gamma_multiply(0.09), None);
                    }
                }
                _ => {}
            }
            let pc = text_col.gamma_multiply(0.22);
            let lw = 0.8 * z.sqrt();
            let step = 7.0 * z;
            match crate::more::kv_get(&fillp, "pattern") {
                Some("stripes") => {
                    let mut x = inner.left() - inner.height();
                    while x < inner.right() {
                        let (x0, x1) = (x.max(inner.left()), (x + inner.height()).min(inner.right()));
                        pen.polyline(&[pos2(x0, inner.bottom() - (x0 - x)), pos2(x1, inner.bottom() - (x1 - x))], lw, pc, false);
                        x += step;
                    }
                }
                Some("grid") | Some("cross") => {
                    let mut x = inner.left() + step;
                    while x < inner.right() {
                        pen.polyline(&[pos2(x, inner.top()), pos2(x, inner.bottom())], lw, pc, false);
                        x += step;
                    }
                    let mut y = inner.top() + step;
                    while y < inner.bottom() {
                        pen.polyline(&[pos2(inner.left(), y), pos2(inner.right(), y)], lw, pc, false);
                        y += step;
                    }
                }
                Some("dots") => {
                    let mut y = inner.top() + step / 2.0;
                    while y < inner.bottom() {
                        let mut x = inner.left() + step / 2.0;
                        while x < inner.right() {
                            pen.circle(pos2(x, y), 0.9 * z.sqrt(), pc, None);
                            x += step;
                        }
                        y += step;
                    }
                }
                _ => {}
            }
        }
        // eigener Rahmen
        let border = crate::more::kv(n.prop(crate::model::P_BORDER));
        if !border.is_empty() {
            let bc = crate::more::kv_get(&border, "color").and_then(parse_hex).unwrap_or(col);
            let bw = crate::more::kv_get(&border, "width").and_then(|w| w.parse::<f32>().ok()).unwrap_or(1.6) * z.sqrt();
            if bw > 0.0 {
                let ring: Vec<Pos2> = match &outline {
                    Some(pts) => pts.iter().copied().chain(pts.first().copied()).collect(),
                    None => vec![r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()],
                };
                if dashed_prop(&border) || outline.is_some() {
                    pen.polyline(&ring, bw, bc, dashed_prop(&border));
                } else {
                    pen.rect(r, corner, Color32::TRANSPARENT, Some((bw, bc)));
                }
            }
        }
        let text_col = n.text_color.as_deref().and_then(parse_hex).unwrap_or(text_col);
        // Formen mit Rand um den Text (Raute, Ellipse …): Inhalt im inneren Rechteck
        let outer = r;
        let r = shape_inner(own_shape, r);
        // Inhalt: Bild, Symbole, Text, Marker
        let pad = node_pad(map, p.id, d) * z;
        let mut img_h = 0.0;
        let mut r = r;
        let mut side_img = false;
        if let (Some(key), Some((iw, ih))) = (n.image.as_deref(), image_box(map, p.id, self.images)) {
            let size = vec2(iw, ih) * z;
            let ir = match mindfrei_core::imaging::position(n) {
                "left" => Rect::from_min_size(pos2(r.left() + pad.x, r.center().y - size.y / 2.0), size),
                "right" => Rect::from_min_size(pos2(r.right() - pad.x - size.x, r.center().y - size.y / 2.0), size),
                "bottom" => Rect::from_center_size(pos2(r.center().x, r.bottom() - pad.y - size.y / 2.0), size),
                _ => Rect::from_center_size(pos2(r.center().x, r.top() + pad.y + size.y / 2.0), size),
            };
            if let Some(name) = key.strip_prefix("clip:") {
                clipart(pen, ir, name, col, t.dark);
            } else {
                pen.image(ir, key);
            }
            // Text und Symbole kommen in den Rest des Punkts
            match mindfrei_core::imaging::position(n) {
                "left" => {
                    r.min.x += size.x + 8.0 * z;
                    side_img = true;
                }
                "right" => {
                    r.max.x -= size.x + 8.0 * z;
                    side_img = true;
                }
                "bottom" => r.max.y -= size.y + 6.0 * z,
                _ => img_h = (ih + 6.0) * z,
            }
        }
        let no_text = n.text.trim().is_empty() && (n.formula.is_some() || n.table.is_some() || n.image.is_some());
        let lines = if no_text { Vec::new() } else { (self.lines)(p.id) };
        let lh = fs * 1.3 * z * mindfrei_core::look::line_spacing(n);
        let icons = icons_of(map, p.id);
        let icons_w = icons.len() as f32 * ICON * z;
        let tw = lines.iter().map(|l| (self.text_w)(l, fs, bold)).fold(0.0f32, f32::max) * z;
        let markers = markers_w(n) * z;
        let cw = icons_w + tw + markers;
        let centered = d <= 1 || free || matches!(p.dir, Dir::Down | Dir::Up | Dir::Spine);
        let x0 = if centered {
            r.center().x - cw / 2.0
        } else if p.dir == Dir::Left {
            r.right() - pad.x - cw
        } else {
            r.left() + pad.x
        };
        // neben einem Bild steht der Text senkrecht in der Mitte
        let top = if side_img { (r.center().y - lines.len().max(1) as f32 * lh / 2.0).max(r.top() + pad.y) } else { r.top() + pad.y + img_h };
        for (i, ic) in icons.iter().enumerate() {
            let at = pos2(x0 + (i as f32 + 0.5) * ICON * z - 0.5 * z, top + lh / 2.0);
            paint_icon(pen, ic, at, 15.0 * z);
            if self.ui {
                ICON_HITS.with(|h| h.borrow_mut().push((Rect::from_center_size(at, vec2(15.0, 15.0) * z), p.id, ic.clone())));
            }
        }
        let tx = x0 + icons_w;
        let mut y = top;
        let align = match n.align.as_deref() {
            Some("left") => 0,
            Some("center") => 1,
            Some("right") => 2,
            _ if centered => 1,
            _ => 0,
        };
        for l in &lines {
            let lw = (self.text_w)(l, fs, bold) * z;
            let lx = match align {
                1 => tx + (tw - lw) / 2.0,
                2 => tx + tw - lw,
                _ => tx,
            };
            let (pos, anchor) = match align {
                1 => (pos2(tx + tw / 2.0, y), Align2::CENTER_TOP),
                2 => (pos2(tx + tw, y), Align2::RIGHT_TOP),
                _ => (pos2(tx, y), Align2::LEFT_TOP),
            };
            if n.italic {
                pen.text_italic(pos, anchor, l, fs * z, bold, text_col);
            } else {
                pen.text(pos, anchor, l, fs * z, bold, text_col);
            }
            let th = (fs * z / 14.0).max(0.8);
            if n.underline {
                let uy = y + fs * z * 1.12;
                pen.polyline(&[pos2(lx, uy), pos2(lx + lw, uy)], th, text_col, false);
            }
            if n.strike {
                let sy = y + fs * z * 0.62;
                pen.polyline(&[pos2(lx, sy), pos2(lx + lw, sy)], th, text_col, false);
            }
            y += lh;
        }
        // Formel unter dem Text
        if let Some(fb) = formula_box(map, p.id, d, self.text_w) {
            let fx = if centered { r.center().x - fb.w * z / 2.0 } else if p.dir == Dir::Left { r.right() - pad.x - fb.w * z } else { r.left() + pad.x };
            let base = y + (fb.asc + 3.0) * z;
            paint_formula(pen, &fb, fx, base, z, text_col);
            y += (fb.asc + fb.desc + 6.0) * z;
        }
        // Tabelle unter Text und Formel
        if let (Some(tbl), Some((cw, w, h))) = (n.table.as_ref(), table_box(map, p.id, self.text_w)) {
            let tx0 = if centered { r.center().x - w * z / 2.0 } else if p.dir == Dir::Left { r.right() - pad.x - w * z } else { r.left() + pad.x };
            let tr = Rect::from_min_size(pos2(tx0, y + 3.0 * z), vec2(w, h) * z);
            let grid = if d <= 1 || free { text_col.gamma_multiply(0.6) } else { col };
            let cell_bg = if d <= 1 || free { Color32::from_white_alpha(40) } else { t.background };
            let fmt = mindfrei_core::table::fmt_of(n);
            pen.rect(tr, 3.0 * z, cell_bg, Some((1.0 * z.sqrt(), grid)));
            pen.rect(Rect::from_min_size(tr.min, vec2(w, TABLE_ROW) * z), 3.0 * z, grid.gamma_multiply(0.25), None);
            let xs: Vec<f32> = std::iter::once(0.0).chain(cw.iter().scan(0.0, |a, x| {
                *a += x;
                Some(*a)
            })).collect();
            let cols = cw.len();
            for (ri, row) in tbl.iter().enumerate() {
                for (c, cell) in row.iter().enumerate().take(cols) {
                    let Some((rs, cs)) = fmt.span(ri, c) else { continue };
                    let (rs, cs) = (rs.min(tbl.len() - ri), cs.min(cols - c));
                    let cr = Rect::from_min_max(
                        pos2(tr.left() + xs[c] * z, tr.top() + ri as f32 * TABLE_ROW * z),
                        pos2(tr.left() + xs[c + cs] * z, tr.top() + (ri + rs) as f32 * TABLE_ROW * z),
                    );
                    if let Some(f) = fmt.fill(ri, c).and_then(parse_hex) {
                        pen.rect(cr.shrink(0.5), 0.0, f, None);
                    }
                    // Linie links und oben, außer am Rand der Tabelle
                    if c > 0 {
                        pen.polyline(&[cr.left_top(), cr.left_bottom()], 0.8 * z.sqrt(), grid, false);
                    }
                    if ri > 0 {
                        pen.polyline(&[cr.left_top(), cr.right_top()], 0.8 * z.sqrt(), grid, false);
                    }
                    if !cell.is_empty() {
                        let fill = fmt.fill(ri, c).and_then(parse_hex);
                        let tc = fill.map_or(text_col, |f| if f.r() as u32 * 299 + f.g() as u32 * 587 + f.b() as u32 * 114 > 140_000 { Color32::from_gray(25) } else { Color32::WHITE });
                        let (pos, al) = if cs > 1 || rs > 1 { (cr.center(), Align2::CENTER_CENTER) } else { (pos2(cr.left() + 7.0 * z, cr.center().y), Align2::LEFT_CENTER) };
                        pen.text(pos, al, cell, TABLE_FS * z, ri == 0, tc);
                    }
                }
            }
            y += (h + 6.0) * z;
        }
        let mut mx = tx + tw + 7.0 * z;
        let mark_col = if d <= 1 || free { text_col.gamma_multiply(0.85) } else { col };
        let my = top + lh / 2.0;
        if !n.note.is_empty() {
            for k in 0..3 {
                let yy = my - 3.0 * z + k as f32 * 3.0 * z;
                pen.polyline(&[pos2(mx - 4.0 * z, yy), pos2(mx + 4.0 * z, yy)], 1.2 * z.sqrt(), mark_col, false);
            }
            mx += 14.0 * z;
        }
        if n.link.is_some() {
            pen.rect(Rect::from_center_size(pos2(mx - 2.0 * z, my), vec2(7.0, 5.0) * z), 2.5 * z, Color32::TRANSPARENT, Some((1.2 * z.sqrt(), mark_col)));
            pen.rect(Rect::from_center_size(pos2(mx + 2.0 * z, my), vec2(7.0, 5.0) * z), 2.5 * z, Color32::TRANSPARENT, Some((1.2 * z.sqrt(), mark_col)));
            mx += 14.0 * z;
        }
        let nc = n.comments().len();
        if nc > 0 {
            let b = Rect::from_center_size(pos2(mx, my - 1.0 * z), vec2(11.0, 8.0) * z);
            pen.rect(b, 2.5 * z, mark_col, None);
            pen.polygon(&[b.left_bottom() + vec2(2.0 * z, -0.5), b.left_bottom() + vec2(6.0 * z, -0.5), b.left_bottom() + vec2(2.5 * z, 3.5 * z)], mark_col);
            mx += 15.0 * z;
        }
        if n.prop(crate::model::P_ATTACH).is_some() {
            // Büroklammer
            let k = z;
            pen.polyline(&[pos2(mx - 2.0 * k, my + 4.0 * k), pos2(mx - 2.0 * k, my - 3.0 * k), pos2(mx, my - 5.0 * k), pos2(mx + 2.0 * k, my - 3.0 * k), pos2(mx + 2.0 * k, my + 3.0 * k), pos2(mx + 0.5 * k, my + 4.5 * k), pos2(mx - 0.5 * k, my + 3.0 * k), pos2(mx - 0.5 * k, my - 2.0 * k)], 1.1 * z.sqrt(), mark_col, false);
            mx += 13.0 * z;
        }
        if n.locked() {
            // Schloss
            let b = Rect::from_center_size(pos2(mx, my + 1.5 * z), vec2(8.0, 6.0) * z);
            pen.rect(b, 1.0 * z, mark_col, None);
            pen.polyline(&[b.left_top() + vec2(1.5 * z, 0.0), pos2(b.left() + 1.5 * z, b.top() - 2.5 * z), pos2(b.center().x, b.top() - 4.0 * z), pos2(b.right() - 1.5 * z, b.top() - 2.5 * z), b.right_top() - vec2(1.5 * z, 0.0)], 1.2 * z.sqrt(), mark_col, false);
            mx += 13.0 * z;
        }
        if n.prop(crate::model::P_REMIND).is_some() {
            // Glocke
            let k = z;
            let bell = [pos2(mx - 4.0 * k, my + 3.0 * k), pos2(mx - 3.0 * k, my + 1.5 * k), pos2(mx - 3.0 * k, my - 1.5 * k), pos2(mx - 1.5 * k, my - 3.5 * k), pos2(mx, my - 4.0 * k), pos2(mx + 1.5 * k, my - 3.5 * k), pos2(mx + 3.0 * k, my - 1.5 * k), pos2(mx + 3.0 * k, my + 1.5 * k), pos2(mx + 4.0 * k, my + 3.0 * k)];
            pen.polygon(&bell, mark_col);
            pen.circle(pos2(mx, my + 4.2 * k), 1.2 * k, mark_col, None);
        }

        // Zweite Zeile: Tags und Aufgabe
        let tags = n.tags();
        let task = task_line(map, p.id);
        if !tags.is_empty() || task.is_some() {
            let w2 = row2_width(map, p.id, self.text_w) * z;
            let mut x = if centered {
                r.center().x - w2 / 2.0
            } else if p.dir == Dir::Left {
                r.right() - pad.x - w2
            } else {
                r.left() + pad.x
            };
            let y2 = y + 2.0 * z;
            let sub = if d <= 1 || free { text_col.gamma_multiply(0.9) } else { t.muted };
            for tg in tags {
                let w = ((self.text_w)(&tg, 11.0, false) + 10.0) * z;
                let pr = Rect::from_min_size(pos2(x, y2), vec2(w, 15.0 * z));
                let fill = if d <= 1 || free { Color32::from_white_alpha(70) } else { mix(t.background, col, 0.22) };
                pen.rect(pr, 7.5 * z, fill, None);
                pen.text(pr.center(), Align2::CENTER_CENTER, &tg, 11.0 * z, false, if d <= 1 || free { text_col } else { t.text });
                x += w + 4.0 * z;
            }
            if let Some(tl) = task {
                pen.text(pos2(x, y2 + 1.0 * z), Align2::LEFT_TOP, &tl, 11.5 * z, false, sub);
            }
        }

        if !self.ui {
            return;
        }
        // Einklapp-Knopf
        if !n.children.is_empty() && p.id != self.layout.root {
            let c = fold_button_pos(p, r, shape);
            if n.folded {
                pen.circle(c, 9.0 * z.sqrt(), col, None);
                pen.text(c, Align2::CENTER_CENTER, &n.children.len().to_string(), 10.0 * z.sqrt(), true, Color32::WHITE);
            } else if self.hover.is_some_and(|h| r.expand(14.0).contains(h)) {
                pen.circle(c, 7.0 * z.sqrt(), t.background, Some((1.3, col)));
                pen.polyline(&[c - vec2(3.5, 0.0) * z.sqrt(), c + vec2(3.5, 0.0) * z.sqrt()], 1.3, col, false);
            }
        }
        let r = outer;
        if self.selected == Some(p.id) || self.multi.contains(&p.id) {
            let rad = if d == 0 { (r.height() / 2.0 + 4.0).min(120.0) } else { 10.0 };
            pen.rect(r.expand(5.0), rad, Color32::TRANSPARENT, Some((2.0, t.select)));
        }
    }

    /// Wasserzeichen: der Text schwach und versetzt über die ganze Map verteilt.
    fn watermark(&self, pen: &mut dyn Pen) {
        let Some(w) = self.map.style.watermark.as_deref() else { return };
        let b = self.layout.bounds;
        let area = Rect::from_min_size(pos2(b.x, b.y), vec2(b.w, b.h));
        let area = Rect::from_min_max(self.origin + area.min.to_vec2() * self.z, self.origin + area.max.to_vec2() * self.z).expand(40.0 * self.z);
        let size = 40.0 * self.z;
        let col = self.theme.text.gamma_multiply(0.07);
        let step_x = ((self.text_w)(w, 40.0, true) + 120.0) * self.z;
        let step_y = 150.0 * self.z;
        let mut y = area.top() + step_y / 2.0;
        let mut row = 0;
        while y < area.bottom() && row < 60 {
            let mut x = area.left() + if row % 2 == 0 { 0.0 } else { step_x / 2.0 };
            while x < area.right() {
                pen.text(pos2(x, y), Align2::LEFT_CENTER, w, size, true, col);
                x += step_x.max(40.0);
            }
            y += step_y;
            row += 1;
        }
    }

    /// Lage der Sprechblase: auf der linken Seite nach links, sonst nach rechts oben.
    /// Sprechblase: Platz aus der Anordnung (dort freigehalten), in Bildschirmkoordinaten.
    pub fn callout_rect(&self, p: &Placed) -> Option<Rect> {
        self.map.nodes[p.id].callout.as_ref()?;
        p.callout.as_ref().map(|c| self.r(c))
    }

    /// Alles, was gezeichnet wird (Punkte, Beziehungsbögen mit Beschriftung, Sprechblasen), in Bildschirmkoordinaten.
    pub fn extent(&self) -> Rect {
        let mut b = Rect::NOTHING;
        for p in &self.layout.placed {
            b = b.union(self.r(&p.rect));
            if let Some(c) = self.callout_rect(p) {
                b = b.union(c);
            }
        }
        for sb in &self.layout.summaries {
            b = b.union(self.r(&sb.label));
        }
        // Äste, die um Punkte herum geführt werden, können über die Punkte hinausragen
        for c in self.layout.curves.iter().flatten().filter(|p| p.len() > 1).flat_map(|p| p.iter()) {
            for q in bezier_points(c.map(|(x, y)| self.s(x, y)), 12) {
                b = b.union(Rect::from_center_size(q, vec2(6.0, 6.0) * self.z));
            }
        }
        // Gitter der Tabellen und Ringe des Sonnendiagramms
        if self.layout.kind.plain_axes() {
            for &(x, y) in self.layout.axes.iter().flatten() {
                b = b.union(Rect::from_center_size(self.s(x, y), vec2(4.0, 4.0) * self.z));
            }
        }
        // Achse der Fischgräte reicht 30 px über den letzten Hauptast hinaus
        if self.layout.kind == LayoutKind::Fishbone {
            if let Some(rp) = self.layout.get(self.layout.root) {
                let min_x = self.layout.placed.iter().filter(|p| p.dir == Dir::Spine).map(|p| p.rect.x).fold(rp.rect.x, f32::min);
                let y = rp.rect.center().1;
                b = b.union(Rect::from_two_pos(self.s(min_x - 30.0, y - 4.0), self.s(rp.rect.x, y + 4.0)));
            }
        }
        for i in 0..self.map.arrows.len() {
            if let Some(path) = self.arrow_path(i) {
                let lk = mindfrei_core::look::ArrowLook::of(&self.map.arrows[i]);
                let pts = arrow_points(&path, &lk, self.z);
                for &q in &pts {
                    b = b.union(Rect::from_center_size(q, vec2(12.0, 12.0) * self.z));
                }
                // Beschriftung an ihrer Stelle auf dem Weg
                if !self.map.arrows[i].label.is_empty() {
                    let mid = polyline_at(&pts, lk.label_at);
                    let w = (self.text_w)(&self.map.arrows[i].label, 12.0, false) * self.z + 16.0 * self.z;
                    b = b.union(Rect::from_center_size(mid, vec2(w, 24.0 * self.z)));
                }
            }
        }
        b
    }

    fn callout(&self, pen: &mut dyn Pen, p: &Placed) {
        let z = self.z;
        let Some(text) = self.map.nodes[p.id].callout.as_deref() else { return };
        let r = self.r(&p.rect);
        let des = design_of(self.map).map(|(d, _)| d.callout);
        let col = des.and_then(|l| design_paint(self.map, p.id, l.line).or_else(|| design_paint(self.map, p.id, l.fill))).unwrap_or_else(|| branch_color(self.map, self.theme, p.id));
        let Some(b) = self.callout_rect(p) else { return };
        // Callout nach dem Design: Füllung, Rand und Schrift wie in EdrawMind
        let fill = des.and_then(|l| design_paint(self.map, p.id, l.fill)).unwrap_or_else(|| mix(self.theme.background, col, 0.14));
        let tcol = des.and_then(|l| design_paint(self.map, p.id, l.text)).map(|c| c.to_opaque()).unwrap_or(if des.is_some() { on(fill) } else { self.theme.text });
        // Spitze von der Kante der Blase, die dem Punkt zugewandt ist, zum Punkt
        let near_x = |x: f32| x.clamp(b.left() + 10.0 * z, b.right() - 24.0 * z);
        if b.bottom() <= r.top() || b.top() >= r.bottom() {
            let above = b.bottom() <= r.top();
            let edge = if above { b.bottom() - 1.0 } else { b.top() + 1.0 };
            let tip_y = if above { r.top() } else { r.bottom() };
            let tip_x = r.center().x.clamp(r.left() + 12.0 * z, r.right() - 12.0 * z).clamp(b.left() - 40.0 * z, b.right() + 40.0 * z);
            let bx = near_x(tip_x - 7.0 * z);
            pen.polygon(&[pos2(bx, edge), pos2(bx + 14.0 * z, edge), pos2(tip_x, tip_y)], col);
        } else {
            let left = b.right() <= r.left();
            let edge = if left { b.right() - 1.0 } else { b.left() + 1.0 };
            let tip_x = if left { r.left() } else { r.right() };
            let cy = b.center().y;
            pen.polygon(&[pos2(edge, cy - 7.0 * z), pos2(edge, cy + 7.0 * z), pos2(tip_x, r.center().y)], col);
        }
        pen.rect(b, 8.0 * z, fill, Some((1.4 * z.sqrt(), col)));
        let mut y = b.top() + 6.0 * z;
        for l in text.lines() {
            pen.text(pos2(b.left() + 10.0 * z, y), Align2::LEFT_TOP, l, 12.5 * z, false, tcol);
            y += crate::layout::CALLOUT_LINE * z;
        }
    }

    /// Punkte einer Beziehung (Bildschirm), für Zeichnen und Treffertest.
    pub fn arrow_curve(&self, i: usize) -> Option<[Pos2; 4]> {
        crate::route::arrow_curve(self.layout, self.map, i).map(|c| c.map(|(x, y)| self.s(x, y)))
    }

    /// Weg einer Beziehung auf dem Bildschirm (eine oder mehrere Kurven).
    pub fn arrow_path(&self, i: usize) -> Option<Vec<[Pos2; 4]>> {
        crate::route::arrow_path(self.layout, i).map(|v| v.iter().map(|c| c.map(|(x, y)| self.s(x, y))).collect())
    }

    fn arrows(&self, pen: &mut dyn Pen) {
        let z = self.z;
        for (i, a) in self.map.arrows.iter().enumerate() {
            let Some(path) = self.arrow_path(i) else { continue };
            // ohne eigene Farbe: Farbe der Beziehung aus dem Design
            let rel = design_of(self.map).map(|(d, _)| d.relation);
            let col = a.color.as_deref().and_then(parse_hex).or_else(|| rel.and_then(|r| design_paint(self.map, self.map.root, r.line))).unwrap_or(mix(self.theme.muted, self.theme.text, 0.3));
            let sel = self.sel_arrow == Some(i);
            let lk = mindfrei_core::look::ArrowLook::of(a);
            let w = if sel { lk.width + 0.9 } else { lk.width } * z.sqrt();
            let col = if sel { self.theme.select } else { col };
            let pts = arrow_points(&path, &lk, z);
            let (Some(&first), Some(&end)) = (pts.first(), pts.last()) else { continue };
            match lk.dash {
                mindfrei_core::look::Dash::Dash => pen.polyline(&pts, w, col, true),
                d => dashed_polyline(pen, &pts, w, col, d.pattern(w)),
            }
            let s = (6.0 + 2.0 * lk.width) * z.sqrt();
            let n = pts.len();
            if lk.end && n >= 2 {
                // Richtung aus einem Stück Abstand, damit kurze Endstücke der Kurve nicht kippen
                let back = pts.iter().rev().find(|q| q.distance(end) > s * 0.8).copied().unwrap_or(pts[n - 2]);
                arrow_head(pen, back, end, s, col);
            }
            if lk.start && n >= 2 {
                let fwd = pts.iter().find(|q| q.distance(first) > s * 0.8).copied().unwrap_or(pts[1]);
                arrow_head(pen, fwd, first, s, col);
            }
            if !a.label.is_empty() {
                let m = polyline_at(&pts, lk.label_at);
                let fs = 12.0 * z;
                let w = (self.text_w)(&a.label, 12.0, false) * z + 12.0 * z;
                let r = Rect::from_center_size(m, vec2(w, fs + 8.0 * z));
                pen.rect(r, 5.0 * z, self.theme.background, Some((1.0, col)));
                pen.text(m, Align2::CENTER_CENTER, &a.label, fs, false, self.theme.text);
            }
        }
    }

    /// Welche Beziehung liegt unter dem Zeiger?
    pub fn hit_arrow(&self, pos: Pos2) -> Option<usize> {
        (0..self.map.arrows.len()).find(|&i| {
            self.arrow_path(i).is_some_and(|v| {
                let pts = arrow_points(&v, &mindfrei_core::look::ArrowLook::of(&self.map.arrows[i]), self.z);
                pts.windows(2).any(|w| dist_to_segment(pos, w[0], w[1]) < 7.0)
            })
        })
    }
}

/// Linienzug einer Beziehung in ihrer Form: gerade, gewinkelt oder wie geführt.
pub fn arrow_points(path: &[[Pos2; 4]], look: &mindfrei_core::look::ArrowLook, z: f32) -> Vec<Pos2> {
    let (Some(f), Some(l)) = (path.first(), path.last()) else { return Vec::new() };
    let (first, end) = (f[0], l[3]);
    match look.shape {
        mindfrei_core::look::LineShape::Straight => vec![first, end],
        mindfrei_core::look::LineShape::Elbow => {
            let mx = (first.x + end.x) / 2.0 + look.mid * z;
            vec![first, pos2(mx, first.y), pos2(mx, end.y), end]
        }
        // mehrteilig als ein Linienzug, damit die Strichelung durchläuft
        mindfrei_core::look::LineShape::Curve => path.iter().enumerate().flat_map(|(k, c)| bezier_points(*c, 24).into_iter().skip(usize::from(k > 0))).collect(),
    }
}

/// Lage eines Punkts als Anteil der Länge eines Linienzugs (0 = Anfang, 1 = Ende).
pub fn polyline_fraction(pts: &[Pos2], p: Pos2) -> f32 {
    let total: f32 = pts.windows(2).map(|w| w[0].distance(w[1])).sum();
    if total <= 0.0 {
        return 0.5;
    }
    let (mut best, mut best_d, mut run) = (0.5, f32::INFINITY, 0.0);
    for w in pts.windows(2) {
        let ab = w[1] - w[0];
        let len = ab.length();
        let t = if len > 0.0 { ((p - w[0]).dot(ab) / (len * len)).clamp(0.0, 1.0) } else { 0.0 };
        let d = p.distance(w[0] + ab * t);
        if d < best_d {
            (best, best_d) = ((run + t * len) / total, d);
        }
        run += len;
    }
    best
}

/// Punkt bei einem Anteil `t` der Länge eines Linienzugs.
pub fn polyline_at(pts: &[Pos2], t: f32) -> Pos2 {
    let total: f32 = pts.windows(2).map(|w| w[0].distance(w[1])).sum();
    let mut left = total * t.clamp(0.0, 1.0);
    for w in pts.windows(2) {
        let d = w[0].distance(w[1]);
        if d >= left && d > 0.0 {
            return w[0] + (w[1] - w[0]) * (left / d);
        }
        left -= d;
    }
    pts.last().copied().unwrap_or(Pos2::ZERO)
}

/// Abstand eines Punkts zu einer Strecke.
fn dist_to_segment(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    let ab = b - a;
    let t = if ab.length_sq() > 0.0 { ((p - a).dot(ab) / ab.length_sq()).clamp(0.0, 1.0) } else { 0.0 };
    p.distance(a + ab * t)
}

/// Umriss eines abgerundeten Rechtecks als geschlossener Linienzug.
fn round_rect_points(r: Rect, radius: f32) -> Vec<Pos2> {
    let rad = radius.min(r.width() / 2.0).min(r.height() / 2.0).max(0.0);
    let mut out = Vec::with_capacity(40);
    let corners = [(r.right() - rad, r.top() + rad, -90.0f32), (r.right() - rad, r.bottom() - rad, 0.0), (r.left() + rad, r.bottom() - rad, 90.0), (r.left() + rad, r.top() + rad, 180.0)];
    for (cx, cy, a0) in corners {
        for k in 0..=8 {
            let a = (a0 + 90.0 * k as f32 / 8.0).to_radians();
            out.push(pos2(cx + rad * a.cos(), cy + rad * a.sin()));
        }
    }
    if let Some(&f) = out.first() {
        out.push(f);
    }
    out
}

/// Linienzug gestrichelt bzw. gepunktet (Strich, Lücke in Bildpunkten).
pub fn dashed_polyline(pen: &mut dyn Pen, pts: &[Pos2], w: f32, c: Color32, pattern: Option<(f32, f32)>) {
    let Some((on, off)) = pattern else {
        pen.polyline(pts, w, c, false);
        return;
    };
    let mut drawing = true;
    let mut left = on;
    let mut seg: Vec<Pos2> = pts.first().copied().into_iter().collect();
    for win in pts.windows(2) {
        let (mut a, b) = (win[0], win[1]);
        let mut len = a.distance(b);
        while len > 1e-3 {
            let step = left.min(len);
            let p = a + (b - a).normalized() * step;
            if drawing {
                seg.push(p);
            }
            left -= step;
            len -= step;
            a = p;
            if left <= 1e-3 {
                if drawing && seg.len() > 1 {
                    pen.polyline(&seg, w, c, false);
                }
                drawing = !drawing;
                left = if drawing { on } else { off };
                seg = vec![a];
            }
        }
    }
    if drawing && seg.len() > 1 {
        pen.polyline(&seg, w, c, false);
    }
}

/// Pfeilspitze am Ende einer Linie von `a` nach `b`.
fn arrow_head(pen: &mut dyn Pen, a: Pos2, b: Pos2, size: f32, c: Color32) {
    if a.distance(b) < 0.01 {
        return;
    }
    let dir = (b - a).normalized();
    let side = vec2(-dir.y, dir.x);
    pen.polygon(&[b, b - dir * size + side * size * 0.5, b - dir * size - side * size * 0.5], c);
}

/// Handgezeichneter Stil: Linien leicht zittrig und doppelt, Rahmen als freie Linien.
struct SketchPen<'a> {
    inner: &'a mut dyn Pen,
    /// Füllung: hachure | crosshatch | zigzag | dots; None = voll
    fill: Option<&'a str>,
    /// Hintergrund: so gefüllte Flächen (Beschriftungen) bleiben voll
    bg: Color32,
    /// dunkle Schrift für helle, schraffierte Flächen (weiße Schrift wäre unlesbar)
    ink: Option<Color32>,
}

/// Schraffurlinien in einem Umriss: Strecken unter `angle` Grad im Abstand `gap` (gerade/ungerade-Regel).
pub fn hachure(poly: &[Pos2], angle: f32, gap: f32) -> Vec<(Pos2, Pos2)> {
    if poly.len() < 3 || gap <= 0.5 {
        return Vec::new();
    }
    let (sn, cs) = angle.to_radians().sin_cos();
    // in ein Koordinatensystem drehen, in dem die Schraffur waagrecht liegt
    let rot = |p: Pos2| pos2(p.x * cs + p.y * sn, -p.x * sn + p.y * cs);
    let back = |p: Pos2| pos2(p.x * cs - p.y * sn, p.x * sn + p.y * cs);
    let pts: Vec<Pos2> = poly.iter().map(|&p| rot(p)).collect();
    let (y0, y1) = pts.iter().fold((f32::INFINITY, f32::NEG_INFINITY), |(a, b), p| (a.min(p.y), b.max(p.y)));
    let mut out = Vec::new();
    let mut y = y0 + gap / 2.0;
    let mut guard = 0;
    while y < y1 && guard < 2000 {
        let mut xs: Vec<f32> = Vec::new();
        for k in 0..pts.len() {
            let (a, b) = (pts[k], pts[(k + 1) % pts.len()]);
            if (a.y <= y && b.y > y) || (b.y <= y && a.y > y) {
                xs.push(a.x + (y - a.y) / (b.y - a.y) * (b.x - a.x));
            }
        }
        xs.sort_by(f32::total_cmp);
        for pair in xs.chunks_exact(2) {
            if pair[1] - pair[0] > 1.0 {
                out.push((back(pos2(pair[0], y)), back(pos2(pair[1], y))));
            }
        }
        y += gap;
        guard += 1;
    }
    out
}

/// Liegt `p` im Umriss (gerade/ungerade-Regel)?
fn inside(poly: &[Pos2], p: Pos2) -> bool {
    let mut c = false;
    for k in 0..poly.len() {
        let (a, b) = (poly[k], poly[(k + 1) % poly.len()]);
        if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
            c = !c;
        }
    }
    c
}

/// Sanfte Verschiebung, die nur vom Ort abhängt: aneinanderstoßende Stücke passen zusammen,
/// und das Bild bleibt von Bild zu Bild gleich.
fn wobble(p: Pos2, pass: usize, amp: f32) -> Pos2 {
    let ph = pass as f32 * 1.7;
    let dx = (p.y * 0.045 + p.x * 0.012 + ph).sin() * 0.7 + (p.x * 0.11 - p.y * 0.031 + ph * 2.3).sin() * 0.3;
    let dy = (p.x * 0.047 - p.y * 0.015 + ph).cos() * 0.7 + (p.y * 0.12 + p.x * 0.027 + ph * 1.9).cos() * 0.3;
    p + vec2(dx, dy) * amp
}

impl SketchPen<'_> {
    fn sketch(&mut self, pts: &[Pos2], w: f32, c: Color32, dashed: bool) {
        // unterteilen, damit lange Strecken leicht wellig werden
        let mut fine = Vec::with_capacity(pts.len() * 4);
        for win in pts.windows(2) {
            let n = ((win[0].distance(win[1]) / 12.0).ceil() as usize).clamp(1, 80);
            for k in 0..n {
                fine.push(win[0] + (win[1] - win[0]) * (k as f32 / n as f32));
            }
        }
        if let Some(&l) = pts.last() {
            fine.push(l);
        }
        let amp = (w * 0.45).clamp(0.8, 2.2);
        for pass in 0..2 {
            let moved: Vec<Pos2> = fine.iter().map(|p| wobble(*p, pass, amp)).collect();
            self.inner.polyline(&moved, if pass == 0 { w } else { (w * 0.55).max(0.6) }, if pass == 0 { c } else { c.gamma_multiply(0.7) }, dashed);
        }
    }
}

impl SketchPen<'_> {
    /// Helle Schrift wird bei schraffierten Flächen dunkel (sie stünde sonst auf hellem Grund).
    fn ink_for(&self, c: Color32) -> Color32 {
        let l = 0.299 * c.r() as f32 + 0.587 * c.g() as f32 + 0.114 * c.b() as f32;
        match self.ink {
            Some(ink) if l > 200.0 => ink,
            _ => c,
        }
    }

    /// Soll diese Fläche schraffiert statt voll gefüllt werden?
    fn hatched(&self, fill: Color32, size: egui::Vec2) -> Option<&str> {
        let f = self.fill.filter(|f| *f != "solid")?;
        (fill.a() > 40 && fill != self.bg && size.x > 10.0 && size.y > 8.0 && size.x * size.y < 400_000.0).then_some(f)
    }

    /// Umriss leicht getönt und darüber Schraffur, Zickzack oder Punkte in der Füllfarbe.
    fn fill_sketch(&mut self, poly: &[Pos2], fill: Color32, style: &str) {
        self.inner.fill_shape(poly, fill.gamma_multiply(0.16));
        let (lo, hi) = poly.iter().fold((pos2(f32::INFINITY, f32::INFINITY), pos2(f32::NEG_INFINITY, f32::NEG_INFINITY)), |(lo, hi), p| (lo.min(*p), hi.max(*p)));
        let gap = ((hi - lo).min_elem() / 5.0).clamp(4.0, 8.0);
        let col = fill;
        match style {
            "dots" => {
                let mut y = lo.y + gap / 2.0;
                let mut row = 0;
                while y < hi.y {
                    let mut x = lo.x + gap / 2.0 + if row % 2 == 0 { 0.0 } else { gap / 2.0 };
                    while x < hi.x {
                        if inside(poly, pos2(x, y)) {
                            self.inner.circle(wobble(pos2(x, y), 3, 0.6), 1.2, col, None);
                        }
                        x += gap;
                    }
                    y += gap * 0.87;
                    row += 1;
                }
            }
            "zigzag" => {
                let lines = hachure(poly, -41.0, gap);
                let mut path: Vec<Pos2> = Vec::with_capacity(lines.len() * 2);
                for (k, (a, b)) in lines.into_iter().enumerate() {
                    if k % 2 == 0 {
                        path.extend([a, b]);
                    } else {
                        path.extend([b, a]);
                    }
                }
                let moved: Vec<Pos2> = path.iter().map(|p| wobble(*p, 2, 0.8)).collect();
                self.inner.polyline(&moved, 1.0, col, false);
            }
            _ => {
                let mut lines = hachure(poly, -41.0, gap);
                if style == "crosshatch" {
                    lines.extend(hachure(poly, 49.0, gap));
                }
                for (a, b) in lines {
                    self.inner.polyline(&[wobble(a, 1, 0.8), wobble(b, 2, 0.8)], 1.0, col, false);
                }
            }
        }
    }
}

impl Pen for SketchPen<'_> {
    fn bezier(&mut self, p: [Pos2; 4], w: f32, c: Color32, dashed: bool) {
        let pts = bezier_points(p, 20);
        self.sketch(&pts, w, c, dashed);
    }
    fn polyline(&mut self, pts: &[Pos2], w: f32, c: Color32, dashed: bool) {
        self.sketch(pts, w, c, dashed);
    }
    fn rect(&mut self, r: Rect, radius: f32, fill: Color32, stroke: Option<(f32, Color32)>) {
        match self.hatched(fill, r.size()).map(String::from) {
            Some(style) => self.fill_sketch(&round_rect_points(r, radius), fill, &style),
            None => self.inner.rect(r, radius, fill, None),
        }
        if let Some((w, c)) = stroke {
            let pts = round_rect_points(r, radius);
            self.sketch(&pts, w, c, false);
        }
    }
    fn circle(&mut self, c: Pos2, r: f32, fill: Color32, stroke: Option<(f32, Color32)>) {
        let ring: Vec<Pos2> = (0..=24).map(|k| k as f32 / 24.0 * std::f32::consts::TAU).map(|a| c + vec2(a.cos(), a.sin()) * r).collect();
        match self.hatched(fill, vec2(2.0 * r, 2.0 * r)).map(String::from) {
            Some(style) => self.fill_sketch(&ring, fill, &style),
            None => self.inner.circle(c, r, fill, None),
        }
        if let Some((w, col)) = stroke {
            self.sketch(&ring, w, col, false);
        }
    }
    fn fill_shape(&mut self, pts: &[Pos2], fill: Color32) {
        let (lo, hi) = pts.iter().fold((pos2(f32::INFINITY, f32::INFINITY), pos2(f32::NEG_INFINITY, f32::NEG_INFINITY)), |(lo, hi), p| (lo.min(*p), hi.max(*p)));
        match self.hatched(fill, hi - lo).map(String::from) {
            Some(style) => self.fill_sketch(pts, fill, &style),
            None => self.inner.fill_shape(pts, fill),
        }
    }
    fn polygon(&mut self, pts: &[Pos2], fill: Color32) {
        let (lo, hi) = pts.iter().fold((pos2(f32::INFINITY, f32::INFINITY), pos2(f32::NEG_INFINITY, f32::NEG_INFINITY)), |(lo, hi), p| (lo.min(*p), hi.max(*p)));
        // Dreiecke (Pfeilspitzen, Fächer nichtkonvexer Formen) bleiben voll
        match self.hatched(fill, hi - lo).filter(|_| pts.len() > 3).map(String::from) {
            Some(style) => self.fill_sketch(pts, fill, &style),
            None => self.inner.polygon(pts, fill),
        }
    }
    fn text(&mut self, p: Pos2, anchor: Align2, s: &str, size: f32, bold: bool, c: Color32) {
        let c = self.ink_for(c);
        self.inner.text(p, anchor, s, size, bold, c);
    }
    fn text_italic(&mut self, p: Pos2, anchor: Align2, s: &str, size: f32, bold: bool, c: Color32) {
        let c = self.ink_for(c);
        self.inner.text_italic(p, anchor, s, size, bold, c);
    }
    fn image(&mut self, r: Rect, key: &str) {
        self.inner.image(r, key);
    }
}

pub fn fold_button_pos(p: &Placed, r: Rect, shape: Shape) -> Pos2 {
    let y = if p.depth >= 2 && shape == Shape::Underline { r.bottom() } else { r.center().y };
    match p.dir {
        Dir::Right | Dir::Free | Dir::Spine => pos2(r.right() + 9.0, y),
        Dir::Left => pos2(r.left() - 9.0, y),
        Dir::Down | Dir::List => pos2(r.center().x, r.bottom() + 9.0),
        Dir::Up | Dir::ListUp => pos2(r.center().x, r.top() - 9.0),
    }
}

/// Bricht Text an Wortgrenzen um. Harte Zeilenumbrüche bleiben erhalten.
pub fn wrap_text(text: &str, max: f32, width: &dyn Fn(&str) -> f32) -> Vec<String> {
    let mut out = Vec::new();
    for para in text.split('\n') {
        // passt der ganze Absatz, gilt das auch für jeden Anfang davon: eine Messung statt einer je Wort
        // (führende Leerzeichen fallen beim Umbruch weg, daher dort wortweise)
        if !para.contains(' ') || (!para.starts_with(' ') && width(para) <= max) {
            out.push(para.to_string());
            continue;
        }
        // Breite eines Zeilenanfangs aus Wortbreiten schätzen (die werden über alle Punkte
        // wiederverwendet); genau gemessen wird nur, wenn die Schätzung nahe an der Grenze liegt.
        // So fällt jede Entscheidung wie bei genauer Messung jedes Anfangs.
        let space = width(" ");
        let mut line = String::new();
        let mut est = 0.0f32;
        let mut words = 0usize;
        for word in para.split(' ') {
            if line.is_empty() {
                line = word.to_string();
                est = width(word);
                words = 1;
                continue;
            }
            let guess = est + space + width(word);
            let margin = 2.0 + 0.5 * words as f32;
            let cand = format!("{line} {word}");
            let (wide, w) = if (guess - max).abs() <= margin {
                let w = width(&cand);
                (w > max, w)
            } else {
                (guess > max, guess)
            };
            if wide {
                out.push(std::mem::replace(&mut line, word.to_string()));
                est = width(word);
                words = 1;
            } else {
                line = cand;
                est = w;
                words += 1;
            }
        }
        out.push(line);
    }
    if out.is_empty() {
        out.push(String::new());
    }
    out
}

/// Ganze Map als SVG-Dokument in natürlicher Größe.
/// `transparent`: Hintergrund der Map auf „Keine Farbe“ – das Bild bekommt keine Hintergrundfläche.
pub fn svg_document(build: &dyn Fn(Pos2, f32) -> String, layout: &Layout, theme: &Theme, transparent: bool) -> String {
    let b = layout.bounds;
    let m = 40.0;
    let (w, h) = (b.w + 2.0 * m, b.h + 2.0 * m);
    let body = build(pos2(-b.x + m, -b.y + m), 1.0);
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w:.0}\" height=\"{h:.0}\" viewBox=\"0 0 {w:.0} {h:.0}\">\n{}{body}</svg>\n",
        if transparent { String::new() } else { format!("<rect width=\"100%\" height=\"100%\" fill=\"{}\"/>\n", rgba(theme.background)) }
    )
}

/// Schriftgröße der Kopfzeile in pt
pub const HEADER_PT: f32 = 9.0;

/// Grundlinie der Kopfzeile in pt ab Blattoberkante: mitten im oberen Rand.
pub fn header_baseline(page: &crate::page::PageSetup) -> f32 {
    (page.margin_mm * crate::page::MM_TO_PT * 0.5 + HEADER_PT * 0.35).max(HEADER_PT + 2.0)
}

/// x-Position (pt) und Ausrichtung von links, Mitte, rechts.
pub fn header_slots(page: &crate::page::PageSetup, pw: f32) -> [(f32, &'static str); 3] {
    let m = (page.margin_mm * crate::page::MM_TO_PT).max(12.0);
    [(m, "start"), (pw / 2.0, "middle"), (pw - m, "end")]
}

/// Text so setzen, dass er in `width` (pt) passt: erst kleiner (bis 70 %), dann mit „…“ gekürzt.
/// Breite geschätzt, damit Bildschirm und PDF gleich kürzen.
pub fn fit_text(text: &str, size: f32, width: f32, bold: bool) -> (String, f32) {
    let per = if bold { 0.58 } else { 0.53 };
    let est = |t: &str, sz: f32| t.chars().count() as f32 * sz * per;
    let w = est(text, size);
    if w <= width {
        return (text.to_string(), size);
    }
    let small = (size * width / w).max(size * 0.7);
    if est(text, small) <= width {
        return (text.to_string(), small);
    }
    let keep = ((width / (small * per)) as usize).saturating_sub(1);
    (text.chars().take(keep).collect::<String>().trim_end().to_string() + "…", small)
}

/// Bezeichnung, Inhalt und Lage eines Felds des Schriftkopfs, in pt relativ zum Blatt.
pub struct TbText {
    pub label: (String, f32, Pos2),
    pub value: (String, f32, Pos2),
    pub bold: bool,
}

/// Rahmen, Trennlinien (je Start, Ende in pt relativ zum Blatt) und Texte des Schriftkopfs.
pub fn title_block_parts(page: &crate::page::PageSetup, sheet: (f32, f32), vars: &crate::page::PageVars) -> (Rect, Vec<[Pos2; 2]>, Vec<TbText>) {
    use crate::page::{MM_TO_PT, TB_LABEL_PT, TB_TITLE_PT, TB_VALUE_PT};
    let tb = &page.title_block;
    let ((x, y, w, h), cells) = tb.cells(sheet, page.margin_mm * MM_TO_PT);
    let outer = Rect::from_min_size(pos2(x, y), vec2(w, h));
    let mut lines = Vec::new();
    let mut texts = Vec::new();
    let pad = 1.6 * MM_TO_PT;
    for c in &cells {
        if c.y > y + 0.1 {
            lines.push([pos2(c.x, c.y), pos2(c.x + c.w, c.y)]);
        }
        if c.x > x + 0.1 {
            lines.push([pos2(c.x, c.y), pos2(c.x, c.y + c.h)]);
        }
        let Some((label, value)) = tb.fields.get(c.field) else { continue };
        let inner = c.w - 2.0 * pad;
        let (l, ls) = fit_text(&crate::i18n::tr_dyn(label).to_uppercase(), TB_LABEL_PT, inner, false);
        let vsize = if c.big { TB_TITLE_PT } else { TB_VALUE_PT };
        let (v, vs) = fit_text(&vars.fill(value), vsize, inner, c.big);
        let vy = c.y + c.h - if c.big { 2.6 } else { 1.7 } * MM_TO_PT;
        texts.push(TbText { label: (l, ls, pos2(c.x + pad, c.y + pad * 0.6 + ls)), value: (v, vs, pos2(c.x + pad, vy)), bold: c.big });
    }
    (outer, lines, texts)
}

/// Schriftkopf auf dem Bildschirm: Blatt links oben bei `top`, `k` Bildpunkte je pt.
#[allow(clippy::too_many_arguments)]
pub fn paint_title_block(painter: &egui::Painter, page: &crate::page::PageSetup, sheet: (f32, f32), top: Pos2, k: f32, vars: &crate::page::PageVars, paper: Color32, ink: Color32) {
    let (outer, lines, texts) = title_block_parts(page, sheet, vars);
    let at = |p: Pos2| top + p.to_vec2() * k;
    let r = Rect::from_min_max(at(outer.min), at(outer.max));
    painter.rect_filled(r, 0.0, paper);
    let thin = egui::Stroke::new((0.35 * k).max(0.6), ink.gamma_multiply(0.55));
    for [a, b] in lines {
        painter.line_segment([at(a), at(b)], thin);
    }
    painter.rect_stroke(r, 0.0, egui::Stroke::new((0.8 * k).max(1.0), ink.gamma_multiply(0.85)), egui::StrokeKind::Middle);
    if crate::page::TB_LABEL_PT * k < 3.0 {
        return;
    }
    for t in texts {
        painter.text(at(t.label.2) + vec2(0.0, t.label.1 * k * 0.22), Align2::LEFT_BOTTOM, &t.label.0, egui::FontId::new(t.label.1 * k, family(false)), ink.gamma_multiply(0.55));
        painter.text(at(t.value.2) + vec2(0.0, t.value.1 * k * 0.22), Align2::LEFT_BOTTOM, &t.value.0, egui::FontId::new(t.value.1 * k, family(t.bold)), ink);
    }
}

/// Schriftkopf als SVG, Blatt links oben bei `(x0, y0)` pt.
#[allow(clippy::too_many_arguments)]
fn svg_title_block(out: &mut String, page: &crate::page::PageSetup, sheet: (f32, f32), x0: f32, y0: f32, vars: &crate::page::PageVars, paper: &str, ink: Color32, font: &str) {
    let (outer, lines, texts) = title_block_parts(page, sheet, vars);
    let o = outer.translate(vec2(x0, y0));
    out.push_str(&format!("<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" fill=\"{paper}\"/>\n", o.min.x, o.min.y, o.width(), o.height()));
    let thin = rgba(ink.gamma_multiply(0.55));
    for [a, b] in lines {
        out.push_str(&format!("<line x1=\"{:.2}\" y1=\"{:.2}\" x2=\"{:.2}\" y2=\"{:.2}\" stroke=\"{thin}\" stroke-width=\"0.35\"/>\n", a.x + x0, a.y + y0, b.x + x0, b.y + y0));
    }
    out.push_str(&format!("<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" fill=\"none\" stroke=\"{}\" stroke-width=\"0.8\"/>\n", o.min.x, o.min.y, o.width(), o.height(), rgba(ink.gamma_multiply(0.85))));
    let dim = rgba(ink.gamma_multiply(0.55));
    for t in texts {
        out.push_str(&format!(
            "<text x=\"{:.2}\" y=\"{:.2}\" font-family=\"{font}\" font-size=\"{:.2}\" letter-spacing=\"0.3\" fill=\"{dim}\">{}</text>\n",
            t.label.2.x + x0,
            t.label.2.y + y0,
            t.label.1,
            esc(&t.label.0)
        ));
        out.push_str(&format!(
            "<text x=\"{:.2}\" y=\"{:.2}\" font-family=\"{font}\" font-size=\"{:.2}\" font-weight=\"{}\" fill=\"{}\">{}</text>\n",
            t.value.2.x + x0,
            t.value.2.y + y0,
            t.value.1,
            if t.bold { "bold" } else { "normal" },
            rgba(ink),
            esc(&t.value.0)
        ));
    }
}

/// Map auf ihre Blätter gesetzt (Maße in Punkt), für PDF und Druck: ein SVG über alle Blätter,
/// das `render_pdf_pages` in Seiten schneidet. `vars(n)` liefert die Platzhalter für Blatt `n`.
pub fn svg_page(build: &dyn Fn(Pos2, f32) -> String, theme: &Theme, page: &crate::page::PageSetup, sheets: &crate::page::Sheets, transparent: bool, vars: &dyn Fn(u32) -> crate::page::PageVars) -> String {
    let z = sheets.scale;
    let (pw, ph) = (sheets.cols as f32 * sheets.page.0, sheets.rows as f32 * sheets.page.1);
    let origin = pos2(-sheets.origin.0 * z, -sheets.origin.1 * z);
    let mut body = build(origin, z);
    let bg = if page.background && transparent { "none".into() } else if page.background { rgba(theme.background) } else { "#ffffff".into() };
    if page.has_header() || page.title_block.visible() {
        let font = current_font().unwrap_or(crate::fonts::DEFAULT);
        let ink = if page.background { theme.text } else { Color32::from_gray(40) };
        let col = rgba(if page.background { theme.text.gamma_multiply(0.7) } else { Color32::from_gray(90) });
        let paper = if page.background && !transparent { rgba(theme.background) } else { "#ffffff".into() };
        for r in 0..sheets.rows {
            for c in 0..sheets.cols {
                let (x0, y0) = (c as f32 * sheets.page.0, r as f32 * sheets.page.1);
                let n = r * sheets.cols + c + 1;
                let v = vars(n);
                if page.has_header() {
                    for (i, (x, anchor)) in header_slots(page, sheets.page.0).into_iter().enumerate() {
                        let text = page.header_text(i, &v);
                        if !text.trim().is_empty() {
                            body.push_str(&format!(
                                "<text x=\"{:.1}\" y=\"{:.1}\" font-family=\"{font}\" font-size=\"{HEADER_PT:.1}\" fill=\"{col}\" text-anchor=\"{anchor}\">{}</text>\n",
                                x0 + x,
                                y0 + header_baseline(page),
                                esc(&text)
                            ));
                        }
                    }
                }
                if page.title_block.on_page(n, sheets.count()) {
                    svg_title_block(&mut body, page, sheets.page, x0, y0, &v, &paper, ink, font);
                }
            }
        }
    }
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{pw:.2}\" height=\"{ph:.2}\" viewBox=\"0 0 {pw:.2} {ph:.2}\">\n<rect width=\"100%\" height=\"100%\" fill=\"{bg}\"/>\n{body}</svg>\n"
    )
}

/// Bilder von der Platte, einmal geladen und als Textur zwischengespeichert.
#[derive(Default)]
pub struct ImageCache {
    pub(crate) entries: std::cell::RefCell<std::collections::HashMap<String, Option<ImageEntry>>>,
    pub ctx: Option<egui::Context>,
    /// Ordner der Map: relative Bildpfade (Freeplane) gelten relativ dazu
    pub base: std::cell::RefCell<Option<std::path::PathBuf>>,
}

pub(crate) struct ImageEntry {
    size: (f32, f32),
    tex: Option<egui::TextureHandle>,
    bytes: Vec<u8>,
    mime: &'static str,
    rgba: Option<egui::ColorImage>,
}

impl ImageCache {
    fn load(&self, key: &str) {
        if self.entries.borrow().contains_key(key) {
            return;
        }
        let entry = (|| {
            if key.starts_with("clip:") {
                return None;
            }
            if let Some((bytes, mime)) = crate::media::data_uri_bytes(key) {
                let img = image::load_from_memory(&bytes).ok()?;
                let (bytes, mime) = if mime == "image/png" || mime == "image/jpeg" {
                    (bytes, if mime == "image/png" { "image/png" } else { "image/jpeg" })
                } else {
                    let mut out = std::io::Cursor::new(Vec::new());
                    img.write_to(&mut out, image::ImageFormat::Png).ok()?;
                    (out.into_inner(), "image/png")
                };
                let small = img.thumbnail(720, 560).to_rgba8();
                let size = (img.width() as f32, img.height() as f32);
                let ci = egui::ColorImage::from_rgba_unmultiplied([small.width() as usize, small.height() as usize], small.as_raw());
                return Some(ImageEntry { size, tex: None, bytes, mime, rgba: Some(ci) });
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                let path = std::path::Path::new(key);
                let path = match (path.is_relative(), self.base.borrow().as_ref()) {
                    (true, Some(b)) if b.join(path).exists() => b.join(path),
                    _ => path.to_path_buf(),
                };
                let bytes = std::fs::read(&path).ok()?;
                let img = image::load_from_memory(&bytes).ok()?;
                let mime = if key.to_lowercase().ends_with(".png") { "image/png" } else { "image/jpeg" };
                // für SVG/PDF immer als PNG einbetten, wenn kein JPEG
                let (bytes, mime) = if mime == "image/jpeg" && !(key.to_lowercase().ends_with(".jpg") || key.to_lowercase().ends_with(".jpeg")) {
                    let mut out = std::io::Cursor::new(Vec::new());
                    img.write_to(&mut out, image::ImageFormat::Png).ok()?;
                    (out.into_inner(), "image/png")
                } else {
                    (bytes, mime)
                };
                let small = img.thumbnail(720, 560).to_rgba8();
                let size = (img.width() as f32, img.height() as f32);
                let ci = egui::ColorImage::from_rgba_unmultiplied([small.width() as usize, small.height() as usize], small.as_raw());
                Some(ImageEntry { size, tex: None, bytes, mime, rgba: Some(ci) })
            }
            #[cfg(target_arch = "wasm32")]
            {
                let _ = key;
                None
            }
        })();
        self.entries.borrow_mut().insert(key.to_string(), entry);
    }
}

impl Images for ImageCache {
    fn size(&self, key: &str) -> Option<(f32, f32)> {
        self.load(key);
        self.entries.borrow().get(key)?.as_ref().map(|e| e.size)
    }
    fn texture(&self, key: &str) -> Option<egui::TextureId> {
        self.load(key);
        let mut map = self.entries.borrow_mut();
        let e = map.get_mut(key)?.as_mut()?;
        if e.tex.is_none() {
            let ctx = self.ctx.as_ref()?;
            let img = e.rgba.take()?;
            // eingebettete Bilder: kurzer Name statt der ganzen data:-Adresse
            let name = if key.len() > 200 { format!("eingebettet-{:x}", fnv(key)) } else { key.to_string() };
            e.tex = Some(ctx.load_texture(name, img, egui::TextureOptions::LINEAR));
        }
        e.tex.as_ref().map(|t| t.id())
    }
    fn bytes(&self, key: &str) -> Option<(Vec<u8>, &'static str)> {
        self.load(key);
        self.entries.borrow().get(key)?.as_ref().map(|e| (e.bytes.clone(), e.mime))
    }
}

/// Ganze Map als SVG ohne Bildschirm (Tests, Kommandozeile): Textbreiten geschätzt.
pub fn standalone_svg(map: &Map, theme: &Theme, images: &dyn Images) -> String {
    let tw = |s: &str, size: f32, bold: bool| s.chars().count() as f32 * size * if bold { 0.58 } else { 0.54 };
    let lines: std::collections::HashMap<NodeId, Vec<String>> = map
        .nodes
        .iter()
        .enumerate()
        .filter(|(_, n)| n.alive)
        .map(|(id, _)| {
            let d = map.depth(id);
            let fs = node_font(map, id, d);
            let bold = is_bold(map, id, d);
            (id, wrap_text(&display_text(map, id), wrap_width(map, id, d), &|s| tw(s, fs, bold)))
        })
        .collect();
    let empty = Vec::new();
    let measure = |id: NodeId, d: usize| measure(map, id, d, lines.get(&id).unwrap_or(&empty), &tw, images);
    let layout = layout::compute(map, map.style.layout, &measure);
    let lines_fn = |id: NodeId| lines.get(&id).cloned().unwrap_or_default();
    let none = HashSet::new();
    let scene = |origin: Pos2, z: f32| Scene {
        map,
        layout: &layout,
        theme,
        lines: &lines_fn,
        text_w: &tw,
        z,
        origin,
        selected: None,
        multi: &none,
        images,
        clip: None,
        hits: &none,
        sel_arrow: None,
        hover: None,
        ui: false,
    };
    let mut framed = layout.clone();
    let e = scene(Pos2::ZERO, 1.0).extent();
    if e.is_positive() {
        framed.bounds = layout::Rect { x: e.min.x, y: e.min.y, w: e.width(), h: e.height() };
    }
    let build = |origin: Pos2, z: f32| {
        let mut pen = SvgPen { out: String::new(), images };
        scene(origin, z).draw(&mut pen);
        pen.out
    };
    svg_document(&build, &framed, theme, crate::theme::is_no_color(map.style.background.as_deref()))
}

/// Eingebaute Cliparts: eigene Vektorzeichnungen in einem 16 × 16-Raster.
pub fn clipart(pen: &mut dyn Pen, r: Rect, name: &str, accent: Color32, dark: bool) {
    let side = r.width().min(r.height());
    let o = r.center() - vec2(side, side) / 2.0;
    let u = side / 16.0;
    let p = |x: f32, y: f32| o + vec2(x, y) * u;
    let ink = if dark { Color32::from_gray(230) } else { Color32::from_rgb(52, 56, 66) };
    let yellow = Color32::from_rgb(246, 190, 40);
    let red = Color32::from_rgb(220, 64, 70);
    let green = Color32::from_rgb(46, 160, 90);
    let blue = Color32::from_rgb(52, 120, 220);
    let orange = Color32::from_rgb(240, 140, 40);
    let w = (1.1 * u).max(1.0);
    let poly = |pen: &mut dyn Pen, pts: &[(f32, f32)], c: Color32| pen.polygon(&pts.iter().map(|&(x, y)| p(x, y)).collect::<Vec<_>>(), c);
    let line = |pen: &mut dyn Pen, pts: &[(f32, f32)], c: Color32, lw: f32| pen.polyline(&pts.iter().map(|&(x, y)| p(x, y)).collect::<Vec<_>>(), lw, c, false);
    let star = |pen: &mut dyn Pen, cx: f32, cy: f32, ro: f32, c: Color32| {
        let pts: Vec<(f32, f32)> = (0..10)
            .map(|i| {
                let a = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::PI / 5.0;
                let rr = if i % 2 == 0 { ro } else { ro * 0.45 };
                (cx + rr * a.cos(), cy + rr * a.sin())
            })
            .collect();
        // Stern als Fächer aus Dreiecken (konvexe Teile)
        for i in 0..10 {
            let a = pts[i];
            let b = pts[(i + 1) % 10];
            pen.polygon(&[p(cx, cy), p(a.0, a.1), p(b.0, b.1)], c);
        }
    };
    match name {
        "idea" => {
            pen.circle(p(8.0, 6.5), 4.6 * u, yellow, Some((w, ink)));
            pen.rect(Rect::from_min_max(p(6.0, 10.6), p(10.0, 13.6)), 1.0 * u, Color32::from_gray(160), Some((w * 0.8, ink)));
            line(pen, &[(6.0, 12.1), (10.0, 12.1)], ink, w * 0.8);
            line(pen, &[(7.0, 14.6), (9.0, 14.6)], ink, w);
            line(pen, &[(7.0, 8.5), (8.0, 5.0), (9.0, 8.5)], ink, w * 0.8);
        }
        "star" => star(pen, 8.0, 8.6, 7.0, yellow),
        "heart" => {
            pen.circle(p(5.5, 6.0), 3.3 * u, red, None);
            pen.circle(p(10.5, 6.0), 3.3 * u, red, None);
            poly(pen, &[(2.35, 7.0), (13.65, 7.0), (8.0, 14.0)], red);
        }
        "check" => {
            pen.circle(p(8.0, 8.0), 7.0 * u, green, None);
            line(pen, &[(4.5, 8.2), (7.0, 10.8), (11.8, 5.4)], Color32::WHITE, 1.8 * u);
        }
        "cross" => {
            pen.circle(p(8.0, 8.0), 7.0 * u, red, None);
            line(pen, &[(5.2, 5.2), (10.8, 10.8)], Color32::WHITE, 1.8 * u);
            line(pen, &[(10.8, 5.2), (5.2, 10.8)], Color32::WHITE, 1.8 * u);
        }
        "warning" => {
            poly(pen, &[(8.0, 1.0), (15.2, 14.2), (0.8, 14.2)], orange);
            line(pen, &[(8.0, 5.5), (8.0, 10.0)], Color32::WHITE, 1.6 * u);
            pen.circle(p(8.0, 12.2), 0.9 * u, Color32::WHITE, None);
        }
        "question" | "info" => {
            pen.circle(p(8.0, 8.0), 7.0 * u, blue, None);
            if name == "info" {
                pen.circle(p(8.0, 4.6), 1.0 * u, Color32::WHITE, None);
                line(pen, &[(8.0, 7.0), (8.0, 12.0)], Color32::WHITE, 1.7 * u);
            } else {
                line(pen, &[(5.8, 6.0), (6.3, 4.4), (8.0, 3.8), (9.8, 4.5), (10.2, 6.0), (8.0, 8.0), (8.0, 9.6)], Color32::WHITE, 1.5 * u);
                pen.circle(p(8.0, 12.0), 1.0 * u, Color32::WHITE, None);
            }
        }
        "target" => {
            for (i, rr) in [7.0, 5.0, 3.0, 1.2].iter().enumerate() {
                pen.circle(p(8.0, 8.0), rr * u, if i % 2 == 0 { red } else { Color32::WHITE }, None);
            }
        }
        "rocket" => {
            poly(pen, &[(8.0, 0.8), (10.6, 4.5), (10.6, 11.0), (5.4, 11.0), (5.4, 4.5)], Color32::from_gray(225));
            line(pen, &[(8.0, 0.8), (10.6, 4.5), (10.6, 11.0), (5.4, 11.0), (5.4, 4.5), (8.0, 0.8)], ink, w);
            pen.circle(p(8.0, 6.0), 1.4 * u, blue, Some((w * 0.7, ink)));
            poly(pen, &[(5.4, 8.0), (3.0, 12.5), (5.4, 11.0)], red);
            poly(pen, &[(10.6, 8.0), (13.0, 12.5), (10.6, 11.0)], red);
            poly(pen, &[(6.5, 11.0), (9.5, 11.0), (8.0, 15.3)], orange);
        }
        "trophy" => {
            poly(pen, &[(4.0, 1.5), (12.0, 1.5), (11.0, 7.5), (8.0, 9.5), (5.0, 7.5)], yellow);
            line(pen, &[(4.2, 3.0), (1.8, 3.0), (2.4, 6.0), (5.0, 7.0)], yellow, w * 1.2);
            line(pen, &[(11.8, 3.0), (14.2, 3.0), (13.6, 6.0), (11.0, 7.0)], yellow, w * 1.2);
            pen.rect(Rect::from_min_max(p(7.2, 9.0), p(8.8, 12.0)), 0.0, yellow, None);
            pen.rect(Rect::from_min_max(p(5.0, 12.0), p(11.0, 14.5)), 0.8 * u, Color32::from_rgb(150, 100, 40), None);
        }
        "flag" => {
            line(pen, &[(3.5, 1.5), (3.5, 15.0)], ink, 1.3 * u);
            poly(pen, &[(3.8, 1.8), (13.5, 4.8), (3.8, 8.6)], accent);
        }
        "person" | "team" => {
            let fig = |pen: &mut dyn Pen, x: f32, s: f32, c: Color32| {
                pen.circle(p(x, 5.0 * s + (1.0 - s) * 6.0), 2.6 * s * u, c, None);
                let top = 9.0 * s + (1.0 - s) * 8.0;
                pen.rect(Rect::from_min_max(p(x - 4.2 * s, top), p(x + 4.2 * s, 15.0)), 3.5 * s * u, c, None);
            };
            if name == "team" {
                fig(pen, 4.4, 0.75, accent.gamma_multiply(0.7));
                fig(pen, 11.6, 0.75, accent.gamma_multiply(0.7));
            }
            fig(pen, 8.0, 1.0, accent);
        }
        "house" => {
            poly(pen, &[(8.0, 1.5), (15.0, 7.8), (1.0, 7.8)], red);
            pen.rect(Rect::from_min_max(p(3.0, 7.5), p(13.0, 14.5)), 0.0, Color32::from_rgb(236, 220, 190), Some((w * 0.8, ink)));
            pen.rect(Rect::from_min_max(p(7.0, 10.0), p(9.6, 14.5)), 0.0, Color32::from_rgb(150, 100, 40), None);
        }
        "gear" => {
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::FRAC_PI_4;
                let (s, c) = a.sin_cos();
                line(pen, &[(8.0 + 4.5 * c, 8.0 + 4.5 * s), (8.0 + 7.0 * c, 8.0 + 7.0 * s)], Color32::from_gray(120), 2.4 * u);
            }
            pen.circle(p(8.0, 8.0), 5.2 * u, Color32::from_gray(140), None);
            pen.circle(p(8.0, 8.0), 2.0 * u, Color32::WHITE, None);
        }
        "clock" => {
            pen.circle(p(8.0, 8.0), 7.0 * u, Color32::WHITE, Some((1.2 * u, ink)));
            line(pen, &[(8.0, 3.5), (8.0, 8.0), (11.0, 10.0)], ink, 1.2 * u);
        }
        "calendar" => {
            pen.rect(Rect::from_min_max(p(1.5, 3.0), p(14.5, 15.0)), 1.2 * u, Color32::WHITE, Some((w, ink)));
            pen.rect(Rect::from_min_max(p(1.5, 3.0), p(14.5, 6.5)), 1.2 * u, red, None);
            for (x, y) in [(4.5, 9.0), (8.0, 9.0), (11.5, 9.0), (4.5, 12.0), (8.0, 12.0)] {
                pen.circle(p(x, y), 0.9 * u, ink, None);
            }
        }
        "mail" => {
            pen.rect(Rect::from_min_max(p(1.0, 3.5), p(15.0, 12.5)), 1.0 * u, Color32::WHITE, Some((w, ink)));
            line(pen, &[(1.3, 3.8), (8.0, 9.0), (14.7, 3.8)], ink, w);
        }
        "phone" => {
            pen.rect(Rect::from_min_max(p(4.5, 0.8), p(11.5, 15.2)), 1.6 * u, ink, None);
            pen.rect(Rect::from_min_max(p(5.5, 2.4), p(10.5, 12.4)), 0.4 * u, blue, None);
            pen.circle(p(8.0, 13.8), 0.7 * u, Color32::WHITE, None);
        }
        "book" => {
            poly(pen, &[(1.0, 3.0), (7.6, 4.2), (7.6, 14.5), (1.0, 13.0)], accent);
            poly(pen, &[(8.4, 4.2), (15.0, 3.0), (15.0, 13.0), (8.4, 14.5)], accent.gamma_multiply(0.75));
            line(pen, &[(8.0, 4.2), (8.0, 14.5)], ink, w * 0.8);
        }
        "money" => {
            pen.circle(p(8.0, 8.0), 7.0 * u, yellow, Some((w, Color32::from_rgb(170, 120, 20))));
            pen.text(p(8.0, 8.2), Align2::CENTER_CENTER, "€", 9.5 * u, true, Color32::from_rgb(120, 80, 10));
        }
        "chart" => {
            line(pen, &[(1.5, 1.5), (1.5, 14.5), (14.5, 14.5)], ink, w);
            for (i, (h, c)) in [(5.0, blue), (8.5, green), (11.5, orange)].iter().enumerate() {
                let x = 3.5 + i as f32 * 3.8;
                pen.rect(Rect::from_min_max(p(x, 14.0 - h), p(x + 2.8, 14.0)), 0.0, *c, None);
            }
        }
        "lock" => {
            line(pen, &[(4.8, 7.0), (4.8, 4.5), (6.0, 2.2), (8.0, 1.6), (10.0, 2.2), (11.2, 4.5), (11.2, 7.0)], ink, 1.5 * u);
            pen.rect(Rect::from_min_max(p(3.0, 7.0), p(13.0, 15.0)), 1.2 * u, yellow, Some((w * 0.8, ink)));
            pen.circle(p(8.0, 10.6), 1.2 * u, ink, None);
        }
        "key" => {
            pen.circle(p(4.8, 8.0), 3.5 * u, yellow, Some((w, ink)));
            pen.circle(p(4.8, 8.0), 1.1 * u, Color32::WHITE, None);
            line(pen, &[(8.2, 8.0), (15.0, 8.0), (15.0, 10.5)], ink, 1.4 * u);
            line(pen, &[(12.5, 8.0), (12.5, 10.0)], ink, 1.4 * u);
        }
        "globe" => {
            pen.circle(p(8.0, 8.0), 7.0 * u, blue, None);
            poly(pen, &[(4.0, 4.0), (8.0, 3.0), (8.5, 7.0), (5.0, 9.5), (3.0, 7.0)], green);
            poly(pen, &[(10.0, 8.5), (13.0, 9.0), (12.0, 13.0), (9.5, 12.0)], green);
            pen.circle(p(8.0, 8.0), 7.0 * u, Color32::TRANSPARENT, Some((w * 0.8, ink)));
        }
        "cloud" => {
            let c = Color32::from_rgb(170, 200, 235);
            pen.circle(p(5.0, 9.5), 3.3 * u, c, None);
            pen.circle(p(8.5, 7.2), 4.2 * u, c, None);
            pen.circle(p(11.8, 9.8), 3.0 * u, c, None);
            pen.rect(Rect::from_min_max(p(5.0, 9.5), p(11.8, 12.8)), 0.0, c, None);
        }
        "sun" => {
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::FRAC_PI_4;
                let (s, c) = a.sin_cos();
                line(pen, &[(8.0 + 5.2 * c, 8.0 + 5.2 * s), (8.0 + 7.4 * c, 8.0 + 7.4 * s)], orange, 1.3 * u);
            }
            pen.circle(p(8.0, 8.0), 4.2 * u, yellow, None);
        }
        "leaf" => {
            let pts: Vec<(f32, f32)> = (0..=12).map(|i| { let t = i as f32 / 12.0; (2.5 + 11.0 * t, 13.5 - 11.0 * t - 4.5 * (std::f32::consts::PI * t).sin()) }).chain((0..=12).map(|i| { let t = 1.0 - i as f32 / 12.0; (2.5 + 11.0 * t + 4.5 * (std::f32::consts::PI * t).sin(), 13.5 - 11.0 * t) })).collect();
            // als Fächer um die Mitte zeichnen (die Blattform ist konvex)
            for k in 0..pts.len() {
                let a = pts[k];
                let b = pts[(k + 1) % pts.len()];
                pen.polygon(&[p(8.0, 8.0), p(a.0, a.1), p(b.0, b.1)], green);
            }
            line(pen, &[(2.0, 14.0), (12.5, 3.5)], Color32::from_rgb(30, 110, 60), w);
        }
        "puzzle" => {
            pen.rect(Rect::from_min_max(p(2.0, 4.0), p(12.0, 14.0)), 1.0 * u, accent, None);
            pen.circle(p(7.0, 3.6), 2.0 * u, accent, None);
            pen.circle(p(12.4, 9.0), 2.0 * u, accent, None);
        }
        name => clipart_more(pen, r, name, accent, dark),
    }
}

/// Weitere Cliparts (Büro, Technik, Natur, Reisen, Alltag, Gefühle) im selben 16er-Raster.
fn clipart_more(pen: &mut dyn Pen, r: Rect, name: &str, accent: Color32, dark: bool) {
    let side = r.width().min(r.height());
    let o = r.center() - vec2(side, side) / 2.0;
    let u = side / 16.0;
    let p = |x: f32, y: f32| o + vec2(x, y) * u;
    let rc = |x0: f32, y0: f32, x1: f32, y1: f32| Rect::from_min_max(p(x0, y0), p(x1, y1));
    let ink = if dark { Color32::from_gray(230) } else { Color32::from_rgb(52, 56, 66) };
    let paper = if dark { Color32::from_gray(70) } else { Color32::WHITE };
    let grey = Color32::from_gray(150);
    let yellow = Color32::from_rgb(246, 190, 40);
    let red = Color32::from_rgb(220, 64, 70);
    let green = Color32::from_rgb(46, 160, 90);
    let blue = Color32::from_rgb(52, 120, 220);
    let orange = Color32::from_rgb(240, 140, 40);
    let brown = Color32::from_rgb(140, 92, 56);
    let purple = Color32::from_rgb(140, 90, 200);
    let w = (1.1 * u).max(1.0);
    let poly = |pen: &mut dyn Pen, pts: &[(f32, f32)], c: Color32| pen.polygon(&pts.iter().map(|&(x, y)| p(x, y)).collect::<Vec<_>>(), c);
    let line = |pen: &mut dyn Pen, pts: &[(f32, f32)], c: Color32, lw: f32| pen.polyline(&pts.iter().map(|&(x, y)| p(x, y)).collect::<Vec<_>>(), lw, c, false);
    let arc = |cx: f32, cy: f32, rx: f32, ry: f32, a0: f32, a1: f32| -> Vec<(f32, f32)> {
        (0..=16).map(|i| { let a = (a0 + (a1 - a0) * i as f32 / 16.0).to_radians(); (cx + rx * a.cos(), cy + ry * a.sin()) }).collect()
    };
    let cloud = |pen: &mut dyn Pen, c: Color32| {
        pen.circle(p(5.5, 8.0), 3.0 * u, c, None);
        pen.circle(p(9.0, 6.5), 3.8 * u, c, None);
        pen.circle(p(12.0, 8.6), 2.6 * u, c, None);
        pen.rect(rc(5.5, 8.0, 12.0, 11.2), 1.5 * u, c, None);
    };
    match name {
        "laptop" => {
            pen.rect(rc(3.0, 3.5, 13.0, 10.5), 0.8 * u, ink, None);
            pen.rect(rc(4.0, 4.5, 12.0, 9.5), 0.3 * u, blue, None);
            poly(pen, &[(1.0, 12.8), (15.0, 12.8), (13.6, 10.8), (2.4, 10.8)], grey);
        }
        "document" | "clipboard" => {
            let top = if name == "clipboard" { 3.0 } else { 1.5 };
            pen.rect(rc(3.5, top, 12.5, 14.5), 1.0 * u, paper, Some((w, ink)));
            if name == "clipboard" {
                pen.rect(rc(6.0, 1.8, 10.0, 4.2), 0.6 * u, brown, None);
            }
            for y in [6.0, 8.0, 10.0, 12.0] {
                line(pen, &[(5.5, y), (10.5, y)], grey, 0.8 * u);
            }
        }
        "folder" => {
            poly(pen, &[(1.5, 4.0), (6.0, 4.0), (7.5, 5.5), (14.5, 5.5), (14.5, 13.5), (1.5, 13.5)], orange);
            pen.rect(rc(1.5, 7.0, 14.5, 13.5), 0.6 * u, yellow, None);
        }
        "pencil" => {
            poly(pen, &[(3.0, 13.0), (11.0, 5.0), (13.0, 7.0), (5.0, 15.0)], yellow);
            poly(pen, &[(3.0, 13.0), (5.0, 15.0), (1.6, 16.0)], Color32::from_rgb(240, 210, 160));
            poly(pen, &[(11.0, 5.0), (12.6, 3.4), (14.6, 5.4), (13.0, 7.0)], red);
        }
        "briefcase" => {
            pen.rect(rc(6.0, 2.5, 10.0, 5.0), 0.8 * u, Color32::TRANSPARENT, Some((w, brown)));
            pen.rect(rc(1.5, 4.5, 14.5, 13.5), 1.2 * u, brown, None);
            line(pen, &[(1.5, 8.5), (14.5, 8.5)], mix(brown, Color32::BLACK, 0.3), w);
        }
        "printer" => {
            pen.rect(rc(4.5, 2.0, 11.5, 6.0), 0.3 * u, paper, Some((w * 0.8, ink)));
            pen.rect(rc(1.5, 5.5, 14.5, 11.5), 1.2 * u, grey, None);
            pen.rect(rc(4.5, 9.5, 11.5, 14.5), 0.3 * u, paper, Some((w * 0.8, ink)));
            pen.circle(p(12.5, 7.5), 0.7 * u, green, None);
        }
        "server" | "database" => {
            if name == "server" {
                for (k, y) in [2.0f32, 6.2, 10.4].iter().enumerate() {
                    pen.rect(rc(2.5, *y, 13.5, *y + 3.6), 0.8 * u, ink, None);
                    pen.circle(p(11.5, *y + 1.8), 0.7 * u, if k == 0 { green } else { blue }, None);
                }
            } else {
                for y in [11.0f32, 7.5, 4.0] {
                    pen.rect(rc(3.0, y - 0.2, 13.0, y + 3.0), 0.0, blue, None);
                    pen.fill_shape(&arc(8.0, y + 3.0, 5.0, 1.6, 0.0, 180.0).iter().map(|&(x, y)| p(x, y)).collect::<Vec<_>>(), blue);
                    line(pen, &arc(8.0, y, 5.0, 1.6, 0.0, 180.0), paper, 0.6 * u);
                }
                pen.fill_shape(&arc(8.0, 3.8, 5.0, 1.6, 0.0, 360.0).iter().map(|&(x, y)| p(x, y)).collect::<Vec<_>>(), mix(blue, Color32::WHITE, 0.35));
            }
        }
        "wifi" => {
            for (k, rr) in [8.0f32, 5.4, 2.8].iter().enumerate() {
                line(pen, &arc(8.0, 12.5, *rr, *rr, 225.0, 315.0), if k == 0 { ink } else { mix(ink, accent, 0.25 * k as f32) }, 1.6 * u);
            }
            pen.circle(p(8.0, 12.5), 1.4 * u, ink, None);
        }
        "battery" => {
            pen.rect(rc(1.5, 4.5, 13.5, 11.5), 1.2 * u, Color32::TRANSPARENT, Some((1.2 * u, ink)));
            pen.rect(rc(13.5, 6.5, 15.0, 9.5), 0.4 * u, ink, None);
            pen.rect(rc(3.0, 6.0, 10.0, 10.0), 0.4 * u, green, None);
        }
        "bug" => {
            for y in [6.5f32, 9.0, 11.5] {
                line(pen, &[(2.5, y - 1.0), (13.5, y + 1.0)], ink, 0.8 * u);
                line(pen, &[(13.5, y - 1.0), (2.5, y + 1.0)], ink, 0.8 * u);
            }
            pen.circle(p(8.0, 5.0), 2.4 * u, ink, None);
            pen.fill_shape(&arc(8.0, 9.5, 4.0, 5.0, 0.0, 360.0).iter().map(|&(x, y)| p(x, y)).collect::<Vec<_>>(), red);
            line(pen, &[(8.0, 5.0), (8.0, 14.4)], ink, 0.8 * u);
        }
        "code" => {
            pen.rect(rc(1.0, 2.5, 15.0, 13.5), 1.2 * u, ink, None);
            line(pen, &[(5.5, 5.5), (3.0, 8.0), (5.5, 10.5)], green, 1.2 * u);
            line(pen, &[(10.5, 5.5), (13.0, 8.0), (10.5, 10.5)], green, 1.2 * u);
            line(pen, &[(9.0, 4.8), (7.0, 11.2)], paper, 1.0 * u);
        }
        "robot" => {
            line(pen, &[(8.0, 1.5), (8.0, 4.0)], ink, w);
            pen.circle(p(8.0, 1.5), 0.9 * u, red, None);
            pen.rect(rc(3.0, 4.0, 13.0, 12.0), 2.0 * u, grey, None);
            pen.circle(p(6.0, 7.5), 1.2 * u, blue, None);
            pen.circle(p(10.0, 7.5), 1.2 * u, blue, None);
            line(pen, &[(6.0, 10.0), (10.0, 10.0)], ink, w);
            pen.rect(rc(5.0, 12.0, 11.0, 15.0), 0.8 * u, ink, None);
        }
        "rain" | "snow" | "lightning" => {
            cloud(pen, if dark { Color32::from_gray(180) } else { Color32::from_gray(170) });
            match name {
                "rain" => {
                    for x in [5.5f32, 8.5, 11.5] {
                        line(pen, &[(x, 12.5), (x - 1.0, 15.0)], blue, 1.1 * u);
                    }
                }
                "snow" => {
                    for x in [5.0f32, 8.0, 11.0] {
                        pen.circle(p(x, 13.6), 0.9 * u, if dark { Color32::WHITE } else { Color32::from_rgb(150, 190, 235) }, None);
                    }
                }
                _ => poly(pen, &[(9.0, 10.5), (6.0, 13.8), (8.2, 13.8), (7.0, 16.0), (10.8, 12.4), (8.6, 12.4), (10.0, 10.5)], yellow),
            }
        }
        "moon" => {
            // Kreis minus versetzter Kreis, Bögen treffen sich in den Schnittpunkten
            let mut pts = arc(8.0, 8.0, 6.5, 6.5, 23.36, 277.15);
            pts.extend(arc(11.5, 6.0, 5.2, 5.2, 238.83, 61.68));
            pen.fill_shape(&pts.iter().map(|&(x, y)| p(x, y)).collect::<Vec<_>>(), yellow);
        }
        "tree" => {
            pen.rect(rc(7.0, 10.0, 9.0, 15.0), 0.3 * u, brown, None);
            pen.circle(p(8.0, 6.5), 4.6 * u, green, None);
            pen.circle(p(5.2, 9.0), 2.8 * u, green, None);
            pen.circle(p(10.8, 9.0), 2.8 * u, green, None);
        }
        "flower" => {
            line(pen, &[(8.0, 9.0), (8.0, 15.0)], green, 1.1 * u);
            for k in 0..6 {
                let a = (k as f32 * 60.0).to_radians();
                pen.circle(p(8.0 + 2.8 * a.cos(), 6.0 + 2.8 * a.sin()), 1.9 * u, Color32::from_rgb(230, 100, 160), None);
            }
            pen.circle(p(8.0, 6.0), 1.6 * u, yellow, None);
        }
        "umbrella" => {
            let mut top = arc(8.0, 8.0, 7.0, 6.0, 180.0, 360.0);
            top.push((8.0, 8.0));
            pen.fill_shape(&top.iter().map(|&(x, y)| p(x, y)).collect::<Vec<_>>(), red);
            line(pen, &[(8.0, 8.0), (8.0, 13.5)], ink, w);
            line(pen, &arc(9.2, 13.5, 1.2, 1.2, 0.0, 180.0), ink, w);
        }
        "car" => {
            poly(pen, &[(4.0, 8.0), (5.5, 4.5), (10.5, 4.5), (12.0, 8.0)], blue);
            pen.rect(rc(1.5, 7.5, 14.5, 11.5), 1.5 * u, blue, None);
            poly(pen, &[(5.2, 7.6), (6.2, 5.4), (9.8, 5.4), (10.8, 7.6)], paper);
            pen.circle(p(4.8, 11.8), 1.8 * u, ink, None);
            pen.circle(p(11.2, 11.8), 1.8 * u, ink, None);
        }
        "bike" => {
            pen.circle(p(4.0, 10.5), 3.0 * u, Color32::TRANSPARENT, Some((w, ink)));
            pen.circle(p(12.0, 10.5), 3.0 * u, Color32::TRANSPARENT, Some((w, ink)));
            line(pen, &[(4.0, 10.5), (7.0, 6.0), (11.0, 6.0), (12.0, 10.5)], red, w);
            line(pen, &[(7.0, 6.0), (8.5, 10.5), (11.0, 6.0)], red, w);
            line(pen, &[(6.0, 4.5), (8.0, 4.5)], ink, w);
        }
        "plane" => {
            poly(pen, &[(1.5, 8.6), (14.0, 7.2), (15.0, 8.0), (14.0, 8.8)], blue);
            poly(pen, &[(6.0, 8.2), (9.5, 8.0), (5.5, 14.0), (4.0, 14.0)], blue);
            poly(pen, &[(6.0, 8.0), (9.5, 8.0), (5.5, 2.4), (4.0, 2.4)], blue);
            poly(pen, &[(1.5, 8.6), (3.0, 8.4), (2.0, 5.0), (1.0, 5.0)], blue);
        }
        "train" => {
            pen.rect(rc(3.0, 2.0, 13.0, 12.5), 2.0 * u, red, None);
            pen.rect(rc(4.5, 3.5, 11.5, 7.5), 0.6 * u, paper, None);
            pen.circle(p(5.5, 10.0), 0.9 * u, yellow, None);
            pen.circle(p(10.5, 10.0), 0.9 * u, yellow, None);
            line(pen, &[(5.0, 12.5), (3.0, 15.0)], ink, w);
            line(pen, &[(11.0, 12.5), (13.0, 15.0)], ink, w);
        }
        "ship" => {
            poly(pen, &[(1.0, 9.5), (15.0, 9.5), (12.5, 13.5), (3.5, 13.5)], blue);
            pen.rect(rc(5.0, 5.5, 11.0, 9.5), 0.4 * u, paper, Some((w * 0.7, ink)));
            pen.rect(rc(7.0, 2.5, 9.5, 5.5), 0.3 * u, red, None);
            line(pen, &[(1.0, 15.0), (4.0, 14.2), (7.0, 15.0), (10.0, 14.2), (13.0, 15.0)], blue, 0.8 * u);
        }
        "pin" => {
            let mut drop = arc(8.0, 6.0, 4.6, 4.6, 150.0, 390.0);
            drop.push((8.0, 15.0));
            pen.fill_shape(&drop.iter().map(|&(x, y)| p(x, y)).collect::<Vec<_>>(), red);
            pen.circle(p(8.0, 6.0), 1.8 * u, Color32::WHITE, None);
        }
        "coffee" => {
            pen.rect(rc(3.0, 6.0, 11.5, 14.0), 1.5 * u, brown, None);
            pen.circle(p(12.0, 9.5), 2.2 * u, Color32::TRANSPARENT, Some((1.1 * u, brown)));
            for x in [5.5f32, 8.5] {
                line(pen, &[(x, 4.8), (x + 0.6, 3.6), (x, 2.4), (x + 0.6, 1.2)], grey, 0.8 * u);
            }
        }
        "apple" => {
            pen.circle(p(6.3, 9.3), 4.4 * u, red, None);
            pen.circle(p(9.7, 9.3), 4.4 * u, red, None);
            line(pen, &[(8.0, 5.5), (8.6, 2.5)], brown, w);
            poly(pen, &[(8.6, 3.6), (11.5, 2.0), (12.0, 3.4), (9.2, 4.6)], green);
        }
        "cake" => {
            pen.rect(rc(2.0, 8.0, 14.0, 14.5), 1.0 * u, Color32::from_rgb(240, 200, 150), None);
            pen.rect(rc(2.0, 8.0, 14.0, 10.0), 1.0 * u, Color32::from_rgb(230, 110, 150), None);
            for x in [5.0f32, 8.0, 11.0] {
                pen.rect(rc(x - 0.4, 4.5, x + 0.4, 8.0), 0.2 * u, blue, None);
                pen.circle(p(x, 3.8), 0.7 * u, orange, None);
            }
        }
        "pizza" => {
            poly(pen, &[(8.0, 15.0), (1.5, 3.0), (14.5, 3.0)], yellow);
            pen.rect(rc(1.2, 1.8, 14.8, 3.6), 0.9 * u, Color32::from_rgb(210, 150, 80), None);
            for (x, y) in [(6.0, 5.5), (10.0, 6.0), (8.0, 9.5)] {
                pen.circle(p(x, y), 1.1 * u, red, None);
            }
        }
        "graduation" => {
            poly(pen, &[(8.0, 3.0), (15.0, 6.5), (8.0, 10.0), (1.0, 6.5)], ink);
            poly(pen, &[(4.0, 8.0), (12.0, 8.0), (12.0, 12.0), (8.0, 13.5), (4.0, 12.0)], ink);
            line(pen, &[(14.0, 7.0), (14.0, 11.5)], yellow, 0.8 * u);
            pen.circle(p(14.0, 11.8), 0.7 * u, yellow, None);
        }
        "flask" => {
            pen.rect(rc(6.5, 1.5, 9.5, 2.5), 0.3 * u, ink, None);
            poly(pen, &[(6.8, 2.5), (9.2, 2.5), (9.2, 6.5), (13.8, 14.5), (2.2, 14.5), (6.8, 6.5)], Color32::from_gray(225));
            poly(pen, &[(4.4, 10.5), (11.6, 10.5), (13.8, 14.5), (2.2, 14.5)], green);
            pen.circle(p(7.0, 12.5), 0.6 * u, Color32::WHITE, None);
        }
        "medical" => {
            pen.rect(rc(1.5, 1.5, 14.5, 14.5), 2.5 * u, red, None);
            pen.rect(rc(6.5, 3.5, 9.5, 12.5), 0.3 * u, Color32::WHITE, None);
            pen.rect(rc(3.5, 6.5, 12.5, 9.5), 0.3 * u, Color32::WHITE, None);
        }
        "pill" => {
            let rot = |x: f32, y: f32| {
                let (s, c) = (-std::f32::consts::FRAC_1_SQRT_2, std::f32::consts::FRAC_1_SQRT_2);
                (8.0 + (x - 8.0) * c - (y - 8.0) * s, 8.0 + (x - 8.0) * s + (y - 8.0) * c)
            };
            let half = |x0: f32, x1: f32| -> Vec<(f32, f32)> { vec![rot(x0, 5.5), rot(x1, 5.5), rot(x1, 10.5), rot(x0, 10.5)] };
            poly(pen, &half(4.5, 8.0), red);
            poly(pen, &half(8.0, 11.5), paper);
            let (a, b) = (rot(4.5, 8.0), rot(11.5, 8.0));
            pen.circle(p(a.0, a.1), 2.5 * u, red, None);
            pen.circle(p(b.0, b.1), 2.5 * u, paper, Some((0.6 * u, grey)));
        }
        "pulse" => {
            pen.circle(p(5.5, 6.0), 3.3 * u, red.gamma_multiply(0.25), None);
            pen.circle(p(10.5, 6.0), 3.3 * u, red.gamma_multiply(0.25), None);
            line(pen, &[(0.5, 8.5), (4.0, 8.5), (5.5, 5.0), (7.5, 12.5), (9.5, 3.5), (11.0, 8.5), (15.5, 8.5)], red, 1.2 * u);
        }
        "ball" => {
            pen.circle(p(8.0, 8.0), 6.8 * u, paper, Some((w, ink)));
            let hex: Vec<(f32, f32)> = (0..5).map(|k| { let a = (-90.0 + 72.0 * k as f32).to_radians(); (8.0 + 2.6 * a.cos(), 8.0 + 2.6 * a.sin()) }).collect();
            poly(pen, &hex, ink);
            for &(x, y) in &hex {
                line(pen, &[(x, y), (8.0 + (x - 8.0) * 2.4, 8.0 + (y - 8.0) * 2.4)], ink, 0.8 * u);
            }
        }
        "medal" => {
            poly(pen, &[(4.0, 1.0), (7.0, 1.0), (9.0, 7.0), (6.5, 8.0)], blue);
            poly(pen, &[(12.0, 1.0), (9.0, 1.0), (7.0, 7.0), (9.5, 8.0)], red);
            pen.circle(p(8.0, 10.5), 4.2 * u, yellow, Some((w * 0.8, orange)));
            pen.text(p(8.0, 10.6), Align2::CENTER_CENTER, "1", 4.8 * u, true, orange);
        }
        "gift" => {
            pen.rect(rc(2.0, 7.0, 14.0, 14.5), 0.6 * u, red, None);
            pen.rect(rc(1.5, 5.0, 14.5, 7.5), 0.6 * u, mix(red, Color32::BLACK, 0.15), None);
            pen.rect(rc(7.0, 5.0, 9.0, 14.5), 0.0, yellow, None);
            pen.circle(p(6.0, 3.8), 1.8 * u, Color32::TRANSPARENT, Some((1.0 * u, yellow)));
            pen.circle(p(10.0, 3.8), 1.8 * u, Color32::TRANSPARENT, Some((1.0 * u, yellow)));
        }
        "balloon" => {
            pen.fill_shape(&arc(8.0, 6.5, 4.8, 5.6, 0.0, 360.0).iter().map(|&(x, y)| p(x, y)).collect::<Vec<_>>(), purple);
            poly(pen, &[(7.2, 12.4), (8.8, 12.4), (8.0, 11.4)], purple);
            line(pen, &[(8.0, 12.4), (7.2, 13.6), (8.8, 14.6), (8.0, 15.6)], ink, 0.7 * u);
            pen.circle(p(6.3, 4.6), 1.0 * u, Color32::from_white_alpha(140), None);
        }
        "music" => {
            line(pen, &[(6.0, 12.0), (6.0, 3.0), (13.0, 1.5), (13.0, 10.5)], ink, 1.1 * u);
            line(pen, &[(6.0, 5.5), (13.0, 4.0)], ink, 1.1 * u);
            pen.circle(p(4.5, 12.2), 2.0 * u, accent, None);
            pen.circle(p(11.5, 10.7), 2.0 * u, accent, None);
        }
        "happy" | "sad" => {
            pen.circle(p(8.0, 8.0), 7.0 * u, yellow, None);
            pen.circle(p(5.6, 6.2), 0.9 * u, ink, None);
            pen.circle(p(10.4, 6.2), 0.9 * u, ink, None);
            let mouth = if name == "happy" { arc(8.0, 8.6, 3.6, 3.0, 20.0, 160.0) } else { arc(8.0, 13.2, 3.2, 2.4, 200.0, 340.0) };
            line(pen, &mouth, ink, 1.0 * u);
        }
        "thumbs" => {
            pen.rect(rc(1.5, 7.0, 4.5, 14.5), 0.6 * u, blue, None);
            poly(pen, &[(5.0, 7.0), (8.0, 2.0), (9.5, 2.4), (9.0, 6.5), (14.0, 6.5), (14.6, 7.6), (13.0, 14.5), (5.0, 14.5)], yellow);
        }
        _ => pen.rect(r, 4.0 * u, accent.gamma_multiply(0.3), Some((w, accent))),
    }
}

/// Formel-Teile zeichnen: `fx` linker Rand, `base` Grundlinie, `z` Zoom.
pub fn paint_formula(pen: &mut dyn Pen, fb: &crate::formula::Boxed, fx: f32, base: f32, z: f32, col: Color32) {
    for piece in &fb.pieces {
        match piece {
            crate::formula::Piece::Text { x, y: py, size, text, italic } => {
                // Text oben angelegt: Grundlinie liegt etwa bei 0,8 × Schriftgröße
                let pos = pos2(fx + x * z, base + (py - size * 0.8) * z);
                if *italic {
                    pen.text_italic(pos, Align2::LEFT_TOP, text, size * z, false, col);
                } else {
                    pen.text(pos, Align2::LEFT_TOP, text, size * z, false, col);
                }
            }
            crate::formula::Piece::Line { pts, width } => {
                let pts: Vec<Pos2> = pts.iter().map(|(x, py)| pos2(fx + x * z, base + py * z)).collect();
                pen.polyline(&pts, width * z, col, false);
            }
        }
    }
}

#[cfg(test)]
mod icon_tests {
    use super::*;

    struct NoImages;
    impl Images for NoImages {
        fn size(&self, _: &str) -> Option<(f32, f32)> {
            None
        }
    }

    fn svg(name: &str) -> String {
        let mut pen = SvgPen { out: String::new(), images: &NoImages };
        paint_icon(&mut pen, name, pos2(10.0, 10.0), 16.0);
        pen.out
    }

    /// Jedes Symbol der Bibliothek hat eine eigene Zeichnung (nicht den Platzhalterkreis),
    /// und keine zwei Symbole sehen gleich aus.
    #[test]
    fn every_icon_is_drawn() {
        let fallback = svg("gibt-es-nicht");
        let mut seen = std::collections::HashMap::new();
        for name in mindfrei_core::model::icons() {
            let out = svg(name);
            assert_ne!(out, fallback, "{name} wird nicht gezeichnet");
            if let Some(other) = seen.insert(out, name) {
                panic!("{name} sieht aus wie {other}");
            }
        }
        assert!(seen.len() >= 100);
    }
}

#[cfg(test)]
mod round_elbow_tests {
    use super::*;

    /// Die runden Ecken schließen ohne Sprung an: kein Schritt länger als die Strecken.
    #[test]
    fn round_elbow_is_continuous() {
        for (a, b) in [((0.0, 0.0), (100.0, 60.0)), ((0.0, 0.0), (100.0, -60.0)), ((0.0, 0.0), (-100.0, 60.0)), ((0.0, 0.0), (-100.0, -60.0))] {
            for vertical in [false, true] {
                let (a, b) = (pos2(a.0, a.1), pos2(b.0, b.1));
                let (a, b) = if vertical { (pos2(a.y, a.x), pos2(b.y, b.x)) } else { (a, b) };
                let pts = round_elbow(a, b, vertical, 10.0);
                let total: f32 = pts.windows(2).map(|w| (w[1] - w[0]).length()).sum();
                assert!(total < 100.0 + 60.0 + 1.0, "{a:?}→{b:?} {vertical}: Länge {total}");
                for w in pts.windows(2) {
                    assert!((w[1] - w[0]).length() < 61.0, "{a:?}→{b:?} {vertical}: Sprung {:?}", w);
                }
            }
        }
    }
}
