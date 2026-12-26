//! Schriften, Bildumwandlung und PDF/PNG-Erzeugung ohne Fenster.

use super::*;

pub(super) const FONT_REGULAR: &[u8] = include_bytes!("../../../../assets/fonts/FiraSans-Regular.ttf");

pub(super) const FONT_BOLD: &[u8] = include_bytes!("../../../../assets/fonts/FiraSans-SemiBold.ttf");

/// Rückfall für Zeichen, die den auf Latein reduzierten Schriften fehlen: Formelzeichen, Pfeile,
/// Tastensymbole (⌘ ⌥), geometrische Formen, Griechisch, Kyrillisch.
pub(super) const FONT_SYMBOLS: &[u8] = include_bytes!("../../../../assets/fonts/DejaVuSans.ttf");

#[cfg(not(target_arch = "wasm32"))]
mod fallback;

/// Schriften und Regeln, um dieses SVG umzuwandeln.
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn svg_options_for(svg: &str) -> resvg::usvg::Options<'static> {
    // einmal je Programmlauf: die Schriften des Systems zu lesen dauert
    static DB: std::sync::OnceLock<std::sync::Arc<resvg::usvg::fontdb::Database>> = std::sync::OnceLock::new();
    let db = DB.get_or_init(|| std::sync::Arc::new(export_fonts()));
    if fallback::needed(svg) {
        return fallback::options(db);
    }
    resvg::usvg::Options { fontdb: db.clone(), ..Default::default() }
}

/// Das SVG, gelesen mit den Schriften des Exports.
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn svg_tree(svg: &str) -> Result<resvg::usvg::Tree, String> {
    let svg = fallback::one_by_one(svg);
    resvg::usvg::Tree::from_str(&svg, &svg_options_for(&svg)).map_err(|e| e.to_string())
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

/// Liest ein eben selbst erzeugtes PNG. Ohne die Grenze von 512 MB, die für fremde Bilder gilt: Sonst
/// ginge ein großes Blatt als PNG, aber nicht als JPG oder TIFF.
#[cfg(not(target_arch = "wasm32"))]
fn own_png(png: &[u8]) -> Result<image::DynamicImage, String> {
    let mut r = image::ImageReader::with_format(std::io::Cursor::new(png), image::ImageFormat::Png);
    r.no_limits();
    r.decode().map_err(|e| e.to_string())
}

/// PNG (doppelte Auflösung) als PostScript bzw. Encapsulated PostScript mit eingebettetem Bild.
#[cfg(not(target_arch = "wasm32"))]
pub fn postscript(png: &[u8], eps: bool) -> Result<Vec<u8>, String> {
    let img = own_png(png)?.to_rgba8();
    let (w, h) = img.dimensions();
    // 2 Pixel je Punkt wie beim PNG-Export
    let (pw, ph) = ((w as f32 / 2.0).ceil() as u32, (h as f32 / 2.0).ceil() as u32);
    let mut s = String::with_capacity(w as usize * h as usize * 6 + 2000);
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
    let img = own_png(png)?;
    let fmt = match kind {
        "jpg" => image::ImageFormat::Jpeg,
        "bmp" => image::ImageFormat::Bmp,
        "tiff" => image::ImageFormat::Tiff,
        "gif" => image::ImageFormat::Gif,
        _ => image::ImageFormat::WebP,
    };
    let img = if kind == "jpg" || kind == "gif" {
        // JPEG kennt keine Transparenz: durchsichtige Stellen (Hintergrund „Keine Farbe“) auf Weiß legen
        // (ohne zweite Kopie, große Seiten brauchen sonst fast ein Gigabyte)
        let rgba = img.into_rgba8();
        let on_white = |x, y| {
            let [r, g, b, a] = rgba.get_pixel(x, y).0;
            image::Rgb([r, g, b].map(|v| ((v as u16 * a as u16 + 255 * (255 - a as u16)) / 255) as u8))
        };
        image::DynamicImage::ImageRgb8(image::RgbImage::from_fn(rgba.width(), rgba.height(), on_white))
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
    let tree = svg_tree(svg)?;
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
        let mut app = Mindfrei::with_settings(&ctx, Settings::default());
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

/// Stelle der Matrix, mit der `svg2pdf` die Zeichnung `id` auf 1 × 1 verkleinert. Chrome und Edge
/// lassen in so kleinen Zeichnungen schmale Buchstaben aus: Suchen und Kopieren fänden kaum etwas.
#[cfg(not(target_arch = "wasm32"))]
fn unit_matrix(chunk: &[u8], id: pdf_writer::Ref) -> Option<std::ops::Range<usize>> {
    let find = |from: usize, what: &[u8]| chunk[from..].windows(what.len()).position(|w| w == what).map(|p| from + p);
    let head = format!("{} 0 obj\n<<", id.get());
    let object = if chunk.starts_with(head.as_bytes()) { 0 } else { find(0, format!("\n{head}").as_bytes())? };
    let start = find(object, b"/Matrix [")? + b"/Matrix [".len();
    // sie muss noch zu diesem Objekt gehören
    if find(object, b"stream\n")? < start {
        return None;
    }
    Some(start..find(start, b"]")?)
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
    // jede Zeichnung und die Stelle ihrer Matrix, die gleich durch die volle Größe ersetzt wird
    let mut chunks = Vec::new();
    const FULL: &[u8] = b"1 0 0 1 0 0";
    let mut names: Vec<(String, Ref)> = Vec::new();
    for (k, (svg, sheets)) in parts.iter().enumerate() {
        let tree = svg_tree(svg)?;
        let size = tree.size();
        let (chunk, svg_ref) = with_any_font(|o| svg2pdf::to_chunk(&tree, o))?;
        let mut map = std::collections::HashMap::new();
        let chunk = chunk.renumber(|old| *map.entry(old).or_insert_with(|| alloc.bump()));
        let svg_id = *map.get(&svg_ref).ok_or("SVG fehlt im PDF")?;
        let name = format!("S{}", k + 1);
        names.push((name.clone(), svg_id));
        let matrix = unit_matrix(chunk.as_bytes(), svg_id).filter(|m| m.len() >= FULL.len());
        let unit = if matrix.is_some() { (size.width(), size.height()) } else { (1.0, 1.0) };
        chunks.push((chunk, matrix));
        if sheets.count() <= 1 {
            let (w, h) = (size.width(), size.height());
            pages.push((alloc.bump(), alloc.bump(), name, [w / unit.0, 0.0, 0.0, h / unit.1, 0.0, 0.0], (w, h)));
            continue;
        }
        let (pw, ph) = sheets.page;
        let (w, h) = (sheets.cols as f32 * pw, sheets.rows as f32 * ph);
        for r in 0..sheets.rows {
            for c in 0..sheets.cols {
                // PDF zählt von unten: Zeile 0 ist die oberste
                let dy = -((sheets.rows - 1 - r) as f32) * ph;
                pages.push((alloc.bump(), alloc.bump(), name.clone(), [w / unit.0, 0.0, 0.0, h / unit.1, -(c as f32) * pw, dy], (pw, ph)));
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
    let mut at = Vec::new();
    for (chunk, matrix) in &chunks {
        at.extend(matrix.as_ref().map(|m| pdf.len() + m.start..pdf.len() + m.end));
        pdf.extend(chunk);
    }
    let mut out = pdf.finish();
    // gleich lang, damit das Verzeichnis der Objekte stimmt
    for m in at {
        let full = FULL.iter().copied().chain(std::iter::repeat(b' '));
        out[m].iter_mut().zip(full).for_each(|(to, b)| *to = b);
    }
    Ok(out)
}

/// Gibt dem PDF Gliederung, Sprache und einen Titel, den Anzeigeprogramme statt des Dateinamens im Fenster zeigen. Gelingt das
/// nicht, bleibt das PDF, wie es ist.
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn titled_pdf(pdf: Vec<u8>, title: &str, doc_props: &mindfrei_core::props::DocProps, tags: &[pdf_tags::Tag], lang: &str) -> Vec<u8> {
    use lopdf::{dictionary, text_string, Document, Object};
    let with_title = || -> lopdf::Result<Vec<u8>> {
        let mut doc = Document::load_mem(&pdf)?;
        let mut about = dictionary! { "Title" => text_string(title), "Creator" => text_string("Mindfrei") };
        for (key, v) in [("Author", &doc_props.author), ("Subject", &doc_props.subject), ("Keywords", &doc_props.keywords)] {
            if !v.is_empty() {
                about.set(key, text_string(v));
            }
        }
        let info = doc.add_object(about);
        doc.trailer.set("Info", info);
        doc.catalog_mut()?.set("ViewerPreferences", dictionary! { "DisplayDocTitle" => Object::Boolean(true) });
        pdf_tags::apply(&mut doc, tags, lang)?;
        let mut out = Vec::with_capacity(pdf.len() + 512);
        doc.save_to(&mut out)?;
        Ok(out)
    };
    with_title().unwrap_or(pdf)
}

pub fn render_pdf(svg: &str) -> Result<Vec<u8>, String> {
    let tree = svg_tree(svg)?;
    with_any_font(|o| svg2pdf::to_pdf(&tree, o, svg2pdf::PageOptions::default()))
}

/// Schriften des Systems, deren Zeichen Bilder sind, lassen sich nicht ins PDF einbetten. Dann
/// kommt die Schrift als Umriss hinein, sonst gäbe es gar kein PDF.
fn with_any_font<T>(make: impl Fn(svg2pdf::ConversionOptions) -> Result<T, svg2pdf::ConversionError>) -> Result<T, String> {
    use svg2pdf::ConversionError::{InvalidFont, SubsetError};
    let made = match make(svg2pdf::ConversionOptions::default()) {
        Err(SubsetError(_) | InvalidFont(_)) => make(svg2pdf::ConversionOptions { embed_text: false, ..Default::default() }),
        other => other,
    };
    made.map_err(|e| format!("{e:?}"))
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
    still::new_fonts();
    ctx.set_fonts(fonts);
}
