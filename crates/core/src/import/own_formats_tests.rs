//! Dateien, deren Aufbau hier nachgebaut wird, weil keine Beispieldatei im Repo liegt.

use super::*;

/// Seite einer EdrawMind-Datei im binären Aufbau: erst das Schema, dann die Nachricht dazu.
#[test]
fn a_binary_edraw_file_opens_with_all_its_pages() {
    use std::io::Write;
    let text = |out: &mut Vec<u8>, s: &str| {
        out.extend(s.as_bytes());
        out.push(0);
    };
    // Art 2: Felder mit Nummern bis zur 0; Typ −4 = Zahl, −6 = Text, sonst die Stelle in dieser Liste
    type Fields<'a> = &'a [(&'a str, i64, bool)];
    let fields: [(&str, Fields); 4] = [
        ("KWObject", &[("name", -6, false), ("children", 0, true), ("type", -4, false), ("id", -4, false), ("superID", -4, false), ("text", 1, false)]),
        ("KWText", &[("paragraphs", 2, true)]),
        ("KWParagraph", &[("fragments", 3, true)]),
        ("KWFragment", &[("content", -6, false)]),
    ];
    let mut schema = vec![fields.len() as u8];
    for (name, list) in fields {
        text(&mut schema, name);
        schema.extend([2, list.len() as u8]);
        for (i, (field, ty, array)) in list.iter().enumerate() {
            text(&mut schema, field);
            schema.extend([((ty << 1) ^ (ty >> 63)) as u8, u8::from(*array), i as u8 + 1]);
        }
    }
    let hidden: Vec<u8> = schema.iter().zip(emmx::EMMX_SCHEMA_KEY).map(|(a, b)| a ^ b).collect();
    let topic = |ty: u8, id: u8, above: u8, title: &str| {
        let mut o = vec![3, ty, 4, id, 5, above, 6, 1, 1, 1, 1, 1];
        text(&mut o, title);
        o.extend([0, 0, 0, 0]);
        o
    };
    let page = |name: &str, topics: &[Vec<u8>]| {
        let mut o = vec![1];
        text(&mut o, name);
        o.extend([2, topics.len() as u8]);
        o.extend(topics.concat());
        o.push(0);
        o
    };
    let first = page("Übersicht", &[topic(27, 1, 0, "Mitte"), topic(28, 2, 1, "Ast"), topic(29, 3, 2, "Punkt"), topic(28, 4, 1, "Zweiter")]);
    let second = page("Mehr", &[topic(27, 1, 0, "Andere Mitte"), topic(28, 2, 1, "Zeile eins")]);
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (name, data) in [("mm.bkiwi", &hidden), ("mmpage/page1.bin", &first), ("mmpage/page2.bin", &second)] {
        z.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(data).unwrap();
    }
    let m = emmx::emmx(&z.finish().unwrap().into_inner(), "Datei").unwrap();
    assert_eq!((m.page_title.as_str(), m.nodes[m.root].text.as_str(), m.count()), ("Übersicht", "Mitte", 4));
    let kids: Vec<&str> = m.nodes[m.root].children.iter().map(|&c| m.nodes[c].text.as_str()).collect();
    assert_eq!(kids, ["Ast", "Zweiter"]);
    let [more] = &m.pages[..] else { panic!("eine weitere Seite") };
    assert_eq!((more.title.as_str(), more.map.nodes[more.map.root].text.as_str(), more.map.count()), ("Mehr", "Andere Mitte", 2));
}

#[test]
fn a_simplemind_file_opens_as_a_tree() {
    use std::io::Write;
    let xml = r#"<simplemind-mindmaps><mindmap><topics>
        <topic id="0" parent="-1" text="Mitte"/>
        <topic id="1" parent="0" text="Zeile 1\NZeile 2"><note>Notiz</note><link urllink="https://a.de"/></topic>
        <topic id="2" parent="1" text="Blatt"/>
    </topics></mindmap></simplemind-mindmaps>"#;
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    z.start_file("document/mindmap.xml", zip::write::SimpleFileOptions::default()).unwrap();
    z.write_all(xml.as_bytes()).unwrap();
    let m = other_apps::smmx(&z.finish().unwrap().into_inner()).unwrap();
    let a = &m.nodes[m.nodes[m.root].children[0]];
    assert_eq!((m.nodes[m.root].text.as_str(), a.text.as_str(), a.note.as_str(), a.link.as_deref()), ("Mitte", "Zeile 1\nZeile 2", "Notiz", Some("https://a.de")));
    assert_eq!(m.nodes[a.children[0]].text, "Blatt");
}

#[test]
fn a_mindnode_folder_opens_from_its_list() {
    let dir = std::env::temp_dir().join(format!("mindfrei-mindnode-{}.mindnode", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let node = |title: &str, more: &str| format!("<dict><key>title</key><dict><key>text</key><string>&lt;p&gt;{title}&lt;/p&gt;</string></dict>{more}</dict>");
    let leaf = node("Ast &amp;amp; Zweig", "<key>note</key><dict><key>text</key><string>Notiz</string></dict>");
    let main = node("Mitte", &format!("<key>subnodes</key><array>{leaf}</array>"));
    let xml = format!("<?xml version=\"1.0\"?><plist version=\"1.0\"><dict><key>offen</key><true/><key>canvas</key><dict><key>mindMaps</key><array><dict><key>mainNode</key>{main}</dict></array></dict></dict></plist>");
    std::fs::write(dir.join("contents.xml"), xml).unwrap();
    let m = import_file(&dir);
    std::fs::remove_dir_all(&dir).unwrap();
    let m = m.unwrap();
    let a = &m.nodes[m.nodes[m.root].children[0]];
    assert_eq!((m.nodes[m.root].text.as_str(), a.text.as_str(), a.note.as_str()), ("Mitte", "Ast & Zweig", "Notiz"));
}
