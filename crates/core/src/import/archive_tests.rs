//! Gepackte Dateien anderer Programme: Bilder, Aufgaben, Links und Blätter.

use super::*;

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
        assert_eq!((back.page_title.as_str(), back.pages.len(), back.pages[0].title.as_str()), ("1", 1, "2"));
        for page in [&back, &back.pages[0].map] {
            let n = page.nodes.iter().find(with).unwrap();
            assert_eq!((&n.image, &n.formula), (&a.image, &a.formula));
            let to = page.nodes.iter().find(|x| n.link == Some(format!("#{}", x.uid))).unwrap();
            assert_eq!((to.text.as_str(), to.parent), ("B", n.parent));
        }
    }
}

#[test]
fn xmind_tasks_of_every_version() {
    let pack = |name: &str, content: &str| {
        use std::io::Write;
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        z.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(content.as_bytes()).unwrap();
        z.finish().unwrap().into_inner()
    };
    let new = r#"[{"title":"Map 1","rootTopic":{"title":"M","extensions":[{"provider":"org.xmind.ui.task","content":{"start":"2026-01-05T00:00:00","due":"2026-02-06","assignee":"Kim","status":"done"}}]}}]"#;
    let list = r#"[{"rootTopic":{"title":"M","extensions":[{"provider":"org.xmind.ui.taskInfo","content":[{"name":"start-date","content":"2026-01-05"},{"name":"end-date","content":"2026-02-06"},{"name":"assigned-to","content":"Kim"},{"name":"progress","content":1}]}]}}]"#;
    let xml = r#"<xmap-content><sheet><topic><title>M</title><extensions><extension provider="org.xmind.ui.taskInfo"><content><start-date>2026-01-05 08:00</start-date><end-date>2026-02-06</end-date><assigned-to>Kim</assigned-to><progress>1</progress></content></extension></extensions></topic></sheet></xmap-content>"#;
    for bytes in [pack("content.json", new), pack("content.json", list), pack("content.xml", xml)] {
        let m = xmind(&bytes).unwrap();
        let n = &m.nodes[m.root];
        let got = [crate::model::TASK_START, crate::model::TASK_END, crate::model::TASK_OWNER, crate::model::TASK_PROGRESS].map(|k| n.attr(k).unwrap_or(""));
        assert_eq!((got, m.page_title.as_str()), (["2026-01-05", "2026-02-06", "Kim", "100"], ""));
    }
}

#[test]
fn mindmanager_pictures_come_along() {
    use std::io::Write;
    let mut png = std::io::Cursor::new(Vec::new());
    image::RgbImage::from_pixel(4, 3, image::Rgb([9, 0, 0])).write_to(&mut png, image::ImageFormat::Png).unwrap();
    let topic = |name: &str, file: &str| format!(r#"<ap:Topic><ap:Text PlainText="{name}"/><ap:OneImage><ap:Image><ap:ImageData ImageType="urn:mindjet:PngImage"><cor:Uri xmlns:cor="y">mmarch://bin/{file}.bin</cor:Uri></ap:ImageData></ap:Image></ap:OneImage></ap:Topic>"#);
    let xml = format!(r#"<ap:Map xmlns:ap="x"><ap:OneTopic><ap:Topic><ap:Text PlainText="Z"/><ap:SubTopics>{}{}</ap:SubTopics></ap:Topic></ap:OneTopic></ap:Map>"#, topic("A", "1"), topic("B", "fehlt"));
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (n, b) in [("Document.xml", xml.as_bytes()), ("bin/1.bin", png.get_ref())] {
        z.start_file(n, zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(b).unwrap();
    }
    let m = mmap(&z.finish().unwrap().into_inner()).unwrap();
    let image = |i: usize| m.nodes[m.nodes[m.root].children[i]].image.as_deref();
    assert!(image(0).is_some_and(|i| i.starts_with("data:image/png")) && image(1).is_none() && m.nodes[m.root].image.is_none());
}

#[test]
fn odd_numbers_in_edraw_pages_do_no_harm() {
    let topic = |id: u64, more: serde_json::Value| {
        let mut o = serde_json::json!({"id": id, "type": 26 + id, "superID": 1});
        o.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        o
    };
    let page = serde_json::json!({"children": [
        topic(1, serde_json::json!({})),
        topic(2, serde_json::json!({"taskInfo": {"percent": 40.0}, "table": {"cells": [{"rowNum": i64::MAX, "colNum": i64::MAX, "text": "x"}]}})),
    ]});
    let m = emmx::emmx_page(&page, "T", &|_| None).unwrap();
    let n = &m.nodes[m.nodes[m.root].children[0]];
    assert_eq!(n.attr(crate::model::TASK_PROGRESS), Some("100"));
    assert!(n.table.is_none());
}

#[test]
fn every_icon_survives_an_xmind_file() {
    for icon in crate::model::icons() {
        let mut m = Map::new("T");
        let a = m.add_child(m.root, "A");
        m.nodes[a].icons.push(icon.to_string());
        let bytes = crate::office::xmind(&m).unwrap();
        let back = xmind(&bytes).unwrap();
        let got = &back.nodes[back.nodes[back.root].children[0]].icons;
        let want = match icon {
            // „erledigt“ und „100 %“ sind in XMind dasselbe Zeichen, eine rosa Flagge fehlt dort
            "button_ok" => "100%",
            "flag-pink" => "flag-purple",
            icon => icon,
        };
        assert_eq!(got, &[want.to_string()], "{icon}");
    }
}
