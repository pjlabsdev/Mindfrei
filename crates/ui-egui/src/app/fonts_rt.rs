//! Installierte Schriften bei Bedarf laden, Text in Map-Schrift messen und zeichnen.
//!
//! egui kennt eine Schrift erst ab dem Bild, nach dem sie angemeldet wurde. Bis dahin zeichnet die
//! Standardschrift: `family_of` merkt den Wunsch vor, `Mindfrei::sync_fonts` erfüllt ihn.

use super::*;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// Größer als so viele Bildschirmpixel wird keine Glyphe gerastert, sonst sprengen riesige
/// Schriften die Glyphentextur; darüber wird das Schriftbild vergrößert.
const MAX_GLYPH_PX: f32 = 300.0;

type Faces = (Arc<egui::FontData>, Arc<egui::FontData>);

#[derive(Default)]
struct State {
    wanted: BTreeSet<&'static str>,
    /// angemeldet, ab dem nächsten Bild benutzbar
    pending: BTreeSet<&'static str>,
    ready: BTreeSet<&'static str>,
    data: BTreeMap<&'static str, Option<Faces>>,
    no_bold: BTreeMap<&'static str, bool>,
}

thread_local! {
    static STATE: std::cell::RefCell<State> = std::cell::RefCell::default();
    /// Familien der benutzbaren Schriften
    static NAMES: std::cell::RefCell<std::collections::HashMap<(&'static str, bool), FontFamily>> = std::cell::RefCell::default();
}

fn is_bundled(name: &str) -> bool {
    crate::fonts::canonical(name).is_some()
}

/// egui-Familie zum Zeichnen; eine noch nicht geladene Schrift wird vorgemerkt.
pub(super) fn family_of(name: &'static str, bold: bool) -> FontFamily {
    // je Zeile und Bild oft gefragt: ist die Schrift da, bleibt ihr Name
    if let Some(f) = NAMES.with_borrow(|n| n.get(&(name, bold)).cloned()) {
        return f;
    }
    let usable = STATE.with_borrow(|s| s.ready.contains(name)) || is_bundled(name);
    if !usable {
        want(name);
    }
    let family = FontFamily::Name(crate::fonts::family_name(if usable { name } else { crate::fonts::DEFAULT }, bold).into());
    if usable {
        NAMES.with_borrow_mut(|n| n.insert((name, bold), family.clone()));
    }
    family
}

/// Schrift für die nächsten Bilder vormerken.
pub(super) fn want(name: &'static str) {
    STATE.with_borrow_mut(|s| {
        if !s.ready.contains(name) && !s.pending.contains(name) && !matches!(s.data.get(name), Some(None)) && !is_bundled(name) {
            s.wanted.insert(name);
        }
    });
}

/// Fett ohne eigenen fetten Schnitt: wird beim Zeichnen nachgebildet.
pub(super) fn faux_bold(name: &'static str, bold: bool) -> bool {
    bold && STATE.with_borrow_mut(|s| *s.no_bold.entry(name).or_insert_with(|| !crate::fonts::has_bold(name)))
}

#[cfg(not(target_arch = "wasm32"))]
fn read(name: &str) -> Option<Faces> {
    let f = crate::fonts::system().iter().find(|f| f.name == name)?;
    let load = |file: &crate::fonts::FontFile| {
        let mut d = egui::FontData::from_owned(std::fs::read(&file.path).ok()?);
        d.index = file.index;
        Some(super::render::map_font(d))
    };
    let regular = load(&f.regular)?;
    let bold = f.bold.as_ref().and_then(load).unwrap_or_else(|| regular.clone());
    Some((regular, bold))
}

#[cfg(target_arch = "wasm32")]
fn read(_: &str) -> Option<Faces> {
    None
}

/// Geladene installierte Schriften bei egui eintragen (Teil von `install_fonts`).
pub(super) fn register(fonts: &mut egui::FontDefinitions, regular_fallback: &[String], bold_fallback: &[String]) {
    STATE.with_borrow(|s| {
        for name in s.ready.iter().chain(&s.pending) {
            let Some(Some((r, b))) = s.data.get(name) else { continue };
            for (bold, data, fallback) in [(false, r, regular_fallback), (true, b, bold_fallback)] {
                let fam = crate::fonts::family_name(name, bold);
                let key = format!("sys:{fam}");
                fonts.font_data.insert(key.clone(), data.clone());
                fonts.families.insert(FontFamily::Name(fam.into()), std::iter::once(key).chain(fallback.iter().cloned()).collect());
            }
        }
    });
}

/// Vorgemerkte Schriften einlesen; true, wenn egui neue bekommen muss.
fn load_wanted() -> bool {
    STATE.with_borrow_mut(|s| {
        for name in std::mem::take(&mut s.wanted) {
            let faces = read(name);
            if faces.is_some() {
                s.pending.insert(name);
            }
            s.data.insert(name, faces);
        }
        !s.pending.is_empty()
    })
}

fn finish_pending() -> bool {
    STATE.with_borrow_mut(|s| {
        let new = std::mem::take(&mut s.pending);
        let any = !new.is_empty();
        s.ready.extend(new);
        any
    })
}

/// Führt `f` mit einem eigenen egui-Kontext aus; dort geladene Schriften gelten danach nicht als
/// geladen, denn der Kontext des Fensters kennt sie noch nicht.
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn with_own_fonts<R>(f: impl FnOnce() -> R) -> R {
    let (ready, pending) = STATE.with_borrow(|s| (s.ready.clone(), s.pending.clone()));
    let r = f();
    STATE.with_borrow_mut(|s| {
        s.ready = ready;
        s.pending = pending;
    });
    r
}

impl Mindfrei {
    /// Am Anfang jedes Bilds: Schriften der Map (alle Seiten) und Vorschauen nachladen.
    pub(super) fn sync_fonts(&mut self, ctx: &egui::Context) {
        if finish_pending() {
            self.forget_text_sizes();
        }
        self.want_map_fonts();
        if load_wanted() {
            install_fonts(ctx, self.ui_font.as_deref());
            ctx.request_repaint();
        }
    }

    fn want_map_fonts(&self) {
        let m = &self.s.map;
        let pages = m.pages.iter().flat_map(|p| p.map.nodes.iter().map(|n| &n.font).chain(std::iter::once(&p.map.style.font)));
        for name in m.nodes.iter().map(|n| &n.font).chain(std::iter::once(&m.style.font)).chain(pages).flatten() {
            if let Some(f) = crate::fonts::resolve(name) {
                want(f);
            }
        }
    }

    /// Alle Schriften der Map sofort laden (Zeichnen ohne Fenster).
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn load_map_fonts_now(&mut self, ctx: &egui::Context) {
        self.want_map_fonts();
        if load_wanted() {
            install_fonts(ctx, self.ui_font.as_deref());
            ctx.run_ui(egui::RawInput::default(), |_| {}).textures_delta.clear();
            finish_pending();
            self.forget_text_sizes();
        }
    }

    /// Nach einem Schriftwechsel alles neu messen und anordnen.
    pub(super) fn forget_text_sizes(&mut self) {
        self.widths.clear();
        self.tpl_shots.clear();
        #[cfg(not(target_arch = "wasm32"))]
        self.recent_shots.clear();
        self.lines_memo.clear();
        self.sizes.get_mut().clear();
        self.layout_cache = None;
    }
}

/// Zum Rastern geeignete Größe und der Faktor zurück auf die gewünschte.
pub(super) fn raster_size(ctx: &egui::Context, size: f32) -> (f32, f32) {
    let max = MAX_GLYPH_PX / ctx.pixels_per_point();
    if size > max { (max, size / max) } else { (size, 1.0) }
}

/// Vergrößert gesetzten Text samt Glyphenlagen, damit in einem Textfeld auch Cursor und
/// Markierung stimmen (`TextShape::transform` lässt die Glyphen aus).
pub(super) fn scaled_galley(galley: Arc<egui::Galley>, k: f32) -> Arc<egui::Galley> {
    if k <= 1.0 {
        return galley;
    }
    let mut shape = egui::epaint::TextShape::new(Pos2::ZERO, galley, Color32::WHITE);
    shape.transform(egui::emath::TSTransform::from_scaling(k));
    let mut galley = shape.galley;
    for placed in &mut Arc::make_mut(&mut galley).rows {
        for g in &mut Arc::make_mut(&mut placed.row).glyphs {
            g.pos = (g.pos.to_vec2() * k).to_pos2();
            for v in [&mut g.advance_width, &mut g.line_height, &mut g.font_ascent, &mut g.font_height, &mut g.font_face_ascent, &mut g.font_face_height] {
                *v *= k;
            }
        }
    }
    galley
}

/// `s` in einer Zeile mit Zeichenabstand und Großbuchstaben des aktuellen Punkts, zum Messen.
pub(super) fn spaced_galley(painter: &egui::Painter, s: &str, font: FontId) -> std::sync::Arc<egui::Galley> {
    let extra_letter_spacing = draw::current_spacing() * font.size;
    let job = egui::text::LayoutJob::single_section(s.to_string(), egui::TextFormat { font_id: font, color: Color32::WHITE, extra_letter_spacing, ..Default::default() });
    painter.layout_job(draw::with_caps(painter.ctx(), job, draw::current_lettering().caps))
}

/// Breite von `s` in der Schrift des aktuellen Punkts.
pub fn text_width(painter: &egui::Painter, s: &str, size: f32, bold: bool) -> f32 {
    let (fs, k) = raster_size(painter.ctx(), size);
    spaced_galley(painter, s, FontId::new(fs, draw::family(bold))).size().x * k
}

/// Zeichnet Text in der Schrift des aktuellen Punkts, auch sehr groß, kursiv und fett ohne
/// eigenen fetten Schnitt.
#[allow(clippy::too_many_arguments)]
pub(super) fn paint_text(painter: &egui::Painter, p: Pos2, anchor: Align2, s: &str, size: f32, bold: bool, italic: bool, c: Color32) {
    let (fs, k) = raster_size(painter.ctx(), size);
    let faux = faux_bold(draw::current_font().unwrap_or(crate::fonts::DEFAULT), bold);
    let format = egui::TextFormat { font_id: FontId::new(fs, draw::family(bold)), color: c, italics: italic, extra_letter_spacing: draw::current_spacing() * fs, ..Default::default() };
    let caps = draw::current_lettering().caps;
    // nur kleine Großbuchstaben: die Zeile wäre niedriger, die Grundlinie bleibt aber, wo sie ist
    let full = if caps.is_some() { painter.ctx().fonts_mut(|f| f.row_height(&format.font_id)) } else { 0.0 };
    let galley = painter.layout_job(draw::with_caps(painter.ctx(), egui::text::LayoutJob::single_section(s.to_string(), format), caps));
    let lower = (full - galley.size().y).max(0.0);
    let mut r = anchor.anchor_size(p, (galley.size() + vec2(0.0, lower)) * k);
    r.min.y += lower * k;
    for dx in [0.0, size * 0.035].into_iter().take(if faux { 2 } else { 1 }) {
        let mut shape = egui::epaint::TextShape::new(Pos2::ZERO, galley.clone(), c);
        if k > 1.0 {
            shape.transform(egui::emath::TSTransform::from_scaling(k));
        }
        shape.pos += r.min.to_vec2() + vec2(dx, 0.0);
        painter.add(shape);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scaled_text_keeps_cursor_and_size_in_step() {
        let ctx = egui::Context::default();
        install_fonts(&ctx, None);
        ctx.run_ui(egui::RawInput::default(), |_| {}).textures_delta.clear();
        let set = |size: f32, wrap: f32| {
            let font = FontId::new(size, draw::family(false));
            ctx.fonts_mut(|f| f.layout_job(egui::text::LayoutJob::simple("Große Schrift".into(), font, Color32::WHITE, wrap)))
        };
        let (fs, k) = raster_size(&ctx, 600.0);
        assert!(fs < 600.0 && (fs * k - 600.0).abs() < 0.1);
        let small = set(fs, 2000.0 / k);
        let big = scaled_galley(small.clone(), k);
        assert_eq!(big.rows.len(), 2, "Umbruch wie bei voller Größe");
        assert!((big.size() - small.size() * k).length() < 0.5);
        for i in [0, 3, 13] {
            let c = egui::text::CCursor::new(i);
            let (a, b) = (small.pos_from_cursor(c), big.pos_from_cursor(c));
            assert!((a.min.to_vec2() * k - b.min.to_vec2()).length() < 0.5 && (a.height() * k - b.height()).abs() < 0.5, "Cursor {i}");
        }
    }
}
