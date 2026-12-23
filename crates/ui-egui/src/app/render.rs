//! Schriften, Bildumwandlung und PDF/PNG-Erzeugung ohne Fenster.

use super::*;

pub(super) const FONT_REGULAR: &[u8] = include_bytes!("../../../../assets/fonts/FiraSans-Regular.ttf");

pub(super) const FONT_BOLD: &[u8] = include_bytes!("../../../../assets/fonts/FiraSans-SemiBold.ttf");

/// Rückfall für Zeichen, die den auf Latein reduzierten Schriften fehlen: Formelzeichen, Pfeile,
/// Tastensymbole (⌘ ⌥), geometrische Formen, Griechisch, Kyrillisch.
pub(super) const FONT_SYMBOLS: &[u8] = include_bytes!("../../../../assets/fonts/DejaVuSans.ttf");

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn svg_options() -> resvg::usvg::Options<'static> {
    // einmal je Programmlauf: die Schriften des Systems zu lesen dauert
    static DB: std::sync::OnceLock<std::sync::Arc<resvg::usvg::fontdb::Database>> = std::sync::OnceLock::new();
    resvg::usvg::Options { fontdb: DB.get_or_init(|| std::sync::Arc::new(export_fonts())).clone(), ..Default::default() }
}

#[cfg(not(target_arch = "wasm32"))]
fn export_fonts() -> resvg::usvg::fontdb::Database {
    use resvg::usvg::fontdb::{Database, Language, Source, Weight};
    let mut db = Database::new();
    // Emoji und Zeichen außerhalb des Katalogs aus dem System
    db.load_system_fonts();
    // mitgelieferte Schriften gelten vor gleichnamigen installierten, sonst passten die gemessenen
    // Breiten nicht zum Export
    let same: Vec<_> = db.faces().filter(|f| f.families.iter().any(|(n, _)| crate::fonts::canonical(n).is_some())).map(|f| f.id).collect();
    for id in same {
        db.remove_face(id);
    }
    for (name, _, r, b) in crate::fonts::FONTS {
        for (data, weight) in [(r, Weight::NORMAL), (b, Weight::BOLD)].into_iter().filter(|x| !x.0.is_empty()) {
            for id in db.load_font_source(Source::Binary(std::sync::Arc::new(*data))) {
                // in manchen Dateien steht der Name eines anderen Schnitts („… Light“): Katalogname gilt
                if let Some(mut face) = db.face(id).cloned() {
                    face.families = vec![(name.to_string(), Language::English_UnitedStates)];
                    face.weight = weight;
                    db.remove_face(id);
                    db.push_face_info(face);
                }
            }
        }
    }
    db.load_font_data(FONT_SYMBOLS.to_vec());
    db.set_sans_serif_family(crate::fonts::DEFAULT);
    db
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn open_with_system(path: &std::path::Path) {
    // Tests starten keine fremden Programme
    if cfg!(test) {
        return;
    }
    #[cfg(target_os = "macos")]
    crate::devlog::check("Datei öffnen", std::process::Command::new("open").arg(path).spawn());
    #[cfg(target_os = "windows")]
    shell_open(path);
    #[cfg(all(unix, not(target_os = "macos")))]
    crate::devlog::check("Datei öffnen", std::process::Command::new("xdg-open").arg(path).spawn());
}

/// Öffnet eine Datei mit dem zugeordneten Programm. Nicht über `cmd /C start`: dort hätten
/// Zeichen wie `&` oder `%` im Dateinamen eine eigene Bedeutung.
#[cfg(target_os = "windows")]
#[allow(unsafe_code)]
fn shell_open(path: &std::path::Path) {
    use std::os::windows::ffi::OsStrExt;
    #[link(name = "shell32")]
    extern "system" {
        fn ShellExecuteW(hwnd: *mut std::ffi::c_void, verb: *const u16, file: *const u16, args: *const u16, dir: *const u16, show: i32) -> *mut std::ffi::c_void;
    }
    let wide = |s: &std::ffi::OsStr| s.encode_wide().chain(Some(0)).collect::<Vec<u16>>();
    let (verb, file) = (wide("open".as_ref()), wide(path.as_os_str()));
    // SAFETY: beide Zeichenketten sind mit 0 abgeschlossen und leben bis nach dem Aufruf.
    unsafe {
        ShellExecuteW(std::ptr::null_mut(), verb.as_ptr(), file.as_ptr(), std::ptr::null(), std::ptr::null(), 1);
    }
}

/// PNG (doppelte Auflösung) als PostScript bzw. Encapsulated PostScript mit eingebettetem Bild.
#[cfg(not(target_arch = "wasm32"))]
pub fn postscript(png: &[u8], eps: bool) -> Result<Vec<u8>, String> {
    let img = image::load_from_memory_with_format(png, image::ImageFormat::Png).map_err(|e| e.to_string())?.to_rgba8();
    let (w, h) = img.dimensions();
    // 2 Pixel je Punkt wie beim PNG-Export
    let (pw, ph) = ((w as f32 / 2.0).ceil() as u32, (h as f32 / 2.0).ceil() as u32);
    let mut s = String::with_capacity((w * h * 6 + 2000) as usize);
    if eps {
        s.push_str("%!PS-Adobe-3.0 EPSF-3.0\n");
    } else {
        s.push_str("%!PS-Adobe-3.0\n");
    }
    s.push_str(&format!("%%BoundingBox: 0 0 {pw} {ph}\n%%Creator: Mindfrei\n%%Pages: 1\n%%EndComments\n"));
    if !eps {
        s.push_str(&format!("%%Page: 1 1\n<< /PageSize [{pw} {ph}] >> setpagedevice\n"));
    }
    s.push_str(&format!("gsave\n{pw} {ph} scale\n/line {} string def\n{w} {h} 8 [{w} 0 0 -{h} 0 {h}]\n{{currentfile line readhexstring pop}} false 3 colorimage\n", w * 3));
    let hex = b"0123456789abcdef";
    for (i, px) in img.pixels().enumerate() {
        let a = px[3] as u16;
        for c in 0..3 {
            let v = ((px[c] as u16 * a + 255 * (255 - a)) / 255) as u8;
            s.push(hex[(v >> 4) as usize] as char);
            s.push(hex[(v & 15) as usize] as char);
        }
        if (i + 1) % 13 == 0 {
            s.push('\n');
        }
    }
    s.push_str("\ngrestore\nshowpage\n%%EOF\n");
    Ok(s.into_bytes())
}

/// PNG in JPG, BMP, TIFF oder WebP umwandeln.
#[cfg(not(target_arch = "wasm32"))]
pub fn convert_image(png: &[u8], kind: &str) -> Result<Vec<u8>, String> {
    let img = image::load_from_memory_with_format(png, image::ImageFormat::Png).map_err(|e| e.to_string())?;
    let fmt = match kind {
        "jpg" => image::ImageFormat::Jpeg,
        "bmp" => image::ImageFormat::Bmp,
        "tiff" => image::ImageFormat::Tiff,
        "gif" => image::ImageFormat::Gif,
        _ => image::ImageFormat::WebP,
    };
    let img = if kind == "jpg" || kind == "gif" {
        // JPEG kennt keine Transparenz: durchsichtige Stellen (Hintergrund „Keine Farbe“) auf Weiß legen
        let mut rgba = img.to_rgba8();
        for px in rgba.pixels_mut() {
            let a = px[3] as u16;
            for i in 0..3 {
                px[i] = ((px[i] as u16 * a + 255 * (255 - a)) / 255) as u8;
            }
            px[3] = 255;
        }
        image::DynamicImage::ImageRgb8(image::DynamicImage::ImageRgba8(rgba).to_rgb8())
    } else {
        img
    };
    let mut out = std::io::Cursor::new(Vec::new());
    img.write_to(&mut out, fmt).map_err(|e| e.to_string())?;
    Ok(out.into_inner())
}

/// PNG in doppelter Auflösung (scharf auf Retina-Bildschirmen und im Druck).
#[cfg(not(target_arch = "wasm32"))]
/// Gehört auf diesen Hintergrund helle Schrift?
pub(super) fn dark_ground(bg: Color32) -> bool {
    0.299 * bg.r() as f32 + 0.587 * bg.g() as f32 + 0.114 * bg.b() as f32 <= 140.0
}

/// Eigene Hintergrundfarbe der Map: Schrift, Hinweise und Links passend hell oder dunkel machen,
/// sonst stünde z. B. die helle Schrift eines dunklen Themas auf hellem Papier.
pub(super) fn readable_on(t: &mut Theme, bg: Color32) {
    let light_bg = !dark_ground(bg);
    if light_bg == !t.dark {
        return;
    }
    if light_bg {
        t.text = Color32::from_rgb(0x24, 0x24, 0x24);
        t.link = Color32::from_rgb(0x1f, 0x5f, 0xbf);
    } else {
        t.text = Color32::from_rgb(0xf2, 0xf2, 0xf2);
        t.link = Color32::from_rgb(0x8a, 0xb8, 0xff);
    }
    t.muted = draw::mix(bg, t.text, 0.6);
    t.dark = !light_bg;
}

#[cfg(not(target_arch = "wasm32"))]
pub fn render_png(svg: &str) -> Result<Vec<u8>, String> {
    render_png_at(svg, 2.0)
}

/// PNG mit `scale` Bildpunkten je Einheit; sehr große Blätter werden gröber, damit der Speicher reicht.
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn render_png_at(svg: &str, scale: f32) -> Result<Vec<u8>, String> {
    let tree = resvg::usvg::Tree::from_str(svg, &svg_options()).map_err(|e| e.to_string())?;
    let size = tree.size();
    let most = (100.0e6 / (size.width() * size.height()).max(1.0)).sqrt();
    let scale = scale.min(16000.0 / size.width().max(size.height())).min(most.max(2.0));
    let mut pm = resvg::tiny_skia::Pixmap::new((size.width() * scale) as u32, (size.height() * scale) as u32).ok_or("Bild zu groß")?;
    resvg::render(&tree, resvg::tiny_skia::Transform::from_scale(scale, scale), &mut pm.as_mut());
    pm.encode_png().map_err(|e| e.to_string())
}

#[cfg(not(target_arch = "wasm32"))]
/// Meldet den Zeichenkern beim Kern an: `file.export` kann dann auch Bilder, SVG und PDF
/// (Kommandozeile, MCP, Befehlssuche).
#[cfg(not(target_arch = "wasm32"))]
pub fn register_renderer() {
    engine::set_renderer(render_headless);
    engine::set_measurer(page_tools::measure_headless);
}

#[cfg(not(target_arch = "wasm32"))]
thread_local! {
    /// Papier (hell oder dunkel) der laufenden App, damit Exporte über Befehle dem Bildschirm
    /// gleichen; auf der Kommandozeile leer.
    pub(super) static PAPER: std::cell::Cell<Option<CanvasMode>> = const { std::cell::Cell::new(None) };
}

/// Zeichnet eine Sitzung ohne Fenster – mit demselben Zeichenkern und denselben Schriften wie die App.
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn render_headless(s: &Session, kind: &str, sel: &export::Selection) -> Result<Vec<Vec<u8>>, String> {
    with_headless(s, |app, _| {
        // verlangtes Papier, sonst das der laufenden App
        if let Some(mode) = sel.dark.map(|d| if d { CanvasMode::Dark } else { CanvasMode::Light }).or(PAPER.get()) {
            app.canvas_mode = mode;
        }
        app.export_pages(kind, sel)
    })
}

/// Führt `f` mit einer App ohne Fenster aus, die eine Kopie der Sitzung geöffnet hat.
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn with_headless<R>(s: &Session, f: impl FnOnce(&mut Mindfrei, &egui::Context) -> R) -> R {
    let lang = crate::i18n::current().code;
    let r = fonts_rt::with_own_fonts(|| {
        let ctx = egui::Context::default();
        // ohne Arbeitsfläche gibt es kein Papier: Designs so, wie sie gezeichnet sind
        let mut app = Mindfrei::with_settings(&ctx, Settings { canvas_mode: CanvasMode::Original, ..Settings::default() });
        let mut out = ctx.run_ui(egui::RawInput::default(), |_| {});
        out.textures_delta.clear();
        app.s = s.clone();
        *app.images.base.borrow_mut() = s.path.as_ref().and_then(|p| p.parent()).map(PathBuf::from);
        app.load_map_fonts_now(&ctx);
        f(&mut app, &ctx)
    });
    // die Hilfs-App stellt die Sprache auf die des Systems – die gewählte wiederherstellen
    crate::i18n::set(Some(lang));
    r
}

/// PDF mit einer Seite je Blatt: das SVG über alle Blätter wird einmal eingebettet und auf jeder
/// Seite passend verschoben gezeigt.
#[cfg(not(target_arch = "wasm32"))]
pub fn render_pdf_pages(svg: &str, sheets: &crate::page::Sheets) -> Result<Vec<u8>, String> {
    render_pdf_multi(&[(svg.to_string(), *sheets)])
}

/// Ein PDF aus mehreren Mindmap-Seiten, jede auf ihren Blättern.
#[cfg(not(target_arch = "wasm32"))]
pub fn render_pdf_multi(parts: &[(String, crate::page::Sheets)]) -> Result<Vec<u8>, String> {
    use pdf_writer::{Content, Finish, Name, Pdf, Rect as PRect, Ref};
    match parts {
        [] => return Err("nichts zu exportieren".into()),
        [(svg, sheets)] if sheets.count() <= 1 => return render_pdf(svg),
        _ => {}
    }
    let mut alloc = Ref::new(1);
    let catalog = alloc.bump();
    let tree_id = alloc.bump();
    /// (Seite, Inhalt, Name des SVG, Transformation, Seitengröße)
    type PdfPage = (Ref, Ref, String, [f32; 6], (f32, f32));
    let mut pages: Vec<PdfPage> = Vec::new();
    let mut chunks = Vec::new();
    let mut names: Vec<(String, Ref)> = Vec::new();
    for (k, (svg, sheets)) in parts.iter().enumerate() {
        let tree = svg2pdf::usvg::Tree::from_str(svg, &svg_options()).map_err(|e| e.to_string())?;
        let size = tree.size();
        let (chunk, svg_ref) = svg2pdf::to_chunk(&tree, svg2pdf::ConversionOptions::default()).map_err(|e| format!("{e:?}"))?;
        let mut map = std::collections::HashMap::new();
        let chunk = chunk.renumber(|old| *map.entry(old).or_insert_with(|| alloc.bump()));
        let svg_id = *map.get(&svg_ref).ok_or("SVG fehlt im PDF")?;
        let name = format!("S{}", k + 1);
        names.push((name.clone(), svg_id));
        chunks.push(chunk);
        if sheets.count() <= 1 {
            let (w, h) = (size.width(), size.height());
            pages.push((alloc.bump(), alloc.bump(), name, [w, 0.0, 0.0, h, 0.0, 0.0], (w, h)));
            continue;
        }
        let (pw, ph) = sheets.page;
        let (w, h) = (sheets.cols as f32 * pw, sheets.rows as f32 * ph);
        for r in 0..sheets.rows {
            for c in 0..sheets.cols {
                // PDF zählt von unten: Zeile 0 ist die oberste
                let dy = -((sheets.rows - 1 - r) as f32) * ph;
                pages.push((alloc.bump(), alloc.bump(), name.clone(), [w, 0.0, 0.0, h, -(c as f32) * pw, dy], (pw, ph)));
            }
        }
    }
    let mut pdf = Pdf::new();
    pdf.catalog(catalog).pages(tree_id);
    pdf.pages(tree_id).kids(pages.iter().map(|p| p.0)).count(pages.len() as i32);
    for (page_id, content_id, name, tf, (pw, ph)) in &pages {
        let svg_id = names.iter().find(|(n, _)| n == name).map(|x| x.1).ok_or("SVG fehlt im PDF")?;
        let mut page = pdf.page(*page_id);
        page.media_box(PRect::new(0.0, 0.0, *pw, *ph));
        page.parent(tree_id);
        page.contents(*content_id);
        page.resources().x_objects().pair(Name(name.as_bytes()), svg_id);
        page.finish();
        let mut content = Content::new();
        content.transform(*tf).x_object(Name(name.as_bytes()));
        pdf.stream(*content_id, &content.finish());
    }
    for chunk in &chunks {
        pdf.extend(chunk);
    }
    Ok(pdf.finish())
}

pub fn render_pdf(svg: &str) -> Result<Vec<u8>, String> {
    let tree = svg2pdf::usvg::Tree::from_str(svg, &svg_options()).map_err(|e| e.to_string())?;
    svg2pdf::to_pdf(&tree, svg2pdf::ConversionOptions::default(), svg2pdf::PageOptions::default()).map_err(|e| format!("{e:?}"))
}

thread_local! {
    /// Name der Systemschrift der Oberfläche, falls geladen
    pub(super) static UI_FONT: std::cell::Cell<Option<&'static str>> = const { std::cell::Cell::new(None) };
}

impl Mindfrei {
    /// Oberflächenschrift wechseln: `None` = wie Office, sonst eine mitgelieferte Schrift. Gilt sofort.
    pub(crate) fn set_ui_font(&mut self, font: Option<String>) {
        let font = font.and_then(|f| crate::fonts::canonical(&f).map(String::from));
        if font != self.ui_font {
            self.ui_font = font;
            install_fonts(&self.fonts_ctx, self.ui_font.as_deref());
            self.forget_text_sizes();
        }
    }

    /// Name der Systemschrift, falls die Oberfläche sie nutzt.
    pub(crate) fn system_ui_font() -> Option<&'static str> {
        UI_FONT.with(|c| c.get())
    }

    /// Name der Systemschrift, falls es sie auf diesem Rechner gibt (auch wenn gerade eine andere gewählt ist).
    pub(crate) fn system_ui_font_available() -> Option<&'static str> {
        #[cfg(not(target_arch = "wasm32"))]
        return crate::ui_font::system_name();
        #[cfg(target_arch = "wasm32")]
        None
    }
}

/// Eine Schrift der Map. Sie wird nicht an ganze Bildpunkte angepasst wie die Schrift der Oberfläche:
/// Beim Zoomen sprang die Höhe der Buchstaben sonst von Stufe zu Stufe, und bei kleiner Ansicht waren
/// normale und fette Texte verschieden hoch.
pub(super) fn map_font(data: egui::FontData) -> std::sync::Arc<egui::FontData> {
    std::sync::Arc::new(data.tweak(egui::FontTweak { hinting: Some(false), ..Default::default() }))
}

/// Lädt alle Schriften. `ui`: Oberflächenschrift (`None` = Systemschrift wie Office, sonst mitgelieferte Schrift).
pub(super) fn install_fonts(ctx: &egui::Context, ui: Option<&str>) {
    use std::sync::Arc;
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "fira".into(),
        Arc::new(egui::FontData::from_static(FONT_REGULAR)),
    );
    fonts.font_data.insert(
        "fira-semibold".into(),
        Arc::new(egui::FontData::from_static(FONT_BOLD)),
    );
    fonts.font_data.insert("symbols".into(), Arc::new(egui::FontData::from_static(FONT_SYMBOLS)));
    // Fira zuerst, dann Formel- und Sonderzeichen, dann egui (Ubuntu, Emoji)
    if let Some(p) = fonts.families.get_mut(&FontFamily::Proportional) {
        p.insert(0, "fira".into());
        p.insert(1, "symbols".into());
    }
    if let Some(p) = fonts.families.get_mut(&FontFamily::Monospace) {
        p.push("symbols".into());
    }
    let mut bold = vec!["fira-semibold".to_string()];
    if let Some(p) = fonts.families.get(&FontFamily::Proportional) {
        bold.extend(p.iter().filter(|f| f.as_str() != "fira").cloned());
    }
    fonts.families.insert(FontFamily::Name("bold".into()), bold.clone());
    // alle mitgelieferten Schriften: je Familie normal und fett, Rückfall auf Fira/Emoji
    let fallback: Vec<String> = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    for (name, _, regular, boldf) in crate::fonts::FONTS.iter().skip(1) {
        let r = format!("pj:{name}");
        let b = format!("pj:{name}:bold");
        fonts.font_data.insert(r.clone(), map_font(egui::FontData::from_static(regular)));
        // ohne fetten Schnitt dient der normale, das Zeichnen macht ihn fetter (`fonts_rt::faux_bold`)
        fonts.font_data.insert(b.clone(), map_font(egui::FontData::from_static(if boldf.is_empty() { regular } else { boldf })));
        let mut fam = vec![r];
        fam.extend(fallback.iter().cloned());
        fonts.families.insert(FontFamily::Name(crate::fonts::family_name(name, false).into()), fam);
        let mut famb = vec![b];
        famb.extend(bold.iter().cloned());
        fonts.families.insert(FontFamily::Name(crate::fonts::family_name(name, true).into()), famb);
    }
    fonts_rt::register(&mut fonts, &fallback, &bold);
    // Fira selbst als benannte Familie: Standardschrift der Map (und Vorschau in Auswahllisten)
    for (is_bold, data, rest) in [(false, FONT_REGULAR, fallback), (true, FONT_BOLD, bold)] {
        let name = crate::fonts::family_name("Fira Sans", is_bold);
        let key = format!("map:{name}");
        fonts.font_data.insert(key.clone(), map_font(egui::FontData::from_static(data)));
        fonts.families.insert(FontFamily::Name(name.into()), std::iter::once(key).chain(rest).collect());
    }
    UI_FONT.with(|c| c.set(None));
    // Oberfläche: gewählte mitgelieferte Schrift …
    if let Some(name) = ui.and_then(crate::fonts::canonical).filter(|n| *n != crate::fonts::DEFAULT) {
        for (fam, map, own) in [(FontFamily::Proportional, format!("pj:{name}"), format!("ui:{name}")), (FontFamily::Name("bold".into()), format!("pj:{name}:bold"), format!("ui:{name}:bold"))] {
            let data = fonts.font_data.get(&map).map(|d| egui::FontData::clone(d).tweak(egui::FontTweak::default()));
            if let (Some(data), Some(list)) = (data, fonts.families.get_mut(&fam)) {
                list.insert(0, own.clone());
                fonts.font_data.insert(own, Arc::new(data));
            }
        }
    }
    // … oder wie Office: Systemschrift (Segoe UI bzw. San Francisco), sonst Fira
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(f) = ui.is_none().then(crate::ui_font::system).flatten() {
        fonts.font_data.insert("ui-system".into(), Arc::new(f.regular));
        fonts.font_data.insert("ui-system-bold".into(), Arc::new(f.bold));
        for (fam, name) in [(FontFamily::Proportional, "ui-system"), (FontFamily::Name("bold".into()), "ui-system-bold")] {
            if let Some(list) = fonts.families.get_mut(&fam) {
                list.insert(0, name.into());
            }
        }
        UI_FONT.with(|c| c.set(Some(f.name)));
    }
    ctx.set_fonts(fonts);
}
