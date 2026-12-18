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
