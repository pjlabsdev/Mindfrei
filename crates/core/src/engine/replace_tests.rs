use super::*;

#[test]
fn replace_counts_occurrences_including_notes() {
    let mut s = Session::new(Map::new("İ A a A"));
    let id = s.map.root;
    s.map.nodes[id].note = "a a".into();
    let v = s.execute("edit.replace", json!({"find":"a", "replace":"aa", "notes":true})).unwrap();
    assert_eq!(v["replaced"], 5);
    assert_eq!(s.map.nodes[id].text, "İ aa aa aa");
    assert_eq!(s.map.nodes[id].note, "aa aa");
    assert_eq!(s.undo.len(), 1);
    assert_eq!(replace_counted("AAa", "A", "A", true, true).unwrap().1, 2);
}

#[test]
fn table_paste_preserves_quotes_and_rolls_back_invalid_input() {
    let mut s = Session::new(Map::new("T"));
    s.execute("node.table", json!({"csv":"A,B\r\n\"x;y,z\",\"a\"\"b\"\r\n"})).unwrap();
    let saved = s.map.clone();
    let table = saved.nodes[saved.root].table.as_ref().unwrap();
    assert_eq!(table[1], ["x;y,z", "a\"b"]);
    for csv in ["\"offen".to_string(), "a;".repeat(crate::table::MAX_COLS), "a\n".repeat(crate::table::MAX_ROWS + 1)] {
        assert!(s.execute("node.table", json!({"csv":csv})).is_err());
        assert_eq!(s.map, saved);
        assert_eq!(s.undo.len(), 1);
    }
    let rows = crate::model::parse_table("A\tB\r\n\"a\nb\"\tc\r\n").unwrap();
    assert_eq!(rows[1], ["a\nb", "c"]);
    s.execute("node.table", json!({"cells":[["A"],[""]]})).unwrap();
    assert_eq!(s.map.nodes[s.map.root].table.as_ref().unwrap().len(), 2);
    let saved = crate::mm::parse(&crate::mm::write(&s.map)).unwrap();
    assert_eq!(saved.nodes[saved.root].table, s.map.nodes[s.map.root].table);
}

#[test]
fn unicode_replace() {
    assert_eq!(replace_text("İstanbul x", "x", "y", true, false).as_deref(), Some("İstanbul y"));
    assert_eq!(replace_text("ẞtraße groß", "groß", "klein", true, false).as_deref(), Some("ẞtraße klein"));
    assert_eq!(replace_text("Kelvin K k", "k", "_", true, false).as_deref(), Some("_elvin _ _"));
    assert_eq!(replace_text("aXbXc", "x", "-", false, false).as_deref(), Some("a-bXc"));
}

#[test]
fn bad_ids_are_errors() {
    let mut s = Session::default();
    s.execute("node.addChild", json!({"text": "A"})).unwrap();
    assert!(s.execute("node.reparent", json!({"path": "0", "parent": 999})).is_err());
    assert!(s.execute("arrow.add", json!({"from": 1, "to": 999})).is_err());
    assert!(s.execute("node.linkTo", json!({"path": "0", "target": 999})).is_err());
    // Vorbedingung prüft das Ziel, nicht die Auswahl
    s.execute("node.addChild", json!({"path": "0", "text": "B"})).unwrap();
    s.sel = s.map.root;
    assert!(s.execute("format.bold", json!({"path": "0/0"})).is_ok());
    // Befehl ohne Wirkung: kein Verlaufsschritt
    let n = s.undo.len();
    s.execute("node.moveUp", json!({"path": "0/0"})).unwrap();
    assert_eq!(s.undo.len(), n);
}
