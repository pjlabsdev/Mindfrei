//! Notizen der Punkte als Vortragsnotizen unter der Folie.

use super::*;

pub(super) const TYPES: &str = r#"<Override PartName="/ppt/notesMasters/notesMaster1.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.notesMaster+xml"/><Override PartName="/ppt/theme/theme2.xml" ContentType="application/vnd.openxmlformats-officedocument.theme+xml"/>"#;
pub(super) const REL: &str = r#"<Relationship Id="rId3" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/notesMaster" Target="notesMasters/notesMaster1.xml"/>"#;
const HEAD: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#;
const NS: &str = r#"xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main""#;

/// Vorschau der Folie oben, Text darunter; Maße in EMU auf einer Seite von 6858000 × 9144000.
fn frames(text: &str) -> String {
    format!(
        r#"<p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/><p:sp><p:nvSpPr><p:cNvPr id="2" name="Folie"/><p:cNvSpPr><a:spLocks noGrp="1" noRot="1" noChangeAspect="1"/></p:cNvSpPr><p:nvPr><p:ph type="sldImg"/></p:nvPr></p:nvSpPr><p:spPr><a:xfrm><a:off x="685800" y="1143000"/><a:ext cx="5486400" cy="3086100"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:noFill/><a:ln w="12700"><a:solidFill><a:prstClr val="black"/></a:solidFill></a:ln></p:spPr></p:sp><p:sp><p:nvSpPr><p:cNvPr id="3" name="Notizen"/><p:cNvSpPr><a:spLocks noGrp="1"/></p:cNvSpPr><p:nvPr><p:ph type="body" idx="1"/></p:nvPr></p:nvSpPr><p:spPr><a:xfrm><a:off x="685800" y="4400550"/><a:ext cx="5486400" cy="3600450"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr><p:txBody><a:bodyPr/><a:lstStyle/>{text}</p:txBody></p:sp></p:spTree></p:cSld>"#
    )
}

/// Notizenseite einer Folie: Notiz, Beschriftungen, Aufgabe, Formel und Beziehungen (`to`) ihres Punkts, danach die der Stichpunkte mit deren Namen davor.
pub(super) fn xml(s: &Slide, to: &Leaving) -> Option<String> {
    let lang = language();
    let mut text = String::new();
    for id in s.topics() {
        let n = &s.map.nodes[id];
        let mut more = crate::export::told(n, true);
        more.extend(to.get(&id).into_iter().flatten().map(|(_, t)| format!("{}: {t}", word("Beziehung"))));
        if n.note.trim().is_empty() && more.is_empty() {
            continue;
        }
        let mut run = |t: &str, bold: bool| text.push_str(&format!("<a:p><a:r><a:rPr lang=\"{lang}\"{}/><a:t>{}</a:t></a:r></a:p>", if bold { " b=\"1\"" } else { "" }, x(t)));
        if s.head != Some(id) {
            run(&one_line(&n.text), true);
        }
        n.note.trim().lines().chain(more.iter().flat_map(|l| l.lines())).for_each(|l| run(l, false));
    }
    (!text.is_empty()).then(|| format!("{HEAD}\n<p:notes {NS}>{}<p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:notes>", frames(&text)))
}

pub(super) fn add(z: &mut Zip, n: usize, xml: &str) -> R<()> {
    z.add(&format!("ppt/notesSlides/notesSlide{n}.xml"), xml.as_bytes())?;
    z.add(
        &format!("ppt/notesSlides/_rels/notesSlide{n}.xml.rels"),
        format!(r#"{HEAD}
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/notesMaster" Target="../notesMasters/notesMaster1.xml"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slide" Target="../slides/slide{n}.xml"/></Relationships>"#).as_bytes(),
    )
}

/// Vorlage aller Notizenseiten; sie braucht ihre eigene Farbtabelle.
pub(super) fn master(z: &mut Zip) -> R<()> {
    let frames = frames(&format!("<a:p><a:r><a:rPr lang=\"{}\"/><a:t>{}</a:t></a:r></a:p>", language(), x(&word("Notizen"))));
    z.add("ppt/notesMasters/notesMaster1.xml", format!(r#"{HEAD}
<p:notesMaster {NS}>{frames}<p:clrMap bg1="lt1" tx1="dk1" bg2="lt2" tx2="dk2" accent1="accent1" accent2="accent2" accent3="accent3" accent4="accent4" accent5="accent5" accent6="accent6" hlink="hlink" folHlink="folHlink"/><p:notesStyle><a:lvl1pPr><a:defRPr sz="1200"><a:solidFill><a:schemeClr val="tx1"/></a:solidFill><a:latin typeface="+mn-lt"/></a:defRPr></a:lvl1pPr></p:notesStyle></p:notesMaster>"#).as_bytes())?;
    z.add("ppt/notesMasters/_rels/notesMaster1.xml.rels", format!(r#"{HEAD}
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/theme" Target="../theme/theme2.xml"/></Relationships>"#).as_bytes())?;
    z.add("ppt/theme/theme2.xml", THEME_XML.as_bytes())
}
