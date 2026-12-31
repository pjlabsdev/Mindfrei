//! Weitere Dateiformate: Import von PDF-Lesezeichen, Export als Evernote-Notiz (.enex).

use crate::model::{Map, NodeId};

/// Gliederung als Evernote-Notiz (verschachtelte Liste mit Notizen).
pub fn to_enex(map: &Map) -> String {
    to_enex_pages(&[map])
}

fn lines(s: &str) -> String {
    s.split('\n').map(crate::mm::escape).collect::<Vec<_>>().join("<br/>")
}

/// Alles, was am Punkt hängt: Notiz, Link, Formel, Tabelle, Aufgabe, Kommentare …
fn details((maps, page): (&[&Map], usize), id: NodeId, to: &crate::office::Leaving, out: &mut String) {
    let map = maps[page];
    let n = &map.nodes[id];
    if !n.note.is_empty() {
        out.push_str(&format!("<br/><i>{}</i>", lines(&n.note)));
    }
    if let Some(l) = n.link.as_deref().and_then(crate::export::href) {
        match l.strip_prefix('#') {
            // Notizen kennen keine Sprungziele: Der Name des Punkts sagt, was gemeint ist
            Some(uid) => {
                if let Some((p, t)) = crate::links::topic_on(maps, page, uid) {
                    out.push_str(&format!("<br/>→ {}", lines(&maps[p].nodes[t].text)));
                }
            }
            None => {
                let l = crate::mm::escape(&l);
                out.push_str(&format!("<br/><a href=\"{l}\">{l}</a>"));
            }
        }
    }
    if let Some(f) = &n.formula {
        out.push_str(&format!("<br/>{}", lines(&crate::formula::to_text(f))));
    }
    for (k, v) in crate::export::below(n, true) {
        out.push_str(&format!("<br/>{}: {}", crate::mm::escape(&crate::export::named(k)), lines(&v)));
    }
    for (_, t) in to.get(&id).into_iter().flatten() {
        out.push_str(&format!("<br/>{}: {}", crate::mm::escape(&crate::office::word("Beziehung")), lines(t)));
    }
    if let Some(t) = &n.table {
        let cell = |c: &String| format!("<td>{}</td>", lines(c));
        let rows: String = t.iter().map(|r| format!("<tr>{}</tr>", r.iter().map(cell).collect::<String>())).collect();
        out.push_str(&format!("<table>{rows}</table>"));
    }
}

/// Mehrere Seiten: je Seite eine Notiz in derselben Exportdatei.
pub fn to_enex_pages(maps: &[&Map]) -> String {
    fn list((maps, page): (&[&Map], usize), id: NodeId, to: &crate::office::Leaving, out: &mut String) {
        let map = maps[page];
        let kids = &map.nodes[id].children;
        if kids.is_empty() {
            return;
        }
        out.push_str("<ul>");
        for &c in kids {
            out.push_str("<li>");
            out.push_str(&lines(&map.nodes[c].text));
            details((maps, page), c, to, out);
            crate::model::deep(|| list((maps, page), c, to, out));
            out.push_str("</li>");
        }
        out.push_str("</ul>");
    }
    let mut notes = String::new();
    for (page, map) in maps.iter().enumerate() {
        let title = &map.nodes[map.root].text;
        let mut body = String::new();
        let to = crate::office::leaving(map);
        details((maps, page), map.root, &to, &mut body);
        list((maps, page), map.root, &to, &mut body);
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
    fn enex_keeps_what_hangs_on_a_topic() {
        let mut m = Map::new("Plan");
        let a = m.add_child(m.root, "Kauf");
        let n = &mut m.nodes[a];
        n.note = "eins\nzwei".into();
        n.link = Some("beispiel.de".into());
        n.callout = Some("Achtung".into());
        n.table = Some(vec![vec!["Lkw".into(), "2 & 3".into()]]);
        n.attributes.push((crate::model::COMMENT.into(), "Stimmt das?".into()));
        let e = to_enex(&m);
        for part in ["eins<br/>zwei", "beispiel.de</a>", "Achtung", "<td>2 &amp; 3</td>", "Stimmt das?"] {
            assert!(e.contains(part), "{part}: {e}");
        }
    }

    #[test]
    fn pdf_without_outline_is_an_error() {
        assert!(pdf_bookmarks(b"kein pdf", "x").is_err());
    }
}
