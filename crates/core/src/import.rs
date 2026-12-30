//! Import aus OPML, Markdown/Text und XMind.

use crate::engine::{graft, parse_outline};
use crate::model::{Map, NodeId};
use quick_xml::events::Event;
use quick_xml::Reader;

mod details;
mod markdown;
pub(crate) mod marks;
mod opml;
mod xmind;
mod xmind_task;
mod xml;
mod emmx;
mod emmx_xml;
mod other_apps;
mod topic_look;
pub(crate) use topic_look::{MANAGER_SIZES, XMIND_SIZES};
pub use markdown::*;
pub use opml::*;
pub use xmind::*;
pub use xml::*;
pub use emmx::*;
use emmx_xml::*;
pub use other_apps::*;

/// Liest eine Datei anhand ihrer Endung in eine Map.
/// Alle lesbaren Endungen (für Dateidialoge und Startargumente).
pub const IMPORT_EXT: &[&str] = &["mm", "emmx", "xmind", "mmap", "itmz", "smmx", "mindnode", "mup", "opml", "md", "markdown", "txt", "km", "json", "html", "htm", "docx", "pdf"];

pub fn import_file(path: &std::path::Path) -> Result<Map, String> {
    // sehr tief verschachtelte Dateien: Einlesen (auch JSON-Bäume und ihr Abbau) auf großem Stapel
    let m = crate::model::deep_stack(|| import_file_inner(path))?;
    m.check_depth()?;
    Ok(m)
}

/// Liest eine Textdatei: UTF-8 oder UTF-16, sonst Windows-1252 von älteren Programmen.
fn read_text(path: &std::path::Path) -> Result<String, String> {
    crate::disk::read(path).map(|b| crate::disk::decode(&b)).map_err(|e| e.to_string())
}

fn import_file_inner(path: &std::path::Path) -> Result<Map, String> {
    let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    let name = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "Import".into());
    match ext.as_str() {
        "mm" => {
            if crate::disk::read(path).is_ok_and(|b| crate::crypt::is_encrypted(&b)) {
                return Err(crate::crypt::NEEDS_PASSWORD.into());
            }
            let t = read_text(path)?;
            crate::mm::parse(&t).map_err(|e| e.0)
        }
        "opml" => opml(&read_text(path)?),
        "md" | "markdown" => Ok(markdown(&read_text(path)?, &name)),
        "txt" => Ok(outline(&read_text(path)?, &name)),
        #[cfg(not(target_arch = "wasm32"))]
        "xmind" => xmind(&crate::disk::read(path).map_err(|e| e.to_string())?),
        #[cfg(not(target_arch = "wasm32"))]
        "emmx" | "emm" | "edmx" => emmx(&crate::disk::read(path).map_err(|e| e.to_string())?, &name),
        #[cfg(not(target_arch = "wasm32"))]
        "mmap" => mmap(&crate::disk::read(path).map_err(|e| e.to_string())?),
        #[cfg(not(target_arch = "wasm32"))]
        "itmz" => itmz(&crate::disk::read(path).map_err(|e| e.to_string())?),
        #[cfg(not(target_arch = "wasm32"))]
        "smmx" => smmx(&crate::disk::read(path).map_err(|e| e.to_string())?),
        "mup" | "mindmup" => mup(&read_text(path)?),
        "mindnode" => mindnode(path),
        "json" | "km" => {
            let t = read_text(path)?;
            let v = json_value(&t)?;
            // eigenes JSON, .km (root.data) oder MindMup
            if v["format"].as_str() == Some("mindfrei-json") {
                crate::more::from_json_tree(&v)
            } else if v["root"]["data"].is_object() {
                crate::more::from_km(&v)
            } else {
                mup(&t)
            }
        }
        "html" | "htm" => Ok(crate::more::from_html(&read_text(path)?, &name)),
        #[cfg(not(target_arch = "wasm32"))]
        "docx" => crate::more::from_docx(&crate::disk::read(path).map_err(|e| e.to_string())?, &name),
        #[cfg(not(target_arch = "wasm32"))]
        "pdf" => crate::formats::pdf_bookmarks(&crate::disk::read(path).map_err(|e| e.to_string())?, &name),
        #[cfg(not(target_arch = "wasm32"))]
        "" if path.is_dir() => crate::more::folder(path, 2000),
        other => Err(format!(
            "Dateityp „.{other}“ wird nicht unterstützt (mm, emmx, xmind, mmap, itmz, smmx, mindnode, mup, km, json, opml, md, txt, html, docx, pdf)"
        )),
    }
}

/// JSON ohne die Tiefengrenze von serde_json (läuft innerhalb von [`import_file`] auf großem Stapel).
fn json_value(s: &str) -> Result<serde_json::Value, String> {
    use serde::Deserialize;
    let mut de = serde_json::Deserializer::from_str(s);
    de.disable_recursion_limit();
    let v = serde_json::Value::deserialize(&mut de).map_err(|e| e.to_string())?;
    de.end().map_err(|e| e.to_string())?;
    Ok(v)
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod archive_tests;
#[cfg(test)]
mod look_tests;
#[cfg(test)]
mod own_formats_tests;
