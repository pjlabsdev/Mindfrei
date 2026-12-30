//! Zeichenkern der Map: dieselbe Routine zeichnet auf den Bildschirm (egui) und in SVG
//! (daraus PNG und PDF), damit Export und Ansicht gleich aussehen.

use crate::layout::{self, Dir, Layout, LayoutKind, Placed};
use crate::model::{LineStyle, Map, NodeId, Shape, TASK_END, TASK_OWNER, TASK_PROGRESS, TASK_START};
use crate::theme::{parse_hex, Theme};
use egui::{pos2, vec2, Align2, Color32, Pos2, Rect};
use std::collections::HashSet;

mod pens;
mod fade;
mod shapes;
mod edraw_shape;
mod edraw_geo;
mod node_size;
mod icon_paint;
mod icon_more;
mod industry;
mod scene;
mod scene_edges;
mod stems;
mod scene_panels;
mod scene_nodes;
mod scene_grips;
mod label_spot;
mod jumps;
mod motif;
mod watermark;
mod node_inner;
mod changes;
mod node_shape;
mod node_effects;
mod sketch;
mod table;
mod text_hits;
mod text_line;
mod pages;
mod grid;
mod images;
mod image_look;
mod clipart;
mod clipart_more;
pub use pens::*;
pub use shapes::*;
pub use edraw_shape::{design_kind, KINDS as EDRAW_KINDS};
pub use node_size::*;
pub use icon_paint::*;
use industry::*;
pub use scene::*;
pub(in crate::app) use motif::draw_thing;
pub use stems::{line_use, own_line, LineUse};
pub use node_inner::ring;
pub use changes::{author_color, bar_color, marked_job, marked_text, CHANGE_MARK};
pub(crate) use scene_edges::brace;
pub(crate) use scene_panels::ring_outline;
pub use sketch::*;
pub use watermark::watermark_on;
pub use table::*;
pub use text_hits::{char_at, place as text_place};
pub use pages::*;
pub use text_line::*;
pub use grid::*;
pub use images::*;
pub use image_look::*;
pub use clipart::*;
use clipart_more::*;

/// Schrift eines Punkts und worauf sie steht, wie gezeichnet.
#[derive(Clone, Copy, Debug)]
pub struct Seen {
    pub id: NodeId,
    pub text: Color32,
    pub ground: Color32,
    pub pt: f32,
    pub bold: bool,
}

thread_local! {
    static WATCHED: std::cell::RefCell<Option<Vec<Seen>>> = const { std::cell::RefCell::new(None) };
}

/// Führt `f` aus und sammelt dabei die Farben aller gezeichneten Punkte.
pub fn watch_colors<R>(f: impl FnOnce() -> R) -> (R, Vec<Seen>) {
    WATCHED.set(Some(Vec::new()));
    let r = f();
    (r, WATCHED.take().unwrap_or_default())
}

fn watching() -> bool {
    WATCHED.with_borrow(|w| w.is_some())
}

fn saw(s: Seen) {
    WATCHED.with_borrow_mut(|w| w.iter_mut().for_each(|w| w.push(s)));
}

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
    /// Um seine Mitte gedrehter Text (Grad im Uhrzeigersinn); `style` = fett, kursiv
    fn text_turned(&mut self, center: Pos2, s: &str, size: f32, style: (bool, bool), c: Color32, _deg: f32) {
        self.text(center, Align2::CENTER_CENTER, s, size, style.0, c);
    }
    /// Bild (Schlüssel = Pfad) in ein Rechteck
    fn image(&mut self, _r: Rect, _key: &str) {}
    /// Beginn einer Zeichnung mit Alternativtext (nur SVG kann ihn tragen); endet mit `alt_end`
    fn alt_begin(&mut self, _alt: &str) {}
    fn alt_end(&mut self) {}
    /// Rohes SVG einfügen (nur [`SvgPen`]): die Marken für die Gliederung im PDF
    fn raw(&mut self, _svg: &str) {}
    /// Alles Folgende tritt zurück (1 = voll da), nur [`fade::FadePen`] kann das
    fn fade(&mut self, _seen: f32) {}
    /// Sichtbare Fläche (Blatt, Bild oder Ausschnitt), falls bekannt – für Hintergründe bis zum Rand
    fn canvas(&self) -> Option<Rect> {
        None
    }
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
    n.font.as_deref().or(map.style.font.as_deref()).and_then(crate::fonts::resolve).filter(|f| *f != crate::fonts::DEFAULT)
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
    super::fonts_rt::family_of(current_font().unwrap_or(crate::fonts::DEFAULT), bold)
}

/// Gemessene Textbreiten der Map-Schriften. Beim Tippen in großen Maps wird jedes Bild neu
/// angeordnet; ohne diesen Speicher ginge jede Zeile jedes Punkts erneut durch die Textsatz-Engine.
/// Schrift, fett, Größe und Zeichenabstand (Bits), Großbuchstaben
type WidthKey = (Option<&'static str>, bool, u32, u32, Option<mindfrei_core::look::Caps>);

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
        let known = all.entry((font, bold, size.to_bits(), current_spacing().to_bits(), current_lettering().caps)).or_default();
        if let Some(&w) = known.get(s) {
            return w;
        }
        let family = super::fonts_rt::family_of(font.unwrap_or(crate::fonts::DEFAULT), bold);
        let (fs, k) = super::fonts_rt::raster_size(painter.ctx(), size);
        let w = super::fonts_rt::spaced_galley(painter, s, egui::FontId::new(fs, family)).size().x * k;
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


#[cfg(test)]
mod icon_tests;

#[cfg(test)]
mod round_elbow_tests;
