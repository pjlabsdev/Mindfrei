//! Einstellbares Verhalten: Einfügen als ein Punkt, Grenze für Rückgängig.

use super::*;

#[test]
fn paste_text_as_one_topic() {
    let mut s = Session::new(Map::new("Wurzel"));
    let root = s.map.root;
    let v = s.execute("edit.paste", json!({"text": "Erste Zeile\nZweite Zeile\n", "as": "one"})).unwrap();
    assert_eq!(v["inserted"], 1);
    assert_eq!(s.map.nodes[root].children.len(), 1);
    let id = s.map.nodes[root].children[0];
    assert_eq!(s.map.nodes[id].text, "Erste Zeile\nZweite Zeile");
}

#[test]
fn paste_text_as_outline_stays_default() {
    let mut s = Session::new(Map::new("Wurzel"));
    let root = s.map.root;
    s.execute("edit.paste", json!({"text": "A\nB\nC"})).unwrap();
    assert_eq!(s.map.nodes[root].children.len(), 3);
}

#[test]
fn undo_keeps_only_the_newest_steps() {
    let mut s = Session::new(Map::new("Wurzel"));
    let root = s.map.root;
    for i in 0..30 {
        s.execute("node.addChild", json!({"id": root, "text": format!("P{i}")})).unwrap();
    }
    assert_eq!(s.undo.len(), 30);
    s.trim_undo_to(10);
    assert_eq!(s.undo.len(), 10);
    // die neuesten bleiben: zehnmal zurück lässt noch 20 Unterpunkte stehen
    for _ in 0..10 {
        s.execute("edit.undo", json!({})).unwrap();
    }
    assert_eq!(s.map.nodes[root].children.len(), 20);
}

#[test]
fn pasted_addresses_become_links() {
    let mut s = Session::new(Map::new("Wurzel"));
    let link = |s: &Session| s.map.nodes[s.sel].link.clone();
    s.execute("edit.paste", json!({"path": "", "text": "https://example.com/seite\n"})).unwrap();
    assert_eq!((s.map.nodes[s.sel].text.as_str(), link(&s).as_deref()), ("https://example.com/seite", Some("https://example.com/seite")));
    s.execute("edit.paste", json!({"path": "", "text": "name@beispiel.de", "as": "one"})).unwrap();
    assert_eq!(link(&s).as_deref(), Some("name@beispiel.de"));
    s.execute("edit.paste", json!({"path": "", "text": "Quellen\n  www.beispiel.de\n  Node.js"})).unwrap();
    let kids = s.map.nodes[s.sel].children.clone();
    assert_eq!(kids.iter().map(|&k| s.map.nodes[k].link.is_some()).collect::<Vec<_>>(), [true, false]);
    s.execute("edit.paste", json!({"path": "", "text": "https://example.com", "links": false})).unwrap();
    assert_eq!(link(&s), None);
}

#[test]
fn copied_cells_become_a_table() {
    let mut s = Session::new(Map::new("Wurzel"));
    s.execute("edit.paste", json!({"text": "Name\tPreis\r\nApfel\t\"2\n3\"\r\n", "as": "table"})).unwrap();
    assert_eq!(s.map.nodes[s.sel].table, Some(vec![vec!["Name".to_string(), "Preis".into()], vec!["Apfel".into(), "2\n3".into()]]));
    s.execute("edit.undo", json!({})).unwrap();
    assert!(s.map.nodes[s.map.root].children.is_empty());
    let long = "A\tB\n".repeat(crate::table::MAX_ROWS + 1);
    assert!(s.execute("edit.paste", json!({"text": long, "as": "table"})).is_err());
}
