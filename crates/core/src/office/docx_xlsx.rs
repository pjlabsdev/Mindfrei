//! Ausgabe als Word-Dokument und Excel-Tabelle.

use super::*;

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

pub(super) fn col_name(mut i: usize) -> String {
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
pub(super) fn sheet_name(title: &str, used: &mut Vec<String>) -> String {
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

pub(super) const XLSX_STYLES: &[u8] = br#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><fonts count="2"><font><sz val="11"/><name val="Calibri"/></font><font><b/><sz val="11"/><name val="Calibri"/></font></fonts><fills count="2"><fill><patternFill patternType="none"/></fill><fill><patternFill patternType="gray125"/></fill></fills><borders count="1"><border><left/><right/><top/><bottom/><diagonal/></border></borders><cellStyleXfs count="1"><xf numFmtId="0" fontId="0" fillId="0" borderId="0"/></cellStyleXfs><cellXfs count="2"><xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0"/><xf numFmtId="0" fontId="1" fillId="0" borderId="0" xfId="0" applyFont="1"/></cellXfs></styleSheet>"#;

/// Ein Arbeitsblatt: eine Zeile je Punkt.
pub(super) fn xlsx_sheet(map: &Map) -> String {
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
