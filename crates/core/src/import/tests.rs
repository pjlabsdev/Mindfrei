use super::*;

#[test]
fn opml_import() {
    let m = opml(r#"<opml><head><title>T</title></head><body><outline text="A" _note="n"><outline text="A1"/></outline><outline text="B"/></body></opml>"#).unwrap();
    assert_eq!(m.nodes[m.root].text, "T");
    assert_eq!(m.count(), 4);
    assert_eq!(m.nodes[m.nodes[m.root].children[0]].note, "n");
}

#[test]
fn emmx_xml_uses_document_order_then_archive_order() {
    use std::io::Write;
    for (order, expected) in [("2;1", vec!["Z", "B", "A"]), ("", vec!["B", "A", "Z"])] {
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        let opts = zip::write::SimpleFileOptions::default();
        z.start_file("document.xml", opts).unwrap();
        write!(z, r#"<Document><Pages V="{order}"/></Document>"#).unwrap();
        for (id, name) in [(1, "B"), (3, "A"), (2, "Z")] {
            z.start_file(format!("Page/{id}.xml"), opts).unwrap();
            write!(z, r#"<Page Name="{name}"><Topic Text="Mitte"><Topic Text="Ast"/></Topic></Page>"#).unwrap();
        }
        let m = emmx(&z.finish().unwrap().into_inner(), "Test").unwrap();
        let titles: Vec<_> = std::iter::once(m.page_title.as_str()).chain(m.pages.iter().map(|p| p.title.as_str())).collect();
        assert_eq!(titles, expected);
    }
}

#[test]
fn emmx_keeps_first_nonempty_link() {
    let mut m = Map::new("Test");
    let root = m.root;
    let obj = serde_json::json!({"Hyper":{"hypers":[{"addr":" "},{"addr":"https://example.org"}]}});
    fill_node(&mut m, root, &obj, &|_| None);
    assert_eq!(m.nodes[root].link.as_deref(), Some("https://example.org"));
}

#[test]
fn foreign_formats() {
    // MindManager
    let mm = mmap_doc(r#"<ap:Map xmlns:ap="x"><ap:OneTopic><ap:Topic><ap:Text PlainText="Zentrale"/><ap:SubTopics><ap:Topic><ap:Text PlainText="A"/><ap:Hyperlink Url="https://a"/></ap:Topic></ap:SubTopics></ap:Topic></ap:OneTopic></ap:Map>"#);
    assert_eq!(mm.count(), 2);
    // EdrawMind-artig: flach mit ParentID
    let doc = parse_xml(r#"<Page><Shape ID="1"><Text><TextBlock>Mitte</TextBlock></Text></Shape><Shape ID="2" ParentID="1"><Text><TextBlock>Ast</TextBlock></Text></Shape><Shape ID="3" ParentID="2"><Text>Blatt</Text></Shape></Page>"#).unwrap();
    let e = edraw_from_doc(&doc, "x").unwrap();
    assert_eq!(e.nodes[e.root].text, "Mitte");
    assert_eq!(e.count(), 3);
    // EdrawMind-artig: verschachtelt
    let doc = parse_xml(r#"<Doc><Topic Text="Mitte"><Topic Text="A"><Topic Text="A1"/></Topic><Topic Text="B"/></Topic></Doc>"#).unwrap();
    assert_eq!(edraw_from_doc(&doc, "x").unwrap().count(), 4);
    // MindMup
    let m = mup(r#"{"formatVersion":3,"id":"root","ideas":{"1":{"title":"Mitte","ideas":{"1":{"title":"A"},"-1":{"title":"B"}}}}}"#).unwrap();
    assert_eq!(m.count(), 3);
    // altes XMind
    let x = xmind_xml(r#"<xmap-content><sheet><topic><title>M</title><children><topics type="attached"><topic><title>A</title></topic></topics></children></topic></sheet></xmap-content>"#).unwrap();
    assert_eq!(x.count(), 2);
}

fn mmap_doc(xml: &str) -> Map {
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    use std::io::Write;
    z.start_file("Document.xml", zip::write::SimpleFileOptions::default()).unwrap();
    z.write_all(xml.as_bytes()).unwrap();
    mmap(&z.finish().unwrap().into_inner()).unwrap()
}

#[test]
fn edraw_sublevel_and_ithoughts() {
    let doc = parse_xml(r#"<Page><Shape ID="1" Type="MainIdea"><SubLevel V="2;3"/><Text><tp>Mitte</tp></Text></Shape><Shape ID="2" Type="MainTopic"><SubLevel V="4"/><Text><tp>Ast A</tp></Text></Shape><Shape ID="3" Type="MainTopic"><Text><tp>Ast B</tp></Text></Shape><Shape ID="4" Type="SubTopic"><Text><tp>Blatt A1</tp></Text></Shape><Shape ID="9" Type="MMConnector"><Text><tp>Linie</tp></Text></Shape></Page>"#).unwrap();
    let m = edraw_from_doc(&doc, "x").unwrap();
    assert_eq!(m.nodes[m.root].text, "Mitte");
    assert_eq!(m.count(), 4);
    let a = m.nodes[m.root].children[0];
    assert_eq!(m.nodes[m.nodes[a].children[0]].text, "Blatt A1");

    let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    use std::io::Write;
    z.start_file("mapdata.xml", zip::write::SimpleFileOptions::default()).unwrap();
    z.write_all(br#"<iThoughts><topics><topic uuid="a" text="Mitte"><topic uuid="b" text="A"><topic uuid="c" text="A1"/></topic></topic></topics></iThoughts>"#).unwrap();
    let m = itmz(&z.finish().unwrap().into_inner()).unwrap();
    assert_eq!(m.nodes[m.root].text, "Mitte");
    assert_eq!(m.count(), 3);
}

#[test]
fn extremely_deep_files_are_refused() {
    // tiefer als jede Grenze (Gliederung: MAX_DEPTH, XML-Elemente: 8 je Ebene)
    let n = 8 * crate::model::MAX_DEPTH + 100;
    let opml = format!("<opml><body>{}{}</body></opml>", "<outline text=\"x\">".repeat(n), "</outline>".repeat(n));
    assert!(opml_text_guard(&opml));
    let xml = format!("<a>{}{}</a>", "<b>".repeat(n), "</b>".repeat(n));
    assert!(parse_xml(&xml).is_err());
}

fn opml_text_guard(t: &str) -> bool {
    opml(t).is_err()
}

#[test]
fn xmind8_xml_details() {
    let xml = r#"<xmap-content><sheet id="s1"><topic id="r"><title>Mitte</title><children><topics type="attached"><topic id="a" branch="folded"><title>A</title><marker-refs><marker-ref marker-id="priority-2"/></marker-refs><children><topics type="attached"><topic id="a1"><title>A1</title></topic></topics></children></topic><topic id="b"><title>B</title></topic></topics></children></topic><relationships><relationship end1="a" end2="b"><title>hängt ab</title></relationship></relationships></sheet><sheet id="s2"><title>Zweites</title><topic id="z"><title>Z</title></topic></sheet></xmap-content>"#;
    let m = xmind_xml(xml).unwrap();
    let a = m.nodes[m.root].children[0];
    assert!(m.nodes[a].folded);
    assert_eq!(m.nodes[a].icons, vec!["full-2".to_string()]);
    assert_eq!(m.arrows.len(), 1);
    let z = *m.nodes[m.root].children.last().unwrap();
    assert_eq!(m.nodes[z].text, "Zweites");
    assert!(m.nodes[z].free.is_some());
}

#[test]
fn opml_title_entity() {
    let m = opml(r#"<opml><head><title>A &amp; B</title></head><body><outline text="x"/><outline text="y"/></body></opml>"#).unwrap();
    assert_eq!(m.nodes[m.root].text, "A & B");
}

#[test]
fn binary_plist() {
    // {"canvas": {"mindMaps": [{"mainNode": {"title": "M", "subnodes": [{"title": "A"}]}}]}} – von Hand kodiert
    let mut objs: Vec<Vec<u8>> = Vec::new();
    let s = |t: &str| { let mut v = vec![0x50 | t.len() as u8]; v.extend(t.as_bytes()); v };
    // 0 root dict {canvas:1}
    objs.push(vec![0xD1, 2, 1]);
    objs.push(vec![0xD1, 3, 4]); // 1 canvas dict {mindMaps:4}
    objs.push(s("canvas")); // 2
    objs.push(s("mindMaps")); // 3
    objs.push(vec![0xA1, 5]); // 4 array [5]
    objs.push(vec![0xD1, 6, 7]); // 5 {mainNode:7}
    objs.push(s("mainNode")); // 6
    objs.push(vec![0xD2, 8, 9, 10, 11]); // 7 {title:10, subnodes:11}
    objs.push(s("title")); // 8
    objs.push(s("subnodes")); // 9
    objs.push(s("M")); // 10
    objs.push(vec![0xA1, 12]); // 11 [12]
    objs.push(vec![0xD1, 8, 13]); // 12 {title:13}
    objs.push(s("A")); // 13
    let mut b = b"bplist00".to_vec();
    let mut offs = Vec::new();
    for o in &objs { offs.push(b.len() as u8); b.extend(o); }
    let table = b.len();
    b.extend(&offs);
    let mut trailer = vec![0u8; 6];
    trailer.push(1); trailer.push(1);
    trailer.extend((objs.len() as u64).to_be_bytes());
    trailer.extend(0u64.to_be_bytes());
    trailer.extend((table as u64).to_be_bytes());
    b.extend(trailer);
    let v = bplist(&b).unwrap();
    let m = mindnode_value(&v).unwrap();
    assert_eq!(m.nodes[m.root].text, "M");
    assert_eq!(m.count(), 2);
}

#[test]
fn markdown_roundtrip_and_structure() {
    let md = "# Titel\n\nEinleitung als Notiz.\n\n## Kapitel 1\n\n- Punkt **a**\n  - Unter\n1. Nummer\n+ Plus\n\n### Unterkapitel\n\n- [Link](https://x.org)\n- **fett**\n\n## Kapitel 2\n";
    let m = markdown(md, "x");
    assert_eq!(m.nodes[m.root].text, "Titel");
    assert_eq!(m.nodes[m.root].note, "Einleitung als Notiz.");
    let k: Vec<_> = m.nodes[m.root].children.iter().map(|&c| m.nodes[c].text.clone()).collect();
    assert_eq!(k, vec!["Kapitel 1", "Kapitel 2"]);
    let k1 = m.nodes[m.root].children[0];
    let names: Vec<_> = m.nodes[k1].children.iter().map(|&c| m.nodes[c].text.clone()).collect();
    assert_eq!(names, vec!["Punkt a", "Nummer", "Plus", "Unterkapitel"]);
    let uk = *m.nodes[k1].children.last().unwrap();
    let l = m.nodes[uk].children[0];
    assert_eq!((m.nodes[l].text.as_str(), m.nodes[l].link.as_deref()), ("Link", Some("https://x.org")));
    assert!(m.nodes[m.nodes[uk].children[1]].bold);

    // eigener Export zurück
    let mut src = Map::new("Plan");
    let a = src.add_child(src.root, "A *wichtig*");
    src.nodes[a].note = "Notiz A".into();
    let a1 = src.add_child(a, "A1");
    src.nodes[a1].link = Some("https://example.com/a b".into());
    src.nodes[a1].note = "zwei\nZeilen".into();
    src.add_child(a1, "A1a");
    src.add_child(src.root, "B");
    let back = markdown(&crate::export::markdown(&src), "x");
    assert_eq!(back.count(), src.count());
    let a = back.nodes[back.root].children[0];
    assert_eq!(back.nodes[a].text, "A *wichtig*");
    assert_eq!(back.nodes[a].note, "Notiz A");
    let a1 = back.nodes[a].children[0];
    assert_eq!(back.nodes[a1].link.as_deref(), Some("https://example.com/a b"));
    assert_eq!(back.nodes[a1].note, "zwei\nZeilen");
}

#[test]
fn markdown_code_and_underlined_headings() {
    // `#` im Codeblock ist keine Überschrift: die eine oberste Überschrift bleibt das zentrale Thema
    let m = markdown("# Plan\n\n## A\n- a1\n\n```sh\n# Kommentar\n- keine Liste\n```\n## B\n", "x");
    assert_eq!(m.nodes[m.root].text, "Plan");
    let k: Vec<_> = m.nodes[m.root].children.iter().map(|&c| m.nodes[c].text.clone()).collect();
    assert_eq!(k, vec!["A", "B"]);
    let a = m.nodes[m.root].children[0];
    assert_eq!(m.nodes[a].children.len(), 1);
    // Code wird zur Notiz des Punkts davor
    assert!(m.nodes[m.nodes[a].children[0]].note.contains("# Kommentar"));

    // unterstrichene Überschriften
    let m = markdown("Titel\n=====\n\nEinleitung\n\nKapitel\n-------\n- Punkt\n\n2024 Rückblick\n--------------\n", "x");
    assert_eq!(m.nodes[m.root].text, "Titel");
    assert_eq!(m.nodes[m.root].note, "Einleitung");
    let k: Vec<_> = m.nodes[m.root].children.iter().map(|&c| m.nodes[c].text.clone()).collect();
    assert_eq!(k, vec!["Kapitel", "2024 Rückblick"]);
    assert_eq!(m.nodes[m.nodes[m.root].children[0]].children.len(), 1);
}

#[test]
fn markdown_import() {
    let m = outline("# Plan\n## Ziele\n- Umsatz\n## Risiken\n", "x");
    assert_eq!(m.nodes[m.root].text, "Plan");
    assert_eq!(m.count(), 4);
}

#[test]
fn mindmup_with_odd_keys_opens() {
    let ideas: Vec<String> = (0..60).map(|i| format!(r#""{}":{{"title":"P{i}"}}"#, match i % 8 {
        0 => ["nan", "NaN", "-nan", "+nan", "NAN", "nAn", "-NaN", "+NaN"][i / 8].to_string(),
        _ => (60 - i).to_string(),
    })).collect();
    let m = mup(&format!(r#"{{"ideas":{{"1":{{"title":"M","ideas":{{{}}}}}}}}}"#, ideas.join(","))).unwrap();
    assert!(m.count() > 40);
}

#[test]
fn a_tab_after_the_hash_is_a_heading_too() {
    let m = markdown("#\tMitte\n## Ast\n- Blatt\n", "x");
    assert_eq!(m.nodes[m.root].text, "Mitte");
    assert_eq!(m.nodes[m.nodes[m.root].children[0]].text, "Ast");
}

/// Auszeichnung gilt nur für einen ganzen Punkt, Links stehen auch neben Klammern und haben Klammern im Ziel.
#[test]
fn markdown_marks_and_links_inside_a_line() {
    let show = |t: &str| {
        let (text, bold, italic, strike, link) = super::markdown::md_inline(t);
        (text, [bold, italic, strike].map(|b| b as u8), link.unwrap_or_default())
    };
    for (from, text, marks, link) in [
        ("**a** und **b**", "a und b", [0, 0, 0], ""),
        ("~~a~~ b ~~c~~", "a b c", [0, 0, 0], ""),
        ("***alles***", "alles", [1, 1, 0], ""),
        ("~~**weg**~~", "weg", [1, 0, 1], ""),
        ("Punkt [1] siehe [Link](http://x.de)", "Punkt [1] siehe Link", [0, 0, 0], "http://x.de"),
        ("[Wiki](https://x.de/A_(B))", "Wiki", [0, 0, 0], "https://x.de/A_(B)"),
        ("[a [b] c](<http://x/a b>)", "a [b] c", [0, 0, 0], "http://x/a b"),
        ("![Bild](b.png) Text", "Bild Text", [0, 0, 0], "b.png"),
        ("\\[x\\](y)", "[x](y)", [0, 0, 0], ""),
        ("\\~\\~s\\~\\~", "~~s~~", [0, 0, 0], ""),
        ("offen [x", "offen [x", [0, 0, 0], ""),
        ("[ü](", "[ü](", [0, 0, 0], ""),
        ("**", "**", [0, 0, 0], ""),
    ] {
        assert_eq!(show(from), (text.to_string(), marks, link.to_string()), "{from}");
    }
}

/// Text mit Zeichen, die in Markdown und HTML etwas bedeuten, kommt nach Export und Import gleich zurück.
#[test]
fn odd_text_survives_markdown_and_html() {
    let texts = ["**a** und **b**", "[x](y)", "Punkt [1] (2)", "~~s~~", "_x_", "a\\b", "`x`", "<b>", "C#", "![x](y)", "a * b"];
    let mut m = Map::new("Mitte");
    for t in texts {
        m.add_child(m.root, t);
    }
    for back in [markdown(&crate::export::markdown(&m), "x"), crate::more::from_html(&crate::export::html(&m), "x")] {
        let got: Vec<&str> = back.nodes[back.root].children.iter().map(|&c| back.nodes[c].text.as_str()).collect();
        assert_eq!(got, texts);
    }
}

#[test]
fn markdown_front_matter_and_rules_are_no_points() {
    let m = markdown("---\ntitle: Vorspann\ntags:\n  - a\n---\nPlan\n====\n\nText\n\n* * *\n- eins\n\n___\n", "x");
    let r = &m.nodes[m.root];
    assert_eq!(r.text, "Plan");
    assert_eq!(r.note, "title: Vorspann\ntags:\n  - a\nText");
    assert_eq!(r.children.len(), 1);
    assert_eq!(m.nodes[r.children[0]].text, "eins");
    // ohne Ende ist es eine gewöhnliche Trennlinie
    assert_eq!(markdown("---\n# A\n- b\n", "x").count(), 2);
}

#[test]
fn xmind_pictures_formulas_and_inner_links() {
    use std::io::Write;
    let mut png = std::io::Cursor::new(Vec::new());
    image::RgbImage::from_pixel(4, 3, image::Rgb([9, 0, 0])).write_to(&mut png, image::ImageFormat::Png).unwrap();
    let pack = |name: &str, content: &str| {
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        for (n, b) in [(name, content.as_bytes()), ("resources/a.png", png.get_ref())] {
            z.start_file(n, zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(b).unwrap();
        }
        z.finish().unwrap().into_inner()
    };
    let new = pack("content.json", r##"[{"rootTopic":{"id":"r","title":"M","children":{"attached":[
        {"id":"a","title":"A","href":"xmind:#b","image":{"src":"xap:resources/a.png"},"extensions":[{"provider":"org.xmind.ui.mathJax","content":{"content":"x^2"}}]},
        {"id":"b","title":"B","href":"xmind:#fehlt","image":{"src":"xap:resources/fehlt.png"}}]}}}]"##);
    let old = pack("content.xml", r##"<xmap-content><sheet><topic id="r"><title>M</title><children><topics type="attached">
        <topic id="a" xlink:href="xmind:#b"><title>A</title><xhtml:img xhtml:src="xap:resources/a.png"/></topic><topic id="b"><title>B</title></topic></topics></children></topic></sheet></xmap-content>"##);
    for bytes in [new, old] {
        let m = xmind(&bytes).unwrap();
        let (a, b) = (&m.nodes[m.nodes[m.root].children[0]], &m.nodes[m.nodes[m.root].children[1]]);
        assert!(a.image.as_deref().is_some_and(|i| i.starts_with("data:image/png")));
        assert!(b.image.is_none() && !b.uid.is_empty());
        assert_eq!(a.link, Some(format!("#{}", b.uid)));
        // und wieder hinaus: Bild, Formel und Link bleiben, auch auf der zweiten Seite
        let out = crate::office::xmind_pages(&[("1".into(), &m), ("2".into(), &m)]).unwrap();
        let back = xmind(&out).unwrap();
        let with = |i: &&crate::model::Node| i.text == "A";
        assert_eq!(back.nodes.iter().filter(with).count(), 2);
        for n in back.nodes.iter().filter(with) {
            assert_eq!((&n.image, &n.formula), (&a.image, &a.formula));
            let to = back.nodes.iter().find(|x| n.link == Some(format!("#{}", x.uid))).unwrap();
            assert_eq!((to.text.as_str(), to.parent), ("B", n.parent));
        }
    }
}

#[test]
fn markdown_written_elsewhere_reads_like_text() {
    let md = "# Plan\n\nMit **fett** und `code`.\n\n- **Titel:** ein langer Satz, der\n  hier *weitergeht*\n- [Seite](https://a.de \"Hinweis\") und mehr\n- eins  \n  zwei\n- drei\\\n  vier\n\n  ein Absatz\n\n## Zahlen\n\n| A | **B** |\n|---|:-:|\n| 1 | 2 \\| 3 |\n| 4 |\n\n| kein | Kopf |\n\nEnde\n";
    let m = markdown(md, "x");
    let n = |id: usize| &m.nodes[id];
    assert_eq!(n(m.root).note, "Mit fett und code.");
    let top = &n(m.root).children;
    let texts: Vec<&str> = top.iter().map(|&c| n(c).text.as_str()).collect();
    assert_eq!(texts, ["Titel: ein langer Satz, der hier weitergeht", "Seite und mehr", "eins\nzwei", "drei\nvier", "Zahlen"]);
    assert_eq!(n(top[1]).link.as_deref(), Some("https://a.de"));
    assert_eq!(n(top[3]).note, "ein Absatz");
    assert_eq!(n(top[4]).table, Some(vec![vec!["A".into(), "B".into()], vec!["1".into(), "2 | 3".into()], vec!["4".into(), String::new()]]));
    assert_eq!(n(top[4]).note, "| kein | Kopf |\nEnde");
}

#[test]
fn own_markdown_keeps_tables_and_entities() {
    let mut m = Map::new("A &amp; B, R&D; <br>");
    let r = m.root;
    let a = m.add_child(r, "**nicht fett** `x` \\");
    let b = m.add_child(a, "Tabelle");
    m.nodes[b].table = Some(vec![vec!["Kopf".into(), String::new()], vec!["eins\nzwei".into(), "a|b *c* \\".into()]]);
    let c = m.add_child(b, "| kein Kopf | \\");
    let back = markdown(&crate::export::markdown(&m), "x");
    assert_eq!(back.nodes[back.root].text, m.nodes[r].text);
    for id in [a, b, c] {
        assert_eq!((&back.nodes[id].text, &back.nodes[id].table), (&m.nodes[id].text, &m.nodes[id].table));
    }
}

#[test]
fn opml_from_outliners_has_no_tags_and_keeps_ticks() {
    let m = opml(r#"<opml><body><outline text="&lt;b&gt;A&lt;/b&gt; &amp;amp; B" _note="x &lt;a href=&quot;https://a.de&quot;&gt;y&lt;/a&gt;"><outline text="fertig" _complete="true"/><outline text="1 &lt; 2"/></outline></body></opml>"#).unwrap();
    let kids = &m.nodes[m.root].children;
    assert_eq!((m.nodes[m.root].text.as_str(), m.nodes[m.root].note.as_str()), ("A & B", "x y"));
    assert_eq!((m.nodes[kids[0]].attr(crate::model::TASK_PROGRESS), m.nodes[kids[1]].text.as_str()), (Some("100"), "1 < 2"));
    let again = opml(&crate::export::opml(&m)).unwrap();
    assert_eq!(again.nodes[kids[0]].attr(crate::model::TASK_PROGRESS), Some("100"));
}

#[test]
fn pasted_checkboxes_become_tasks() {
    let list = crate::engine::parse_outline("- [ ] offen\n- [x] **fertig:** ja\n\u{2611} auch\n[x] kein Punkt");
    let got: Vec<_> = list.iter().map(|m| (m.nodes[0].text.as_str(), m.nodes[0].attr(crate::model::TASK_PROGRESS))).collect();
    assert_eq!(got, [("offen", Some("0")), ("fertig: ja", Some("100")), ("auch", Some("100")), ("[x] kein Punkt", None)]);
}

#[test]
fn markdown_brings_its_pictures() {
    let m = markdown("# M\n\n![Logo](bilder/mein%20logo.png)\n\n- ![Foto](foto.JPG) Text\n- [[Seite|Anzeige]] und [[Zwei]]\n- ![[skizze.png|300]]\n- ![Netz](https://a.de/b.png)\n- [a [[b]] c\n", "x");
    let n: Vec<_> = m.preorder().into_iter().map(|i| (m.nodes[i].text.as_str(), m.nodes[i].image.as_deref(), m.nodes[i].link.as_deref())).collect();
    assert_eq!(n, [
        ("M", Some("bilder/mein logo.png"), None),
        ("Foto Text", Some("foto.JPG"), None),
        ("Anzeige und Zwei", None, None),
        ("", Some("skizze.png"), None),
        ("Netz", None, Some("https://a.de/b.png")),
        ("[a b c", None, None),
    ]);
}
