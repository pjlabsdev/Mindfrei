//! Ausgabe als Word-Dokument.

use super::*;

/// Word mit mehreren Seiten: jede Seite beginnt auf einer neuen Druckseite mit ihrem Titel.
pub fn docx_pages(maps: &[&Map]) -> R<Vec<u8>> {
    let mut body = String::new();
    let para = |style: &str, text: &str| format!("<w:p><w:pPr><w:pStyle w:val=\"{style}\"/></w:pPr><w:r><w:t xml:space=\"preserve\">{}</w:t></w:r></w:p>", x(text));
    // Notiz, Link, Kommentare, Anhänge und Bild unter dem Punkt
    fn below(n: &crate::model::Node, body: &mut String, para: &dyn Fn(&str, &str) -> String, pics: &mut Vec<Picture>) {
        for l in n.note.lines().filter(|l| !l.trim().is_empty()) {
            body.push_str(&para("Normal", l));
        }
        if let Some(l) = &n.link {
            body.push_str(&para("Normal", l));
        }
        let tags = n.tags();
        let tags = (!tags.is_empty()).then(|| (crate::model::TAGS.to_string(), tags.join(", ")));
        for (k, v) in tags.into_iter().chain(crate::export::rest(n, false)) {
            for l in format!("{k}: {v}").lines() {
                body.push_str(&para("Normal", l));
            }
        }
        if let Some(p) = Picture::of(n) {
            pics.push(p);
            body.push_str(&pics[pics.len() - 1].xml(pics.len()));
        }
    }
    let mut pics = Vec::new();
    fn walk(map: &Map, id: NodeId, d: usize, body: &mut String, para: &dyn Fn(&str, &str) -> String, pics: &mut Vec<Picture>) {
        for &c in &map.nodes[id].children {
            let n = &map.nodes[c];
            let mut text = one_line(&n.text);
            let task: Vec<String> = TASK_KEYS.iter().filter_map(|k| n.attr(k).map(|v| format!("{k}: {}", crate::export::readable(k, v)))).collect();
            if !task.is_empty() {
                text.push_str(&format!("  ({})", task.join(", ")));
            }
            match d {
                0..=2 => body.push_str(&para(["Heading1", "Heading2", "Heading3"][d], &text)),
                // Word kennt neun Ebenen je Liste
                _ => body.push_str(&format!("<w:p><w:pPr><w:pStyle w:val=\"ListBullet\"/><w:numPr><w:ilvl w:val=\"{}\"/><w:numId w:val=\"1\"/></w:numPr></w:pPr><w:r><w:t xml:space=\"preserve\">{}</w:t></w:r></w:p>", (d - 3).min(8), x(&text))),
            }
            below(n, body, para, pics);
            if let Some(f) = &n.formula {
                body.push_str(&para("Normal", &crate::formula::to_text(f)));
            }
            if let Some(t) = crate::table::Table::of(n) {
                body.push_str(&t.docx());
                body.push_str(&para("Normal", ""));
            }
            crate::model::deep(|| walk(map, c, d + 1, body, para, pics));
        }
    }
    for (i, map) in maps.iter().enumerate() {
        if i > 0 {
            body.push_str("<w:p><w:r><w:br w:type=\"page\"/></w:r></w:p>");
        }
        body.push_str(&para("Title", &one_line(&map.nodes[map.root].text)));
        below(&map.nodes[map.root], &mut body, &para, &mut pics);
        walk(map, map.root, 0, &mut body, &para, &mut pics);
    }
    let doc = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>{body}<w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1417" w:right="1417" w:bottom="1134" w:left="1417" w:header="708" w:footer="708" w:gutter="0"/></w:sectPr></w:body></w:document>"#
    );
    let style = |id: &str, name: &str, size: u32, bold: bool, color: &str| {
        format!(
            r#"<w:style w:type="paragraph" w:styleId="{id}"><w:name w:val="{name}"/><w:basedOn w:val="Normal"/><w:pPr><w:spacing w:before="{}" w:after="80"/></w:pPr><w:rPr>{}<w:color w:val="{color}"/><w:sz w:val="{size}"/></w:rPr></w:style>"#,
            if size > 24 { 240 } else { 60 },
            if bold { "<w:b/>" } else { "" }
        )
    };
    let styles = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii="Calibri" w:hAnsi="Calibri" w:cs="Calibri"/><w:sz w:val="22"/><w:lang w:val="de-AT"/></w:rPr></w:rPrDefault></w:docDefaults><w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/><w:pPr><w:spacing w:after="60"/></w:pPr></w:style>{}{}{}{}{}</w:styles>"#,
        style("Title", "Title", 48, true, "00838A"),
        style("Heading1", "heading 1", 32, true, "1F2A44"),
        style("Heading2", "heading 2", 26, true, "1F2A44"),
        style("Heading3", "heading 3", 23, true, "404040"),
        style("ListBullet", "List Bullet", 22, false, "242424"),
    );
    let mut z = Zip::new();
    z.add("[Content_Types].xml", br#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Default Extension="png" ContentType="image/png"/><Default Extension="jpeg" ContentType="image/jpeg"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/><Override PartName="/word/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml"/><Override PartName="/word/numbering.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.numbering+xml"/></Types>"#)?;
    z.add("_rels/.rels", br#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#)?;
    let mut rels = String::from(r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/numbering" Target="numbering.xml"/>"#);
    for (i, p) in pics.iter().enumerate() {
        let k = i + 1;
        rels.push_str(&format!("<Relationship Id=\"pic{k}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/image\" Target=\"media/image{k}.{}\"/>", p.ext));
        z.add(&format!("word/media/image{k}.{}", p.ext), &p.bytes)?;
    }
    rels.push_str("</Relationships>");
    z.add("word/_rels/document.xml.rels", rels.as_bytes())?;
    z.add("word/document.xml", doc.as_bytes())?;
    z.add("word/styles.xml", styles.as_bytes())?;
    z.add("word/numbering.xml", bullets().as_bytes())?;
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

    /// Absatz mit dem Bild, höchstens 450 × 340 pt groß.
    fn xml(&self, k: usize) -> String {
        let (w, h) = (f64::from(self.size.0.max(1)), f64::from(self.size.1.max(1)));
        let s = (450.0 / w).min(340.0 / h).min(0.75) * 12700.0;
        let (w, h) = ((w * s).max(1.0) as i64, (h * s).max(1.0) as i64);
        format!(
            r#"<w:p><w:r><w:drawing><wp:inline xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" distT="0" distB="0" distL="0" distR="0"><wp:extent cx="{w}" cy="{h}"/><wp:docPr id="{k}" name="Bild {k}" descr="{}"/><a:graphic xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/picture"><pic:pic xmlns:pic="http://schemas.openxmlformats.org/drawingml/2006/picture"><pic:nvPicPr><pic:cNvPr id="{k}" name="Bild {k}"/><pic:cNvPicPr/></pic:nvPicPr><pic:blipFill><a:blip xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" r:embed="pic{k}"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill><pic:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="{w}" cy="{h}"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr></pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing></w:r></w:p>"#,
            xa(&self.alt)
        )
    }
}
