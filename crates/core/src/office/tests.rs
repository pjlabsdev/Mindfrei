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
