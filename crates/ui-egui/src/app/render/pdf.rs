//! PDF aus den Zeichnungen: eine Seite je Blatt, dazu Titel, Gliederung und Sprache.

use super::*;

/// PDF mit einer Seite je Blatt: das SVG über alle Blätter wird einmal eingebettet und auf jeder
/// Seite passend verschoben gezeigt.
#[cfg(test)]
pub(in crate::app) fn render_pdf_pages(svg: &str, sheets: &crate::page::Sheets) -> Result<Vec<u8>, String> {
    render_pdf_multi(&[(svg.to_string(), *sheets)])
}

/// Stelle der Matrix, mit der `svg2pdf` die Zeichnung `id` auf 1 × 1 verkleinert. Chrome und Edge
/// lassen in so kleinen Zeichnungen schmale Buchstaben aus: Suchen und Kopieren fänden kaum etwas.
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
pub(in crate::app) fn render_pdf_multi(parts: &[(String, crate::page::Sheets)]) -> Result<Vec<u8>, String> {
    use pdf_writer::{Content, Finish, Name, Pdf, Rect as PRect, Ref};
    if parts.is_empty() {
        return Err("nichts zu exportieren".into());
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
pub(in crate::app) fn titled_pdf(pdf: Vec<u8>, title: &str, doc_props: &mindfrei_core::props::DocProps, tags: &[pdf_tags::Tag], lang: &str) -> Vec<u8> {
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
