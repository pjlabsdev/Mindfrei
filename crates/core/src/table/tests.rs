use super::*;
use crate::engine::Session;
use crate::model::Map;

fn sample() -> (Session, NodeId) {
    let mut s = Session::new(Map::new("Mitte"));
    s.execute("node.addChild", json!({"text": "Zahlen"})).unwrap();
    let id = s.sel;
    s.execute("node.table", json!({"id": id, "csv": "Monat;Umsatz;Ziel\nJänner;12.400;12.000\nFebruar;9.800;12.000\nMärz;1,5;3"})).unwrap();
    (s, id)
}

fn cells(s: &Session, id: NodeId) -> Vec<Vec<String>> {
    s.map.nodes[id].table.clone().unwrap()
}

#[test]
fn numbers() {
    assert_eq!(parse_number("12.400"), Some((12400.0, true)));
    assert_eq!(parse_number("1.234,5"), Some((1234.5, true)));
    assert_eq!(parse_number("1,5"), Some((1.5, true)));
    assert_eq!(parse_number("3.25"), Some((3.25, false)));
    assert_eq!(parse_number("1,234.5"), Some((1234.5, false)));
    assert_eq!(parse_number("-7 €"), Some((-7.0, false)));
    assert_eq!(parse_number("12 %"), Some((12.0, false)));
    assert_eq!(parse_number("Jänner"), None);
    assert_eq!(format_number(23701.5, true), "23.701,5");
    assert_eq!(format_number(1234.0, false), "1234");
    assert_eq!(format_number(-0.333, false), "-0.33");
}

#[test]
fn calc_column_appends_labelled_row_and_reuses_it() {
    let (mut s, id) = sample();
    let r = s.execute("table.calc", json!({"id": id, "fn": "sum", "col": 1})).unwrap();
    assert_eq!(r["text"], "22.201,5");
    let t = cells(&s, id);
    assert_eq!(t.len(), 5);
    assert_eq!(t[4][0], "Summe");
    // zweite Spalte in dieselbe Ergebniszeile
    s.execute("table.calc", json!({"id": id, "fn": "sum", "col": 2})).unwrap();
    let t = cells(&s, id);
    assert_eq!(t.len(), 5);
    assert_eq!(t[4][2], "24.003");
    let r = s.execute("table.calc", json!({"id": id, "fn": "avg", "row": 1, "write": false})).unwrap();
    assert_eq!(r["text"], "12.200");
    let r = s.execute("table.calc", json!({"id": id, "fn": "max", "col": 1, "at": {"row": 0, "col": 0}})).unwrap();
    assert_eq!(r["text"], "12.400");
    assert!(s.execute("table.calc", json!({"id": id, "fn": "sum", "col": 0, "write": false})).is_err());
    assert_eq!(s.execute("table.calc", json!({"id": id, "fn": "count", "col": 0, "write": false})).unwrap()["value"], 0.0);
}

#[test]
fn merge_split_and_structure_changes() {
    let (mut s, id) = sample();
    s.execute("table.merge", json!({"id": id, "row": 1, "col": 1, "cols": 2})).unwrap();
    let t = cells(&s, id);
    assert_eq!(t[1][1], "12.400 12.000");
    assert_eq!(t[1][2], "");
    let f = fmt_of(&s.map.nodes[id]);
    assert_eq!(f.span(1, 1), Some((1, 2)));
    assert_eq!(f.span(1, 2), None);
    // Bereich, der die Verbindung schneidet
    assert!(s.execute("table.merge", json!({"id": id, "row": 0, "col": 2, "rows": 2})).is_err());
    // Spalte davor einfügen verschiebt, mitten hinein vergrößert
    s.execute("table.insert", json!({"id": id, "col": 0})).unwrap();
    assert_eq!(fmt_of(&s.map.nodes[id]).merges, vec![Merge { row: 1, col: 2, rows: 1, cols: 2 }]);
    s.execute("table.insert", json!({"id": id, "col": 2, "after": true})).unwrap();
    assert_eq!(fmt_of(&s.map.nodes[id]).merges, vec![Merge { row: 1, col: 2, rows: 1, cols: 3 }]);
    s.execute("table.delete", json!({"id": id, "col": 3})).unwrap();
    s.execute("table.delete", json!({"id": id, "col": 3})).unwrap();
    // auf eine Zelle geschrumpft: Verbindung fällt weg
    assert!(fmt_of(&s.map.nodes[id]).merges.is_empty());
    s.execute("table.merge", json!({"id": id, "row": 2, "col": 0, "rows": 2})).unwrap();
    s.execute("table.split", json!({"id": id, "row": 3, "col": 0})).unwrap();
    assert!(fmt_of(&s.map.nodes[id]).merges.is_empty());
    assert!(s.execute("table.split", json!({"id": id, "row": 3, "col": 0})).is_err());
    // rückgängig stellt die Verbindung wieder her
    s.execute("edit.undo", json!({})).unwrap();
    assert_eq!(fmt_of(&s.map.nodes[id]).merges.len(), 1);
}

#[test]
fn transpose_fill_width_and_file_roundtrip() {
    let (mut s, id) = sample();
    s.execute("table.merge", json!({"id": id, "row": 0, "col": 1, "cols": 2})).unwrap();
    s.execute("table.fill", json!({"id": id, "row": 1, "col": 0, "cols": 2, "color": "#FFEE00"})).unwrap();
    s.execute("table.width", json!({"id": id, "col": 0, "width": 150})).unwrap();
    s.execute("table.transpose", json!({"id": id})).unwrap();
    let t = cells(&s, id);
    assert_eq!((t.len(), t[0].len()), (3, 4));
    assert_eq!(t[1][0], "Umsatz Ziel");
    let f = fmt_of(&s.map.nodes[id]);
    assert_eq!(f.merges, vec![Merge { row: 1, col: 0, rows: 2, cols: 1 }]);
    assert_eq!(f.fill(0, 1), Some("#ffee00"));
    assert_eq!(f.fill(1, 1), Some("#ffee00"));
    s.execute("table.width", json!({"id": id, "col": 1, "width": 9999})).unwrap();
    assert_eq!(fmt_of(&s.map.nodes[id]).width(1), Some(600.0));
    assert!(s.execute("table.fill", json!({"id": id, "row": 0, "col": 0, "color": "rot"})).is_err());
    // in der Datei bleibt alles erhalten
    let xml = crate::mm::write(&s.map);
    let m = crate::mm::parse(&xml).unwrap();
    let n = m.preorder().into_iter().find(|&i| m.nodes[i].text == "Zahlen").unwrap();
    assert_eq!(fmt_of(&m.nodes[n]), fmt_of(&s.map.nodes[id]));
    // Tabelle entfernen nimmt die Gestaltung mit
    s.execute("node.table", json!({"id": id, "remove": true})).unwrap();
    assert!(s.map.nodes[id].prop(P_TABLE_FMT).is_none());
}

#[test]
fn format_survives_garbage() {
    let f = TableFmt::decode("m 0 0 2 2;m 1 1 2 2;f 9 9 #zzzzzz;w 1 abc;x;m 0 0 1 1");
    assert_eq!(f.merges.len(), 2);
    let mut g = f.clone();
    g.fit(3, 3);
    assert_eq!(g.merges.len(), 1);
    assert!(g.fills.is_empty() && g.widths.is_empty());
}
