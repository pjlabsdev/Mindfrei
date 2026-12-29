//! Bilder im Speicher und eigenständiges SVG.

use super::*;

/// Bilder von der Platte, einmal geladen und als Textur zwischengespeichert.
#[derive(Default)]
pub struct ImageCache {
    pub(crate) entries: std::cell::RefCell<std::collections::HashMap<String, Option<ImageEntry>, BuildKeyHash>>,
    pub ctx: Option<egui::Context>,
    /// Ordner der Map: relative Bildpfade (Freeplane) gelten relativ dazu
    pub base: std::cell::RefCell<Option<std::path::PathBuf>>,
    /// Schlüssel berechneter Bilder (Korrekturen, Form, Schatten), älteste zuerst
    pub(crate) derived: std::cell::RefCell<std::collections::VecDeque<String>>,
}

/// So viele berechnete Bilder bleiben im Speicher; beim Ziehen eines Reglers entsteht je Stufe eines.
const DERIVED_MAX: usize = 64;

/// Schlüssel im Zwischenspeicher. Berechnete Bilder heißen nach Aussehen und Prüfsumme: ein
/// eingebettetes Bild steht ganz in seinem Schlüssel und läge sonst je Reglerstufe erneut im Speicher.
fn slot(key: &str) -> std::borrow::Cow<'_, str> {
    let Some((look, base)) = key.strip_prefix("fx:").and_then(|k| k.split_once('|')) else {
        return key.into();
    };
    format!("fx:{look}|{}-{:016x}", base.len(), digest(base.as_bytes())).into()
}

/// Prüfsumme über alles, acht Bytes je Schritt: sie entsteht in jedem Bild für jedes Foto neu.
fn digest(b: &[u8]) -> u64 {
    let step = |h: u64, w: u64| (h ^ w).wrapping_mul(0x9E37_79B9_7F4A_7C15).rotate_left(29);
    let (words, rest) = b.as_chunks::<8>();
    let h = words.iter().fold(b.len() as u64, |h, w| step(h, u64::from_le_bytes(*w)));
    let h = rest.iter().fold(h, |h, &c| step(h, c as u64));
    step(h, h >> 32)
}

/// Streuwert für den Zwischenspeicher: ein eingebettetes Foto ist selbst sein Schlüssel, oft mehrere
/// Millionen Zeichen lang. Anfang, Ende und Stichproben genügen, um die Fächer zu verteilen; ob es
/// wirklich dasselbe Bild ist, vergleicht die Tabelle danach ganz.
#[derive(Default, Clone, Copy)]
pub(crate) struct KeyHash(u64);
pub(crate) type BuildKeyHash = std::hash::BuildHasherDefault<KeyHash>;

impl std::hash::Hasher for KeyHash {
    fn write(&mut self, b: &[u8]) {
        const END: usize = 128;
        let sum = if b.len() <= 4 * END {
            digest(b)
        } else {
            let mid = &b[END..b.len() - END];
            let picks: Vec<u8> = mid.iter().step_by(mid.len() / 64).copied().collect();
            digest(&b[..END]) ^ digest(&b[b.len() - END..]).rotate_left(17) ^ digest(&picks).rotate_left(41) ^ b.len() as u64
        };
        self.0 = (self.0 ^ sum).wrapping_mul(0x9E37_79B9_7F4A_7C15).rotate_left(29);
    }

    fn finish(&self) -> u64 {
        self.0
    }
}

pub(crate) struct ImageEntry {
    pub(super) size: (f32, f32),
    pub(super) tex: Option<egui::TextureHandle>,
    pub(super) bytes: Vec<u8>,
    pub(super) mime: &'static str,
    pub(super) rgba: Option<egui::ColorImage>,
}

/// Kleine Bilder bleiben, wie sie sind, große auf höchstens `side` Pixel je Seite.
fn shrink(img: &image::DynamicImage, side: u32) -> image::RgbaImage {
    if img.width().max(img.height()) > side { img.thumbnail(side, side).to_rgba8() } else { img.to_rgba8() }
}

/// Längste Seite für ein weiteres Bild, wenn schon `pixels` Bildpunkte im Speicher liegen (je 4 Byte):
/// scharf auf hochauflösenden Bildschirmen, bei Maps mit sehr vielen Bildern sparsamer.
fn side_for(pixels: usize) -> u32 {
    match pixels / (1024 * 1024) {
        0..=23 => 2048,
        24..=47 => 1024,
        _ => 720,
    }
}

impl ImageCache {
    fn max_side(&self) -> u32 {
        let area = |[w, h]: [usize; 2]| w * h;
        let pixels = self.entries.borrow().values().flatten().map(|e| e.tex.as_ref().map(|t| area(t.resolution())).or(e.rgba.as_ref().map(|c| area(c.resolution()))).unwrap_or(0)).sum();
        side_for(pixels)
    }
    pub(super) fn load(&self, key: &str) {
        let slot = slot(key);
        if self.entries.borrow().contains_key(slot.as_ref()) {
            return;
        }
        if let Some((fx, base)) = mindfrei_core::imaging::split_key(key) {
            let entry = self.derive(&fx, base);
            self.entries.borrow_mut().insert(slot.to_string(), entry);
            let mut old = self.derived.borrow_mut();
            old.push_back(slot.into_owned());
            if old.len() > DERIVED_MAX {
                if let Some(k) = old.pop_front() {
                    self.entries.borrow_mut().remove(&k);
                }
            }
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
                let small = shrink(&img, self.max_side());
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
                let bytes = crate::media::upright(mindfrei_core::disk::read(&path).ok()?);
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
                let small = shrink(&img, self.max_side());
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

impl ImageCache {
    /// Vorschau eines Bilds mit Korrekturen; die volle Auflösung berechnet erst der Export (`bytes`).
    #[cfg(not(target_arch = "wasm32"))]
    fn derive(&self, fx: &mindfrei_core::imaging::Fx, base: &str) -> Option<ImageEntry> {
        self.load(base);
        let (size, img) = {
            let map = self.entries.borrow();
            let e = map.get(base)?.as_ref()?;
            (e.size, image::load_from_memory(&e.bytes).ok()?)
        };
        let img = if img.width() > 720 || img.height() > 560 { img.thumbnail(720, 560) } else { img };
        let out = mindfrei_core::imaging::apply(&img, fx);
        let ci = egui::ColorImage::from_rgba_unmultiplied([out.width() as usize, out.height() as usize], out.as_raw());
        Some(ImageEntry { size, tex: None, bytes: Vec::new(), mime: "image/png", rgba: Some(ci) })
    }

    #[cfg(target_arch = "wasm32")]
    fn derive(&self, _: &mindfrei_core::imaging::Fx, _: &str) -> Option<ImageEntry> {
        None
    }
}

impl Images for ImageCache {
    fn size(&self, key: &str) -> Option<(f32, f32)> {
        self.load(key);
        self.entries.borrow().get(slot(key).as_ref())?.as_ref().map(|e| e.size)
    }
    fn texture(&self, key: &str) -> Option<egui::TextureId> {
        self.load(key);
        let mut map = self.entries.borrow_mut();
        let e = map.get_mut(slot(key).as_ref())?.as_mut()?;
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
        #[cfg(not(target_arch = "wasm32"))]
        if let Some((fx, base)) = mindfrei_core::imaging::split_key(key) {
            let img = image::load_from_memory(&self.bytes(base)?.0).ok()?;
            return Some((mindfrei_core::imaging::png(&mindfrei_core::imaging::apply(&img, &fx))?, "image/png"));
        }
        self.load(key);
        self.entries.borrow().get(slot(key).as_ref())?.as_ref().map(|e| (e.bytes.clone(), e.mime))
    }
}

/// Ganze Map als SVG ohne Bildschirm (Tests, Kommandozeile): Textbreiten geschätzt.
pub fn standalone_svg(map: &Map, theme: &Theme, images: &dyn Images) -> String {
    let tw = |s: &str, size: f32, bold: bool| s.chars().count() as f32 * size * (if bold { 0.58 } else { 0.54 } * if current_lettering().caps == Some(mindfrei_core::look::Caps::All) { 1.2 } else { 1.0 } + current_spacing());
    let lines: std::collections::HashMap<NodeId, Vec<String>> = map
        .nodes
        .iter()
        .enumerate()
        .filter(|(_, n)| n.alive)
        .map(|(id, _)| {
            let d = map.depth(id);
            let fs = node_font(map, id, d);
            let bold = is_bold(map, id, d);
            let _spaced = Spaced::new(node_lettering(map, id, d));
            (id, wrap_text(&display_text(map, id), wrap_width(map, id, d), &|s| tw(s, fs, bold)))
        })
        .collect();
    let empty = Vec::new();
    let measure = |id: NodeId, d: usize| measure(map, id, d, lines.get(&id).unwrap_or(&empty), &tw, images);
    let layout = layout::compute(map, map.style.layout, &measure);
    let lines_fn = |id: NodeId| lines.get(&id).cloned().unwrap_or_default().into();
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
        show: Show { markup: Some(Default::default()), ..Default::default() },
    };
    let mut framed = layout.clone();
    let e = scene(Pos2::ZERO, 1.0).extent();
    if e.is_positive() {
        framed.bounds = layout::Rect { x: e.min.x, y: e.min.y, w: e.width(), h: e.height() };
    }
    let build = |size: (f32, f32), origin: Pos2, z: f32| {
        let mut pen = SvgPen { out: String::new(), images, size: Some(size) };
        scene(origin, z).svg(&mut pen, size, theme);
        pen.out
    };
    svg_document(&build, &framed, theme, crate::theme::is_no_color(map.style.background.as_deref()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn many_images_use_less_memory_each() {
        let big = image::DynamicImage::new_rgba8(3000, 1500);
        assert_eq!(shrink(&big, side_for(0)).dimensions(), (2048, 1024));
        assert_eq!(shrink(&big, side_for(30 << 20)).width(), 1024);
        assert_eq!(shrink(&big, side_for(500 << 20)).width(), 720);
        let small = image::DynamicImage::new_rgba8(300, 200);
        assert_eq!(shrink(&small, 2048).dimensions(), (300, 200));
    }

    /// Lange Schlüssel unterscheiden sich im Streuwert an Anfang, Ende und Länge, und gleiche
    /// Schlüssel haben immer denselben.
    #[test]
    fn long_keys_spread() {
        let hash = |s: &str| std::hash::BuildHasher::hash_one(&BuildKeyHash::default(), s);
        let base = "A".repeat(50_000);
        let all = [base.clone(), format!("{base}A"), format!("B{base}"), format!("{base}B"), "A".into(), String::new()];
        for (i, a) in all.iter().enumerate() {
            assert_eq!(hash(a), hash(&a.clone()));
            assert!(all[i + 1..].iter().all(|b| hash(a) != hash(b)));
        }
        assert_ne!(slot(&format!("fx:x|{base}B{base}")), slot(&format!("fx:x|{base}C{base}")));
    }
}
