use super::super::tests::docx;
use super::*;
use crate::look::{caps, letter_spacing, strike, underline, Caps, Strike, Underline};

const STYLES: &str = r#"<w:docDefaults><w:rPrDefault><w:rPr><w:sz w:val="22"/></w:rPr></w:rPrDefault></w:docDefaults>
    <w:style w:type="paragraph" w:default="1" w:styleId="Standard"><w:name w:val="Normal"/></w:style>
    <w:style w:type="paragraph" w:styleId="berschrift1"><w:name w:val="heading 1"/><w:basedOn w:val="Standard"/><w:rPr><w:b/><w:color w:val="0F4761"/><w:sz w:val="40"/></w:rPr></w:style>
    <w:style w:type="paragraph" w:styleId="berschrift2"><w:name w:val="heading 2"/><w:basedOn w:val="berschrift1"/></w:style>
    <w:style w:type="character" w:styleId="berschrift1Zchn"><w:name w:val="Überschrift 1 Zchn"/><w:link w:val="berschrift1"/><w:rPr><w:color w:val="0F4761"/><w:sz w:val="40"/></w:rPr></w:style>
    <w:style w:type="character" w:styleId="Fett"><w:name w:val="Strong"/><w:rPr><w:b/></w:rPr></w:style>
    <w:style w:type="character" w:styleId="Laut"><w:name w:val="Laut"/><w:basedOn w:val="Fett"/><w:rPr><w:color w:val="C00000"/></w:rPr></w:style>
    <w:style w:type="character" w:styleId="Hyperlink"><w:name w:val="Hyperlink"/><w:rPr><w:color w:val="0563C1"/><w:u w:val="single"/></w:rPr></w:style>"#;

fn r(look: &str, text: &str) -> String {
    format!("<w:r><w:rPr>{look}</w:rPr><w:t xml:space=\"preserve\">{text}</w:t></w:r>")
}

/// Themen unter einem gemeinsamen Titel, je Absatz (Vorlage und weitere Angaben, Textstücke) eines
fn open(paras: &[(&str, String)]) -> Map {
    let body: String = paras.iter().map(|(ppr, runs)| format!("<w:p><w:pPr>{ppr}</w:pPr>{runs}</w:p>")).collect();
    from_docx(&docx(&body, STYLES, r#"<Relationship Id="r1" Target="https://example.org"/>"#), "Datei").unwrap()
}

fn topic<'a>(m: &'a Map, text: &str) -> &'a crate::model::Node {
    m.nodes.iter().find(|n| n.text == text).unwrap_or_else(|| panic!("„{text}“ fehlt"))
}

const H1: &str = r#"<w:pStyle w:val="berschrift1"/>"#;
const H2: &str = r#"<w:pStyle w:val="berschrift2"/>"#;

#[test]
fn a_topic_brings_the_format_of_its_whole_text() {
    let all = r#"<w:rFonts w:ascii="Lato"/><w:i/><w:smallCaps/><w:dstrike/><w:color w:val="C00000"/><w:spacing w:val="30"/><w:sz w:val="80"/><w:u w:val="wave"/><w:shd w:val="clear" w:color="auto" w:fill="FFF2CC"/>"#;
    let m = open(&[
        (H1, r("", "Eins")),
        (H1, r(all, "Zwei") + &r("", " ") + &r(all, "Wörter")),
        (H2, r("<w:b/>", "Ein fettes") + &r("", " Wort")),
        (H2, r(r#"<w:rStyle w:val="Laut"/>"#, "Vorlage")),
        (H2, r(r#"<w:rStyle w:val="berschrift1Zchn"/>"#, "Überschrift")),
        (H2, r(r#"<w:b w:val="0"/><w:highlight w:val="yellow"/><w:shd w:val="clear" w:fill="00B0F0"/><w:caps/><w:strike/><w:strike w:val="0"/><w:u w:val="none"/>"#, "Marker")),
        (r#"<w:pStyle w:val="berschrift2"/><w:shd w:val="clear" w:color="auto" w:fill="E2EFD9"/>"#, r("", "Schattiert")),
    ]);
    let n = topic(&m, "Zwei Wörter");
    assert_eq!((n.font.as_deref(), n.italic, n.bold, n.font_scale), (Some("Lato"), true, false, Some(2.0)));
    assert_eq!((caps(n), strike(n), underline(n), letter_spacing(n)), (Some(Caps::Small), Some(Strike::Double), Some(Underline::Wavy), 1.5));
    assert_eq!((n.text_color.as_deref(), n.background.as_deref()), (Some("#c00000"), Some("#fff2cc")));
    // Farbe, Größe und Fett der Vorlage zeigt in der Map die Ebene; ein einzelnes fettes Wort zählt nicht
    for t in ["Eins", "Ein fettes Wort", "Überschrift"] {
        let n = topic(&m, t);
        assert_eq!((n.bold, n.not_bold, n.font_scale, n.text_color.as_deref()), (false, false, None, None), "{t}");
    }
    let n = topic(&m, "Vorlage");
    assert_eq!((n.bold, n.text_color.as_deref()), (true, Some("#c00000")));
    let n = topic(&m, "Marker");
    assert_eq!((n.background.as_deref(), caps(n), strike(n), underline(n)), (Some("#ffff00"), Some(Caps::All), None, None));
    assert_eq!(topic(&m, "Schattiert").background.as_deref(), Some("#e2efd9"));
}

#[test]
fn links_and_the_colors_of_paper_are_no_format() {
    let link = |look: &str| format!("<w:hyperlink r:id=\"r1\">{}</w:hyperlink>", r(look, "Seite"));
    let m = open(&[
        (H1, r(r#"<w:color w:val="000000"/><w:shd w:val="clear" w:fill="FFFFFF"/>"#, "Schwarz auf Weiß")),
        (H1, r(r#"<w:color w:val="auto"/><w:shd w:val="clear" w:fill="auto"/><w:rFonts w:ascii="Lato" w:asciiTheme="minorHAnsi"/>"#, "Automatisch")),
        (H2, link(r#"<w:rStyle w:val="Hyperlink"/><w:i/>"#)),
        (H2, link(r#"<w:color w:val="1155CC"/><w:u w:val="single"/>"#).replace("Seite", "Andere")),
    ]);
    for t in ["Schwarz auf Weiß", "Automatisch", "Seite", "Andere"] {
        let n = topic(&m, t);
        assert_eq!((n.text_color.as_deref(), n.background.as_deref(), underline(n), n.font.as_deref()), (None, None, None, None), "{t}");
    }
    assert!(topic(&m, "Seite").italic);
}

/// Was der eigene Export schreibt, kommt beim Öffnen genauso zurück.
#[test]
fn own_word_files_keep_the_format() {
    use crate::engine::Session;
    use serde_json::json;
    let mut m = Map::new("Mitte");
    let a = m.add_child(m.root, "Schlicht");
    let ids: Vec<NodeId> = (0..5).scan(a, |at, i| Some(std::mem::replace(at, m.add_child(*at, &format!("Punkt {i}"))))).skip(1).collect();
    let b = m.add_child(m.root, "Nicht fett");
    let mut s = Session::new(m);
    s.execute("node.font", json!({"id": b, "bold": false, "family": "Lato", "color": "#c00000"})).unwrap();
    for (i, &id) in ids.iter().enumerate() {
        let kind = ["single", "words", "double", "thick", "dotted"][i];
        s.execute("node.font", json!({"id": id, "bold": true, "italic": i % 2 == 0, "underline": kind, "scale": 1.5, "letterSpacing": 2, "caps": "all", "strike": "single"})).unwrap();
        s.map.nodes[id].set_attr(crate::model::TASK_OWNER, Some("Ada"));
    }
    s.execute("format.marker", json!({"id": ids[0], "color": "#1f3a93"})).unwrap();
    let m = from_docx(&crate::office::docx(&s.map).unwrap(), "Datei").unwrap();
    for n in &s.map.nodes {
        let back = topic(&m, &n.text);
        let look = |n: &crate::model::Node| (n.bold, n.not_bold, n.italic, n.font.clone(), n.text_color.clone(), n.background.clone(), underline(n), strike(n), caps(n), letter_spacing(n));
        assert_eq!(look(n), look(back), "{}", n.text);
        assert!((n.font_scale.unwrap_or(1.0) - back.font_scale.unwrap_or(1.0)).abs() < 0.03, "{}: {:?}", n.text, back.font_scale);
        assert_eq!(n.attr(crate::model::TASK_OWNER), back.attr(crate::model::TASK_OWNER));
    }
}
