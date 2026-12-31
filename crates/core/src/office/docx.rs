//! Ausgabe als Word-Dokument.

use super::*;
use super::letters::Letters;
use crate::links::LinkTarget;
use std::collections::HashSet;

mod comments;
mod math;

/// Schriftgrößen der Vorlagen in halben Punkt: Titel, Überschrift 1 bis 3, Liste
const SIZES: [u32; 5] = [48, 32, 26, 23, 22];

const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

/// Ohne die Angabe 15 öffnet Word das Dokument im Kompatibilitätsmodus.
const SETTINGS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:settings xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:defaultTabStop w:val="708"/><w:compat><w:compatSetting w:name="compatibilityMode" w:uri="http://schemas.microsoft.com/office/word" w:val="15"/></w:compat></w:settings>"#;

/// Sammelt den Text des Dokuments und alles, was daneben in eigenen Teilen der Datei steht.
struct Writer<'a> {
    map: &'a Map,
    /// Nummer der Seite: Kennungen von Punkten gelten nur je Seite
    page: usize,
    pages: &'a [&'a Map],
    /// Seite und Punkt, auf die ein Link oder eine Beziehung führt
    targets: HashSet<(usize, NodeId)>,
    body: String,
    /// Einzug der Absätze unter einem Punkt: unter Listenpunkten so weit wie deren Text
    under: usize,
    pics: Vec<Picture>,
    /// Adressen außerhalb des Dokuments
    links: Vec<String>,
    /// Zahl der Textmarken
    marks: usize,
    comments: Vec<(crate::comments::Comment, Option<usize>)>,
    /// Beziehungen je Punkt, von dem sie ausgehen
    relations: Relations,
}

/// Aufgabe hinter dem Text eines Punkts: „  (Start: 05.01.2026, Fortschritt: 40 %)“
fn task(n: &crate::model::Node) -> String {
    let all: Vec<String> = TASK_KEYS.iter().filter_map(|k| n.attr(k).map(|v| format!("{}: {}", word(k), crate::export::readable(k, v)))).collect();
    if all.is_empty() { String::new() } else { format!("  ({})", all.join(", ")) }
}

impl<'a> Writer<'a> {
    fn para(&mut self, style: &str, text: &str) {
        self.body.push_str(&format!("<w:p><w:pPr><w:pStyle w:val=\"{style}\"/>{}</w:pPr>{}</w:p>", self.indent(), run(text)));
    }

    fn indent(&self) -> String {
        if self.under == 0 { String::new() } else { format!("<w:ind w:left=\"{}\"/>", self.under) }
    }

    /// Absatz eines Punkts, mit Textmarke für Links dorthin und seinen Kommentaren am Rand. `half`: Größe
    /// der Vorlage in halben Punkt; `more` steht ohne das Format des Punkts dahinter.
    fn topic(&mut self, id: NodeId, (ppr, half): (&str, u32), more: &str) {
        let n = &self.map.nodes[id];
        let (from, to) = comments::anchors(&mut self.comments, self.map.threads(id));
        self.body.push_str(&format!("<w:p><w:pPr>{ppr}</w:pPr>"));
        if self.targets.contains(&(self.page, id)) {
            self.marks += 1;
            self.body.push_str(&format!("<w:bookmarkStart w:id=\"{0}\" w:name=\"{1}\"/><w:bookmarkEnd w:id=\"{0}\"/>", self.marks, mark(self.page, &n.uid)));
        }
        let more = if more.is_empty() { String::new() } else { run(more) };
        let text = format!("<w:r>{}<w:t xml:space=\"preserve\">{}</w:t></w:r>", Letters::of(n).word(half), x(&one_line(&n.text)));
        self.body.push_str(&format!("{from}{text}{more}{to}</w:p>"));
    }

    /// Der Link im Wortlaut, anklickbar; führt er zu einem anderen Punkt, steht dessen Text da.
    /// Eine Adresse, die Word nicht annähme, bleibt einfacher Text.
    fn link(&mut self, l: &str) {
        let (at, text) = match crate::links::resolve(l, None) {
            Some(LinkTarget::Topic(uid)) => match crate::links::topic_on(self.pages, self.page, &uid) {
                Some((page, id)) => (format!("w:anchor=\"{}\"", mark(page, &uid)), one_line(&self.pages[page].nodes[id].text)),
                // das Ziel gibt es nicht mehr oder es steht nicht in diesem Dokument
                None => return,
            },
            Some(LinkTarget::Url(u)) if web_link(&u).is_some() => {
                self.links.extend(web_link(&u));
                (format!("r:id=\"link{}\"", self.links.len()), l.to_string())
            }
            _ => return self.para("Normal", l),
        };
        let run = link_run(&text);
        self.body.push_str(&format!("<w:p><w:pPr><w:pStyle w:val=\"Normal\"/>{}</w:pPr><w:hyperlink {at}>{run}</w:hyperlink></w:p>", self.indent()));
    }

    /// Notiz, Link, Anhänge, Beziehungen, Bild, Formel und Tabelle unter dem Punkt.
    fn below(&mut self, id: NodeId) {
        let n = &self.map.nodes[id];
        for l in n.note.lines().filter(|l| !l.trim().is_empty()) {
            self.para("Normal", l);
        }
        if let Some(l) = &n.link {
            self.link(l);
        }
        let tags = n.tags();
        let tags = (!tags.is_empty()).then(|| (word(crate::model::TAGS), tags.join(", ")));
        // Kommentare stehen am Rand
        let rest = crate::export::below(n, false).into_iter().filter(|(k, _)| k != crate::model::COMMENT);
        for (k, v) in tags.into_iter().chain(rest.map(|(k, v)| (crate::export::named(k), v))) {
            for l in format!("{k}: {v}").lines() {
                self.para("Normal", l);
            }
        }
        self.relations(id);
        if let Some(p) = Picture::of(n) {
            self.pics.push(p);
            let xml = self.pics[self.pics.len() - 1].xml(self.pics.len(), self.under, &self.indent());
            self.body.push_str(&xml);
        }
        if let Some(f) = &n.formula {
            match math::paragraph(f) {
                Some(m) => self.body.push_str(&format!("<w:p><w:pPr><w:pStyle w:val=\"Normal\"/>{}</w:pPr>{m}</w:p>", self.indent())),
                None => self.para("Normal", &crate::formula::to_text(f)),
            }
        }
        if let Some(t) = crate::table::Table::of(n) {
            self.body.push_str(&t.docx(self.under));
            self.para("Normal", "");
        }
    }

    /// Beziehungen, die vom Punkt ausgehen; ein Klick springt zum anderen Punkt.
    fn relations(&mut self, id: NodeId) {
        for (other, sign, text) in self.relations.remove(&id).unwrap_or_default() {
            if sign != '→' {
                continue;
            }
            let uid = &self.map.nodes[other].uid;
            let text = format!("{sign} {text}");
            let to = if uid.is_empty() { run(&text) } else { format!("<w:hyperlink w:anchor=\"{}\">{}</w:hyperlink>", mark(self.page, uid), link_run(&text)) };
            self.body.push_str(&format!("<w:p><w:pPr><w:pStyle w:val=\"Normal\"/>{}</w:pPr>{}{to}</w:p>", self.indent(), run(&format!("{}: ", word("Beziehung")))));
        }
    }

    fn walk(&mut self, id: NodeId, d: usize) {
        let map = self.map;
        for &c in &map.nodes[id].children {
            let ppr = match d {
                0..=2 => format!("<w:pStyle w:val=\"Heading{}\"/>", d + 1),
                // Word kennt neun Ebenen je Liste
                _ => format!("<w:pStyle w:val=\"ListBullet\"/><w:numPr><w:ilvl w:val=\"{}\"/><w:numId w:val=\"1\"/></w:numPr>", (d - 3).min(8)),
            };
            self.topic(c, (&ppr, SIZES[(d + 1).min(4)]), &task(&map.nodes[c]));
            // Word kennt neun Ebenen je Liste; der Text steht je Ebene einen halben Zoll weiter rechts
            self.under = if d > 2 { ((d - 3).min(8) + 1) * 720 } else { 0 };
            self.below(c);
            crate::model::deep(|| self.walk(c, d + 1));
        }
    }
}

fn run(text: &str) -> String {
    format!("<w:r><w:t xml:space=\"preserve\">{}</w:t></w:r>", x(text))
}

/// Textstück, das wie ein Link aussieht.
fn link_run(text: &str) -> String {
    format!("<w:r><w:rPr><w:rStyle w:val=\"Hyperlink\"/></w:rPr><w:t xml:space=\"preserve\">{}</w:t></w:r>", x(text))
}

/// Name der Textmarke eines Punkts: höchstens 40 Buchstaben, Ziffern und Unterstriche, wie Word es verlangt.
fn mark(page: usize, uid: &str) -> String {
    let name: String = uid.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
    format!("p{}_{}", page + 1, &name[..name.len().min(30)])
}

/// Punkte aller Seiten, die eine Textmarke brauchen.
fn targets(maps: &[&Map]) -> HashSet<(usize, NodeId)> {
    let mut out = HashSet::new();
    for (i, map) in maps.iter().enumerate() {
        let links = map.nodes.iter().filter(|n| n.alive).filter_map(|n| n.link.as_deref()?.trim().strip_prefix('#'));
        out.extend(links.filter_map(|uid| crate::links::topic_on(maps, i, uid)));
        out.extend(map.arrows.iter().filter(|a| map.nodes.get(a.to).is_some_and(|n| !n.uid.is_empty())).map(|a| (i, a.to)));
    }
    out
}

/// Word mit mehreren Seiten: jede Seite beginnt auf einer neuen Druckseite mit ihrem Titel.
pub fn docx_pages(maps: &[&Map]) -> R<Vec<u8>> {
    let empty = Map::new("");
    let first = maps.first().copied().unwrap_or(&empty);
    let mut w = Writer { map: first, page: 0, pages: maps, targets: targets(maps), body: String::new(), under: 0, pics: Vec::new(), links: Vec::new(), marks: 0, comments: Vec::new(), relations: Relations::new() };
    for (i, &map) in maps.iter().enumerate() {
        if i > 0 {
            w.body.push_str("<w:p><w:r><w:br w:type=\"page\"/></w:r></w:p>");
        }
        (w.map, w.page) = (map, i);
        w.relations = relations(map);
        w.topic(map.root, ("<w:pStyle w:val=\"Title\"/>", SIZES[0]), &task(&map.nodes[map.root]));
        w.under = 0;
        w.below(map.root);
        w.walk(map.root, 0);
    }
    let Writer { body, pics, links, comments, .. } = w;
    let doc = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:r="{REL}" xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><w:body>{body}<w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1417" w:right="1417" w:bottom="1134" w:left="1417" w:header="708" w:footer="708" w:gutter="0"/></w:sectPr></w:body></w:document>"#
    );
    let style = |id: &str, name: &str, size: u32, bold: bool, color: &str| {
        // Überschriften stehen nie allein am Ende einer Seite und tragen ihre Ebene (Navigationsbereich, Inhaltsverzeichnis)
        let level = id.strip_prefix("Heading").and_then(|l| l.parse::<usize>().ok());
        let (keep, outline) = level.map_or_else(Default::default, |l| ("<w:keepNext/><w:keepLines/>", format!("<w:outlineLvl w:val=\"{}\"/>", l - 1)));
        let next = if size > 22 { "<w:next w:val=\"Normal\"/>" } else { "" };
        format!(
            r#"<w:style w:type="paragraph" w:styleId="{id}"><w:name w:val="{name}"/><w:basedOn w:val="Normal"/>{next}<w:qFormat/><w:pPr>{keep}<w:spacing w:before="{}" w:after="80"/>{outline}</w:pPr><w:rPr>{}<w:color w:val="{color}"/><w:sz w:val="{size}"/></w:rPr></w:style>"#,
            if size > 24 { 240 } else { 60 },
            if bold { "<w:b/>" } else { "" }
        )
    };
    let styles = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii="Calibri" w:hAnsi="Calibri" w:cs="Calibri"/><w:sz w:val="22"/><w:lang w:val="{lang}"/></w:rPr></w:rPrDefault></w:docDefaults><w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/><w:pPr><w:spacing w:after="60"/></w:pPr></w:style>{}{}{}{}{}<w:style w:type="character" w:styleId="Hyperlink"><w:name w:val="Hyperlink"/><w:rPr><w:color w:val="0563C1"/><w:u w:val="single"/></w:rPr></w:style></w:styles>"#,
        style("Title", "Title", SIZES[0], true, "00838A"),
        style("Heading1", "heading 1", SIZES[1], true, "1F2A44"),
        style("Heading2", "heading 2", SIZES[2], true, "1F2A44"),
        style("Heading3", "heading 3", SIZES[3], true, "404040"),
        style("ListBullet", "List Bullet", SIZES[4], false, "242424"),
        lang = language(),
    );
    let mut z = Zip::new();
    let (notes, notes_rel) = if comments.is_empty() { ("", "") } else { (comments::TYPES, comments::RELS) };
    z.add("[Content_Types].xml", format!(r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Default Extension="png" ContentType="image/png"/><Default Extension="jpeg" ContentType="image/jpeg"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/><Override PartName="/word/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml"/><Override PartName="/word/numbering.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.numbering+xml"/><Override PartName="/word/settings.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.settings+xml"/>{CORE_TYPE}{notes}</Types>"#).as_bytes())?;
    z.add("_rels/.rels", format!(r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/>{CORE_REL}</Relationships>"#).as_bytes())?;
    z.core(first)?;
    let mut rels = String::from(r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/numbering" Target="numbering.xml"/><Relationship Id="rId3" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/settings" Target="settings.xml"/>"#);
    for (i, p) in pics.iter().enumerate() {
        let k = i + 1;
        rels.push_str(&format!("<Relationship Id=\"pic{k}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/image\" Target=\"media/image{k}.{}\"/>", p.ext));
        z.add(&format!("word/media/image{k}.{}", p.ext), &p.bytes)?;
    }
    for (i, l) in links.iter().enumerate() {
        rels.push_str(&format!("<Relationship Id=\"link{}\" Type=\"{REL}/hyperlink\" Target=\"{}\" TargetMode=\"External\"/>", i + 1, xa(l)));
    }
    rels.push_str(notes_rel);
    rels.push_str("</Relationships>");
    if !comments.is_empty() {
        z.add("word/comments.xml", comments::xml(&comments).as_bytes())?;
        z.add("word/commentsExtended.xml", comments::threads_xml(&comments).as_bytes())?;
    }
    z.add("word/_rels/document.xml.rels", rels.as_bytes())?;
    z.add("word/document.xml", doc.as_bytes())?;
    z.add("word/styles.xml", styles.as_bytes())?;
    z.add("word/numbering.xml", bullets().as_bytes())?;
    z.add("word/settings.xml", SETTINGS.as_bytes())?;
    z.finish()
}

/// Aufzählung mit neun Ebenen, die Zeichen wechseln wie in Word (•, ◦, ▪).
fn bullets() -> String {
    let levels: String = (0..9)
        .map(|i| {
            format!(
                r#"<w:lvl w:ilvl="{i}"><w:start w:val="1"/><w:numFmt w:val="bullet"/><w:lvlText w:val="{}"/><w:lvlJc w:val="left"/><w:pPr><w:ind w:left="{}" w:hanging="360"/></w:pPr></w:lvl>"#,
                ["•", "◦", "▪"][i % 3],
                (i + 1) * 720
            )
        })
        .collect();
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:numbering xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:abstractNum w:abstractNumId="0"><w:multiLevelType w:val="hybridMultilevel"/>{levels}</w:abstractNum><w:num w:numId="1"><w:abstractNumId w:val="0"/></w:num></w:numbering>"#
    )
}

/// Eingebettetes Bild eines Punkts für Word, mit seiner Größe in Bildpunkten.
struct Picture {
    bytes: Vec<u8>,
    ext: &'static str,
    size: (u32, u32),
    alt: String,
}

impl Picture {
    fn of(n: &crate::model::Node) -> Option<Picture> {
        let uri = crate::imaging::rendered_uri(n).or_else(|| n.image.as_deref().map(String::from))?;
        let (bytes, mime) = crate::media::data_uri_bytes(&uri)?;
        let ext = match mime.as_str() {
            "image/png" => "png",
            "image/jpeg" => "jpeg",
            _ => return None,
        };
        let size = image::ImageReader::new(std::io::Cursor::new(&bytes)).with_guessed_format().ok()?.into_dimensions().ok()?;
        Some(Picture { bytes, ext, size, alt: crate::imaging::alt(n).to_string() })
    }

    /// Absatz mit dem Bild, höchstens 450 × 340 pt groß, samt dem Einzug `under` (Zwanzigstel Punkt).
    fn xml(&self, k: usize, under: usize, indent: &str) -> String {
        let (w, h) = (f64::from(self.size.0.max(1)), f64::from(self.size.1.max(1)));
        let s = ((450.0 - under as f64 / 20.0) / w).min(340.0 / h).min(0.75) * 12700.0;
        let (w, h) = ((w * s).max(1.0) as i64, (h * s).max(1.0) as i64);
        format!(
            r#"<w:p><w:pPr>{indent}</w:pPr><w:r><w:drawing><wp:inline xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" distT="0" distB="0" distL="0" distR="0"><wp:extent cx="{w}" cy="{h}"/><wp:docPr id="{k}" name="Bild {k}" descr="{}"/><a:graphic xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/picture"><pic:pic xmlns:pic="http://schemas.openxmlformats.org/drawingml/2006/picture"><pic:nvPicPr><pic:cNvPr id="{k}" name="Bild {k}"/><pic:cNvPicPr/></pic:nvPicPr><pic:blipFill><a:blip xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" r:embed="pic{k}"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill><pic:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="{w}" cy="{h}"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr></pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing></w:r></w:p>"#,
            xa(&self.alt)
        )
    }
}
