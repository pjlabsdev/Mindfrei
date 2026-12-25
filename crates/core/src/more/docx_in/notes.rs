//! Kommentare aus einem Word-Dokument.

use super::*;

/// Kommentare des Dokuments. Antworten und „aufgelöst“ stehen in einem eigenen Teil und hängen dort am
/// letzten Absatz des Kommentars.
pub(super) fn read(z: &mut Zip) -> HashMap<String, String> {
    let mut threads: HashMap<String, (bool, bool)> = HashMap::new();
    for e in xml_part(z, "word/commentsExtended.xml").iter().flat_map(|r| &r.children).flat_map(|r| &r.children) {
        if let Some(id) = e.attr("paraId") {
            threads.insert(id.to_string(), (e.attr("paraIdParent").is_some(), matches!(e.attr("done"), Some("1" | "true"))));
        }
    }
    let empty = Doc { styles: HashMap::new(), rels: HashMap::new(), notes: HashMap::new() };
    let mut out = HashMap::new();
    for c in xml_part(z, "word/comments.xml").iter().flat_map(|r| &r.children).flat_map(|r| &r.children).filter(|c| c.local() == "comment") {
        let mut text = String::new();
        empty.inline(c, &mut text, &mut Found::default());
        let last = c.children.iter().rev().find(|p| p.local() == "p").and_then(|p| p.attr("paraId"));
        let (reply, resolved) = last.and_then(|id| threads.get(id)).copied().unwrap_or_default();
        let note = crate::comments::Comment {
            author: c.attr("author").unwrap_or("").to_string(),
            date: c.attr("date").and_then(|d| d.get(..10)).unwrap_or("").to_string(),
            text: text.trim().to_string(),
            reply,
            resolved: resolved && !reply,
        };
        if let Some(id) = c.attr("id").filter(|_| !note.text.is_empty()) {
            out.insert(id.to_string(), note.encode());
        }
    }
    out
}
