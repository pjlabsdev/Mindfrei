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

pub fn family(bold: bool) -> egui::FontFamily {
    match current_font() {
        Some(name) => egui::FontFamily::Name(crate::fonts::family_name(name, bold).into()),
        None if bold => egui::FontFamily::Name("bold".into()),
        None => egui::FontFamily::Proportional,
    }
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
    fn text(&mut self, p: Pos2, anchor: Align2, s: &str, size: f32, bold: bool, c: Color32) {
        self.painter.text(p, anchor, s, egui::FontId::new(size, family(bold)), c);
    }
    fn text_italic(&mut self, p: Pos2, anchor: Align2, s: &str, size: f32, bold: bool, c: Color32) {
        egui_italic(self.painter, p, anchor, s, size, bold, c);
    }
    fn image(&mut self, r: Rect, key: &str) {
        if let Some(t) = self.images.texture(key) {
            self.painter.image(t, r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        } else {
            self.painter.rect_stroke(r, 3.0, egui::Stroke::new(1.0, Color32::GRAY), egui::StrokeKind::Inside);
        }
    }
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

pub const WRAP: [f32; 3] = [260.0, 230.0, 300.0];
const ICON: f32 = 17.0;
const ROW2: f32 = 19.0;

/// Schriftgröße eines Punkts (Ebene × eigener Faktor).
pub fn node_font(map: &Map, id: NodeId, depth: usize) -> f32 {
    font_size(depth) * map.nodes[id].font_scale.unwrap_or(1.0)
}

/// Bildgröße im Punkt (höchstens 180 × 140).
pub fn image_box(map: &Map, id: NodeId, images: &dyn Images) -> Option<(f32, f32)> {
    let key = map.nodes[id].image.as_deref()?;
    let (w, h) = images.size(key).unwrap_or((120.0, 80.0));
    let s = (180.0 / w.max(1.0)).min(140.0 / h.max(1.0)).min(1.0);
    Some((w * s, h * s))
}

pub fn is_bold(map: &Map, id: NodeId, depth: usize) -> bool {
    depth <= 1 || map.nodes[id].bold
}

/// Text, wie er im Punkt steht (mit Nummer, wenn eingeschaltet).
pub fn display_text(map: &Map, id: NodeId) -> String {
    let t = &map.nodes[id].text;
    if map.style.numbering {
        if let Some(n) = map.number(id) {
            return format!("{n}  {t}");
        }
    }
    t.clone()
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
        (Some(a), None) => parts.push(format!("ab {}", short_date(a))),
        (None, Some(b)) => parts.push(format!("bis {}", short_date(b))),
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
    let pad = padding(depth, map.style.shape);
    let icons = icons_of(map, id).len() as f32 * ICON;
    let markers = markers_w(n);
    let r2 = row2_width(map, id, text_w);
    let img = image_box(map, id, images);
    let w = (icons + tw + markers).max(r2).max(img.map(|i| i.0).unwrap_or(0.0)).max(if depth == 0 { 80.0 } else { 24.0 });
    let h = lines.len().max(1) as f32 * fs * 1.3 + if r2 > 0.0 { ROW2 } else { 0.0 } + img.map(|i| i.1 + 6.0).unwrap_or(0.0);
    (w + 2.0 * pad.x, h + 2.0 * pad.y)
}

fn markers_w(n: &crate::model::Node) -> f32 {
    (if n.note.is_empty() { 0.0 } else { 14.0 }) + if n.link.is_some() { 14.0 } else { 0.0 } + if n.comments().is_empty() { 0.0 } else { 15.0 }
}

// ---------- Farben ----------

pub fn branch_color(map: &Map, t: &Theme, id: NodeId) -> Color32 {
    if let Some(c) = map.nodes[id].color.as_deref().and_then(parse_hex) {
        if map.depth(id) >= 1 {
            return c;
        }
    }
    let Some(b) = map.branch_of(id) else { return t.root_fill };
    if let Some(c) = map.nodes[b].color.as_deref().and_then(parse_hex) {
        return c;
    }
    if !map.style.rainbow {
        return t.branches[0];
    }
    let idx = map.nodes[map.root].children.iter().position(|&c| c == b).unwrap_or(0);
    t.branches[idx % t.branches.len()]
}

pub fn mix(a: Color32, b: Color32, f: f32) -> Color32 {
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * f).round() as u8;
    Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}

// ---------- Kanten ----------

/// Liegt die Kante am unteren Rand (unterstrichene Punkte) oder in der Mitte?
fn anchor_y(p: &Placed, shape: Shape) -> f32 {
    if p.depth >= 2 && shape == Shape::Underline {
        p.rect.bottom()
    } else {
        p.rect.center().1
    }
}

/// Anschlusspunkte einer Kante (Weltkoordinaten); `None` für freie Themen.
pub fn edge_points(parent: &Placed, child: &Placed, shape: Shape) -> Option<((f32, f32), (f32, f32))> {
    let pr = parent.rect;
    let cr = child.rect;
    Some(match child.dir {
        Dir::Right => ((pr.right(), anchor_y(parent, shape)), (cr.x, anchor_y(child, shape))),
        Dir::Left => ((pr.x, anchor_y(parent, shape)), (cr.right(), anchor_y(child, shape))),
        Dir::Down => ((pr.center().0, pr.bottom()), (cr.center().0, cr.y)),
        Dir::Up => ((pr.center().0, pr.y), (cr.center().0, cr.bottom())),
        Dir::List => ((pr.x + 12.0, pr.bottom()), (cr.x, cr.center().1)),
        Dir::ListUp => ((pr.x + 12.0, pr.y), (cr.x, cr.center().1)),
        Dir::Spine => ((pr.right(), pr.center().1), (cr.x, cr.center().1)),
        Dir::Free => return None,
    })
}

// ---------- Symbole ----------

pub const ICON_GROUPS: [(&str, &[&str]); 6] = [
    ("Priorität", &["full-1", "full-2", "full-3", "full-4", "full-5", "full-6"]),
    ("Fortschritt", &["0%", "25%", "50%", "75%", "100%"]),
    ("Flaggen", &["flag", "flag-orange", "flag-yellow", "flag-green", "flag-blue", "flag-pink"]),
    ("Zeichen", &["yes", "help", "idea", "button_ok", "button_cancel", "messagebox_warning", "stop-sign", "bookmark"]),
    ("Gesichter", &["smiley-good", "smiley-neutral", "smily_bad"]),
    ("Sonstiges", &["calendar", "clock", "male1", "attach", "Mail", "list"]),
];

/// Symbole derselben Gruppe schließen sich aus (Priorität, Fortschritt).
pub fn exclusive_group(icon: &str) -> Option<&'static [&'static str]> {
    ICON_GROUPS.iter().take(2).find(|(_, v)| v.contains(&icon)).map(|(_, v)| *v)
}

const PRIO: [u32; 6] = [0xE5484D, 0xF2811D, 0xF2C230, 0x2BA471, 0x2F7DD1, 0x8E6BD8];

fn hex(v: u32) -> Color32 {
    Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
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
            pen.text(c, Align2::CENTER_CENTER, &i.to_string(), s * 0.68, true, white);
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
                _ => hex(0xE5484D),
            };
            pen.polyline(&[pt(4.0, 15.0), pt(4.0, 2.0)], w, hex(0x555555), false);
            pen.polygon(&[pt(4.0, 2.5), pt(13.5, 5.5), pt(4.0, 9.0)], col);
        }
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
            let pts: Vec<Pos2> = (0..10)
                .map(|k| {
                    let a = -std::f32::consts::FRAC_PI_2 + std::f32::consts::TAU * k as f32 / 10.0;
                    let rr = if k % 2 == 0 { r } else { r * 0.45 };
                    pos2(c.x + rr * a.cos(), c.y + rr * a.sin())
                })
                .collect();
            for k in 0..10 {
                pen.polygon(&[c, pts[k], pts[(k + 1) % 10]], hex(0xF2C230));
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
        if self.map.style.colored_lines {
            branch_color(self.map, self.theme, id)
        } else {
            mix(self.theme.muted, self.theme.background, 0.35)
        }
    }

    pub fn draw(&self, pen: &mut dyn Pen) {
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
    }

    fn boundaries(&self, pen: &mut dyn Pen) {
        for p in &self.layout.placed {
            let Some(c) = self.map.nodes[p.id].boundary.as_deref() else { continue };
            let col = parse_hex(c).unwrap_or(self.theme.branches[1]);
            if let Some(b) = self.layout.subtree_bounds(self.map, p.id) {
                let r = self.r(&b).expand(10.0 * self.z);
                pen.rect(r, 12.0 * self.z, col.gamma_multiply(0.16), Some((1.4 * self.z.sqrt(), col)));
            }
        }
    }

    fn edges(&self, pen: &mut dyn Pen) {
        let z = self.z;
        let style = self.map.style.line;
        // Achse der Fischgräte
        if self.layout.kind == LayoutKind::Fishbone {
            if let Some(rp) = self.layout.get(self.layout.root) {
                let min_x = self
                    .layout
                    .placed
                    .iter()
                    .filter(|p| p.dir == Dir::Spine)
                    .map(|p| p.rect.x)
                    .fold(rp.rect.x, f32::min);
                let y = rp.rect.center().1;
                pen.polyline(&[self.s(min_x - 30.0, y), self.s(rp.rect.x, y)], 4.0 * z.sqrt(), self.theme.root_fill, false);
                pen.polygon(&[self.s(rp.rect.x + 2.0, y), self.s(rp.rect.x - 12.0, y - 7.0), self.s(rp.rect.x - 12.0, y + 7.0)], self.theme.root_fill);
            }
        }
        for p in &self.layout.placed {
            let Some(par) = self.map.nodes[p.id].parent else { continue };
            let Some(pp) = self.layout.get(par) else { continue };
            let col = self.line_color(p.id);
            let w = match p.depth {
                1 => 4.0,
                2 => 2.2,
                _ => 1.4,
            } * z.sqrt();
            if p.dir == Dir::Spine {
                if self.layout.kind == LayoutKind::Fishbone {
                    // Gräte schräg von der Achse zum Hauptast
                    let y = pp.rect.center().1;
                    let below = p.rect.center().1 > y;
                    let end = if below { (p.rect.right() - 10.0, p.rect.y) } else { (p.rect.right() - 10.0, p.rect.bottom()) };
                    let start = (end.0 + 34.0, y);
                    pen.polyline(&[self.s(start.0, start.1), self.s(end.0, end.1)], w, col, false);
                } else {
                    // Zeitachse: waagrechte Linie; Pfeil am Ende
                    let a = (pp.rect.right(), pp.rect.center().1);
                    let b = (p.rect.x, p.rect.center().1);
                    let prev = self.layout.placed.iter().filter(|q| q.dir == Dir::Spine && q.rect.x < p.rect.x).map(|q| q.rect.right()).fold(a.0, f32::max);
                    pen.polyline(&[self.s(prev, a.1), self.s(b.0, b.1)], 3.0 * z.sqrt(), self.theme.root_fill, false);
                }
                continue;
            }
            let Some((a, b)) = edge_points(pp, p, self.map.style.shape) else { continue };
            let (a, b) = (self.s(a.0, a.1), self.s(b.0, b.1));
            match p.dir {
                Dir::List | Dir::ListUp => pen.polyline(&[a, pos2(a.x, b.y), b], w.min(2.0 * z.sqrt()), col, false),
                _ => {
                    let vertical = matches!(p.dir, Dir::Down | Dir::Up);
                    match style {
                        LineStyle::Straight => pen.polyline(&[a, b], w, col, false),
                        LineStyle::Elbow => {
                            let pts = if vertical {
                                let my = (a.y + b.y) / 2.0;
                                vec![a, pos2(a.x, my), pos2(b.x, my), b]
                            } else {
                                let mx = a.x + (b.x - a.x) * 0.4;
                                vec![a, pos2(mx, a.y), pos2(mx, b.y), b]
                            };
                            pen.polyline(&pts, w, col, false);
                        }
                        LineStyle::Curve | LineStyle::Taper => {
                            let pts = if vertical {
                                let my = (a.y + b.y) / 2.0;
                                [a, pos2(a.x, my), pos2(b.x, my), b]
                            } else {
                                let mx = (a.x + b.x) / 2.0;
                                [a, pos2(mx, a.y), pos2(mx, b.y), b]
                            };
                            if style == LineStyle::Taper && p.depth <= 2 {
                                let sample = bezier_points(pts, 18);
                                for k in 0..sample.len() - 1 {
                                    let f = 1.0 - k as f32 / sample.len() as f32;
                                    pen.polyline(&[sample[k], sample[k + 1]], (w * (0.45 + 1.6 * f)).max(1.0), col, false);
                                }
                            } else {
                                pen.bezier(pts, w, col, false);
                            }
                        }
                    }
                }
            }
        }
    }

    fn summaries(&self, pen: &mut dyn Pen) {
        let z = self.z;
        for sm in &self.layout.summaries {
            let col = self.line_color(sm.id);
            let (s0, s1) = sm.span;
            let mid = (s0 + s1) / 2.0;
            let w = 1.6 * z.sqrt();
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
            pen.rect(r, 6.0 * z, self.theme.background, Some((1.4 * z.sqrt(), col)));
            let text = self.map.nodes[sm.id].summary.clone().unwrap_or_default();
            let mut y = r.top() + 5.0 * z;
            for l in text.lines() {
                pen.text(pos2(r.center().x, y), Align2::CENTER_TOP, l, 13.0 * z, true, self.theme.text);
                y += 18.0 * z;
            }
        }
    }

    fn node(&self, pen: &mut dyn Pen, p: &Placed) {
        with_node_font(self.map, p.id, || self.node_inner(pen, p))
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
        let bg = n.background.as_deref().and_then(parse_hex);
        let text_col = if d == 0 {
            pen.rect(r, (r.height() / 2.0).min(120.0), t.root_fill, None);
            t.root_text
        } else if d == 1 || free {
            let fill = bg.unwrap_or(col);
            pen.rect(r, 9.0 * z, fill, None);
            if bg.is_none() {
                pen.polyline(&[r.left_bottom() + vec2(6.0 * z, 1.5 * z), r.right_bottom() + vec2(-6.0 * z, 1.5 * z)], 2.0 * z, col.gamma_multiply(0.45), false);
            }
            on(fill)
        } else {
            let tint = mix(t.background, col, if t.dark { 0.22 } else { 0.12 });
            let fill = bg.unwrap_or(tint);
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
            } else if n.link.is_some() {
                t.link
            } else {
                t.text
            }
        };

        let text_col = n.text_color.as_deref().and_then(parse_hex).unwrap_or(text_col);
        // Inhalt: Bild, Symbole, Text, Marker
        let pad = padding(d, shape) * z;
        let mut img_h = 0.0;
        if let (Some(key), Some((iw, ih))) = (n.image.as_deref(), image_box(map, p.id, self.images)) {
            let ir = Rect::from_center_size(pos2(r.center().x, r.top() + pad.y + ih * z / 2.0), vec2(iw, ih) * z);
            pen.image(ir, key);
            img_h = (ih + 6.0) * z;
        }
        let lines = (self.lines)(p.id);
        let lh = fs * 1.3 * z;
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
        let top = r.top() + pad.y + img_h;
        for (i, ic) in icons.iter().enumerate() {
            paint_icon(pen, ic, pos2(x0 + (i as f32 + 0.5) * ICON * z - 0.5 * z, top + lh / 2.0), 15.0 * z);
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
        // Achse der Fischgräte reicht 30 px über den letzten Hauptast hinaus
        if self.layout.kind == LayoutKind::Fishbone {
            if let Some(rp) = self.layout.get(self.layout.root) {
                let min_x = self.layout.placed.iter().filter(|p| p.dir == Dir::Spine).map(|p| p.rect.x).fold(rp.rect.x, f32::min);
                let y = rp.rect.center().1;
                b = b.union(Rect::from_two_pos(self.s(min_x - 30.0, y - 4.0), self.s(rp.rect.x, y + 4.0)));
            }
        }
        for i in 0..self.map.arrows.len() {
            if let Some([p0, p1, p2, p3]) = self.arrow_curve(i) {
                for k in 0..=24 {
                    let t = k as f32 / 24.0;
                    let u = 1.0 - t;
                    let q = (p0.to_vec2() * (u * u * u) + p1.to_vec2() * (3.0 * u * u * t) + p2.to_vec2() * (3.0 * u * t * t) + p3.to_vec2() * (t * t * t)).to_pos2();
                    b = b.union(Rect::from_center_size(q, vec2(12.0, 12.0) * self.z));
                }
                // Beschriftung in der Bogenmitte
                if !self.map.arrows[i].label.is_empty() {
                    let mid = ((p0.to_vec2() + p1.to_vec2() * 3.0 + p2.to_vec2() * 3.0 + p3.to_vec2()) / 8.0).to_pos2();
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
        let col = branch_color(self.map, self.theme, p.id);
        let Some(b) = self.callout_rect(p) else { return };
        let fill = mix(self.theme.background, col, 0.14);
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
            pen.text(pos2(b.left() + 10.0 * z, y), Align2::LEFT_TOP, l, 12.5 * z, false, self.theme.text);
            y += crate::layout::CALLOUT_LINE * z;
        }
    }

    /// Punkte einer Beziehung (Bildschirm), für Zeichnen und Treffertest.
    pub fn arrow_curve(&self, i: usize) -> Option<[Pos2; 4]> {
        let a = &self.map.arrows[i];
        let pa = self.layout.get(a.from)?;
        let pb = self.layout.get(a.to)?;
        let ra = self.r(&pa.rect);
        let rb = self.r(&pb.rect);
        let (ca, cb) = (ra.center(), rb.center());
        let start = border_point(ra, cb);
        let end = border_point(rb, ca);
        let dvec = end - start;
        let len = dvec.length().max(1.0);
        let nrm = vec2(-dvec.y, dvec.x) / len * (len * 0.28).min(160.0 * self.z);
        Some([start, start + dvec * 0.25 + nrm, start + dvec * 0.75 + nrm, end])
    }

    fn arrows(&self, pen: &mut dyn Pen) {
        let z = self.z;
        for (i, a) in self.map.arrows.iter().enumerate() {
            let Some(c) = self.arrow_curve(i) else { continue };
            let col = a.color.as_deref().and_then(parse_hex).unwrap_or(mix(self.theme.muted, self.theme.text, 0.3));
            let sel = self.sel_arrow == Some(i);
            let w = if sel { 2.6 } else { 1.7 } * z.sqrt();
            let col = if sel { self.theme.select } else { col };
            pen.bezier(c, w, col, true);
            // Pfeilspitze
            let dir = (c[3] - c[2]).normalized();
            let side = vec2(-dir.y, dir.x);
            let tip = c[3];
            let s = 9.0 * z.sqrt();
            pen.polygon(&[tip, tip - dir * s + side * s * 0.5, tip - dir * s - side * s * 0.5], col);
            if !a.label.is_empty() {
                let m = bezier_points(c, 2)[1];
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
        (0..self.map.arrows.len()).find(|&i| self.arrow_curve(i).is_some_and(|c| bezier_points(c, 40).iter().any(|p| p.distance(pos) < 7.0)))
    }
}

/// Sprechblase unter dem Punkt: Hauptäste unterhalb der Achse (Zeitachse, Fischgräte) und Organigramm-Punkte,
/// damit sie weder Achse noch Verbindungslinie zum Elternpunkt verdecken.
fn border_point(r: Rect, toward: Pos2) -> Pos2 {
    let c = r.center();
    let d = toward - c;
    if d.length() < 1.0 {
        return c;
    }
    let sx = if d.x.abs() > 0.0 { (r.width() / 2.0 + 4.0) / d.x.abs() } else { f32::MAX };
    let sy = if d.y.abs() > 0.0 { (r.height() / 2.0 + 4.0) / d.y.abs() } else { f32::MAX };
    c + d * sx.min(sy)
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
        let mut line = String::new();
        for word in para.split(' ') {
            let cand = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
            if !line.is_empty() && width(&cand) > max {
                out.push(std::mem::take(&mut line));
                line = word.to_string();
            } else {
                line = cand;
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
pub fn svg_document(build: &dyn Fn(Pos2, f32) -> String, layout: &Layout, theme: &Theme) -> String {
    let b = layout.bounds;
    let m = 40.0;
    let (w, h) = (b.w + 2.0 * m, b.h + 2.0 * m);
    let body = build(pos2(-b.x + m, -b.y + m), 1.0);
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w:.0}\" height=\"{h:.0}\" viewBox=\"0 0 {w:.0} {h:.0}\">\n<rect width=\"100%\" height=\"100%\" fill=\"{}\"/>\n{body}</svg>\n",
        rgba(theme.background)
    )
}

/// Map auf eine Seite eingepasst (Maße in Punkt), für PDF und Druck.
pub fn svg_page(build: &dyn Fn(Pos2, f32) -> String, layout: &Layout, theme: &Theme, page: &crate::page::PageSetup) -> String {
    let b = layout.bounds;
    let (pw, ph) = page.page_pt(b.w, b.h);
    let m = page.margin_mm * crate::page::MM_TO_PT;
    let z = ((pw - 2.0 * m) / b.w.max(1.0)).min((ph - 2.0 * m) / b.h.max(1.0)).min(3.0);
    let origin = pos2(pw / 2.0 - (b.x + b.w / 2.0) * z, ph / 2.0 - (b.y + b.h / 2.0) * z);
    let body = build(origin, z);
    let bg = if page.background { rgba(theme.background) } else { "#ffffff".into() };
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
            e.tex = Some(ctx.load_texture(key, img, egui::TextureOptions::LINEAR));
        }
        e.tex.as_ref().map(|t| t.id())
    }
    fn bytes(&self, key: &str) -> Option<(Vec<u8>, &'static str)> {
        self.load(key);
        self.entries.borrow().get(key)?.as_ref().map(|e| (e.bytes.clone(), e.mime))
    }
}
