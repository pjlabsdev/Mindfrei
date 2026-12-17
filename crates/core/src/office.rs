//! Export in Office- und Mindmap-Formate: Word (.docx), Excel (.xlsx), PowerPoint (.pptx),
//! XMind (.xmind) und MindManager (.mmap). Alles von Hand als Office-Open-XML/ZIP geschrieben.

#![cfg(not(target_arch = "wasm32"))]

use crate::mm::escape;
use crate::model::{Map, NodeId, TASK_END, TASK_KEYS, TASK_OWNER, TASK_PROGRESS, TASK_START};
use std::io::Write;
use zip::write::SimpleFileOptions;

type R<T> = Result<T, String>;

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

fn one_line(s: &str) -> String {
    s.replace('\n', " ")
}

// ---------- Word ----------

/// Word: zentrales Thema als Titel, Hauptäste als Überschrift 1, darunter Überschriften bzw. Listen.
pub fn docx(map: &Map) -> R<Vec<u8>> {
    docx_pages(&[map])
}

/// Word mit mehreren Seiten: jede Seite beginnt auf einer neuen Druckseite mit ihrem Titel.
pub fn docx_pages(maps: &[&Map]) -> R<Vec<u8>> {
    let mut body = String::new();
    let para = |style: &str, text: &str| format!("<w:p><w:pPr><w:pStyle w:val=\"{style}\"/></w:pPr><w:r><w:t xml:space=\"preserve\">{}</w:t></w:r></w:p>", x(text));
    fn walk(map: &Map, id: NodeId, d: usize, body: &mut String, para: &dyn Fn(&str, &str) -> String) {
        for &c in &map.nodes[id].children {
            let n = &map.nodes[c];
            let style = match d {
                0 => "Heading1".to_string(),
                1 => "Heading2".to_string(),
                2 => "Heading3".to_string(),
                _ => format!("ListBullet{}", if d > 3 { "2" } else { "" }),
            };
            let mut text = one_line(&n.text);
            let task: Vec<String> = TASK_KEYS.iter().filter_map(|k| n.attr(k).map(|v| format!("{k}: {v}"))).collect();
            if !task.is_empty() {
                text.push_str(&format!("  ({})", task.join(", ")));
            }
            body.push_str(&para(&style, &text));
            for l in n.note.lines().filter(|l| !l.trim().is_empty()) {
                body.push_str(&para("Normal", l));
            }
            if let Some(l) = &n.link {
                body.push_str(&para("Normal", l));
            }
            if let Some(f) = &n.formula {
                body.push_str(&para("Normal", &crate::formula::to_text(f)));
            }
            if let Some(t) = &n.table {
                // Word-Tabelle mit einfachem Rahmen
                body.push_str("<w:tbl><w:tblPr><w:tblBorders><w:top w:val=\"single\" w:sz=\"4\"/><w:left w:val=\"single\" w:sz=\"4\"/><w:bottom w:val=\"single\" w:sz=\"4\"/><w:right w:val=\"single\" w:sz=\"4\"/><w:insideH w:val=\"single\" w:sz=\"4\"/><w:insideV w:val=\"single\" w:sz=\"4\"/></w:tblBorders></w:tblPr>");
                for (i, row) in t.iter().enumerate() {
                    body.push_str("<w:tr>");
                    for cell in row {
                        let b = if i == 0 { "<w:rPr><w:b/></w:rPr>" } else { "" };
                        body.push_str(&format!("<w:tc><w:p><w:r>{b}<w:t xml:space=\"preserve\">{}</w:t></w:r></w:p></w:tc>", x(cell)));
                    }
                    body.push_str("</w:tr>");
                }
                body.push_str("</w:tbl>");
                body.push_str(&para("Normal", ""));
            }
            crate::model::deep(|| walk(map, c, d + 1, body, para));
        }
    }
    for (i, map) in maps.iter().enumerate() {
        if i > 0 {
            body.push_str("<w:p><w:r><w:br w:type=\"page\"/></w:r></w:p>");
        }
        body.push_str(&para("Title", &one_line(&map.nodes[map.root].text)));
        walk(map, map.root, 0, &mut body, &para);
    }
    let doc = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>{body}<w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1417" w:right="1417" w:bottom="1134" w:left="1417" w:header="708" w:footer="708" w:gutter="0"/></w:sectPr></w:body></w:document>"#
    );
    let style = |id: &str, name: &str, size: u32, bold: bool, color: &str, ind: u32| {
        format!(
            r#"<w:style w:type="paragraph" w:styleId="{id}"><w:name w:val="{name}"/><w:basedOn w:val="Normal"/><w:pPr><w:spacing w:before="{}" w:after="80"/>{}</w:pPr><w:rPr>{}<w:color w:val="{color}"/><w:sz w:val="{size}"/></w:rPr></w:style>"#,
            if size > 24 { 240 } else { 60 },
            if ind > 0 { format!("<w:ind w:left=\"{ind}\" w:hanging=\"240\"/>") } else { String::new() },
            if bold { "<w:b/>" } else { "" }
        )
    };
    let styles = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii="Calibri" w:hAnsi="Calibri" w:cs="Calibri"/><w:sz w:val="22"/><w:lang w:val="de-AT"/></w:rPr></w:rPrDefault></w:docDefaults><w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/><w:pPr><w:spacing w:after="60"/></w:pPr></w:style>{}{}{}{}{}{}</w:styles>"#,
        style("Title", "Title", 48, true, "00838A", 0),
        style("Heading1", "heading 1", 32, true, "1F2A44", 0),
        style("Heading2", "heading 2", 26, true, "1F2A44", 0),
        style("Heading3", "heading 3", 23, true, "404040", 0),
        style("ListBullet", "List Bullet", 22, false, "242424", 480),
        style("ListBullet2", "List Bullet 2", 22, false, "242424", 960),
    );
    let mut z = Zip::new();
    z.add("[Content_Types].xml", br#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/><Override PartName="/word/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml"/></Types>"#)?;
    z.add("_rels/.rels", br#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#)?;
    z.add("word/_rels/document.xml.rels", br#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/></Relationships>"#)?;
    z.add("word/document.xml", doc.as_bytes())?;
    z.add("word/styles.xml", styles.as_bytes())?;
    z.finish()
}

// ---------- Excel ----------

fn col_name(mut i: usize) -> String {
    let mut s = String::new();
    loop {
        s.insert(0, (b'A' + (i % 26) as u8) as char);
        if i < 26 {
            break;
        }
        i = i / 26 - 1;
    }
    s
}

/// Excel: eine Zeile je Punkt – Ebene, Nummer, Text eingerückt in Spalten, Notiz, Link, Aufgabe, Tags.
pub fn xlsx(map: &Map) -> R<Vec<u8>> {
    xlsx_pages(&[("Mindmap".to_string(), map)])
}

/// Gültiger, eindeutiger Name eines Excel-Arbeitsblatts (höchstens 31 Zeichen, ohne : \\ / ? * [ ]).
fn sheet_name(title: &str, used: &mut Vec<String>) -> String {
    let clean: String = title.chars().filter(|c| !matches!(c, ':' | '\\' | '/' | '?' | '*' | '[' | ']') && !c.is_control()).collect();
    let clean = clean.trim().trim_matches('\'').to_string();
    let base: String = if clean.is_empty() { "Seite".into() } else { clean.chars().take(31).collect() };
    let mut name = base.clone();
    let mut k = 2;
    while used.iter().any(|u| u.to_lowercase() == name.to_lowercase()) {
        let suffix = format!(" ({k})");
        name = format!("{}{suffix}", base.chars().take(31 - suffix.chars().count()).collect::<String>());
        k += 1;
    }
    used.push(name.clone());
    name
}

/// Excel mit einem Arbeitsblatt je Seite.
pub fn xlsx_pages(pages: &[(String, &Map)]) -> R<Vec<u8>> {
    let sheets: Vec<String> = pages.iter().map(|(_, m)| xlsx_sheet(m)).collect();
    let mut used = Vec::new();
    let names: Vec<String> = pages.iter().map(|(t, _)| sheet_name(t, &mut used)).collect();
    let mut ct = String::from(r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/><Override PartName="/xl/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml"/>"#);
    let mut wb = String::from(r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets>"#);
    let mut rels = String::from(r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/>"#);
    for (i, name) in names.iter().enumerate() {
        let n = i + 1;
        ct.push_str(&format!("<Override PartName=\"/xl/worksheets/sheet{n}.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml\"/>"));
        wb.push_str(&format!("<sheet name=\"{}\" sheetId=\"{n}\" r:id=\"rId{}\"/>", xa(name), n + 1));
        rels.push_str(&format!("<Relationship Id=\"rId{}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet\" Target=\"worksheets/sheet{n}.xml\"/>", n + 1));
    }
    ct.push_str("</Types>");
    wb.push_str("</sheets></workbook>");
    rels.push_str("</Relationships>");
    let mut z = Zip::new();
    z.add("[Content_Types].xml", ct.as_bytes())?;
    z.add("_rels/.rels", br#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/></Relationships>"#)?;
    z.add("xl/workbook.xml", wb.as_bytes())?;
    z.add("xl/_rels/workbook.xml.rels", rels.as_bytes())?;
    z.add("xl/styles.xml", XLSX_STYLES)?;
    for (i, sheet) in sheets.iter().enumerate() {
        z.add(&format!("xl/worksheets/sheet{}.xml", i + 1), sheet.as_bytes())?;
    }
    z.finish()
}

const XLSX_STYLES: &[u8] = br#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><fonts count="2"><font><sz val="11"/><name val="Calibri"/></font><font><b/><sz val="11"/><name val="Calibri"/></font></fonts><fills count="2"><fill><patternFill patternType="none"/></fill><fill><patternFill patternType="gray125"/></fill></fills><borders count="1"><border><left/><right/><top/><bottom/><diagonal/></border></borders><cellStyleXfs count="1"><xf numFmtId="0" fontId="0" fillId="0" borderId="0"/></cellStyleXfs><cellXfs count="2"><xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0"/><xf numFmtId="0" fontId="1" fillId="0" borderId="0" xfId="0" applyFont="1"/></cellXfs></styleSheet>"#;

/// Ein Arbeitsblatt: eine Zeile je Punkt.
fn xlsx_sheet(map: &Map) -> String {
    let ids = map.preorder();
    let maxd = ids.iter().map(|&i| map.depth(i)).max().unwrap_or(0);
    let mut header: Vec<String> = vec!["Ebene".into(), "Nr.".into()];
    for d in 0..=maxd {
        header.push(if d == 0 { "Zentrales Thema".into() } else { format!("Ebene {d}") });
    }
    for h in ["Notiz", "Link", TASK_START, TASK_END, TASK_OWNER, TASK_PROGRESS, "Tags"] {
        header.push(h.into());
    }
    let cell = |r: usize, c: usize, v: &str, bold: bool| {
        let s = if bold { " s=\"1\"" } else { "" };
        format!("<c r=\"{}{}\" t=\"inlineStr\"{s}><is><t xml:space=\"preserve\">{}</t></is></c>", col_name(c), r, x(v))
    };
    let num = |r: usize, c: usize, v: f64| format!("<c r=\"{}{}\"><v>{v}</v></c>", col_name(c), r);
    let mut rows = String::new();
    rows.push_str("<row r=\"1\">");
    for (c, h) in header.iter().enumerate() {
        rows.push_str(&cell(1, c, h, true));
    }
    rows.push_str("</row>");
    for (i, &id) in ids.iter().enumerate() {
        let r = i + 2;
        let n = &map.nodes[id];
        let d = map.depth(id);
        rows.push_str(&format!("<row r=\"{r}\">"));
        rows.push_str(&num(r, 0, d as f64));
        rows.push_str(&cell(r, 1, &map.number(id).unwrap_or_default(), false));
        rows.push_str(&cell(r, 2 + d, &one_line(&n.text), d <= 1));
        let base = 3 + maxd;
        let extras = [
            n.note.clone(),
            n.link.clone().unwrap_or_default(),
            n.attr(TASK_START).unwrap_or("").into(),
            n.attr(TASK_END).unwrap_or("").into(),
            n.attr(TASK_OWNER).unwrap_or("").into(),
            n.attr(TASK_PROGRESS).unwrap_or("").into(),
            n.tags().join(", "),
        ];
        let progress_col = extras.len() - 2;
        for (k, v) in extras.iter().enumerate() {
            if v.is_empty() {
                continue;
            }
            // Fortschritt als Zahl, damit Excel damit rechnen kann
            match (k == progress_col).then(|| v.trim_end_matches('%').trim().parse::<f64>().ok()).flatten().filter(|p| p.is_finite()) {
                Some(p) => rows.push_str(&num(r, base + k, p)),
                None => rows.push_str(&cell(r, base + k, v, false)),
            }
        }
        rows.push_str("</row>");
    }
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetViews><sheetView workbookViewId="0"><pane ySplit="1" topLeftCell="A2" activePane="bottomLeft" state="frozen"/></sheetView></sheetViews><cols><col min="1" max="2" width="8" customWidth="1"/><col min="3" max="{}" width="28" customWidth="1"/></cols><sheetData>{rows}</sheetData></worksheet>"#,
        header.len()
    )
}

// ---------- PowerPoint ----------

const EMU: i64 = 12700; // 1 pt

fn sp_text(id: u32, name: &str, x0: i64, y0: i64, w: i64, h: i64, paras: &[(String, u32, bool, u32)]) -> String {
    // paras: (Text, Größe in 1/100 pt, fett, Einrückungsebene)
    let mut p = String::new();
    for (t, sz, b, lvl) in paras {
        let bullet = if *lvl > 0 { format!("<a:pPr marL=\"{}\" indent=\"-228600\"><a:buChar char=\"•\"/></a:pPr>", 228600 * *lvl as i64 + 114300) } else { "<a:pPr><a:buNone/></a:pPr>".into() };
        p.push_str(&format!(
            "<a:p>{bullet}<a:r><a:rPr lang=\"de-AT\" sz=\"{sz}\" b=\"{}\" dirty=\"0\"/><a:t>{}</a:t></a:r></a:p>",
            if *b { 1 } else { 0 },
            x(t)
        ));
    }
    format!(
        r#"<p:sp><p:nvSpPr><p:cNvPr id="{id}" name="{name}"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="{x0}" y="{y0}"/><a:ext cx="{w}" cy="{h}"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:noFill/></p:spPr><p:txBody><a:bodyPr wrap="square"><a:normAutofit/></a:bodyPr><a:lstStyle/>{p}</p:txBody></p:sp>"#
    )
}

fn slide_xml(shapes: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<p:sld xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main"><p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>{shapes}</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sld>"#
    )
}

fn branch_slide(title: &str, page: usize, paras: &[(String, u32, bool, u32)]) -> String {
    let heading = if page == 1 { title.to_owned() } else { format!("{title} ({page})") };
    let mut shapes = sp_text(2, "Titel", 50 * EMU, 30 * EMU, 860 * EMU, 70 * EMU, &[(heading, 3200, true, 0)]);
    if !paras.is_empty() {
        shapes.push_str(&sp_text(3, "Inhalt", 60 * EMU, 110 * EMU, 840 * EMU, 400 * EMU, paras));
    }
    slide_xml(&shapes)
}

/// PowerPoint (16:9): Titelfolie, Folie mit dem Bild der Map, dann Stichpunkte je Hauptast mit Fortsetzungsfolien.
pub fn pptx(map: &Map, png: Option<&[u8]>) -> R<Vec<u8>> {
    pptx_pages(&[(map, png)])
}

/// PowerPoint mit mehreren Seiten: je Seite Titelfolie, Bild und Hauptast-Folien.
pub fn pptx_pages(pages: &[(&Map, Option<&[u8]>)]) -> R<Vec<u8>> {
    let (sw, sh) = (960 * EMU, 540 * EMU);
    let mut slides: Vec<(String, Option<usize>)> = Vec::new(); // (XML, Nummer des Bilds)
    let mut images: Vec<&[u8]> = Vec::new();
    for &(map, png) in pages {
    let title = one_line(&map.nodes[map.root].text);
    slides.push((slide_xml(&sp_text(2, "Titel", 60 * EMU, 200 * EMU, 840 * EMU, 140 * EMU, &[(title.clone(), 4400, true, 0)])), None));
    if let Some(png) = png {
        let img = image::load_from_memory(png).map_err(|e| e.to_string())?;
        let (iw, ih) = (img.width() as f64, img.height() as f64);
        let s = (880.0 / iw).min(460.0 / ih);
        let (w, h) = ((iw * s) as i64 * EMU, (ih * s) as i64 * EMU);
        let pic = format!(
            r#"<p:pic><p:nvPicPr><p:cNvPr id="2" name="Mindmap"/><p:cNvPicPr><a:picLocks noChangeAspect="1"/></p:cNvPicPr><p:nvPr/></p:nvPicPr><p:blipFill><a:blip r:embed="rId2"/><a:stretch><a:fillRect/></a:stretch></p:blipFill><p:spPr><a:xfrm><a:off x="{}" y="{}"/><a:ext cx="{w}" cy="{h}"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr></p:pic>"#,
            (sw - w) / 2,
            (sh - h) / 2
        );
        images.push(png);
        slides.push((slide_xml(&pic), Some(images.len())));
    }
    // eigene Folien (Folienmodus), sonst Hauptäste und danach freie Themen,
    // jeweils mit Fortsetzungsfolien, wenn die Stichpunkte nicht auf eine Folie passen
    let own = !crate::slides::slides(map).is_empty();
    let list: Vec<(NodeId, String, u32)> = if own {
        crate::slides::shown(map).into_iter().map(|s| (s.node, s.title, s.levels.map_or(4, |l| l.min(4)))).collect()
    } else {
        let mut branches = map.attached_children(map.root);
        branches.extend(map.nodes[map.root].children.iter().copied().filter(|&c| map.nodes[c].free.is_some()));
        branches.into_iter().map(|b| (b, one_line(&map.nodes[b].text), 4)).collect()
    };
    for (b, title, max) in list {
        let mut page = 1;
        let mut lines = 0;
        let mut paras = Vec::new();
        // Iterativ auch sehr tiefe Äste vollständig in Lesereihenfolge durchlaufen.
        let mut stack = vec![(b, 0u32)];
        while let Some((id, depth)) = stack.pop() {
            let node = &map.nodes[id];
            if depth < max {
                stack.extend(node.children.iter().rev().map(|&c| (c, depth + 1)));
            }
            if depth == 0 {
                continue;
            }
            let text = one_line(&node.text);
            // 400 pt Texthöhe, mit Reserve für Umbruch und Absatzabstände.
            // Ein einzelner langer Punkt bleibt zusammen (PowerPoint-Autofit).
            let level = depth.min(5);
            let columns = if level == 1 { 68 } else { 78 - 2 * level as usize };
            let rows = text.chars().count().div_ceil(columns).max(1);
            if !paras.is_empty() && lines + rows > 13 {
                slides.push((branch_slide(&title, page, &paras), None));
                page += 1;
                lines = 0;
                paras.clear();
            }
            paras.push((text, if depth == 1 { 2000 } else { 1700 }, false, level));
            lines += rows;
        }
        slides.push((branch_slide(&title, page, &paras), None));
    }
    }

    let mut z = Zip::new();
    let mut ct = String::from(r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Default Extension="png" ContentType="image/png"/><Override PartName="/ppt/presentation.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.presentation.main+xml"/><Override PartName="/ppt/slideMasters/slideMaster1.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.slideMaster+xml"/><Override PartName="/ppt/slideLayouts/slideLayout1.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.slideLayout+xml"/><Override PartName="/ppt/theme/theme1.xml" ContentType="application/vnd.openxmlformats-officedocument.theme+xml"/>"#);
    for i in 1..=slides.len() {
        ct.push_str(&format!("<Override PartName=\"/ppt/slides/slide{i}.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.presentationml.slide+xml\"/>"));
    }
    ct.push_str("</Types>");
    z.add("[Content_Types].xml", ct.as_bytes())?;
    z.add("_rels/.rels", br#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="ppt/presentation.xml"/></Relationships>"#)?;
    let mut ids = String::new();
    let mut rels = String::from(r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideMaster" Target="slideMasters/slideMaster1.xml"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/theme" Target="theme/theme1.xml"/>"#);
    for i in 1..=slides.len() {
        ids.push_str(&format!("<p:sldId id=\"{}\" r:id=\"rId{}\"/>", 255 + i, 10 + i));
        rels.push_str(&format!("<Relationship Id=\"rId{}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/slide\" Target=\"slides/slide{i}.xml\"/>", 10 + i));
    }
    rels.push_str("</Relationships>");
    z.add(
        "ppt/presentation.xml",
        format!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<p:presentation xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main"><p:sldMasterIdLst><p:sldMasterId id="2147483648" r:id="rId1"/></p:sldMasterIdLst><p:sldIdLst>{ids}</p:sldIdLst><p:sldSz cx="{sw}" cy="{sh}"/><p:notesSz cx="6858000" cy="9144000"/></p:presentation>"#
        )
        .as_bytes(),
    )?;
    z.add("ppt/_rels/presentation.xml.rels", rels.as_bytes())?;
    z.add("ppt/slideMasters/slideMaster1.xml", br#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<p:sldMaster xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main"><p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/></p:spTree></p:cSld><p:clrMap bg1="lt1" tx1="dk1" bg2="lt2" tx2="dk2" accent1="accent1" accent2="accent2" accent3="accent3" accent4="accent4" accent5="accent5" accent6="accent6" hlink="hlink" folHlink="folHlink"/><p:sldLayoutIdLst><p:sldLayoutId id="2147483649" r:id="rId1"/></p:sldLayoutIdLst></p:sldMaster>"#)?;
    z.add("ppt/slideMasters/_rels/slideMaster1.xml.rels", br#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideLayout" Target="../slideLayouts/slideLayout1.xml"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/theme" Target="../theme/theme1.xml"/></Relationships>"#)?;
    z.add("ppt/slideLayouts/slideLayout1.xml", br#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<p:sldLayout xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" type="blank"><p:cSld name="Leer"><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/></p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sldLayout>"#)?;
    z.add("ppt/slideLayouts/_rels/slideLayout1.xml.rels", br#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideMaster" Target="../slideMasters/slideMaster1.xml"/></Relationships>"#)?;
    z.add("ppt/theme/theme1.xml", THEME_XML.as_bytes())?;
    for (i, (xml, img)) in slides.iter().enumerate() {
        let n = i + 1;
        z.add(&format!("ppt/slides/slide{n}.xml"), xml.as_bytes())?;
        let mut r = String::from(r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideLayout" Target="../slideLayouts/slideLayout1.xml"/>"#);
        if let Some(k) = img {
            r.push_str(&format!(r#"<Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="../media/image{k}.png"/>"#));
        }
        r.push_str("</Relationships>");
        z.add(&format!("ppt/slides/_rels/slide{n}.xml.rels"), r.as_bytes())?;
    }
    for (k, png) in images.iter().enumerate() {
        z.add(&format!("ppt/media/image{}.png", k + 1), png)?;
    }
    z.finish()
}

const THEME_XML: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<a:theme xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" name="Mindfrei"><a:themeElements><a:clrScheme name="Mindfrei"><a:dk1><a:srgbClr val="242424"/></a:dk1><a:lt1><a:srgbClr val="FFFFFF"/></a:lt1><a:dk2><a:srgbClr val="1F2A44"/></a:dk2><a:lt2><a:srgbClr val="F3F3F3"/></a:lt2><a:accent1><a:srgbClr val="00838A"/></a:accent1><a:accent2><a:srgbClr val="2F6DB5"/></a:accent2><a:accent3><a:srgbClr val="2F8F6B"/></a:accent3><a:accent4><a:srgbClr val="8A5CC2"/></a:accent4><a:accent5><a:srgbClr val="D08A1F"/></a:accent5><a:accent6><a:srgbClr val="C8463D"/></a:accent6><a:hlink><a:srgbClr val="0B62B5"/></a:hlink><a:folHlink><a:srgbClr val="8A5CC2"/></a:folHlink></a:clrScheme><a:fontScheme name="Mindfrei"><a:majorFont><a:latin typeface="Calibri"/><a:ea typeface=""/><a:cs typeface=""/></a:majorFont><a:minorFont><a:latin typeface="Calibri"/><a:ea typeface=""/><a:cs typeface=""/></a:minorFont></a:fontScheme><a:fmtScheme name="Mindfrei"><a:fillStyleLst><a:solidFill><a:schemeClr val="phClr"/></a:solidFill><a:solidFill><a:schemeClr val="phClr"/></a:solidFill><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:fillStyleLst><a:lnStyleLst><a:ln w="9525"><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:ln><a:ln w="19050"><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:ln><a:ln w="28575"><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:ln></a:lnStyleLst><a:effectStyleLst><a:effectStyle><a:effectLst/></a:effectStyle><a:effectStyle><a:effectLst/></a:effectStyle><a:effectStyle><a:effectLst/></a:effectStyle></a:effectStyleLst><a:bgFillStyleLst><a:solidFill><a:schemeClr val="phClr"/></a:solidFill><a:solidFill><a:schemeClr val="phClr"/></a:solidFill><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:bgFillStyleLst></a:fmtScheme></a:themeElements></a:theme>"#;

// ---------- XMind ----------

/// XMind (ab XMind 8 Zen/2020): content.json, metadata.json, manifest.json.
pub fn xmind(map: &Map) -> R<Vec<u8>> {
    xmind_pages(&[("Blatt 1".to_string(), map)])
}

/// XMind mit einem Blatt je Seite.
pub fn xmind_pages(pages: &[(String, &Map)]) -> R<Vec<u8>> {
    // JSON-Baum: Aufbau, Ausgabe und Abbau sind rekursiv – bei tiefen Maps auf großem Stapel
    crate::model::deep_stack(|| xmind_inner(pages))
}

fn xmind_inner(pages: &[(String, &Map)]) -> R<Vec<u8>> {
    let mut sheets = Vec::new();
    for (k, (title, map)) in pages.iter().enumerate() {
        sheets.push(xmind_sheet(map, title, k));
    }
    let content = serde_json::Value::Array(sheets);
    let mut z = Zip::new();
    z.add("content.json", serde_json::to_string(&content).map_err(|e| e.to_string())?.as_bytes())?;
    z.add("metadata.json", format!(r#"{{"creator":{{"name":"Mindfrei","version":"{}"}}}}"#, env!("CARGO_PKG_VERSION")).as_bytes())?;
    z.add("manifest.json", br#"{"file-entries":{"content.json":{},"metadata.json":{}}}"#)?;
    z.finish()
}

/// Ein XMind-Blatt; `k` macht die Kennungen über alle Blätter eindeutig.
fn xmind_sheet(map: &Map, title: &str, k: usize) -> serde_json::Value {
    let mut counter = 0u32;
    let pre = if k == 0 { String::new() } else { format!("p{k}-") };
    let tid = |id: NodeId| format!("mindfrei-{pre}{id}");
    fn topic(map: &Map, id: NodeId, counter: &mut u32) -> serde_json::Value {
        *counter += 1;
        let n = &map.nodes[id];
        let mut t = serde_json::json!({"id": format!("mindfrei-{id}"), "class": "topic", "title": n.text});
        // Symbole als Marker (Priorität/Fortschritt nach XMind-Namen, sonst eigener Name)
        let markers: Vec<serde_json::Value> = n.icons.iter().map(|i| serde_json::json!({"markerId": xmind_marker(i)})).collect();
        if !markers.is_empty() {
            t["markers"] = serde_json::json!(markers);
        }
        // Aufgabe als XMind-Aufgabeninformation
        let task: Vec<(&str, &str)> = [crate::model::TASK_START, crate::model::TASK_END, crate::model::TASK_OWNER, crate::model::TASK_PROGRESS]
            .iter()
            .filter_map(|k| n.attr(k).map(|v| (*k, v)))
            .collect();
        if !task.is_empty() {
            let mut info = serde_json::json!({});
            for (k, v) in &task {
                match *k {
                    crate::model::TASK_START => info["start"] = serde_json::json!(v),
                    crate::model::TASK_END => info["due"] = serde_json::json!(v),
                    crate::model::TASK_OWNER => info["assignee"] = serde_json::json!(v),
                    _ => info["progress"] = serde_json::json!(v.parse::<f64>().map(|p| p / 100.0).unwrap_or(0.0)),
                }
            }
            t["extensions"] = serde_json::json!([{"provider": "org.xmind.ui.task", "content": info}]);
        }
        if let Some(c) = &n.callout {
            t["children"] = serde_json::json!({"callout": [{"id": format!("mindfrei-callout-{id}"), "title": c}]});
        }
        if let Some((x, y)) = n.free {
            t["position"] = serde_json::json!({"x": x, "y": y});
        }
        if n.folded && !n.children.is_empty() {
            t["branch"] = serde_json::json!("folded");
        }
        if n.boundary.is_some() {
            t["boundaries"] = serde_json::json!([{"id": format!("mindfrei-boundary-{id}"), "range": "master"}]);
        }
        if !n.note.is_empty() {
            t["notes"] = serde_json::json!({"plain": {"content": n.note}});
        }
        if let Some(l) = &n.link {
            t["href"] = serde_json::json!(l);
        }
        let tags = n.tags();
        if !tags.is_empty() {
            t["labels"] = serde_json::json!(tags);
        }
        let attached: Vec<_> = n.children.iter().filter(|&&c| map.nodes[c].free.is_none()).map(|&c| crate::model::deep(|| topic(map, c, counter))).collect();
        let detached: Vec<_> = n.children.iter().filter(|&&c| map.nodes[c].free.is_some()).map(|&c| crate::model::deep(|| topic(map, c, counter))).collect();
        if let Some(sm) = n.summary.as_deref().filter(|_| !attached.is_empty()) {
            let sid = format!("mindfrei-summary-{id}");
            t["summaries"] = serde_json::json!([{"id": format!("mindfrei-sum-{id}"), "range": format!("(0,{})", attached.len() - 1), "topicId": sid}]);
            let mut ch = t.get("children").cloned().unwrap_or_else(|| serde_json::json!({}));
            ch["summary"] = serde_json::json!([{"id": sid, "title": sm}]);
            t["children"] = ch;
        }
        if !attached.is_empty() || !detached.is_empty() {
            let mut ch = t.get("children").cloned().unwrap_or_else(|| serde_json::json!({}));
            if !attached.is_empty() {
                ch["attached"] = serde_json::json!(attached);
            }
            if !detached.is_empty() {
                ch["detached"] = serde_json::json!(detached);
            }
            t["children"] = ch;
        }
        t
    }
    let mut root = topic(map, map.root, &mut counter);
    if k > 0 {
        prefix_ids(&mut root, &pre);
    }
    let rels: Vec<serde_json::Value> = map
        .arrows
        .iter()
        .enumerate()
        .filter(|(_, a)| map.nodes.get(a.from).is_some_and(|n| n.alive) && map.nodes.get(a.to).is_some_and(|n| n.alive))
        .map(|(i, a)| serde_json::json!({"id": format!("mindfrei-rel-{i}"), "end1Id": tid(a.from), "end2Id": tid(a.to), "title": a.label}))
        .collect();
    let rels: Vec<serde_json::Value> = rels
        .into_iter()
        .map(|mut r| {
            if let Some(id) = r["id"].as_str().map(|i| i.replacen("mindfrei-", &format!("mindfrei-{pre}"), 1)) {
                r["id"] = serde_json::json!(id);
            }
            r
        })
        .collect();
    let sid = if k == 0 { "mindfrei-sheet".to_string() } else { format!("mindfrei-sheet-{k}") };
    let mut sheet = serde_json::json!({ "id": sid, "class": "sheet", "title": title, "rootTopic": root });
    if !rels.is_empty() {
        sheet["relationships"] = serde_json::json!(rels);
    }
    sheet
}

/// Alle Kennungen eines Themenbaums (`id`, `topicId`) mit einem Präfix versehen.
fn prefix_ids(v: &mut serde_json::Value, pre: &str) {
    let mut stack = vec![v];
    while let Some(v) = stack.pop() {
        match v {
            serde_json::Value::Object(o) => {
                for key in ["id", "topicId"] {
                    if let Some(s) = o.get(key).and_then(|x| x.as_str()).and_then(|s| s.strip_prefix("mindfrei-")).map(|r| format!("mindfrei-{pre}{r}")) {
                        o.insert(key.into(), serde_json::json!(s));
                    }
                }
                stack.extend(o.values_mut());
            }
            serde_json::Value::Array(a) => stack.extend(a.iter_mut()),
            _ => {}
        }
    }
}

/// Mindfrei-Symbol → XMind-Marker (bekannte Namen übersetzen, sonst unverändert).
fn xmind_marker(icon: &str) -> String {
    match icon {
        "full-1" | "prio1" => "priority-1",
        "full-2" | "prio2" => "priority-2",
        "full-3" | "prio3" => "priority-3",
        "full-4" => "priority-4",
        "full-5" => "priority-5",
        "full-6" => "priority-6",
        "full-7" => "priority-7",
        "full-8" => "priority-8",
        "full-9" => "priority-9",
        "bookmark" => "star-yellow",
        "info" => "symbol-info",
        "0%" => "task-start",
        "25%" => "task-quarter",
        "50%" => "task-half",
        "75%" => "task-3quar",
        "100%" | "button_ok" => "task-done",
        "flag" => "flag-red",
        "flag-orange" => "flag-orange",
        "flag-yellow" => "flag-yellow",
        "flag-green" => "flag-green",
        "flag-blue" => "flag-blue",
        "flag-pink" => "flag-purple",
        "yes" => "symbol-right",
        "help" => "symbol-question",
        "idea" => "symbol-idea",
        "button_cancel" => "symbol-wrong",
        "messagebox_warning" => "symbol-attention",
        "stop-sign" => "symbol-exclam",
        "smiley-good" => "smiley-smile",
        "smiley-neutral" => "smiley-boring",
        "smily_bad" => "smiley-cry",
        other => other,
    }
    .to_string()
}

// ---------- MindManager ----------

/// Mindfrei-Symbol → MindManager-Standardsymbol.
pub(crate) fn mm_icon(icon: &str) -> Option<&'static str> {
    Some(match icon {
        "full-1" => "urn:mindjet:Prio1",
        "full-2" => "urn:mindjet:Prio2",
        "full-3" => "urn:mindjet:Prio3",
        "full-4" => "urn:mindjet:Prio4",
        "full-5" => "urn:mindjet:Prio5",
        "0%" => "urn:mindjet:Prc0",
        "25%" => "urn:mindjet:Prc25",
        "50%" => "urn:mindjet:Prc50",
        "75%" => "urn:mindjet:Prc75",
        "100%" | "button_ok" => "urn:mindjet:Prc100",
        "flag" => "urn:mindjet:FlagRed",
        "flag-orange" => "urn:mindjet:FlagOrange",
        "flag-yellow" => "urn:mindjet:FlagYellow",
        "flag-green" => "urn:mindjet:FlagGreen",
        "flag-blue" => "urn:mindjet:FlagBlue",
        "flag-pink" => "urn:mindjet:FlagPurple",
        "help" => "urn:mindjet:QuestionMark",
        "messagebox_warning" | "stop-sign" => "urn:mindjet:ExclamationMark",
        "smiley-good" => "urn:mindjet:SmileyHappy",
        "smiley-neutral" => "urn:mindjet:SmileyNeutral",
        "smily_bad" => "urn:mindjet:SmileySad",
        "idea" => "urn:mindjet:LightBulb",
        _ => return None,
    })
}

/// MindManager (.mmap): ZIP mit Document.xml im ap-Schema.
pub fn mmap(map: &Map) -> R<Vec<u8>> {
    fn oid(id: NodeId) -> String {
        // MindManager erwartet 22 Zeichen (Base64 einer GUID); eindeutig genügt
        format!("{:0>22}", format!("PJ{id}"))
    }
    fn topic(map: &Map, id: NodeId, out: &mut String) {
        let n = &map.nodes[id];
        out.push_str(&format!("<ap:Topic OId=\"{}\"><ap:Text PlainText=\"{}\"/>", oid(id), xa(&n.text)));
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
        if let Some(l) = &n.link {
            out.push_str(&format!("<ap:Hyperlink Url=\"{}\"/>", x(l)));
        }
        if !n.note.is_empty() {
            out.push_str(&format!(
                "<ap:NotesGroup><ap:NotesXhtmlData PreviewPlainText=\"{}\"><xhtml:html xmlns:xhtml=\"http://www.w3.org/1999/xhtml\"><xhtml:p>{}</xhtml:p></xhtml:html></ap:NotesXhtmlData></ap:NotesGroup>",
                xa(&n.note),
                x(&n.note)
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
mod tests {
    use super::*;

    fn sample() -> Map {
        let mut m = Map::new("Projekt & Co");
        let a = m.add_child(m.root, "Ziele");
        m.add_child(a, "Umsatz <10 %>");
        let b = m.add_child(m.root, "Risiken");
        m.nodes[b].note = "Lieferkette".into();
        m
    }

    #[test]
    fn office_files_are_zips() {
        let m = sample();
        for bytes in [docx(&m).unwrap(), xlsx(&m).unwrap(), pptx(&m, None).unwrap(), xmind(&m).unwrap(), mmap(&m).unwrap()] {
            assert_eq!(&bytes[..2], b"PK");
            zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
        }
        // XMind lässt sich wieder einlesen
        let back = crate::import::xmind(&xmind(&m).unwrap()).unwrap();
        assert_eq!(back.count(), m.count());
    }

    #[test]
    fn exports_carry_relationships_and_tasks() {
        let mut m = sample();
        let a = m.nodes[m.root].children[0];
        let b = m.nodes[m.root].children[1];
        m.arrows.push(crate::model::Arrow { from: a, to: b, label: "bedingt".into(), color: None, bend: None, look: None });
        m.nodes[a].set_attr(crate::model::TASK_PROGRESS, Some("50"));
        m.nodes[a].icons.push("full-1".into());
        let fr = m.add_child(m.root, "Frei");
        m.nodes[fr].free = Some((300.0, -200.0));
        let xm = xmind(&m).unwrap();
        let mut z = zip::ZipArchive::new(std::io::Cursor::new(xm)).unwrap();
        let mut c = String::new();
        std::io::Read::read_to_string(&mut z.by_name("content.json").unwrap(), &mut c).unwrap();
        assert!(c.contains("relationships") && c.contains("bedingt") && c.contains("priority-1") && c.contains("org.xmind.ui.task") && c.contains("detached"));
        // und verlustarm zurück
        let back = crate::import::xmind(&xmind(&m).unwrap()).unwrap();
        assert_eq!(back.arrows.len(), 1);
        assert_eq!(back.arrows[0].label, "bedingt");
        let ba = back.nodes[back.root].children[0];
        assert_eq!(back.nodes[ba].icons, vec!["full-1".to_string()]);
        assert_eq!(back.nodes[ba].attr(crate::model::TASK_PROGRESS), Some("50"));
        let bf = *back.nodes[back.root].children.last().unwrap();
        assert_eq!(back.nodes[bf].free, Some((300.0, -200.0)));
        let mm = mmap(&m).unwrap();
        let mut z = zip::ZipArchive::new(std::io::Cursor::new(mm)).unwrap();
        let mut d = String::new();
        std::io::Read::read_to_string(&mut z.by_name("Document.xml").unwrap(), &mut d).unwrap();
        assert!(d.contains("<ap:Relationship>") && d.contains("TaskPercentage=\"50\"") && d.contains("<ap:Offset"));
        let back = crate::import::mmap(&mmap(&m).unwrap()).unwrap();
        assert_eq!(back.arrows.len(), 1);
        assert_eq!(back.count(), m.count());
        let ba = back.nodes[back.root].children[0];
        assert_eq!(back.nodes[ba].attr(crate::model::TASK_PROGRESS), Some("50"));
        let fr = *back.nodes[back.root].children.last().unwrap();
        assert!(back.nodes[fr].free.is_some_and(|(x, _)| (x - 300.0).abs() < 1.0));
        let pp = pptx(&m, None).unwrap();
        let z = zip::ZipArchive::new(std::io::Cursor::new(pp)).unwrap();
        assert_eq!(z.file_names().filter(|f| f.starts_with("ppt/slides/slide") && f.ends_with(".xml")).count(), 4);
    }

    #[test]
    fn pptx_keeps_deep_topics_in_order_across_slides() {
        use std::io::Read;
        let mut m = Map::new("Projekt");
        let branch = m.add_child(m.root, "Plan");
        // abwechselnd Geschwister und Unterpunkte bis zur vierten Ebene
        let mut parent = branch;
        for i in 0..27 {
            let p = m.add_child(parent, &format!("Punkt {i}"));
            parent = if i % 3 == 2 { branch } else { p };
        }
        m.add_child(branch, "Schluss");
        let mut z = zip::ZipArchive::new(std::io::Cursor::new(pptx(&m, None).unwrap())).unwrap();
        let mut xml = String::new();
        for i in 2..=4 {
            z.by_name(&format!("ppt/slides/slide{i}.xml")).unwrap().read_to_string(&mut xml).unwrap();
        }
        assert!(xml.contains("Plan (3)"));
        let mut rest = xml.as_str();
        for i in 0..27 {
            rest = rest.split_once(&format!("<a:t>Punkt {i}</a:t>")).unwrap().1;
        }
        assert!(rest.contains("Schluss"));
        assert_eq!(xml.matches("<a:t>Punkt ").count(), 27);
    }

    #[test]
    fn deep_xmind_roundtrip() {
        std::thread::Builder::new()
            .stack_size(8 << 20)
            .spawn(|| {
                let mut m = Map::new("R");
                let mut cur = m.root;
                for i in 0..120 {
                    cur = m.add_child(cur, &format!("E{i}"));
                }
                let back = crate::import::xmind(&xmind(&m).unwrap()).unwrap();
                assert_eq!(back.count(), m.count());
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn columns() {
        assert_eq!(col_name(0), "A");
        assert_eq!(col_name(25), "Z");
        assert_eq!(col_name(26), "AA");
    }
}
