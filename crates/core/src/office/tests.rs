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
    assert_eq!(z.file_names().flatten().filter(|f| f.starts_with("ppt/slides/slide") && f.ends_with(".xml")).count(), 4);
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

/// Jede Folie mit Text trägt ihren Titel als Platzhalter: So steht er in der Gliederung von PowerPoint.
#[test]
fn slides_have_real_titles() {
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(pptx(&sample(), None).unwrap())).unwrap();
    let mut text = |name: &str| {
        let mut s = String::new();
        std::io::Read::read_to_string(&mut z.by_name(name).unwrap(), &mut s).unwrap();
        s
    };
    for i in 1..=3 {
        assert_eq!(text(&format!("ppt/slides/slide{i}.xml")).matches("<p:ph type=\"title\"/>").count(), 1);
    }
    for part in ["ppt/slideLayouts/slideLayout1.xml", "ppt/slideMasters/slideMaster1.xml"] {
        assert!(text(part).contains("<p:ph type=\"title\"/>") && text(part).contains("<p:ph idx=\"1\"/>"));
    }
    assert!(text("docProps/core.xml").contains("Projekt &amp; Co"));
}

/// Teil einer ZIP-Datei als Text.
fn part(file: &[u8], name: &str) -> String {
    let mut s = String::new();
    std::io::Read::read_to_string(&mut zip::ZipArchive::new(std::io::Cursor::new(file)).unwrap().by_name(name).unwrap(), &mut s).unwrap();
    s
}

fn has(file: &[u8], name: &str) -> bool {
    zip::ZipArchive::new(std::io::Cursor::new(file)).unwrap().file_names().flatten().any(|n| n == name)
}

/// Map mit einem Ast „Ziele“ (Unterpunkt „Umsatz“) und einem Ast „Risiken“.
fn talk() -> (Map, NodeId, NodeId, NodeId) {
    let mut m = Map::new("Projekt");
    let a = m.add_child(m.root, "Ziele");
    let u = m.add_child(a, "Umsatz");
    let b = m.add_child(m.root, "Risiken");
    (m, a, u, b)
}

#[test]
fn pptx_has_speaker_notes() {
    let (mut m, a, u, _) = talk();
    assert!(!has(&pptx(&m, None).unwrap(), "ppt/notesMasters/notesMaster1.xml"));
    m.nodes[a].note = "Erst grüßen\nDann <zahlen>".into();
    m.nodes[u].note = "Zahl nachreichen".into();
    let f = pptx(&m, None).unwrap();
    let n = part(&f, "ppt/notesSlides/notesSlide2.xml");
    // die Notiz des Asts ohne Namen, die des Stichpunkts mit
    assert!(n.contains("Erst grüßen") && n.contains("Dann &lt;zahlen&gt;") && n.contains("<a:t>Umsatz</a:t>") && n.contains("Zahl nachreichen"));
    assert!(!n.contains("<a:t>Ziele</a:t>"));
    assert!(part(&f, "ppt/slides/_rels/slide2.xml.rels").contains("notesSlide2.xml") && !has(&f, "ppt/notesSlides/notesSlide3.xml"));
    assert!(part(&f, "ppt/presentation.xml").contains("<p:notesMasterId r:id=\"rId3\"/>"));
}

#[test]
fn pptx_links_lead_to_the_web_and_to_slides() {
    let (mut m, a, u, b) = talk();
    m.nodes[a].link = Some("https://example.com/a?b=1&c=2".into());
    let to = m.ensure_uid(b);
    m.nodes[u].link = Some(format!("#{to}"));
    // ein Ziel, das es nicht gibt, darf keine Beziehung ins Leere ergeben
    m.nodes[b].link = Some("#gibt-es-nicht".into());
    let f = pptx(&m, None).unwrap();
    let (s, r) = (part(&f, "ppt/slides/slide2.xml"), part(&f, "ppt/slides/_rels/slide2.xml.rels"));
    assert!(s.contains("<a:hlinkClick r:id=\"link1\"/>") && s.contains("<a:hlinkClick r:id=\"link2\" action=\"ppaction://hlinksldjump\"/>"));
    assert!(r.contains("Target=\"https://example.com/a?b=1&amp;c=2\" TargetMode=\"External\"") && r.contains("Target=\"slide3.xml\""));
    assert!(!part(&f, "ppt/slides/slide3.xml").contains("hlinkClick"));
}

#[test]
fn pptx_carries_comments_and_replies() {
    let (mut m, _, u, _) = talk();
    for (author, text, reply, resolved) in [("Kim", "Stimmt das?", false, true), ("Alex", "Ja", true, false)] {
        let c = crate::comments::Comment { author: author.into(), date: "2026-12-24".into(), text: text.into(), reply, resolved };
        m.nodes[u].attributes.push((crate::model::COMMENT.into(), c.encode()));
    }
    let f = pptx(&m, None).unwrap();
    let c = part(&f, "ppt/comments/comment2.xml");
    assert!(c.contains("<p:text>✓ Umsatz: Stimmt das?</p:text>") && c.contains("<p:text>Ja</p:text>") && c.contains("dt=\"2026-12-24T00:00:00.000\""));
    assert!(c.contains("<p15:parentCm authorId=\"0\" idx=\"1\"/>"));
    assert!(part(&f, "ppt/commentAuthors.xml").contains("name=\"Alex\" initials=\"A\" lastIdx=\"1\""));
}

#[test]
fn pptx_splits_long_tables_and_repeats_the_header() {
    let (mut m, a, u, _) = talk();
    let mut t = crate::table::Table::new(40, 2);
    for (r, row) in t.cells.iter_mut().enumerate() {
        *row = vec![if r == 0 { "Kopf".into() } else { format!("Zeile {r}") }, "x".into()];
    }
    // verbundener Bereich über der ersten Trennstelle
    t.merge(12, 1, 6, 1).unwrap();
    t.store(&mut m.nodes[u]);
    let f = pptx(&m, None).unwrap();
    let tables: Vec<String> = (3..).map(|i| part(&f, &format!("ppt/slides/slide{i}.xml"))).take_while(|s| s.contains("<a:tbl>")).collect();
    assert!(tables.len() >= 3);
    let all = tables.concat();
    assert_eq!(all.matches("<a:t>Kopf</a:t>").count(), tables.len());
    for r in 1..40 {
        assert_eq!(all.matches(&format!("<a:t>Zeile {r}</a:t>")).count(), 1);
    }
    // die Verbindung liegt ganz auf einer Folie
    let s = tables.iter().find(|s| s.contains("rowSpan=\"6\"")).unwrap();
    assert_eq!(s.matches("vMerge=\"1\"").count(), 5);
    assert!(part(&f, "ppt/slides/slide2.xml").contains("Umsatz") && m.nodes[a].table.is_none());
}

/// Was am Punkt eingestellt ist, steht auch in Word und PowerPoint; ein schlichter Punkt folgt nur der Vorlage.
#[test]
fn word_and_powerpoint_carry_the_text_format() {
    set_language("de_AT");
    use crate::engine::Session;
    use serde_json::json;
    let mut m = Map::new("Mitte");
    let a = m.add_child(m.root, "Rot & laut");
    let b = m.add_child(a, "Weiß");
    let c = m.add_child(a, "Schlicht");
    let mut s = Session::new(m);
    s.execute("node.font", json!({"id": a, "family": "Lato", "bold": false, "italic": true, "underline": "wavy", "strike": "double", "caps": "small", "letterSpacing": 1.5, "scale": 2, "color": "#c00000"})).unwrap();
    s.map.nodes[a].set_attr(TASK_OWNER, Some("Ada"));
    s.execute("node.font", json!({"id": b, "color": "#ffffff"})).unwrap();
    let word = part(&docx(&s.map).unwrap(), "word/document.xml");
    let look = r#"<w:r><w:rPr><w:rFonts w:ascii="Lato" w:hAnsi="Lato" w:cs="Lato"/><w:b w:val="0"/><w:i/><w:smallCaps/><w:dstrike/><w:color w:val="C00000"/><w:spacing w:val="30"/><w:sz w:val="64"/><w:u w:val="wave"/></w:rPr><w:t xml:space="preserve">Rot &amp; laut</w:t></w:r>"#;
    assert!(word.contains(look), "{word}");
    // die Aufgabe dahinter bleibt schlicht, Weiß auf Weiß gibt es nicht
    assert!(word.contains(&format!("<w:r><w:t xml:space=\"preserve\">  ({TASK_OWNER}: Ada)</w:t></w:r>")), "{word}");
    for t in ["Weiß", "Schlicht"] {
        assert!(word.contains(&format!("<w:r><w:t xml:space=\"preserve\">{t}</w:t></w:r>")), "{word}");
    }
    let slide = part(&pptx(&s.map, None).unwrap(), "ppt/slides/slide2.xml");
    let look = r#"<a:rPr lang="de-AT" sz="6400" b="0" i="1" u="wavy" strike="dblStrike" cap="small" spc="150" dirty="0"><a:solidFill><a:srgbClr val="C00000"/></a:solidFill><a:latin typeface="Lato"/><a:cs typeface="Lato"/></a:rPr>"#;
    assert!(slide.contains(look), "{slide}");
    // eine dunkle Füllung bekommt helle Schrift wie in der Map
    s.execute("format.marker", json!({"id": c, "color": "#1f3a93"})).unwrap();
    let word = part(&docx(&s.map).unwrap(), "word/document.xml");
    assert!(word.contains(r#"<w:rPr><w:color w:val="FFFFFF"/><w:shd w:val="clear" w:color="auto" w:fill="1F3A93"/></w:rPr>"#), "{word}");
    let slide = part(&pptx(&s.map, None).unwrap(), "ppt/slides/slide2.xml");
    assert!(slide.contains(r#"<a:solidFill><a:srgbClr val="FFFFFF"/></a:solidFill><a:highlight><a:srgbClr val="1F3A93"/></a:highlight>"#), "{slide}");
    // das Aufzählungszeichen davor steht auf der weißen Folie und bleibt dunkel
    assert_eq!(slide.matches(r#"<a:buClr><a:schemeClr val="tx1"/></a:buClr>"#).count(), 1, "{slide}");
    // Fortsetzungen behalten das Format im Titel; etwas größere Schrift füllt eine Folie nicht vorzeitig
    for i in 0..18 {
        let id = s.map.add_child(a, &format!("Punkt {i}"));
        s.map.nodes[id].font_scale = Some(1.25);
    }
    let bytes = pptx(&s.map, None).unwrap();
    let slide = part(&bytes, "ppt/slides/slide2.xml");
    assert!(slide.matches("<a:buChar").count() >= 10, "{slide}");
    let next = part(&bytes, "ppt/slides/slide3.xml");
    assert!(next.contains("Rot &amp; laut (2)") && next.contains(look), "{next}");
}

#[test]
fn html_pages_carry_the_text_format() {
    use crate::engine::Session;
    use serde_json::json;
    let mut m = Map::new("Mitte");
    let a = m.add_child(m.root, "A & B");
    m.nodes[a].link = Some("https://example.org".into());
    m.nodes[a].set_attr(TASK_OWNER, Some("Ada"));
    m.add_child(a, "Schlicht");
    let mut s = Session::new(m);
    s.execute("node.font", json!({"id": a, "family": "Lato", "bold": false, "italic": true, "underline": "wavy", "strike": "double", "caps": "small", "letterSpacing": 1.5, "scale": 2, "color": "#c00000"})).unwrap();
    let html = crate::export::html(&s.map);
    let look = "<a href=\"https://example.org\"><span style=\"font-weight:normal;color:#C00000;font-family:'Lato',sans-serif;font-size:2em\"><span style=\"letter-spacing:1.5pt\"><span style=\"font-variant:small-caps\"><i><u style=\"text-decoration-style:wavy\"><s style=\"text-decoration-style:double;text-line-through:double\">A &amp; B</s></u></i></span></span></span></a><span class=\"task\">";
    assert!(html.contains(look), "{html}");
    assert!(html.contains(">Schlicht</div>"), "{html}");
    // beim Öffnen stört das Format nicht
    let back = crate::more::from_html(&html, "Datei");
    assert_eq!(back.nodes.iter().map(|n| n.text.as_str()).collect::<Vec<_>>(), ["Mitte", "A & B", "Schlicht"]);
}

/// Ohne Angabe öffnet Word das Dokument im Kompatibilitätsmodus.
#[test]
fn docx_opens_without_compatibility_mode() {
    let f = docx_pages(&[&Map::new("Plan")]).unwrap();
    assert!(part(&f, "word/settings.xml").contains(r#"w:name="compatibilityMode" w:uri="http://schemas.microsoft.com/office/word" w:val="15""#));
    assert!(part(&f, "[Content_Types].xml").contains("/word/settings.xml"));
    assert!(part(&f, "word/_rels/document.xml.rels").contains("Target=\"settings.xml\""));
}

/// Word, PowerPoint und Browser prüfen und lesen den Text in der Sprache der Prüfung.
#[test]
fn exports_carry_the_chosen_language() {
    let mut m = Map::new("Plan");
    let a = m.add_child(m.root, "Topic");
    m.nodes[a].note = "Note".into();
    set_language("en_GB.UTF-8");
    let (doc, slides, page) = (docx_pages(&[&m]).unwrap(), pptx(&m, None).unwrap(), crate::export::html(&m));
    set_language("");
    assert!(part(&doc, "word/styles.xml").contains(r#"<w:lang w:val="en-GB"/>"#));
    for name in ["ppt/slides/slide1.xml", "ppt/notesMasters/notesMaster1.xml"] {
        let xml = part(&slides, name);
        assert!(xml.contains("lang=\"en-GB\"") && !xml.contains("lang=\"de"), "{name}");
    }
    assert!(page.contains("<html lang=\"en-GB\">"));
}

/// Notizen und Links unter einem Listenpunkt stehen unter dessen Text, nicht am linken Rand.
#[test]
fn docx_indents_what_belongs_to_a_list_item() {
    let mut m = Map::new("Plan");
    let mut at = m.root;
    for i in 0..5 {
        at = m.add_child(at, &format!("E{i}"));
        m.nodes[at].note = format!("N{i}");
    }
    m.nodes[at].link = Some("https://example.org".into());
    crate::table::Table::new(1, 1).store(&mut m.nodes[at]);
    let last = m.add_child(m.root, "Schluss");
    m.nodes[last].note = "Ende".into();
    let xml = part(&docx_pages(&[&m]).unwrap(), "word/document.xml");
    let before = |t: &str| {
        let head = xml.split(t).next().unwrap();
        head[head.rfind("<w:pPr>").unwrap()..].to_string()
    };
    assert!(!before(">N2<").contains("w:ind") && !before(">Ende<").contains("w:ind"));
    assert!(before(">N3<").contains("<w:ind w:left=\"720\"/>"));
    assert!(before(">N4<").contains("<w:ind w:left=\"1440\"/>"));
    assert!(xml.contains("<w:tblInd w:w=\"1440\" w:type=\"dxa\"/>"));
    assert!(before(">https://example.org<").contains("<w:ind w:left=\"1440\"/>"));
}

/// Was auf der Map neben einem Punkt steht, geht in keinem Dokument verloren, das ihn beschreibt.
#[test]
fn callouts_and_summaries_reach_every_document() {
    let (mut m, a, u, _) = talk();
    m.nodes[a].summary = Some("Fazit & Ende".into());
    m.nodes[u].callout = Some("Achtung".into());
    let pages = pptx(&m, None).unwrap();
    for (what, text) in [
        ("Word", part(&docx(&m).unwrap(), "word/document.xml")),
        ("PowerPoint", part(&pages, "ppt/notesSlides/notesSlide2.xml")),
        ("Excel", part(&xlsx(&m).unwrap(), "xl/worksheets/sheet1.xml")),
        ("HTML", crate::export::html(&m).replace("</b>", "")),
        ("Markdown", crate::export::markdown(&m).replace('&', "&amp;")),
    ] {
        for t in ["Zusammenfassung: Fazit &amp; Ende", "Callout: Achtung"] {
            assert!(text.contains(t), "{what}: {t}");
        }
    }
}

#[test]
fn pptx_shows_every_level_and_no_empty_slide_before_a_table() {
    let (mut m, _, u, b) = talk();
    let mut cur = u;
    for i in 0..9 {
        cur = m.add_child(cur, &format!("Tiefe {i}"));
    }
    let mut t = crate::table::Table::new(2, 2);
    t.cells[0][0] = "Zelle".into();
    t.store(&mut m.nodes[b]);
    let f = pptx(&m, None).unwrap();
    assert!((0..9).all(|i| part(&f, "ppt/slides/slide2.xml").contains(&format!("<a:t>Tiefe {i}</a:t>"))));
    let last = part(&f, "ppt/slides/slide3.xml");
    assert!(last.contains("<a:t>Risiken</a:t>") && last.contains("<a:t>Zelle</a:t>") && !has(&f, "ppt/slides/slide4.xml"));
}

#[test]
fn word_gets_real_formulas_and_mindfrei_reads_them_back() {
    for tex in [
        "\\frac{a+b}{2}", "x_{i}^{2}", "\\sqrt{x^2+y^2}", "\\sqrt[3]{x}", "\\sum_{i=1}^{n} i = \\frac{n(n+1)}{2}", "\\int_0^\\infty e^{-x} dx", "(a+b)^2",
        "\\text{Umsatz pro Jahr} \\cdot 1,19", "\\lim_{x \\to 0} \\sin x", "[0,1)", "\\{a,b\\}", "50\\,\\%", "\\alpha \\le \\beta", "a < b", "\\prod_{k} k + 1", "\\sum",
    ] {
        let (mut m, a, u, _) = talk();
        m.nodes[a].formula = Some(tex.into());
        m.nodes[u].note = "danach".into();
        let f = docx(&m).unwrap();
        let xml = part(&f, "word/document.xml");
        assert!(xml.contains("<m:oMath>") && !xml.contains("<m:e></m:e>"), "{tex}");
        let back = crate::more::from_docx(&f, "x").unwrap();
        let n = back.nodes.iter().find(|n| n.text == "Ziele").unwrap();
        let again = n.formula.as_deref().unwrap_or_else(|| panic!("{tex}: {:?}", n.note));
        let plain = |t: &str| crate::formula::to_text(t).replace([' ', '(', ')'], "");
        assert_eq!((plain(again), n.note.as_str()), (plain(tex), ""), "{tex}");
    }
    // nach „dx“ geht es hinter dem Integral weiter
    let (mut m, a, ..) = talk();
    m.nodes[a].formula = Some("\\int_0^1 x dx + 5".into());
    assert!(part(&docx(&m).unwrap(), "word/document.xml").split_once("</m:nary>").unwrap().1.contains(">+</m:t>"));
    // was Mindfrei nicht lesen kann, bleibt Text
    let mut m = Map::new("M");
    m.nodes[0].formula = Some("\\nichtda".into());
    assert!(part(&docx(&m).unwrap(), "word/document.xml").contains(">\\nichtda</w:t>"));
    // tiefe Klammern und Summen
    for deep in ["(".repeat(900) + "x" + &")".repeat(900), "\\sum ".repeat(300)] {
        m.nodes[0].formula = Some(deep);
        assert!(crate::more::from_docx(&docx(&m).unwrap(), "x").is_ok());
    }
}

#[test]
fn word_names_the_relations_of_a_topic() {
    let (mut m, a, _, b) = talk();
    m.ensure_uid(b);
    m.arrows.push(crate::model::Arrow { from: a, to: b, label: "führt & zu".into(), color: None, bend: None, look: None });
    let xml = part(&docx(&m).unwrap(), "word/document.xml");
    assert!(xml.contains("Beziehung: ") && xml.contains("→ Risiken (führt &amp; zu)") && !xml.contains('←'));
    let name = xml.split("w:hyperlink w:anchor=\"").nth(1).unwrap().split('"').next().unwrap();
    assert!(xml.contains(&format!("w:name=\"{name}\"")));
}

/// Tabelle und Formel des zentralen Themas.
#[test]
fn word_keeps_what_hangs_on_the_central_topic() {
    let mut m = Map::new("Mitte");
    let mut t = crate::table::Table::new(2, 2);
    t.cells[0][0] = "Zelle".into();
    t.store(&mut m.nodes[0]);
    m.nodes[0].formula = Some("x^2".into());
    let xml = part(&docx(&m).unwrap(), "word/document.xml");
    assert!(xml.contains("Zelle") && xml.contains("<m:sSup>"));
}

/// Aufgabe und Formel des zentralen Themas und der übrigen Themen stehen in jedem Office-Dokument.
#[test]
fn tasks_and_formulas_reach_every_office_file() {
    let (mut m, _, u, _) = talk();
    for (id, who) in [(m.root, "Kim"), (u, "Alex")] {
        m.nodes[id].formula = Some("a+b".into());
        m.nodes[id].set_attr(crate::model::TASK_OWNER, Some(who));
        m.nodes[id].set_attr(crate::model::TASK_END, Some("2027-01-05"));
    }
    let word = docx(&m).unwrap();
    let text = part(&word, "word/document.xml");
    let back = crate::more::from_docx(&word, "x").unwrap();
    let slides = pptx(&m, None).unwrap();
    let excel = part(&xlsx(&m).unwrap(), "xl/worksheets/sheet1.xml");
    for (i, who) in [(1, "Kim"), (2, "Alex")] {
        assert!(text.contains(&format!("Verantwortlich: {who}")));
        let n = back.nodes.iter().find(|n| n.attr(crate::model::TASK_OWNER) == Some(who)).unwrap();
        assert_eq!((n.attr(crate::model::TASK_END), n.text.contains('(')), (Some("2027-01-05"), false));
        let notes = part(&slides, &format!("ppt/notesSlides/notesSlide{i}.xml"));
        for t in ["Verantwortlich: ", who, "Ende: 05.01.2027", "Formel: a+b"] {
            assert!(notes.replace(" + ", "+").contains(t), "PowerPoint {i}: {t}: {notes}");
        }
    }
    assert_eq!(excel.replace(" + ", "+").matches("Formel: a+b").count(), 2);
}
