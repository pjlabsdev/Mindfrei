//! Export in Office- und Mindmap-Formate: Word (.docx), Excel (.xlsx), PowerPoint (.pptx),
//! XMind (.xmind) und MindManager (.mmap). Alles von Hand als Office-Open-XML/ZIP geschrieben.

#![cfg(not(target_arch = "wasm32"))]

use crate::mm::escape;
use crate::model::{Map, NodeId, TASK_END, TASK_KEYS, TASK_OWNER, TASK_PROGRESS, TASK_START};
use std::io::Write;
use zip::write::SimpleFileOptions;

mod docx;
mod language;
pub(crate) mod letters;
mod maps;
mod pptx;
mod xlsx;
mod xmind_out;
pub use docx::*;
pub(crate) use language::{date, known, language, word};
pub use language::{set_language, set_words, Words, NAMES};
pub use pptx::*;
pub use xlsx::*;
pub use xlsx::web_link;
pub use xmind_out::*;

type R<T> = Result<T, String>;

/// Eintrag der Eigenschaften (siehe [`Zip::core`]) in `[Content_Types].xml` und `_rels/.rels`.
const CORE_TYPE: &str = r#"<Override PartName="/docProps/core.xml" ContentType="application/vnd.openxmlformats-package.core-properties+xml"/>"#;
const CORE_REL: &str = r#"<Relationship Id="rIdCore" Type="http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties" Target="docProps/core.xml"/>"#;

struct Zip {
    w: zip::ZipWriter<std::io::Cursor<Vec<u8>>>,
}

impl Zip {
    fn new() -> Self {
        Zip { w: zip::ZipWriter::new(std::io::Cursor::new(Vec::new())) }
    }
    fn add(&mut self, name: &str, data: &[u8]) -> R<()> {
        self.w.start_file(name, SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated)).map_err(|e| e.to_string())?;
        self.w.write_all(data).map_err(|e| e.to_string())
    }
    /// Eigenschaften des Dokuments, wie sie „Datei › Informationen“ in Office zeigt.
    fn core(&mut self, map: &Map) -> R<()> {
        let p = crate::props::DocProps::of(map);
        let fields: String = [("dc:subject", &p.subject), ("dc:creator", &p.author), ("cp:keywords", &p.keywords), ("dc:description", &p.comments), ("cp:category", &p.category)]
            .iter()
            .filter(|f| !f.1.is_empty())
            .map(|(tag, v)| format!("<{tag}>{}</{tag}>", x(v)))
            .collect();
        let xml = format!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<cp:coreProperties xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/core-properties" xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>{}</dc:title>{fields}</cp:coreProperties>"#,
            x(&crate::props::DocProps::title_of(map))
        );
        self.add("docProps/core.xml", xml.as_bytes())
    }
    fn finish(self) -> R<Vec<u8>> {
        Ok(self.w.finish().map_err(|e| e.to_string())?.into_inner())
    }
}

fn x(s: &str) -> String {
    // Steuerzeichen sind in OOXML ungültig; Zeilenumbrüche werden je Format eigens behandelt
    escape(&crate::model::clean_text(s)).replace("&#xa;", "\n").replace("&#x9;", "\t")
}

/// Für Attributwerte: Zeilenumbrüche bleiben als `&#xa;` erhalten (XML macht aus einem rohen Umbruch ein Leerzeichen).
fn xa(s: &str) -> String {
    escape(&crate::model::clean_text(s))
}

/// Beziehungen je Punkt: der andere Punkt, „→“ (geht aus) oder „←“ (kommt an) und dessen Name mit der Beschriftung.
type Relations = std::collections::HashMap<NodeId, Vec<(NodeId, char, String)>>;

fn relations(map: &Map) -> Relations {
    let mut of = Relations::new();
    for a in map.arrows.iter().filter(|a| map.nodes[a.from].alive && map.nodes[a.to].alive) {
        let label = a.label.trim();
        let more = if label.is_empty() { String::new() } else { format!(" ({})", one_line(label)) };
        for (at, other, sign) in [(a.from, a.to, '→'), (a.to, a.from, '←')] {
            of.entry(at).or_default().push((other, sign, format!("{}{more}", one_line(&map.nodes[other].text))));
        }
    }
    of
}

/// Beziehungen, die von einem Punkt ausgehen, als „→ Ziel (Beschriftung)“: für Dokumente ohne Linien.
pub(crate) type Leaving = std::collections::HashMap<NodeId, Vec<(NodeId, String)>>;

pub(crate) fn leaving(map: &Map) -> Leaving {
    let out = |l: Vec<(NodeId, char, String)>| l.into_iter().filter(|r| r.1 == '→').map(|(to, sign, t)| (to, format!("{sign} {t}"))).collect::<Vec<_>>();
    relations(map).into_iter().map(|(id, l)| (id, out(l))).filter(|r| !r.1.is_empty()).collect()
}

fn one_line(s: &str) -> String {
    s.replace('\n', " ")
}

// ---------- Word ----------

/// Word: zentrales Thema als Titel, Hauptäste als Überschrift 1, darunter Überschriften bzw. Listen.
pub fn docx(map: &Map) -> R<Vec<u8>> {
    docx_pages(&[map])
}

/// MindManager (.mmap): ZIP mit Document.xml im ap-Schema.
pub fn mmap(map: &Map) -> R<Vec<u8>> {
    fn oid(id: NodeId) -> String {
        // MindManager erwartet 22 Zeichen (Base64 einer GUID); eindeutig genügt
        format!("{:0>22}", format!("PJ{id}"))
    }
    fn topic(map: &Map, id: NodeId, out: &mut String) {
        let n = &map.nodes[id];
        out.push_str(&format!("<ap:Topic OId=\"{}\">{}", oid(id), maps::manager(map, id)));
        if let Some((fx, fy)) = n.free {
            out.push_str(&format!("<ap:Offset CX=\"{:.1}\" CY=\"{:.1}\"/>", fx / 2.835, fy / 2.835));
        }
        let start = n.attr(crate::model::TASK_START);
        let due = n.attr(crate::model::TASK_END);
        let pct = n.attr(crate::model::TASK_PROGRESS);
        if start.is_some() || due.is_some() || pct.is_some() {
            out.push_str("<ap:Task");
            if let Some(p) = pct {
                out.push_str(&format!(" TaskPercentage=\"{}\"", x(p)));
            }
            if let Some(d) = start {
                out.push_str(&format!(" StartDate=\"{}T00:00:00\"", x(d)));
            }
            if let Some(d) = due {
                out.push_str(&format!(" DeadlineDate=\"{}T00:00:00\"", x(d)));
            }
            out.push_str("/>");
        }
        if let Some(o) = n.attr(crate::model::TASK_OWNER) {
            out.push_str(&format!("<ap:Resources><ap:Resource Name=\"{}\"/></ap:Resources>", x(o)));
        }
        let icons: Vec<&str> = n.icons.iter().filter_map(|i| mm_icon(i)).collect();
        if !icons.is_empty() {
            out.push_str("<ap:IconsGroup><ap:Icons>");
            for i in icons {
                out.push_str(&format!("<ap:Icon xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" xsi:type=\"ap:StockIcon\" IconType=\"{i}\"/>"));
            }
            out.push_str("</ap:Icons></ap:IconsGroup>");
        }
        if let Some(l) = crate::links::outside(n) {
            out.push_str(&format!("<ap:Hyperlink Url=\"{}\"/>", x(l)));
        }
        let note = crate::carry::note(n, &crate::model::TASK_KEYS);
        if !note.is_empty() {
            out.push_str(&format!(
                "<ap:NotesGroup><ap:NotesXhtmlData PreviewPlainText=\"{}\"><xhtml:html xmlns:xhtml=\"http://www.w3.org/1999/xhtml\"><xhtml:p>{}</xhtml:p></xhtml:html></ap:NotesXhtmlData></ap:NotesGroup>",
                xa(&note),
                x(&note)
            ));
        }
        let (free, attached): (Vec<NodeId>, Vec<NodeId>) = n.children.iter().partition(|&&c| map.nodes[c].free.is_some());
        if !attached.is_empty() {
            out.push_str("<ap:SubTopics>");
            for c in attached {
                crate::model::deep(|| topic(map, c, out));
            }
            out.push_str("</ap:SubTopics>");
        }
        if !free.is_empty() {
            out.push_str("<ap:FloatingTopics>");
            for c in free {
                crate::model::deep(|| topic(map, c, out));
            }
            out.push_str("</ap:FloatingTopics>");
        }
        out.push_str("</ap:Topic>");
    }
    let mut t = String::new();
    topic(map, map.root, &mut t);
    let mut rel = String::new();
    for a in &map.arrows {
        if map.nodes.get(a.from).is_some_and(|n| n.alive) && map.nodes.get(a.to).is_some_and(|n| n.alive) {
            rel.push_str(&format!(
                "<ap:Relationship><ap:ConnectionGroup Index=\"0\"><ap:Connection><ap:ObjectReference OIdRef=\"{}\"/></ap:Connection></ap:ConnectionGroup><ap:ConnectionGroup Index=\"1\"><ap:Connection><ap:ObjectReference OIdRef=\"{}\"/></ap:Connection></ap:ConnectionGroup>{}</ap:Relationship>",
                oid(a.from),
                oid(a.to),
                if a.label.is_empty() { String::new() } else { format!("<ap:Text PlainText=\"{}\"/>", xa(&a.label)) }
            ));
        }
    }
    let rels = if rel.is_empty() { String::new() } else { format!("<ap:Relationships>{rel}</ap:Relationships>") };
    let doc = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="no"?>
<ap:Map xmlns:ap="http://schemas.mindjet.com/MindManager/Application/2003" xmlns:cor="http://schemas.mindjet.com/MindManager/Core/2003" Dirty="0000000000000000"><ap:OneTopic>{t}</ap:OneTopic>{rels}</ap:Map>"#
    );
    let mut z = Zip::new();
    z.add("Document.xml", doc.as_bytes())?;
    z.finish()
}

#[cfg(test)]
mod tests;
