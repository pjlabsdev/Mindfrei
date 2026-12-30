use super::*;

#[test]
fn styles_and_unknown_kept() {
    let xml = r#"<map version="freeplane 1.9.13"><node TEXT="Wurzel" ID="r" CREATED="1"><hook NAME="MapStyle"><map_styles><stylenode LOCALIZED_TEXT="x"><font BOLD="true"/><icon BUILTIN="idea"/></stylenode></map_styles></hook><richcontent TYPE="DETAILS"><html><body><p>d</p></body></html></richcontent><node TEXT="A" POSITION="right"/><node TEXT="B" POSITION="right"/></node></map>"#;
    let m = parse(xml).unwrap();
    let r = &m.nodes[m.root];
    assert!(!r.bold && r.icons.is_empty() && r.note.is_empty());
    assert_eq!(r.raw_xml.len(), 2);
    assert!(m.nodes.iter().filter(|n| n.parent == Some(m.root)).all(|n| n.side == Side::Right));
    let out = write(&m);
    assert!(out.contains("<map_styles>") && out.contains("TYPE=\"DETAILS\"") && out.contains("CREATED=\"1\""));
    let m2 = parse(&out).unwrap();
    assert_eq!(m2.nodes[m2.root].raw_xml.len(), 2);
}

#[test]
fn bent_lines_kept() {
    let mut m = Map::new("R");
    let a = m.add_child(m.root, "A");
    let b = m.add_child(a, "B");
    m.nodes[b].bend = Some([(12.0, -4.5), (-30.0, 8.0)]);
    m.nodes[b].uid = "b".into();
    m.nodes[a].uid = "a".into();
    m.arrows.push(crate::model::Arrow { from: a, to: b, label: String::new(), color: None, bend: Some([(1.0, 2.0), (3.0, 4.0)]), look: None });
    let back = parse(&write(&m)).unwrap();
    let bb = back.nodes.iter().position(|n| n.text == "B").unwrap();
    assert_eq!(back.nodes[bb].bend, Some([(12.0, -4.5), (-30.0, 8.0)]));
    assert_eq!(back.arrows[0].bend, Some([(1.0, 2.0), (3.0, 4.0)]));
    assert!(decode_bend("1;2;x;4").is_none() && decode_bend("NaN;1;2;3").is_none());
}

#[test]
fn extreme_font_sizes_survive_saving() {
    // kleinste und größte Größe auf jeder Ebene: nach Speichern und Öffnen dieselbe Größe
    let mut s = crate::engine::Session::default();
    s.execute("node.addChild", serde_json::json!({"text": "A"})).unwrap();
    s.execute("node.addChild", serde_json::json!({"text": "A1"})).unwrap();
    let ids = [s.map.root, s.resolve_path("0").unwrap(), s.resolve_path("0/0").unwrap()];
    for pt in [1.0f32, 6.0, 11.5, 96.0, 400.0] {
        for &id in &ids {
            s.execute("node.font", serde_json::json!({"id": id, "size": pt})).unwrap();
        }
        let back = parse(&write(&s.map)).unwrap();
        for (d, &id) in ids.iter().enumerate() {
            let got = back.nodes[id].font_scale.unwrap_or(1.0) * crate::model::base_font_size(d);
            assert!((got - pt).abs() < 0.05, "Ebene {d}: {got} statt {pt}");
        }
    }
    // „größer“ macht nie kleiner, „kleiner“ nie größer
    for v in (2..=800).map(|v| v as f32 / 2.0) {
        assert!(crate::model::font_step(v, 1) >= v && crate::model::font_step(v, -1) <= v, "{v}");
    }
    let run = |from: f32, d: i64| (1..=5).map(|n| crate::model::font_step(from, d * n)).collect::<Vec<_>>();
    assert_eq!(run(48.0, 1), [72.0, 80.0, 90.0, 100.0, 110.0]);
    assert_eq!(run(100.0, -1), [90.0, 80.0, 72.0, 48.0, 36.0]);
    assert_eq!(run(5.0, 1), [6.0, 7.0, 8.0, 9.0, 10.0]);
    assert_eq!(run(9.0, -1), [8.0, 7.0, 6.0, 5.0, 4.0]);
    assert_eq!((crate::model::font_step(396.0, 1), crate::model::font_step(400.0, 1), crate::model::font_step(1.0, -1)), (400.0, 400.0, 1.0));
}

#[test]
fn exact_font_size() {
    let mut m = Map::new("R");
    let a = m.add_child(m.root, "A");
    let b = m.add_child(a, "B");
    m.nodes[b].font_scale = Some(10.0 / 14.0);
    let c = m.add_child(a, "C");
    m.nodes[c].font_scale = Some(11.0 / 14.0);
    let back = parse(&write(&m)).unwrap();
    let f = |i: usize| back.nodes[i].font_scale.unwrap() * 14.0;
    assert!((f(b) - 10.0).abs() < 0.01 && (f(c) - 11.0).abs() < 0.01);
}

#[test]
fn truncated_and_two_roots() {
    assert!(parse(r#"<map version="1.0.1"><node TEXT="A"><node TEXT="B">"#).is_err());
    let m = parse(r#"<map><node TEXT="A"/><node TEXT="B"/></map>"#).unwrap();
    assert_eq!(m.nodes[m.root].text, "A");
    let b = m.nodes[m.root].children[0];
    assert!(m.nodes[b].free.is_some_and(|(_, y)| y > 100.0));
}

#[test]
fn malformed_files_do_not_panic_or_lose_data() {
    assert!(parse("<map><node TEXT=\"a\"/><mindfrei_page</mindfrei_page></map>").is_err());
    assert!(parse("<map><node TEXT=\"A\"><node TEXT=\"B\"><richcontent TYPE=\"NOTE\"><html><body><p>x").is_err());
    let m = parse("<map><node TEXT=\"A\" HGAP_QUANTITY=\"NaN pt\"><node TEXT=\"B\" FREE=\"true\"><node TEXT=\"C\" FREE=\"true\" HGAP_QUANTITY=\"30\"/></node></node></map>").unwrap();
    let c = m.nodes.iter().position(|n| n.text == "C").unwrap();
    assert!(m.nodes[c].free.is_none());
    assert_eq!(m.nodes[c].offset, Some((30.0, 0.0)));
    // lange Folgen von „&“ ohne Entität sind schnell
    let t = std::time::Instant::now();
    let _ = unescape(&format!("{};", "&".repeat(200_000)));
    assert!(t.elapsed().as_secs() < 2);
}

#[test]
fn note_keeps_blank_lines_and_indent() {
    let mut m = Map::new("A");
    m.nodes[0].note = "a\n\n    code".into();
    let back = parse(&write(&m)).unwrap();
    assert_eq!(back.nodes[back.root].note, "a\n\n    code");
    // Freeplane-HTML mit Einrückung bleibt sauber
    let f = parse("<map><node TEXT=\"A\"><richcontent TYPE=\"NOTE\"><html>\n  <body>\n    <p>\n      eins\n    </p>\n    <p>\n      zwei\n    </p>\n  </body>\n</html></richcontent></node></map>").unwrap();
    assert_eq!(f.nodes[f.root].note, "eins\nzwei");
}

#[test]
fn control_chars_escaped() {
    let mut m = Map::new("a\u{b}b\u{1}c");
    m.add_child(0, "x\ty");
    let out = write(&m);
    assert!(!out.chars().any(|c| (c as u32) < 0x20 && c != '\n'));
    let m2 = parse(&out).unwrap();
    assert_eq!(m2.nodes[m2.root].text, "a\nbc");
}

const SAMPLE: &str = r##"<map version="1.0.1">
<node ID="n1" TEXT="NISG 2026 &amp; Co">
  <font NAME="Montserrat" SIZE="16" BOLD="true"/>
  <node ID="n2" TEXT="Lactosan" POSITION="right" COLOR="#ffffff" BACKGROUND_COLOR="#C5151B"><edge COLOR="#C5151B"/>
    <node ID="n3" TEXT="Konzern" BACKGROUND_COLOR="#f7dcdc" LINK="https://example.com/?a=1&amp;b=2"/>
    <node ID="n4"><richcontent TYPE="NODE"><html><body><p>Mehrzeilig</p></body></html></richcontent>
      <richcontent TYPE="NOTE"><html><body><p>Eine Notiz &amp; mehr</p><p>Zweite Zeile</p></body></html></richcontent>
    </node>
  </node>
  <node ID="n5" TEXT="Strafen" POSITION="left" FOLDED="true"><node TEXT="bis 10 Mio. &#x20ac;"/></node>
</node>
</map>"##;

#[test]
fn parse_sample() {
    let m = parse(SAMPLE).unwrap();
    assert_eq!(m.nodes[m.root].text, "NISG 2026 & Co");
    assert!(m.nodes[m.root].bold);
    assert_eq!(m.count(), 6);
    let lac = m.nodes[m.root].children[0];
    assert_eq!(m.nodes[lac].color.as_deref(), Some("#C5151B"));
    assert_eq!(m.nodes[lac].background.as_deref(), Some("#C5151B"));
    let k = m.nodes[lac].children[0];
    assert_eq!(m.nodes[k].link.as_deref(), Some("https://example.com/?a=1&b=2"));
    let r = m.nodes[lac].children[1];
    assert_eq!(m.nodes[r].text, "Mehrzeilig");
    assert_eq!(m.nodes[r].note, "Eine Notiz & mehr\nZweite Zeile");
    let s = m.nodes[m.root].children[1];
    assert_eq!(m.nodes[s].side, Side::Left);
    assert!(m.nodes[s].folded);
    assert_eq!(m.nodes[m.nodes[s].children[0]].text, "bis 10 Mio. €");
}

#[test]
fn roundtrip_extras() {
    let mut m = Map::new("R");
    let a = m.add_child(m.root, "A");
    let b = m.add_child(m.root, "B");
    let f = m.add_child(m.root, "Frei");
    m.nodes[f].free = Some((120.0, -80.0));
    m.nodes[a].boundary = Some("#ff0000".into());
    m.nodes[a].summary = Some("Kurz".into());
    m.nodes[b].set_attr("Start", Some("2026-01-05"));
    m.nodes[b].icons.push("full-1".into());
    m.arrows.push(crate::model::Arrow { from: a, to: b, label: "hängt ab".into(), color: None, bend: None, look: None });
    m.style.layout = crate::model::LayoutKind::Timeline;
    m.style.numbering = true;
    let m2 = parse(&write(&m)).unwrap();
    assert_eq!(m2.style, m.style);
    assert_eq!(m2.arrows.len(), 1);
    assert_eq!(m2.arrows[0].label, "hängt ab");
    assert_eq!(m2.nodes[m2.arrows[0].to].text, "B");
    let a2 = m2.nodes[m2.root].children[0];
    assert_eq!(m2.nodes[a2].boundary.as_deref(), Some("#ff0000"));
    assert_eq!(m2.nodes[a2].summary.as_deref(), Some("Kurz"));
    let b2 = m2.nodes[m2.root].children[1];
    assert_eq!(m2.nodes[b2].attr("Start"), Some("2026-01-05"));
    assert_eq!(m2.nodes[b2].icons, vec!["full-1".to_string()]);
    let f2 = m2.nodes[m2.root].children[2];
    assert_eq!(m2.nodes[f2].free, Some((120.0, -80.0)));
}

#[test]
fn roundtrip() {
    let m = parse(SAMPLE).unwrap();
    let out = write(&m);
    let m2 = parse(&out).unwrap();
    assert_eq!(m.count(), m2.count());
    for (a, b) in m.preorder().iter().zip(m2.preorder().iter()) {
        let (x, y) = (&m.nodes[*a], &m2.nodes[*b]);
        assert_eq!(x.text, y.text);
        assert_eq!(x.note, y.note);
        assert_eq!(x.link, y.link);
        assert_eq!(x.background, y.background);
        assert_eq!(x.folded, y.folded);
        assert_eq!(x.side, y.side);
    }
}

#[test]
fn reads_files_from_before_rename() {
    let old = format!(
        "<map><node TEXT=\"A\" {a}SUMMARY=\"S\" {a}ALIGN=\"left\" {a}PAGE=\"Eins\"><node TEXT=\"b\" {a}LOCKED=\"1\"/></node><{p} TITLE=\"Zwei\"><node TEXT=\"C\"/></{p}></map>",
        a = "ABMIND_",
        p = "abmind_page"
    );
    let m = parse(&old).unwrap();
    let r = m.root;
    assert_eq!(m.nodes[r].summary.as_deref(), Some("S"));
    assert_eq!(m.nodes[r].align.as_deref(), Some("left"));
    assert_eq!(m.page_title, "Eins");
    assert_eq!(m.nodes[m.nodes[r].children[0]].prop(crate::model::P_LOCKED), Some("1"));
    assert_eq!(m.pages.len(), 1);
    assert_eq!(m.pages[0].title, "Zwei");
    let out = write(&m);
    assert!(!out.contains("ABMIND_") && !out.contains("abmind_page"));
    assert!(out.contains("MINDFREI_SUMMARY") && out.contains("<mindfrei_page"));
    // Text und fremde Attribute bleiben, wie sie sind.
    assert_eq!(current_pages("ümind_page <a TEXT=\"abmind_page\"/>"), "ümind_page <a TEXT=\"abmind_page\"/>");
    assert_eq!(current_key("BORDER_WIDTH".into()), "BORDER_WIDTH");
    assert_eq!(current_key("FREEMIND_X".into()), "FREEMIND_X");
}

#[test]
fn not_bold_and_missing_fonts_survive_saving() {
    let mut s = crate::engine::Session::default();
    s.execute("node.addChild", serde_json::json!({"text": "A"})).unwrap();
    let (r, a) = (s.map.root, s.resolve_path("0").unwrap());
    assert!(s.map.is_bold(r, 0) && s.map.is_bold(a, 1));
    s.execute("format.bold", serde_json::json!({"id": r})).unwrap();
    s.execute("node.font", serde_json::json!({"id": a, "bold": false, "family": "Calibri"})).unwrap();
    s.map.style.font = Some("Nur bei Anna".into());
    let m = parse(&write(&s.map)).unwrap();
    let a = m.nodes[m.root].children[0];
    assert!(!m.is_bold(m.root, 0) && !m.is_bold(a, 1));
    assert_eq!(m.nodes[a].font.as_deref(), Some("Calibri"));
    assert_eq!(m.style.font.as_deref(), Some("Nur bei Anna"), "fehlende Schrift bleibt in der Datei");
    s.execute("format.bold", serde_json::json!({"id": r})).unwrap();
    assert!(s.map.is_bold(r, 0));
}

#[test]
fn typed_font_sizes() {
    use crate::model::parse_pt;
    assert_eq!(parse_pt(" 11,5 "), Some(11.5));
    assert_eq!(parse_pt("24 pt"), Some(24.0));
    assert_eq!(parse_pt("400"), Some(400.0));
    assert!(parse_pt("0").is_none() && parse_pt("401").is_none() && parse_pt("groß").is_none() && parse_pt("NaN").is_none());
}

#[test]
fn a_damaged_file_stays_readable_after_saving() {
    let m = parse(r#"<map><node TEXT="Mitte"><node TEXT="Ast" FREMD="1" A"B="x_T="y"/></node></map>"#).unwrap();
    let back = parse(&write(&m)).unwrap();
    assert_eq!(back.count(), m.count());
    assert!(back.nodes[back.nodes[back.root].children[0]].extra_attrs.contains(&("FREMD".into(), "1".into())));
}

#[test]
fn freeplane_details_survive_opening_and_saving() {
    let xml = r##"<map version="freeplane 1.11.5"><attribute_registry SHOW_ATTRIBUTES="hide"/><node TEXT="Mitte">
<node ID="A"><cloud COLOR="#f0f0f0" SHAPE="ARC"/><hook NAME="ExternalObject" URI="bild%20eins%C3%BC.png" SIZE="0.5"/>
<richcontent TYPE="NODE"><html><head><style>p { margin: 0 }</style><title/></head><body><h1>Titel</h1><p>Text</p></body></html></richcontent>
<richcontent TYPE="NOTE" CONTENT-TYPE="plain/markdown"><text># Notiz
  *kursiv*

Ende</text></richcontent></node></node></map>"##;
    let m = parse(xml).unwrap();
    let a = &m.nodes[m.nodes[m.root].children[0]];
    assert_eq!(a.text, "Titel\nText", "Gestaltungsangaben sind kein Text");
    assert_eq!(a.note, "# Notiz\n  *kursiv*\n\nEnde");
    assert_eq!(a.image.as_deref(), Some("bild einsü.png"));
    let out = write(&m);
    assert!(out.contains(r#"URI="bild%20einsü.png" SIZE="0.5""#), "{out}");
    assert!(out.contains(r##"COLOR="#f0f0f0" SHAPE="ARC""##));
    assert!(out.find("<attribute_registry") < out.find("<node"), "gehört neben das zentrale Thema");
    let b = parse(&out).unwrap();
    assert_eq!(write(&b), out);
    let mut s = crate::engine::Session::default();
    s.map.pages.push(crate::model::Page { title: "Zwei".into(), map: m });
    let pages = write(&s.map);
    assert!(pages.contains("<attribute_registry"), "auch auf weiteren Seiten");
    assert_eq!(write(&parse(&pages).unwrap()), pages);
}

#[test]
fn picture_addresses_come_back_as_paths() {
    for p in ["bild.png", "Ordner/100 % #1.png", "/home/x/a b.png", "C:/Bilder/a b.png", "//server/freigabe/a.png", "https://example.org/a%20b.png", "clip:star"] {
        assert_eq!(picture_from_uri(picture_to_uri(p)), p);
    }
    assert_eq!(picture_from_uri("file:bild.png".into()), "bild.png", "so schrieb Mindfrei es früher");
    assert_eq!(picture_from_uri("file:///C:/a%20b.png".into()), "C:/a b.png");
}

/// Eine Lage knapp unter null ist gerundet null, auch beim zweiten Speichern.
#[test]
fn a_place_near_zero_is_written_the_same_way_twice() {
    let mut m = Map::new("Mitte");
    let a = m.add_child(m.root, "A");
    m.nodes[a].free = Some((253.0, -0.01));
    let first = write(&m);
    assert!(!first.contains("-0.0"), "{first}");
    assert_eq!(write(&parse(&first).unwrap()), first);
}
