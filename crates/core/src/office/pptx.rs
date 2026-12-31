//! Ausgabe als PowerPoint-Präsentation.

use super::letters::{slide_size, Letters};
use super::*;
use std::collections::HashMap;

mod comments;
mod links;
mod notes;
mod table;

const EMU: i64 = 12700; // 1 pt

/// Platzhalter der Folie: Der Titel steht damit in der Gliederung von PowerPoint und ist für Vorleseprogramme der Name der Folie.
const TITLE: &str = r#"<p:ph type="title"/>"#;
const CONTENT: &str = r#"<p:ph idx="1"/>"#;

/// Absatz einer Folie. `node` ist der Punkt, für den er steht.
struct Para {
    text: String,
    /// Größe in 1/100 pt
    size: u32,
    bold: bool,
    /// Einrückungsebene, 0 = ohne Aufzählungszeichen
    level: u32,
    node: Option<NodeId>,
    /// Format des Punkts
    look: Option<Letters>,
}

impl Para {
    fn plain(text: &str, size: u32, bold: bool) -> Self {
        Para { text: text.into(), size, bold, level: 0, node: None, look: None }
    }
}

/// Eine Folie, bevor feststeht, auf welche Folien ihre Links führen.
struct Slide<'a> {
    map: &'a Map,
    /// Nummer der Seite: ein Link führt nur zu Punkten derselben Seite
    page: usize,
    /// Punkt, dessen Titel die Folie trägt; Fortsetzungen und Tabellen haben keinen
    head: Option<NodeId>,
    title: String,
    /// Punkt, dessen Format der Titel hat, auch auf Fortsetzungen und bei Tabellen
    format: Option<NodeId>,
    paras: Vec<Para>,
    /// Bild oder Tabelle
    object: String,
    /// Nummer des Bilds
    image: Option<usize>,
}

fn sp_text((id, name, ph): (u32, &str, &str), (x0, y0, w, h): (i64, i64, i64, i64), paras: &[Para], links: &HashMap<NodeId, String>) -> String {
    let mut p = String::new();
    for a in paras {
        // sonst hätte das Aufzählungszeichen die Farbe, die nur auf der Füllung lesbar ist
        let dot = if a.look.as_ref().is_some_and(Letters::filled) { "<a:buClr><a:schemeClr val=\"tx1\"/></a:buClr>" } else { "" };
        let bullet = if a.level > 0 { format!("<a:pPr marL=\"{}\" indent=\"-228600\">{dot}<a:buChar char=\"•\"/></a:pPr>", 228600 * i64::from(a.level) + 114300) } else { "<a:pPr><a:buNone/></a:pPr>".into() };
        let link = a.node.and_then(|n| links.get(&n)).map_or("", String::as_str);
        let look = match &a.look {
            Some(l) => l.slide(a.size, a.bold, link),
            None => format!("<a:rPr lang=\"{}\" sz=\"{}\" b=\"{}\" dirty=\"0\">{link}</a:rPr>", language(), a.size, u8::from(a.bold)),
        };
        p.push_str(&format!("<a:p>{bullet}<a:r>{look}<a:t>{}</a:t></a:r></a:p>", x(&a.text)));
    }
    format!(
        r#"<p:sp><p:nvSpPr><p:cNvPr id="{id}" name="{name}"/><p:cNvSpPr/><p:nvPr>{ph}</p:nvPr></p:nvSpPr><p:spPr><a:xfrm><a:off x="{}" y="{}"/><a:ext cx="{}" cy="{}"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:noFill/></p:spPr><p:txBody><a:bodyPr wrap="square" anchor="t"><a:normAutofit/></a:bodyPr><a:lstStyle/>{p}</p:txBody></p:sp>"#,
        x0 * EMU,
        y0 * EMU,
        w * EMU,
        h * EMU
    )
}

fn slide_xml(shapes: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<p:sld xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main"><p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>{shapes}</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sld>"#
    )
}

fn title_box(p: Para, links: &HashMap<NodeId, String>) -> String {
    sp_text((2, "Titel", TITLE), (50, 30, 860, 70), &[p], links)
}

fn content_box(paras: &[Para], links: &HashMap<NodeId, String>) -> String {
    sp_text((3, "Inhalt", CONTENT), (60, 110, 840, 400), paras, links)
}

impl<'a> Slide<'a> {
    fn new((page, map): (usize, &'a Map), head: Option<NodeId>, title: String) -> Self {
        Slide { map, page, head, title, format: head, paras: Vec::new(), object: String::new(), image: None }
    }

    /// Punkte in der Reihenfolge der Folie.
    fn topics(&self) -> impl Iterator<Item = NodeId> + '_ {
        self.head.into_iter().chain(self.paras.iter().filter_map(|p| p.node))
    }

    fn xml(&self, links: &HashMap<NodeId, String>) -> String {
        let title = |size| Para { node: self.head, look: self.format.map(|h| Letters::of(&self.map.nodes[h])), ..Para::plain(&self.title, size, true) };
        // die Titelfolie einer Seite trägt nur den Namen des zentralen Themas
        if self.head == Some(self.map.root) && self.paras.is_empty() {
            return slide_xml(&sp_text((2, "Titel", TITLE), (60, 200, 840, 140), &[title(4400)], links));
        }
        let mut shapes = if self.image.is_some() { String::new() } else { title_box(title(3200), links) };
        if !self.paras.is_empty() {
            shapes.push_str(&content_box(&self.paras, links));
        }
        shapes.push_str(&self.object);
        slide_xml(&shapes)
    }
}

/// Titel einer Folie und ihrer Fortsetzungen.
fn heading(title: &str, page: usize) -> String {
    if page == 1 { title.to_owned() } else { format!("{title} ({page})") }
}

/// Folien mit der Tabelle eines Punkts; eine lange verteilt sich auf mehrere.
fn table_slides<'a>(slides: &mut Vec<Slide<'a>>, at: (usize, &'a Map), id: NodeId) {
    let n = &at.1.nodes[id];
    for (i, object) in crate::table::Table::of(n).map(|t| table::frames(&t)).unwrap_or_default().into_iter().enumerate() {
        slides.push(Slide { object, format: Some(id), ..Slide::new(at, None, heading(&one_line(&n.text), i + 1)) });
    }
}

/// PowerPoint (16:9): Titelfolie, Folie mit dem Bild der Map, dann Stichpunkte je Hauptast mit Fortsetzungsfolien.
pub fn pptx(map: &Map, png: Option<&[u8]>) -> R<Vec<u8>> {
    pptx_pages(&[(map, png)])
}

/// PowerPoint mit mehreren Seiten: je Seite Titelfolie, Bild und Hauptast-Folien. Tabellen bekommen eigene
/// Folien, Notizen stehen als Vortragsnotizen und Kommentare als Kommentare an der Folie ihres Punkts.
pub fn pptx_pages(pages: &[(&Map, Option<&[u8]>)]) -> R<Vec<u8>> {
    let (sw, sh) = (960 * EMU, 540 * EMU);
    let mut slides: Vec<Slide> = Vec::new();
    let mut images: Vec<&[u8]> = Vec::new();
    for (page, &(map, png)) in pages.iter().enumerate() {
        let at = (page, map);
        let title = one_line(&map.nodes[map.root].text);
        slides.push(Slide::new(at, Some(map.root), title.clone()));
        if let Some(png) = png {
            // nur die Größe lesen: das ganze Bild auszupacken scheitert bei einem sehr großen Blatt am Speicher
            let size = image::ImageReader::with_format(std::io::Cursor::new(png), image::ImageFormat::Png).into_dimensions().map_err(|e| e.to_string())?;
            let (iw, ih) = (size.0 as f64, size.1 as f64);
            let s = (880.0 / iw).min(460.0 / ih);
            let (w, h) = ((iw * s) as i64 * EMU, (ih * s) as i64 * EMU);
            let pic = format!(
                r#"<p:pic><p:nvPicPr><p:cNvPr id="2" name="Mindmap" descr="{}"/><p:cNvPicPr><a:picLocks noChangeAspect="1"/></p:cNvPicPr><p:nvPr/></p:nvPicPr><p:blipFill><a:blip r:embed="rId2"/><a:stretch><a:fillRect/></a:stretch></p:blipFill><p:spPr><a:xfrm><a:off x="{}" y="{}"/><a:ext cx="{w}" cy="{h}"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr></p:pic>"#,
                xa(&title),
                (sw - w) / 2,
                (sh - h) / 2
            );
            images.push(png);
            slides.push(Slide { object: pic, image: Some(images.len()), ..Slide::new(at, None, title) });
        }
        table_slides(&mut slides, at, map.root);
        // eigene Folien (Folienmodus), sonst Hauptäste und danach freie Themen,
        // jeweils mit Fortsetzungsfolien, wenn die Stichpunkte nicht auf eine Folie passen
        let own = !crate::slides::slides(map).is_empty();
        let list: Vec<(NodeId, String, u32)> = if own {
            crate::slides::shown(map).into_iter().map(|s| (s.node, s.title, s.levels.unwrap_or(u32::MAX))).collect()
        } else {
            let mut branches = map.attached_children(map.root);
            branches.extend(map.nodes[map.root].children.iter().copied().filter(|&c| map.nodes[c].free.is_some()));
            branches.into_iter().map(|b| (b, one_line(&map.nodes[b].text), u32::MAX)).collect()
        };
        for (b, title, max) in list {
            let mut part = 1;
            let mut lines = 0.0;
            let mut slide = Slide::new(at, Some(b), title.clone());
            let mut tables = Vec::new();
            // Iterativ auch sehr tiefe Äste vollständig in Lesereihenfolge durchlaufen.
            let mut stack = vec![(b, 0u32)];
            while let Some((id, depth)) = stack.pop() {
                let node = &map.nodes[id];
                if depth < max {
                    stack.extend(node.children.iter().rev().map(|&c| (c, depth + 1)));
                }
                // die Tabelle des zentralen Themas steht schon hinter der Titelfolie
                if node.table.is_some() && id != map.root {
                    tables.push(id);
                }
                if depth == 0 {
                    continue;
                }
                let text = one_line(&node.text);
                // 400 pt Texthöhe, mit Reserve für Umbruch und Absatzabstände.
                // Ein einzelner langer Punkt bleibt zusammen (PowerPoint-Autofit).
                let level = depth.min(8);
                let columns = if level == 1 { 68 } else { 78 - 2 * level as usize };
                let size = if depth == 1 { 2000 } else { 1700 };
                let look = Letters::of(node);
                // größere Schrift braucht mehr Platz, in der Breite und in der Höhe
                let grown = slide_size(size, look.scale) as f32 / size as f32;
                let rows = (text.chars().count() as f32 * grown / columns as f32).ceil().max(1.0) * grown;
                if !slide.paras.is_empty() && lines + rows > 13.0 {
                    part += 1;
                    lines = 0.0;
                    slides.push(std::mem::replace(&mut slide, Slide { format: Some(b), ..Slide::new(at, None, heading(&title, part)) }));
                }
                slide.paras.push(Para { text, size, bold: false, level, node: Some(id), look: Some(look) });
                lines += rows;
            }
            // hat die Folie nur ihren Titel, steht die Tabelle des Punkts gleich darauf
            let bare = slide.paras.is_empty();
            let at_slide = slides.len();
            slides.push(slide);
            for id in tables {
                table_slides(&mut slides, at, id);
                if bare && id == b && slides.len() > at_slide + 1 {
                    slides[at_slide].object = slides.remove(at_slide + 1).object;
                }
            }
        }
    }
    let targets = links::targets(&slides);
    let maps: Vec<&Map> = pages.iter().map(|p| p.0).collect();
    let mut talk = comments::Comments::default();

    let mut z = Zip::new();
    let mut ct = String::from(r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Default Extension="png" ContentType="image/png"/><Override PartName="/ppt/presentation.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.presentation.main+xml"/><Override PartName="/ppt/slideMasters/slideMaster1.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.slideMaster+xml"/><Override PartName="/ppt/slideLayouts/slideLayout1.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.slideLayout+xml"/><Override PartName="/ppt/theme/theme1.xml" ContentType="application/vnd.openxmlformats-officedocument.theme+xml"/>"#);
    let to: Vec<Leaving> = pages.iter().map(|p| leaving(p.0)).collect();
    // je Folie: Beziehungen, Notizen und Kommentare
    let parts: Vec<(links::Rels, Option<String>, Option<String>)> = slides.iter().map(|s| (links::Rels::new(s, &maps, &targets), notes::xml(s, &to[s.page]), talk.slide(s))).collect();
    for i in 1..=slides.len() {
        ct.push_str(&format!("<Override PartName=\"/ppt/slides/slide{i}.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.presentationml.slide+xml\"/>"));
    }
    let noted = parts.iter().any(|p| p.1.is_some());
    ct.push_str(if noted { notes::TYPES } else { "" });
    ct.push_str(if talk.is_empty() { "" } else { comments::TYPE });
    for (i, (_, note, comment)) in parts.iter().enumerate() {
        if note.is_some() {
            ct.push_str(&format!("<Override PartName=\"/ppt/notesSlides/notesSlide{}.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.presentationml.notesSlide+xml\"/>", i + 1));
        }
        if comment.is_some() {
            ct.push_str(&format!("<Override PartName=\"/ppt/comments/comment{}.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.presentationml.comments+xml\"/>", i + 1));
        }
    }
    ct.push_str(CORE_TYPE);
    ct.push_str("</Types>");
    z.add("[Content_Types].xml", ct.as_bytes())?;
    z.add("_rels/.rels", format!(r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="ppt/presentation.xml"/>{CORE_REL}</Relationships>"#).as_bytes())?;
    if let Some((m, _)) = pages.first() {
        z.core(m)?;
    }
    let mut ids = String::new();
    let mut rels = String::from(r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideMaster" Target="slideMasters/slideMaster1.xml"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/theme" Target="theme/theme1.xml"/>"#);
    for i in 1..=slides.len() {
        ids.push_str(&format!("<p:sldId id=\"{}\" r:id=\"rId{}\"/>", 255 + i, 10 + i));
        rels.push_str(&format!("<Relationship Id=\"rId{}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/slide\" Target=\"slides/slide{i}.xml\"/>", 10 + i));
    }
    let master = if noted { "<p:notesMasterIdLst><p:notesMasterId r:id=\"rId3\"/></p:notesMasterIdLst>" } else { "" };
    rels.push_str(if noted { notes::REL } else { "" });
    rels.push_str(if talk.is_empty() { "" } else { comments::REL });
    rels.push_str("</Relationships>");
    z.add(
        "ppt/presentation.xml",
        format!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<p:presentation xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main"><p:sldMasterIdLst><p:sldMasterId id="2147483648" r:id="rId1"/></p:sldMasterIdLst>{master}<p:sldIdLst>{ids}</p:sldIdLst><p:sldSz cx="{sw}" cy="{sh}"/><p:notesSz cx="6858000" cy="9144000"/></p:presentation>"#
        )
        .as_bytes(),
    )?;
    z.add("ppt/_rels/presentation.xml.rels", rels.as_bytes())?;
    let none = HashMap::new();
    let frames = format!("{}{}", title_box(Para::plain("Titel", 3200, true), &none), content_box(&[Para { level: 1, ..Para::plain("Inhalt", 2000, false) }], &none));
    z.add("ppt/slideMasters/slideMaster1.xml", format!(r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<p:sldMaster xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main"><p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>{frames}</p:spTree></p:cSld><p:clrMap bg1="lt1" tx1="dk1" bg2="lt2" tx2="dk2" accent1="accent1" accent2="accent2" accent3="accent3" accent4="accent4" accent5="accent5" accent6="accent6" hlink="hlink" folHlink="folHlink"/><p:sldLayoutIdLst><p:sldLayoutId id="2147483649" r:id="rId1"/></p:sldLayoutIdLst><p:txStyles><p:titleStyle><a:lvl1pPr><a:defRPr sz="3200"><a:solidFill><a:schemeClr val="tx1"/></a:solidFill><a:latin typeface="+mj-lt"/></a:defRPr></a:lvl1pPr></p:titleStyle><p:bodyStyle><a:lvl1pPr><a:defRPr sz="2000"><a:solidFill><a:schemeClr val="tx1"/></a:solidFill><a:latin typeface="+mn-lt"/></a:defRPr></a:lvl1pPr></p:bodyStyle><p:otherStyle/></p:txStyles></p:sldMaster>"#).as_bytes())?;
    z.add("ppt/slideMasters/_rels/slideMaster1.xml.rels", br#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideLayout" Target="../slideLayouts/slideLayout1.xml"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/theme" Target="../theme/theme1.xml"/></Relationships>"#)?;
    z.add("ppt/slideLayouts/slideLayout1.xml", format!(r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<p:sldLayout xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" type="obj"><p:cSld name="Titel und Inhalt"><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>{frames}</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sldLayout>"#).as_bytes())?;
    z.add("ppt/slideLayouts/_rels/slideLayout1.xml.rels", br#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideMaster" Target="../slideMasters/slideMaster1.xml"/></Relationships>"#)?;
    z.add("ppt/theme/theme1.xml", THEME_XML.as_bytes())?;
    if noted {
        notes::master(&mut z)?;
    }
    if !talk.is_empty() {
        z.add("ppt/commentAuthors.xml", talk.authors().as_bytes())?;
    }
    for (i, (slide, (links, note, comment))) in slides.iter().zip(&parts).enumerate() {
        let n = i + 1;
        z.add(&format!("ppt/slides/slide{n}.xml"), slide.xml(&links.runs).as_bytes())?;
        let mut r = String::from(r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideLayout" Target="../slideLayouts/slideLayout1.xml"/>"#);
        if let Some(k) = slide.image {
            r.push_str(&format!(r#"<Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="../media/image{k}.png"/>"#));
        }
        r.push_str(&links.xml);
        if let Some(note) = note {
            r.push_str(&format!(r#"<Relationship Id="notes" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/notesSlide" Target="../notesSlides/notesSlide{n}.xml"/>"#));
            notes::add(&mut z, n, note)?;
        }
        if let Some(c) = comment {
            r.push_str(&format!(r#"<Relationship Id="comments" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/comments" Target="../comments/comment{n}.xml"/>"#));
            z.add(&format!("ppt/comments/comment{n}.xml"), c.as_bytes())?;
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
