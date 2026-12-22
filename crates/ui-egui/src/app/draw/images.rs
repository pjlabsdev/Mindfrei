//! Bilder im Speicher und eigenständiges SVG.

use super::*;

/// Bilder von der Platte, einmal geladen und als Textur zwischengespeichert.
#[derive(Default)]
pub struct ImageCache {
    pub(crate) entries: std::cell::RefCell<std::collections::HashMap<String, Option<ImageEntry>>>,
    pub ctx: Option<egui::Context>,
    /// Ordner der Map: relative Bildpfade (Freeplane) gelten relativ dazu
    pub base: std::cell::RefCell<Option<std::path::PathBuf>>,
}

pub(crate) struct ImageEntry {
    pub(super) size: (f32, f32),
    pub(super) tex: Option<egui::TextureHandle>,
    pub(super) bytes: Vec<u8>,
    pub(super) mime: &'static str,
    pub(super) rgba: Option<egui::ColorImage>,
}

impl ImageCache {
    pub(super) fn load(&self, key: &str) {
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
                // groß genug für hochauflösende Bildschirme und vergrößerte Maps; kleine Bilder bleiben, wie sie sind
                let small = if img.width().max(img.height()) > 2048 { img.thumbnail(2048, 2048).to_rgba8() } else { img.to_rgba8() };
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
                // groß genug für hochauflösende Bildschirme und vergrößerte Maps; kleine Bilder bleiben, wie sie sind
                let small = if img.width().max(img.height()) > 2048 { img.thumbnail(2048, 2048).to_rgba8() } else { img.to_rgba8() };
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
