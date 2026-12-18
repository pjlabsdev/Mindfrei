//! Weitere Dateiformate: Import von PDF-Lesezeichen, Export als Evernote-Notiz (.enex).

use crate::model::{Map, NodeId};

/// Gliederung als Evernote-Notiz (verschachtelte Liste mit Notizen).
pub fn to_enex(map: &Map) -> String {
    to_enex_pages(&[map])
}

/// Mehrere Seiten: je Seite eine Notiz in derselben Exportdatei.
pub fn to_enex_pages(maps: &[&Map]) -> String {
    fn list(map: &Map, id: NodeId, out: &mut String) {
        let kids = &map.nodes[id].children;
        if kids.is_empty() {
            return;
        }
        out.push_str("<ul>");
        for &c in kids {
            out.push_str("<li>");
            out.push_str(&crate::mm::escape(&map.nodes[c].text));
            if !map.nodes[c].note.is_empty() {
                out.push_str(&format!("<br/><i>{}</i>", crate::mm::escape(&map.nodes[c].note)));
            }
            crate::model::deep(|| list(map, c, out));
            out.push_str("</li>");
        }
        out.push_str("</ul>");
    }
    let mut notes = String::new();
    for map in maps {
        let title = &map.nodes[map.root].text;
        let mut body = String::new();
        list(map, map.root, &mut body);
        let content = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?><!DOCTYPE en-note SYSTEM \"http://xml.evernote.com/pub/enml2.dtd\"><en-note><h1>{}</h1>{body}</en-note>",
            crate::mm::escape(title)
        );
        notes.push_str(&format!("<note><title>{}</title><content><![CDATA[{}]]></content></note>\n", crate::mm::escape(title), content.replace("]]>", "]]&gt;")));
    }
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE en-export SYSTEM \"http://xml.evernote.com/pub/evernote-export4.dtd\">\n<en-export application=\"Mindfrei\">\n{notes}</en-export>\n"
    )
}

// ---------- Kalender ----------


/// Lesezeichen (Inhaltsverzeichnis) einer PDF-Datei als Map, mit Seitenzahl.
#[cfg(not(target_arch = "wasm32"))]
pub fn pdf_bookmarks(bytes: &[u8], title: &str) -> Result<Map, String> {
    let doc = lopdf::Document::load_mem(bytes).map_err(|e| format!("PDF nicht lesbar: {e}"))?;
    let toc = doc.get_toc().map_err(|_| "Die PDF-Datei hat keine Lesezeichen".to_string())?;
    if toc.toc.is_empty() {
        return Err("Die PDF-Datei hat keine Lesezeichen".into());
    }
    let mut md = String::new();
    for e in &toc.toc {
        md.push_str(&format!("{}- {} (S. {})\n", "  ".repeat(e.level.saturating_sub(1)), e.title.trim(), e.page));
    }
    Ok(crate::import::markdown(&md, title))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enex_has_nested_list() {
        let mut m = Map::new("Plan");
        let a = m.add_child(m.root, "A & B");
        m.add_child(a, "A1");
        let e = to_enex(&m);
        assert!(e.contains("<en-export") && e.contains("A &amp; B") && e.contains("<ul><li>A1"));
    }

    #[test]
    fn pdf_without_outline_is_an_error() {
        assert!(pdf_bookmarks(b"kein pdf", "x").is_err());
    }
}
