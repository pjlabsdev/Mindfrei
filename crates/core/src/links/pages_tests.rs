//! Links auf Punkte anderer Seiten in Dateien, die alle Seiten tragen.

use crate::export::{pages, Scope};
use crate::model::{Map, Page};

fn part(bytes: &[u8], name: &str) -> String {
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut s = String::new();
    std::io::Read::read_to_string(&mut z.by_name(name).unwrap(), &mut s).unwrap();
    s
}

/// Zwei Seiten, deren Punkte „Hin“ und „Her“ aufeinander zeigen.
fn both_ways() -> Map {
    let (mut m, mut other) = (Map::new("Eins"), Map::new("Zwei"));
    let (a, b) = (m.add_child(0, "Hin"), other.add_child(0, "Her"));
    let (to_a, to_b) = (m.ensure_uid(a), other.ensure_uid(b));
    m.nodes[a].link = Some(format!("#{to_b}"));
    other.nodes[b].link = Some(format!("#{to_a}"));
    m.pages.push(Page { title: "Zweite".into(), map: other });
    m
}

/// Text des Punkts, zu dem der Link des ersten Hauptasts der Seite führt, und dessen Seite.
fn goal(m: &Map, page: usize) -> Option<(usize, String)> {
    let all = crate::compare::pages(m);
    let own = all[page];
    let link = own.nodes[own.nodes[own.root].children[0]].link.as_deref()?.strip_prefix('#')?;
    let (to, id) = super::topic_on(&all, page, link)?;
    Some((to, all[to].nodes[id].text.clone()))
}

#[test]
fn word_and_powerpoint_jump_to_another_page() {
    let m = both_ways();
    let maps = crate::compare::pages(&m);
    let xml = part(&crate::office::docx_pages(&maps).unwrap(), "word/document.xml");
    let anchors: Vec<&str> = xml.split("w:anchor=\"").skip(1).filter_map(|p| p.split('"').next()).collect();
    assert_eq!(anchors.len(), 2, "{xml}");
    assert!(anchors[0].starts_with("p2_") && anchors[1].starts_with("p1_"), "{anchors:?}");
    assert!(anchors.iter().all(|a| xml.contains(&format!("w:name=\"{a}\""))), "{xml}");
    let slides = crate::office::pptx_pages(&maps.iter().map(|m| (*m, None)).collect::<Vec<_>>()).unwrap();
    let z = zip::ZipArchive::new(std::io::Cursor::new(&slides[..])).unwrap();
    let names: Vec<String> = z.file_names().flatten().map(|n| n.into_owned()).filter(|n| n.contains("slides/_rels/")).collect();
    let jumps = names.iter().filter(|n| part(&slides, n).contains("Target=\"slide")).count();
    assert!(jumps >= 2, "{names:?}");
}

#[test]
fn xmind_and_json_bring_the_links_back() {
    let m = both_ways();
    let list = pages(&m, Scope::All);
    let xmind = crate::import::xmind(&crate::office::xmind_pages(&list).unwrap()).unwrap();
    let json = crate::more::from_json_tree(&serde_json::from_str(&crate::more::json_pages(&list)).unwrap()).unwrap();
    for (name, back) in [("xmind", xmind), ("json", json)] {
        assert_eq!(goal(&back, 0), Some((1, "Her".into())), "{name}");
        assert_eq!(goal(&back, 1), Some((0, "Hin".into())), "{name}");
    }
}

/// Auf einer kopierten Seite führt der Link zum Punkt der Kopie, wie in Mindfrei selbst.
#[test]
fn html_of_a_copied_page_jumps_within_the_copy() {
    let mut m = Map::new("Plan");
    let (a, b) = (m.add_child(0, "A"), m.add_child(0, "B"));
    let uid = m.ensure_uid(b);
    m.nodes[a].link = Some(format!("#{uid}"));
    let copy = m.clone();
    m.pages.push(Page { title: "Kopie".into(), map: copy });
    let html = crate::export::html_pages(&crate::compare::pages(&m));
    for name in [uid.clone(), format!("{uid}-2")] {
        assert_eq!(html.matches(&format!("href=\"#{name}\"")).count(), 1, "{html}");
        assert_eq!(html.matches(&format!("id=\"{name}\"")).count(), 1, "{html}");
    }
    // ohne die andere Seite bleibt der Text ohne Link, der ins Leere ginge
    let alone = crate::export::html(&both_ways());
    assert!(alone.contains("Hin") && !alone.contains("href=\"#"), "{alone}");
}

#[test]
fn the_command_names_the_page_of_the_target() {
    let mut s = crate::engine::Session::new(both_ways());
    let go = |s: &mut crate::engine::Session| s.execute("node.openLink", serde_json::json!({"path": "0"})).unwrap();
    assert_eq!(go(&mut s), serde_json::json!({"kind": "topic", "target": 1, "page": 1, "path": "0"}));
    s.execute("page.switch", serde_json::json!({"index": 1})).unwrap();
    assert_eq!(go(&mut s)["page"], 0);
}

/// Markdown bekommt Sprungziele nur dort, wo ein Link hinführt, und liest sie wieder ein.
#[test]
fn markdown_links_lead_to_a_goal() {
    let m = both_ways();
    let text = String::from_utf8(crate::export::document(&m, "md", Scope::All, None).unwrap()).unwrap();
    assert_eq!(text.matches("<a id=\"").count(), 2, "{text}");
    let back = crate::import::markdown(&text, "x");
    let named = |t: &str| back.nodes.iter().find(|n| n.text == t).unwrap();
    assert_eq!(named("Hin").link, Some(format!("#{}", named("Her").uid)), "{text}");
    assert_eq!(named("Her").link, Some(format!("#{}", named("Hin").uid)), "{text}");
    // allein führt der Link nirgendwohin
    let alone = crate::export::markdown(&m);
    assert!(alone.contains("## Hin\n") && !alone.contains("<a"), "{alone}");
    // eine Notiz nennt den Punkt beim Namen
    let note = String::from_utf8(crate::export::document(&m, "enex", Scope::All, None).unwrap()).unwrap();
    assert!(note.contains("Hin<br/>→ Her") && !note.contains("#ID_"), "{note}");
}

/// Ein Termin behält seine Kennung, ob seine Seite allein oder mit allen exportiert wird.
#[test]
fn an_appointment_is_the_same_alone_and_with_all_pages() {
    let mut s = crate::engine::Session::new(both_ways());
    s.execute("page.switch", serde_json::json!({"index": 1})).unwrap();
    s.execute("node.task", serde_json::json!({"path": "0", "end": "2026-12-31"})).unwrap();
    let uid = |scope| {
        let cal = String::from_utf8(crate::export::document(&s.map, "ics", scope, None).unwrap()).unwrap();
        cal.lines().find(|l| l.starts_with("UID:")).map(String::from).unwrap()
    };
    assert_eq!(uid(Scope::Current), uid(Scope::All));
}

/// OPML, km und MindManager kennen keine Kennungen: Dort steht kein Link, der ins Leere führt.
#[test]
fn formats_without_goals_write_no_dead_links() {
    let mut m = both_ways();
    let other = m.add_child(0, "Netz");
    m.nodes[other].link = Some("https://example.org".into());
    for f in ["opml", "km"] {
        let text = String::from_utf8(crate::export::document(&m, f, Scope::Current, None).unwrap()).unwrap();
        assert!(text.contains("https://example.org") && !text.contains("#ID_"), "{f}: {text}");
    }
    let xml = part(&crate::office::mmap(&m).unwrap(), "Document.xml");
    assert!(xml.contains("https://example.org") && !xml.contains("#ID_"), "{xml}");
}

/// Excel nennt den verlinkten Punkt beim Namen; auf demselben Blatt springt ein Klick in seine Zeile.
#[test]
fn excel_names_the_linked_topic() {
    let mut m = both_ways();
    let (from, to) = (m.add_child(0, "Von"), m.add_child(0, "Nach"));
    let uid = m.ensure_uid(to);
    m.nodes[from].link = Some(format!("#{uid}"));
    let maps = pages(&m, Scope::All);
    let file = crate::office::xlsx_pages(&maps).unwrap();
    let all: String = zip::ZipArchive::new(std::io::Cursor::new(&file[..])).unwrap().file_names().flatten().map(|n| part(&file, &n)).collect();
    assert!(all.contains("→ Her") && all.contains("→ Hin") && all.contains("→ Nach") && !all.contains("#ID_"), "{all}");
    let sheet = part(&file, "xl/worksheets/sheet1.xml");
    assert!(sheet.contains("!B5\""), "{sheet}");
}

#[test]
fn a_command_links_to_another_page() {
    use serde_json::json;
    let mut m = both_ways();
    let from = m.add_child(0, "Neu");
    m.pages[0].map.add_child(0, "Fern");
    let mut s = crate::engine::Session::new(m);
    s.execute("node.linkTo", json!({"id": from, "target": "1", "page": 1})).unwrap();
    let link = s.map.nodes[from].link.clone().unwrap();
    let (page, id) = s.map.topic_by_uid(&link[1..]).unwrap();
    assert_eq!((page, s.map.page(1).unwrap().nodes[id].text.as_str()), (1, "Fern"));
    assert!(s.execute("node.linkTo", json!({"id": from, "target": "9", "page": 1})).is_err());
    assert!(s.execute("node.linkTo", json!({"id": from, "target": "0", "page": 7})).is_err());
    // zum Zwilling auf einer kopierten Seite geht es auch
    let uid = s.map.ensure_uid(from);
    s.execute("page.add", json!({"copy": true})).unwrap();
    s.execute("page.switch", json!({"index": 0})).unwrap();
    s.execute("node.linkTo", json!({"id": 1, "target": from, "page": 1})).unwrap();
    assert_eq!(s.map.topic_by_uid(&s.map.nodes[1].link.clone().unwrap()[1..]), Some((1, from)));
    // in älteren Dateien trägt er dieselbe Kennung: Der Link führte zum Punkt der eigenen Seite
    s.map.page_mut(1).unwrap().nodes[from].uid = uid;
    assert!(s.execute("node.linkTo", json!({"id": 1, "target": from, "page": 1})).is_err());
}

/// Ausgeschnitten und auf einer anderen Seite eingefügt führt der Link weiter hin; noch einmal eingefügt ist es eine Kopie.
#[test]
fn a_link_follows_a_topic_to_its_new_page() {
    use serde_json::json;
    let mut m = Map::new("Mitte");
    let (from, goal) = (m.add_child(0, "Quelle"), m.add_child(0, "Ziel"));
    let mut s = crate::engine::Session::new(m);
    s.execute("node.linkTo", json!({"id": from, "target": goal})).unwrap();
    let uid = s.map.nodes[from].link.clone().unwrap()[1..].to_string();
    s.execute("page.add", json!({"title": "Zwei"})).unwrap();
    s.execute("page.add", json!({"title": "Drei"})).unwrap();
    s.execute("page.switch", json!({"index": 0})).unwrap();
    s.execute("edit.cut", json!({"id": goal})).unwrap();
    s.execute("page.switch", json!({"index": 1})).unwrap();
    s.execute("edit.paste", json!({"id": 0})).unwrap();
    assert_eq!(s.map.topic_by_uid(&uid).map(|t| t.0), Some(1));
    s.execute("page.switch", json!({"index": 2})).unwrap();
    s.execute("edit.paste", json!({"id": 0})).unwrap();
    assert!(crate::slides::node_of(&s.map, &uid).is_none(), "die zweite Kopie trägt eine eigene Kennung");
    assert_eq!(s.map.topic_by_uid(&uid).map(|t| t.0), Some(1));
}
