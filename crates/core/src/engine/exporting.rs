//! Export einer Sitzung in Dateien: Inhalte erzeugen, Zielnamen planen, schreiben.
//! `file.export`, `file.exportBranch` und `file.exportBatch` gehen alle hierüber.

use super::*;
use crate::export::Overwrite;
use std::collections::HashSet;
use std::path::Path;

/// Textformate, deren Inhalt ohne `path` als Text zurückkommen kann.
pub(crate) fn is_text(fmt: &str) -> bool {
    matches!(fmt, "md" | "markdown" | "opml" | "mm" | "txt" | "outline" | "html" | "svg" | "json" | "km" | "ics" | "csv" | "enex" | "eps" | "ps")
}

/// Inhalte der Exportdateien: PDF und Dokumente eine, Bilder und SVG bei mehreren Seiten eine je Seite.
pub fn export_parts(s: &Session, fmt: &str, sel: &export::Selection) -> Result<Vec<Vec<u8>>> {
    if export::RENDERED.contains(&fmt) {
        let r = renderer().ok_or("Bilder, SVG und PDF zeichnet nur die App bzw. mindfrei-cli")?;
        r(s, fmt, sel)
    } else if let Some(book) = export::workbook(&s.map, fmt, sel) {
        Ok(vec![book?])
    } else if export::DOCUMENTS.contains(&fmt) {
        // PowerPoint zeigt ein Bild der gewählten Ansicht, wenn ein Zeichenkern da ist
        let pngs = if fmt == "pptx" { renderer().and_then(|r| r(s, "png", &sel.one_per_page()).ok()) } else { None };
        let (map, scope) = sel.for_document(fmt).apply(&s.map, true)?;
        Ok(vec![export::document(&map, fmt, scope, pngs.as_deref())?])
    } else {
        Err(format!("unbekanntes Format „{fmt}“ (md, opml, html, mm, txt, docx, xlsx, pptx, xmind, mmap, json, km, ics, csv, enex, png, jpg, bmp, tiff, webp, gif, svg, pdf, eps, ps)"))
    }
}

/// Fertige Inhalte unter `path` ablegen (bei mehreren Teilen `-1`, `-2` …). Die eigene Datei der
/// Sitzung und `sources` werden nie beschrieben; `reserved` sind Namen, die ein Stapel schon
/// vergeben hat. Gibt die tatsächlich geschriebenen Dateien zurück.
pub fn write_parts(s: &Session, parts: &[Vec<u8>], path: &Path, mode: Overwrite, sources: &[PathBuf], reserved: &HashSet<PathBuf>) -> Result<Vec<PathBuf>> {
    let mut protect: Vec<PathBuf> = sources.to_vec();
    protect.extend(s.path.iter().cloned());
    let targets = export::plan(path, parts.len(), &protect, mode, reserved)?;
    export::write(&targets, parts, mode)?;
    Ok(targets)
}

/// Normiertes Format: Kleinbuchstaben, `jpeg` → `jpg`.
pub(crate) fn norm_format(fmt: &str) -> String {
    let f = fmt.to_ascii_lowercase();
    match f.as_str() {
        "jpeg" => "jpg".into(),
        "tif" => "tiff".into(),
        "htm" => "html".into(),
        "markdown" => "md".into(),
        _ => f,
    }
}
