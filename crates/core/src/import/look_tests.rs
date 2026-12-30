use super::*;
use crate::look::{caps, strike, underline, Caps, Strike, Underline};
use crate::model::Node;

fn zip(files: &[(&str, &str)]) -> Vec<u8> {
    use std::io::Write;
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (name, text) in files {
        z.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(text.as_bytes()).unwrap();
    }
    z.finish().unwrap().into_inner()
}

fn topic<'a>(m: &'a Map, text: &str) -> &'a Node {
    m.nodes.iter().find(|n| n.text == text).unwrap_or_else(|| panic!("„{text}“ fehlt"))
}

#[test]
fn xmind_topics_bring_their_format() {
    let json = r##"[{"title":"M","theme":{"mainTopic":{"properties":{"fo:font-size":"20pt"}}},"rootTopic":{"title":"Z","style":{"id":"a","properties":{"fo:font-weight":400}},"children":{"attached":[
        {"title":"A","style":{"properties":{"fo:color":"#C00000FF","svg:fill":"#333333","fo:font-weight":"700","fo:font-style":"italic","fo:font-family":"Lato","fo:font-size":"30pt","fo:text-decoration":" underline line-through","fo:text-transform":"uppercase"}},
         "children":{"attached":[{"title":"B","style":{"properties":{"fo:font-size":"14pt","svg:fill":"#25548A00","fo:color":"none"}}}]}},
        {"title":"C","style":{"properties":"kaputt"}}]}}}]"##;
    let m = xmind(&zip(&[("content.json", json)])).unwrap();
    assert!(topic(&m, "Z").not_bold);
    let n = topic(&m, "A");
    assert_eq!((n.text_color.as_deref(), n.background.as_deref(), n.bold, n.italic), (Some("#c00000"), Some("#333333"), true, true));
    assert_eq!((n.font.as_deref(), n.font_scale, underline(n), strike(n), caps(n)), (Some("Lato"), Some(1.5), Some(Underline::Single), Some(Strike::Single), Some(Caps::All)));
    for t in ["B", "C"] {
        let n = topic(&m, t);
        assert_eq!((n.text_color.as_deref(), n.background.as_deref(), n.font_scale, n.bold), (None, None, None, false), "{t}");
    }
}

#[test]
fn old_xmind_files_keep_the_format_in_another_part() {
    let content = r#"<xmap-content xmlns="x"><sheet id="s"><topic id="t"><title>Z</title><children><topics type="attached"><topic id="u" style-id="s1"><title>A</title></topic><topic style-id="fehlt"><title>B</title></topic></topics></children></topic></sheet></xmap-content>"#;
    let styles = r##"<xmap-styles xmlns="x" xmlns:fo="f" xmlns:svg="v"><styles><style id="s1" type="topic"><topic-properties fo:color="#C00000" fo:font-size="20pt" fo:font-weight="bold" svg:fill="#FFF2CC"/></style></styles></xmap-styles>"##;
    let m = xmind(&zip(&[("styles.xml", styles), ("content.xml", content)])).unwrap();
    let n = topic(&m, "A");
    assert_eq!((n.text_color.as_deref(), n.background.as_deref(), n.bold, n.font_scale), (Some("#c00000"), Some("#fff2cc"), true, None));
    assert_eq!(topic(&m, "B").text_color, None);
}

#[test]
fn mindmanager_topics_bring_their_format() {
    let xml = r#"<ap:Map xmlns:ap="x"><ap:OneTopic><ap:Topic><ap:Text PlainText="Z"><ap:Font/></ap:Text><ap:SubTopics>
        <ap:Topic><ap:SubTopics><ap:Topic><ap:Text PlainText="B"><ap:Font Size="10." Color="ff000000"/></ap:Text></ap:Topic></ap:SubTopics><ap:Text PlainText="A"><ap:Font Color="ffc00000" Size="24." Name="Lato" Bold="false" Italic="true" Underline="true" Strikethrough="false"/></ap:Text><ap:Color FillColor="ffcccccc" LineColor="ff000000"/></ap:Topic>
        <ap:Topic><ap:Text PlainText="C"/><ap:Color FillColor="00ffffff"/></ap:Topic></ap:SubTopics></ap:Topic></ap:OneTopic>
        <ap:StyleGroup><ap:RootSubTopicDefaultsGroup Level="0"><ap:DefaultText><ap:Font Size="16."/></ap:DefaultText></ap:RootSubTopicDefaultsGroup></ap:StyleGroup></ap:Map>"#;
    let m = mmap(&zip(&[("Document.xml", xml)])).unwrap();
    let n = topic(&m, "A");
    assert_eq!((n.text_color.as_deref(), n.background.as_deref(), n.not_bold, n.italic), (Some("#c00000"), Some("#cccccc"), true, true));
    assert_eq!((n.font.as_deref(), n.font_scale, underline(n), strike(n)), (Some("Lato"), Some(1.5), Some(Underline::Single), None));
    for t in ["Z", "B", "C"] {
        let n = topic(&m, t);
        assert_eq!((n.text_color.as_deref(), n.background.as_deref(), n.font_scale, n.not_bold), (None, None, None, false), "{t}");
    }
}

/// Was der eigene Export schreibt, kommt beim Öffnen genauso zurück.
#[test]
fn own_files_keep_the_format() {
    let mut m = Map::new("Z");
    let a = m.add_child(m.root, "A");
    let b = m.add_child(a, "B");
    let c = m.add_child(b, "C");
    m.add_child(c, "Schlicht");
    m.nodes[a].not_bold = true;
    for id in [a, b, c] {
        let n = &mut m.nodes[id];
        (n.italic, n.font_scale, n.font, n.text_color) = (true, Some(1.5), Some("Lato".into()), Some("#c00000".into()));
        crate::look::set_underline(n, Some(Underline::Single));
        crate::look::set_strike(n, Some(Strike::Single));
    }
    m.nodes[c].background = Some("#1f3a93".into());
    let look = |n: &Node| (n.bold, n.not_bold, n.italic, n.font.clone(), n.text_color.clone(), n.background.clone(), n.font_scale, underline(n), strike(n));
    for back in [xmind(&crate::office::xmind(&m).unwrap()).unwrap(), mmap(&crate::office::mmap(&m).unwrap()).unwrap()] {
        for n in &m.nodes {
            assert_eq!(look(n), look(topic(&back, &n.text)), "{}", n.text);
        }
    }
}
