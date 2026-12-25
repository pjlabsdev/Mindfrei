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
    assert_eq!(z.file_names().filter(|f| f.starts_with("ppt/slides/slide") && f.ends_with(".xml")).count(), 4);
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
