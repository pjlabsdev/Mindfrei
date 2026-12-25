//! Ausgabe als PowerPoint-Präsentation.

use super::*;

// ---------- PowerPoint ----------

pub(super) const EMU: i64 = 12700; // 1 pt

/// Platzhalter der Folie: Der Titel steht damit in der Gliederung von PowerPoint und ist für Vorleseprogramme der Name der Folie.
const TITLE: &str = r#"<p:ph type="title"/>"#;
const CONTENT: &str = r#"<p:ph idx="1"/>"#;

pub(super) fn sp_text((id, name, ph): (u32, &str, &str), x0: i64, y0: i64, w: i64, h: i64, paras: &[(String, u32, bool, u32)]) -> String {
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
        r#"<p:sp><p:nvSpPr><p:cNvPr id="{id}" name="{name}"/><p:cNvSpPr/><p:nvPr>{ph}</p:nvPr></p:nvSpPr><p:spPr><a:xfrm><a:off x="{x0}" y="{y0}"/><a:ext cx="{w}" cy="{h}"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:noFill/></p:spPr><p:txBody><a:bodyPr wrap="square" anchor="t"><a:normAutofit/></a:bodyPr><a:lstStyle/>{p}</p:txBody></p:sp>"#
    )
}

pub(super) fn slide_xml(shapes: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<p:sld xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main"><p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>{shapes}</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sld>"#
    )
}

fn title_box(text: &str, size: u32) -> String {
    sp_text((2, "Titel", TITLE), 50 * EMU, 30 * EMU, 860 * EMU, 70 * EMU, &[(text.into(), size, true, 0)])
}

fn content_box(paras: &[(String, u32, bool, u32)]) -> String {
    sp_text((3, "Inhalt", CONTENT), 60 * EMU, 110 * EMU, 840 * EMU, 400 * EMU, paras)
}

pub(super) fn branch_slide(title: &str, page: usize, paras: &[(String, u32, bool, u32)]) -> String {
    let heading = if page == 1 { title.to_owned() } else { format!("{title} ({page})") };
    let mut shapes = title_box(&heading, 3200);
    if !paras.is_empty() {
        shapes.push_str(&content_box(paras));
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
    slides.push((slide_xml(&sp_text((2, "Titel", TITLE), 60 * EMU, 200 * EMU, 840 * EMU, 140 * EMU, &[(title.clone(), 4400, true, 0)])), None));
    if let Some(png) = png {
        let img = image::load_from_memory(png).map_err(|e| e.to_string())?;
        let (iw, ih) = (img.width() as f64, img.height() as f64);
        let s = (880.0 / iw).min(460.0 / ih);
        let (w, h) = ((iw * s) as i64 * EMU, (ih * s) as i64 * EMU);
        let pic = format!(
            r#"<p:pic><p:nvPicPr><p:cNvPr id="2" name="Mindmap" descr="{}"/><p:cNvPicPr><a:picLocks noChangeAspect="1"/></p:cNvPicPr><p:nvPr/></p:nvPicPr><p:blipFill><a:blip r:embed="rId2"/><a:stretch><a:fillRect/></a:stretch></p:blipFill><p:spPr><a:xfrm><a:off x="{}" y="{}"/><a:ext cx="{w}" cy="{h}"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr></p:pic>"#,
            xa(&title),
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
    ct.push_str(CORE_TYPE);
    ct.push_str("</Types>");
    z.add("[Content_Types].xml", ct.as_bytes())?;
    z.add("_rels/.rels", format!(r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="ppt/presentation.xml"/>{CORE_REL}</Relationships>"#).as_bytes())?;
    z.core(pages.first().map_or("", |(m, _)| &m.nodes[m.root].text))?;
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
    let frames = format!("{}{}", title_box("Titel", 3200), content_box(&[("Inhalt".into(), 2000, false, 1)]));
    z.add("ppt/slideMasters/slideMaster1.xml", format!(r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<p:sldMaster xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main"><p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>{frames}</p:spTree></p:cSld><p:clrMap bg1="lt1" tx1="dk1" bg2="lt2" tx2="dk2" accent1="accent1" accent2="accent2" accent3="accent3" accent4="accent4" accent5="accent5" accent6="accent6" hlink="hlink" folHlink="folHlink"/><p:sldLayoutIdLst><p:sldLayoutId id="2147483649" r:id="rId1"/></p:sldLayoutIdLst><p:txStyles><p:titleStyle><a:lvl1pPr><a:defRPr sz="3200"><a:solidFill><a:schemeClr val="tx1"/></a:solidFill><a:latin typeface="+mj-lt"/></a:defRPr></a:lvl1pPr></p:titleStyle><p:bodyStyle><a:lvl1pPr><a:defRPr sz="2000"><a:solidFill><a:schemeClr val="tx1"/></a:solidFill><a:latin typeface="+mn-lt"/></a:defRPr></a:lvl1pPr></p:bodyStyle><p:otherStyle/></p:txStyles></p:sldMaster>"#).as_bytes())?;
    z.add("ppt/slideMasters/_rels/slideMaster1.xml.rels", br#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideLayout" Target="../slideLayouts/slideLayout1.xml"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/theme" Target="../theme/theme1.xml"/></Relationships>"#)?;
    z.add("ppt/slideLayouts/slideLayout1.xml", format!(r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<p:sldLayout xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" type="obj"><p:cSld name="Titel und Inhalt"><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>{frames}</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sldLayout>"#).as_bytes())?;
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

pub(super) const THEME_XML: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<a:theme xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" name="Mindfrei"><a:themeElements><a:clrScheme name="Mindfrei"><a:dk1><a:srgbClr val="242424"/></a:dk1><a:lt1><a:srgbClr val="FFFFFF"/></a:lt1><a:dk2><a:srgbClr val="1F2A44"/></a:dk2><a:lt2><a:srgbClr val="F3F3F3"/></a:lt2><a:accent1><a:srgbClr val="00838A"/></a:accent1><a:accent2><a:srgbClr val="2F6DB5"/></a:accent2><a:accent3><a:srgbClr val="2F8F6B"/></a:accent3><a:accent4><a:srgbClr val="8A5CC2"/></a:accent4><a:accent5><a:srgbClr val="D08A1F"/></a:accent5><a:accent6><a:srgbClr val="C8463D"/></a:accent6><a:hlink><a:srgbClr val="0B62B5"/></a:hlink><a:folHlink><a:srgbClr val="8A5CC2"/></a:folHlink></a:clrScheme><a:fontScheme name="Mindfrei"><a:majorFont><a:latin typeface="Calibri"/><a:ea typeface=""/><a:cs typeface=""/></a:majorFont><a:minorFont><a:latin typeface="Calibri"/><a:ea typeface=""/><a:cs typeface=""/></a:minorFont></a:fontScheme><a:fmtScheme name="Mindfrei"><a:fillStyleLst><a:solidFill><a:schemeClr val="phClr"/></a:solidFill><a:solidFill><a:schemeClr val="phClr"/></a:solidFill><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:fillStyleLst><a:lnStyleLst><a:ln w="9525"><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:ln><a:ln w="19050"><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:ln><a:ln w="28575"><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:ln></a:lnStyleLst><a:effectStyleLst><a:effectStyle><a:effectLst/></a:effectStyle><a:effectStyle><a:effectLst/></a:effectStyle><a:effectStyle><a:effectLst/></a:effectStyle></a:effectStyleLst><a:bgFillStyleLst><a:solidFill><a:schemeClr val="phClr"/></a:solidFill><a:solidFill><a:schemeClr val="phClr"/></a:solidFill><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:bgFillStyleLst></a:fmtScheme></a:themeElements></a:theme>"#;
