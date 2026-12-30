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

fn session(cells: Json) -> (Session, NodeId) {
    let mut s = Session::new(Map::new("Mitte"));
    s.execute("node.addChild", json!({"text": "Zahlen"})).unwrap();
    let id = s.sel;
    s.execute("node.table", json!({"id": id, "cells": cells})).unwrap();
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
    assert_eq!((parse_number("0.125"), parse_number("-0.500")), (Some((0.125, false)), Some((-0.5, false))));
    assert_eq!(parse_number("1,234.5"), Some((1234.5, false)));
    assert_eq!(parse_number("-7 €"), Some((-7.0, false)));
    assert_eq!(parse_number("12 %"), Some((12.0, false)));
    assert_eq!(parse_number("Jänner"), None);
    assert_eq!(format_number(23701.5, true), "23.701,5");
    assert_eq!(format_number(1234.0, false), "1234");
    assert_eq!(format_number(-0.333, false), "-0.33");
    assert_eq!(format_number(2.5e19, true), "25.000.000.000.000.000.000");
    for (t, v) in [("1,234,567", 1_234_567.0), ("30,- €", 30.0), ("CHF100", f64::NAN), ("100.-", 100.0), ("−7", -7.0), ("- 5", -5.0)] {
        assert_eq!(parse_number(t).map(|n| n.0), Some(v).filter(|v| !v.is_nan()), "{t}");
    }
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

#[test]
fn cell_format_borders_and_style_survive_the_file() {
    let (mut s, id) = sample();
    s.execute("table.style", json!({"id": id, "style": "head-1", "total": true})).unwrap();
    s.execute("table.format", json!({"id": id, "row": 1, "col": 1, "rows": 3, "cols": 2, "align": "right", "bold": true, "color": "#AA0000", "size": 14, "turn": 90})).unwrap();
    s.execute("table.border", json!({"id": id, "row": 1, "col": 1, "which": "outside", "line": "double", "width": 1.5, "color": "#112233"})).unwrap();
    s.execute("table.height", json!({"id": id, "row": 2, "height": 60})).unwrap();
    s.execute("table.layout", json!({"id": id, "align": "center", "marginX": 12})).unwrap();
    s.execute("table.cell", json!({"id": id, "row": 1, "col": 0, "text": "zwei\nZeilen"})).unwrap();
    let f = fmt_of(&s.map.nodes[id]);
    let l = f.look(1, 1, 4, 3);
    assert_eq!((l.bold, l.h, l.color, l.size, l.turn), (true, HAlign::Right, Some([0xaa, 0, 0]), Some(14.0), 90));
    assert!(matches!(f.edge_h(1, 1, 4, 3), Edge::Line(l) if l.kind == LineKind::Double && l.width == 1.5 && l.color == "#112233"));
    let m = crate::mm::parse(&crate::mm::write(&s.map)).unwrap();
    let n = m.preorder().into_iter().find(|&i| m.nodes[i].text == "Zahlen").unwrap();
    assert_eq!(fmt_of(&m.nodes[n]), f);
    assert_eq!(m.nodes[n].table, s.map.nodes[id].table);
    assert_eq!(m.nodes[n].table.as_ref().unwrap()[1][0], "zwei\nZeilen");
    // Zurücksetzen lässt die Ausrichtung stehen
    s.execute("table.style", json!({"id": id, "style": null, "reset": true})).unwrap();
    let f = fmt_of(&s.map.nodes[id]);
    assert!(f.lines_h.is_empty() && f.look(1, 1, 4, 3).color.is_none() && f.look(1, 1, 4, 3).h == HAlign::Right);
    for bad in [json!({"id": id, "style": "gibtsnicht"}), json!({"id": id, "style": "head-9"})] {
        assert!(s.execute("table.style", bad).is_err());
    }
}

#[test]
fn rows_and_columns_carry_their_format_along() {
    let mut t = Table::new(3, 3);
    t.set_fill(1, 1, 1, 1, Some("#ff0000")).unwrap();
    t.format(Merge { row: 1, col: 0, rows: 1, cols: 3 }, |f| f.bold = Some(true));
    t.border(Merge { row: 0, col: 0, rows: 3, cols: 3 }, "all", Some(Line::new(LineKind::Solid, 1.0, "#000000"))).unwrap();
    let full = |t: &Table| t.fmt.lines_h.len() == (t.rows() + 1) * t.cols() && t.fmt.lines_v.len() == t.rows() * (t.cols() + 1);
    assert!(full(&t));
    t.insert_row_like(2, Some(1)).unwrap();
    assert_eq!((t.fmt.fill(1, 1), t.fmt.fill(2, 1)), (Some("#ff0000"), Some("#ff0000")));
    assert_eq!(t.fmt.cells[&(2, 0)].bold, Some(true));
    assert!(full(&t), "{:?}", t.fmt.lines_h.keys());
    t.insert_col_like(0, Some(0)).unwrap();
    t.insert_col_like(4, Some(3)).unwrap();
    assert!(full(&t));
    assert_eq!(t.fmt.fill(1, 2), Some("#ff0000"));
    for _ in 0..3 {
        t.delete_row(t.rows() - 1).unwrap();
        assert!(full(&t));
    }
    for _ in 0..4 {
        t.delete_col(0).unwrap();
        assert!(full(&t));
    }
    // Löschen der ersten Zeile einer verbundenen Zelle behält Text und Farbe
    let mut t = Table::new(3, 2);
    t.set_text(0, 0, "bleibt").unwrap();
    t.set_fill(0, 0, 1, 1, Some("#00ff00")).unwrap();
    t.merge(0, 0, 3, 1).unwrap();
    t.delete_row(0).unwrap();
    assert_eq!((t.cells[0][0].as_str(), t.fmt.fill(0, 0), t.fmt.span(0, 0)), ("bleibt", Some("#00ff00"), Some((2, 1))));
}

#[test]
fn split_a_cell_like_word() {
    let mut t = Table::new(2, 2);
    t.set_text(0, 0, "oben").unwrap();
    t.set_text(1, 0, "unten").unwrap();
    t.set_text(0, 1, "rechts").unwrap();
    t.split_into(0, 0, 2, 3).unwrap();
    assert_eq!((t.rows(), t.cols()), (3, 4));
    // die geteilte Zelle: 2 × 3 einzelne Zellen, Text links oben
    for r in 0..2 {
        for c in 0..3 {
            assert_eq!(t.fmt.span(r, c), Some((1, 1)));
        }
    }
    assert_eq!(t.cells[0][0], "oben");
    // Nachbarn erstrecken sich über das neue Raster
    assert_eq!((t.fmt.span(0, 3), t.cells[0][3].as_str()), (Some((2, 1)), "rechts"));
    assert_eq!((t.fmt.span(2, 0), t.cells[2][0].as_str()), (Some((1, 3)), "unten"));
    // verbundene Zelle wieder aufteilen: braucht keine neuen Spalten
    t.split_into(2, 0, 1, 2).unwrap();
    assert_eq!((t.rows(), t.cols()), (3, 4));
    assert_eq!((t.fmt.span(2, 0), t.fmt.span(2, 1)), (Some((1, 1)), Some((1, 2))));
    assert!(t.split_into(0, 0, 1, MAX_COLS + 1).is_err());
    assert!(t.split_into(0, 0, usize::MAX, 2).is_err());
}

#[test]
fn cells_move_when_inserted_or_deleted() {
    let row = |t: &Table, r: usize| t.cells[r].join("|");
    let mut t = Table::new(2, 3);
    t.paste(0, 0, &[vec!["a".into(), "b".into(), "c".into()], vec!["d".into(), "e".into(), "f".into()]]).unwrap();
    let one = |row, col| Merge { row, col, rows: 1, cols: 1 };
    t.shift_cells(one(0, 0), super::structure::Shift::Left).unwrap();
    assert_eq!((row(&t, 0), row(&t, 1)), ("b|c|".into(), "d|e|f".into()));
    t.shift_cells(one(1, 1), super::structure::Shift::Right).unwrap();
    assert_eq!((row(&t, 0), row(&t, 1)), ("b|c||".into(), "d||e|f".into()));
    t.shift_cells(one(0, 0), super::structure::Shift::Up).unwrap();
    assert_eq!((row(&t, 0), row(&t, 1)), ("d|c||".into(), "||e|f".into()));
    t.shift_cells(one(0, 1), super::structure::Shift::Down).unwrap();
    assert_eq!((t.rows(), row(&t, 0), row(&t, 1)), (2, "d|||".into(), "|c|e|f".into()));
    // Einfügen über den Rand hinaus vergrößert die Tabelle
    t.paste(1, 3, &[vec!["x".into(), "y".into()], vec!["z".into()]]).unwrap();
    assert_eq!((t.rows(), t.cols(), t.cells[2][3].as_str()), (3, 5, "z"));
}

#[test]
fn formulas_like_word() {
    let mut t = Table::new(4, 3);
    t.paste(0, 0, &[vec!["Posten".into(), "2".into(), "1,5".into()], vec!["A".into(), "10".into(), "2,5".into()], vec!["B".into(), "20".into(), "".into()]]).unwrap();
    let v = |f: &str| eval_formula(&t, (3, 1), f).map(|x| x.0);
    assert_eq!(v("=SUM(ABOVE)"), Ok(32.0));
    assert_eq!(v("=summe(über)"), Ok(32.0));
    assert_eq!(v("=B2*C2+1"), Ok(26.0));
    assert_eq!(v("=AVERAGE(B1:C2)"), Ok(4.0));
    assert_eq!(v("=ROUND(10/3;2)"), Ok(3.33));
    assert_eq!(v("=2^3^2-1,5"), Ok(510.5));
    assert_eq!(v("=-(B1-5)*10%"), Ok(0.30000000000000004));
    assert_eq!(v("=COUNT(LEFT)"), Ok(0.0));
    for bad in ["", "=", "=1/0", "=SUM(", "=Z99", "=FOO(1)", "=1+", "=((((1", "=A1:B2", "=1 2"] {
        assert!(v(bad).is_err(), "{bad}");
    }
    assert!(v(&format!("={}1", "(".repeat(5000))).is_err());
    assert!(v(&format!("={}1", "-".repeat(5000))).is_ok());
    assert_eq!(t.set_formula(3, 1, Some("SUM(ABOVE)"), Some("#.##0,00 €")).unwrap(), "32,00 €");
    t.set_text(1, 1, "1000").unwrap();
    assert_eq!(t.recalc(), 0);
    assert_eq!(t.cells[3][1], "1.022,00 €");
    // Text eintippen überschreibt die Formel
    t.set_text(3, 1, "fest").unwrap();
    assert_eq!((t.recalc(), t.cells[3][1].as_str()), (0, "fest"));
    assert_eq!((format_as(-0.001, "0,00", true), format_as(1234567.5, "#.##0", true), format_as(12.0, "0 %", true)), ("0,00".into(), "1.234.568".into(), "12 %".into()));
}

/// Zeilen einfügen, löschen, ordnen und spiegeln: Formeln rechnen weiter mit denselben Zellen.
#[test]
fn formulas_follow_their_cells() {
    let formulas = |t: &Table| t.fmt.cells.iter().filter_map(|(k, f)| Some((cell_name(k.0, k.1), f.formula.clone()?))).collect::<Vec<_>>();
    let is = |t: &Table, want: &[(&str, &str)]| assert_eq!(formulas(t), want.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect::<Vec<_>>());
    let mut t = Table::new(4, 4);
    let rows: Vec<Vec<String>> = ["Posten;Menge;Preis;Betrag", "Versand;1;18", "Arbeit;8;65", "Summe"].iter().map(|l| l.split(';').map(String::from).collect()).collect();
    t.paste(0, 0, &rows).unwrap();
    for (r, c, f) in [(1, 3, "=B2*C2"), (2, 3, "=B3 * C3"), (3, 3, "=SUM(D2:D3)"), (3, 1, "=SUM(ABOVE)")] {
        t.set_formula(r, c, Some(f), None).unwrap();
    }
    t.insert_row(1).unwrap();
    is(&t, &[("D3", "=B3*C3"), ("D4", "=B4 * C4"), ("B5", "=SUM(ABOVE)"), ("D5", "=SUM(D3:D4)")]);
    t.delete_row(1).unwrap();
    t.insert_col(0).unwrap();
    is(&t, &[("E2", "=C2*D2"), ("E3", "=C3 * D3"), ("C4", "=SUM(ABOVE)"), ("E4", "=SUM(E2:E3)")]);
    t.delete_col(0).unwrap();
    // nach dem Ordnen steht hinter jedem Posten weiter sein Betrag
    t.sort(&[SortKey { col: 0, ..Default::default() }], true).unwrap();
    assert_eq!((t.cells[1][0].as_str(), t.cells[1][3].as_str(), t.cells[3][0].as_str(), t.cells[3][3].as_str()), ("Arbeit", "520", "Versand", "18"));
    is(&t, &[("D2", "=B2 * C2"), ("B3", "=SUM(ABOVE)"), ("D3", "=SUM(D2:D3)"), ("D4", "=B4*C4")]);
    let mut t = Table::new(3, 2);
    t.paste(0, 0, &[vec!["1".into()], vec!["2".into()]]).unwrap();
    t.set_formula(2, 0, Some("=SUM(ABOVE)"), None).unwrap();
    t.set_formula(2, 1, Some("=SUM(A1:A2)+A1"), None).unwrap();
    t.transpose().unwrap();
    is(&t, &[("C1", "=SUM(LEFT)"), ("C2", "=SUM(A1:B1)+A1")]);
    assert_eq!((t.recalc(), t.cells[0][2].as_str(), t.cells[1][2].as_str()), (0, "3", "4"));
    // eine Zelle fällt weg: Das Ergebnis bleibt stehen, die Formel geht
    t.delete_col(0).unwrap();
    is(&t, &[("B1", "=SUM(LEFT)")]);
    assert_eq!(t.cells[1][1], "4");
}

#[test]
fn chains_are_followed_and_circles_change_nothing() {
    let mut t = Table::new(6, 1);
    t.set_text(5, 0, "1").unwrap();
    for r in (0..5).rev() {
        t.set_formula(r, 0, Some(&format!("=A{}+1", r + 2)), None).unwrap();
    }
    t.set_text(5, 0, "10").unwrap();
    assert_eq!((t.recalc(), t.cells[0][0].as_str()), (0, "15"));
    t.set_formula(5, 0, Some("=A1"), None).unwrap();
    let before = t.cells.clone();
    assert!(t.recalc() > 0);
    assert_eq!(t.cells, before);
    // verbundene Texte überschreibt kein Rechnen mehr
    let mut t = Table::new(1, 2);
    t.set_formula(0, 0, Some("=1+1"), None).unwrap();
    t.set_text(0, 1, "Stück").unwrap();
    t.merge(0, 0, 1, 2).unwrap();
    assert_eq!((t.recalc(), t.cells[0][0].as_str()), (0, "2 Stück"));
}

#[test]
fn sort_text_numbers_and_dates() {
    let mut t = Table::new(1, 1);
    let rows: Vec<Vec<String>> = ["Name;Zahl;Tag", "Öl;10;1.2.2026", "apfel;9;15.1.2026", "Zimt;;3.3.2025", "Apfel;100;"].iter().map(|l| l.split(';').map(String::from).collect()).collect();
    t.paste(0, 0, &rows).unwrap();
    t.set_fill(1, 0, 1, 1, Some("#ff0000")).unwrap();
    let col = |t: &Table, c: usize| t.cells.iter().skip(1).map(|r| r[c].clone()).collect::<Vec<_>>().join(",");
    let key = |col, kind, desc| SortKey { col, kind, desc };
    t.sort(&[key(0, SortKind::Text, false), key(1, SortKind::Number, true)], true).unwrap();
    assert_eq!((col(&t, 0), col(&t, 1)), ("Apfel,apfel,Öl,Zimt".into(), "100,9,10,".into()));
    assert_eq!(t.fmt.fill(3, 0), Some("#ff0000"));
    t.sort(&[key(1, SortKind::Number, false)], true).unwrap();
    assert_eq!(col(&t, 1), "9,10,100,");
    t.sort(&[key(2, SortKind::Date, true)], true).unwrap();
    assert_eq!(col(&t, 2), "1.2.2026,15.1.2026,3.3.2025,");
    t.merge(1, 0, 2, 1).unwrap();
    assert!(t.sort(&[key(0, SortKind::Text, false)], true).is_err());
}

#[test]
fn text_to_table_and_back() {
    let mut s = Session::new(Map::new("Mitte"));
    s.execute("node.addChild", json!({"text": "Name;Ort\nAda;Wien;mehr\nBob"})).unwrap();
    let id = s.sel;
    s.execute("table.fromText", json!({"id": id, "cols": 2})).unwrap();
    assert_eq!(cells(&s, id), vec![vec!["Name", "Ort"], vec!["Ada", "Wien;mehr"], vec!["Bob", ""]]);
    assert_eq!(s.map.nodes[id].text, "");
    let new = s.execute("table.splitTable", json!({"id": id, "row": 2})).unwrap()["id"].as_u64().unwrap() as usize;
    assert_eq!((cells(&s, id).len(), cells(&s, new)), (2, vec![vec!["Bob".to_string(), String::new()]]));
    assert_eq!(s.map.nodes[s.map.root].children, vec![id, new]);
    s.execute("table.toText", json!({"id": id, "separator": "semicolon"})).unwrap();
    assert_eq!(s.map.nodes[id].text, "Name;Ort\nAda;Wien;mehr");
    assert!(s.map.nodes[id].table.is_none());
}

#[test]
fn quick_tables_and_exports() {
    for (id, _) in QUICK {
        let t = Table::quick(id, "2026-12").unwrap();
        assert!(t.cells.iter().all(|r| r.len() == t.cols()), "{id}");
        let (h, d) = (t.html(), t.docx(0));
        assert_eq!(h.matches("<tr").count(), t.rows());
        for tag in ["w:tbl", "w:tr", "w:tc", "w:p", "w:r", "w:tcPr", "w:tcBorders"] {
            let open = d.matches(&format!("<{tag}>")).count();
            assert_eq!(open, d.matches(&format!("</{tag}>")).count(), "{id}: {tag}");
        }
    }
    let t = Table::quick("calendar", "2026-12").unwrap();
    // 1. Dezember 2026 ist ein Dienstag
    assert_eq!((t.cells[2][0].as_str(), t.cells[2][1].as_str(), t.rows()), ("", "1", 7));
    assert_eq!(Table::quick("calendar", "2027-02").unwrap().rows(), 6);
    assert!(Table::quick("calendar", "2026-13").is_err());
    assert!(Table::quick("calendar", &this_month()).is_ok());
    assert_eq!(Table::quick("costs", "").unwrap().cells[4][3], "778,50");
    // alle Vorlagen liefern zu jeder Zelle lesbare Schrift
    let mut t = Table::new(4, 4);
    t.fmt.options = Options { header: true, total: true, band_rows: true, first_col: true, last_col: true, band_cols: true };
    for id in style_ids() {
        t.fmt.style = id.clone();
        let l = t.fmt.look(0, 0, 4, 4);
        assert!(l.fill.is_some() && l.color.is_some() && l.fill != l.color, "{id}");
        assert_eq!(TableFmt::decode(&t.fmt.encode()), t.fmt);
    }
}

#[test]
fn split_every_cell_of_a_range() {
    let mut t = Table::new(2, 2);
    for (i, c) in t.cells.iter_mut().flatten().enumerate() {
        *c = i.to_string();
    }
    t.split_each(Merge { row: 0, col: 0, rows: 2, cols: 2 }, 2, 3).expect("teilen");
    assert_eq!((t.rows(), t.cols()), (4, 6));
    assert!(t.fmt.merges.is_empty(), "{:?}", t.fmt.merges);
    assert_eq!((t.cells[0][0].as_str(), t.cells[0][3].as_str(), t.cells[2][0].as_str(), t.cells[2][3].as_str()), ("0", "1", "2", "3"));
}

#[test]
fn merging_far_outside_is_an_error() {
    let mut t = Table::new(2, 2);
    for (r, c, rows, cols) in [(1, usize::MAX, 1, 4), (0, 0, usize::MAX, usize::MAX), (0, 1, 1, 2), (2, 0, 1, 2)] {
        assert!(t.merge(r, c, rows, cols).is_err(), "{r}/{c} {rows}x{cols}");
    }
    assert!(t.paste(usize::MAX, 0, &[vec!["x".into()]]).is_err() && t.paste(0, usize::MAX, &[vec!["x".into()]]).is_err());
    let mut s = Session::default();
    s.execute("table.create", json!({"rows": 2, "cols": 2})).unwrap();
    for p in [json!({"row": 0, "count": u64::MAX}), json!({"col": 0, "count": u64::MAX}), json!({"row": u64::MAX}), json!({"col": u64::MAX, "after": true})] {
        // eine Stelle hinter dem Ende heißt „am Ende“, zu viele sind ein Fehler
        let r = s.execute("table.insert", p.clone());
        assert_eq!(r.is_err(), p.get("count").is_some(), "{p}: {r:?}");
        assert!(!r.is_err_and(|e| e.contains("interner")), "{p}");
    }
    t.merge(0, 0, 1, 2).unwrap();
}

#[test]
fn copied_cells_are_told_from_outlines() {
    for t in ["Name\tPreis\r\nApfel\t2\r\n", "\tJan\tFeb\nUmsatz\t1\t2", "A\tB", "A\t\"zwei\nZeilen\"\nC\tD", "A\t\n\tB"] {
        assert!(is_cells(t), "{t:?}");
    }
    for t in ["", "A", "A\nB", "A\n\tB\n\tC", "A\n\tB\n\t\tC", "\tA\n\tB", "A\tB\nC", "A\tB\n\nC\tD", "A\t\nB\t", "A\t\"offen"] {
        assert!(!is_cells(t), "{t:?}");
    }
}

/// Wie mit Umschalt+Alt+Pfeil in Word: Die Zeile nimmt Farbe, Verbindungen und Formeln mit.
#[test]
fn rows_move_with_their_look() {
    let (mut s, id) = session(json!([["a", "1", ""], ["b", "2", ""], ["c", "3", ""], ["d", "4", ""]]));
    s.execute("table.fill", json!({"id": id, "row": 0, "col": 0, "color": "#ffee00"})).unwrap();
    s.execute("table.formula", json!({"id": id, "row": 0, "col": 2, "formula": "=B1*10"})).unwrap();
    s.execute("table.merge", json!({"id": id, "row": 1, "col": 2, "rows": 2, "cols": 1})).unwrap();
    // die beiden verbundenen Zeilen rücken gemeinsam auf
    assert_eq!(s.execute("table.moveRows", json!({"id": id, "row": 0})).unwrap()["row"], 2);
    assert_eq!(cells(&s, id).iter().map(|r| r[0].clone()).collect::<Vec<_>>(), ["b", "c", "a", "d"]);
    let f = fmt_of(&s.map.nodes[id]);
    assert_eq!((f.fill(2, 0), f.merges.clone()), (Some("#ffee00"), vec![Merge { row: 0, col: 2, rows: 2, cols: 1 }]));
    assert_eq!(cells(&s, id)[2][2], "10");
    s.execute("table.cell", json!({"id": id, "row": 2, "col": 1, "text": "7"})).unwrap();
    s.execute("table.recalc", json!({"id": id})).unwrap();
    assert_eq!(cells(&s, id)[2][2], "70", "die Formel rechnet mit ihrer Zeile");
    // die zweite Zeile einer Verbindung nimmt die erste mit
    assert_eq!(s.execute("table.moveRows", json!({"id": id, "row": 1})).unwrap()["row"], 2);
    assert_eq!(cells(&s, id).iter().map(|r| r[0].clone()).collect::<Vec<_>>(), ["a", "b", "c", "d"]);
    let steps = s.undo.len();
    assert_eq!(s.execute("table.moveRows", json!({"id": id, "row": 0, "up": true})).unwrap()["row"], 0);
    assert_eq!(s.undo.len(), steps, "am Rand geschieht nichts");
    assert!(s.execute("table.moveRows", json!({"id": id, "row": 9})).is_err());
}

#[test]
fn a_cell_format_is_repeated_at_other_cells() {
    let (mut s, id) = session(json!([["a", "1"], ["b", "2"], ["c", "3"]]));
    s.execute("table.fill", json!({"id": id, "row": 0, "col": 0, "rows": 1, "cols": 1, "color": "#ffee00"})).unwrap();
    s.execute("edit.repeat", json!({"id": id, "cells": {"row": 1, "col": 0, "rows": 2, "cols": 2}})).unwrap();
    let f = fmt_of(&s.map.nodes[id]);
    assert!((1..3).all(|r| (0..2).all(|c| f.fill(r, c) == Some("#ffee00"))) && f.fill(0, 1).is_none());
    s.execute("table.insert", json!({"id": id, "row": 0, "after": true})).unwrap();
    s.execute("edit.repeat", json!({"id": id, "cells": {"row": 2, "col": 0, "rows": 2, "cols": 1}})).unwrap();
    assert_eq!(cells(&s, id).iter().map(|r| r[0].clone()).collect::<Vec<_>>(), ["a", "", "b", "c", ""]);
}

/// Eine Fünf an der letzten Stelle geht nach oben, auch wenn der Rechner sie als 4,999… hält.
#[test]
fn halves_round_up_like_on_paper() {
    for (v, places, want) in [(1.5 * 1.19, 2, 1.79), (2.675, 2, 2.68), (1.005, 2, 1.01), (-2.675, 2, -2.68), (2.5, 0, 3.0), (1250.0, -2, 1300.0), (0.1 + 0.2, 1, 0.3), (1.784, 2, 1.78), (1e300, 9, 1e300)] {
        assert_eq!(round_to(v, places), want, "{v}");
    }
    assert_eq!((format_number(2.675, true), format_as(1.785, "0,00", true), format_as(2.5, "0", true)), ("2,68".into(), "1,79".into(), "3".into()));
    let mut t = Table::from_text("Preis\t1,50\nMit Steuer\tx", "\t", None).unwrap();
    assert_eq!(t.set_formula(1, 1, Some("=B1*1,19"), Some("#.##0,00 €")).unwrap(), "1,79 €");
    assert_eq!(t.set_formula(1, 1, Some("=ROUND(B1*1,19;2)"), Some("0,000")).unwrap(), "1,790");
}

/// Vergleiche und Bedingungen wie in Word: 1 für wahr, 0 für falsch.
#[test]
fn formulas_decide_like_word() {
    let mut t = Table::from_text("120\t0\n0,3\t-11", "\t", None).unwrap();
    t.insert_row(2).unwrap();
    let v = |f: &str| eval_formula(&t, (2, 1), f).map(|r| r.0);
    for (f, want) in [
        ("=IF(A1>100;5;0)", 5.0),
        ("=if(a1<=100; 5; 0)", 0.0),
        ("=WENN(SUMME(ABOVE)<0;A1*2;1)", 240.0),
        // der andere Zweig teilt durch null und stört nicht
        ("=IF(B1=0;0;A1/B1)", 0.0),
        ("=IF(A1>5, 10, 0)", 10.0),
        ("=IF(SUM(ABOVE)>=10,10,0)", 0.0),
        ("=AND(A1>=120;B1=0;TRUE)", 1.0),
        ("=AND(SUM(ABOVE)<10,SUM(LEFT)>=5)", 0.0),
        ("=OR(1=1,1=5)", 1.0),
        ("=NOT(1=1)", 0.0),
        ("=NICHT(FALSCH)", 1.0),
        ("=MOD(7;4)", 3.0),
        ("=REST(-7;4)", 1.0),
        ("=SIGN(B2)", -1.0),
        ("=SIGN(B1)", 0.0),
        ("=0,1+0,2=A2", 1.0),
        ("=0,1+0,2<>A2", 0.0),
        ("=A1<>120", 0.0),
        ("=(A1>100)*3+1", 4.0),
        ("=A3=0", 1.0),
        ("=SUM(A1>1;2)", 3.0),
    ] {
        assert_eq!(v(f), Ok(want), "{f}");
    }
    for f in ["=IF(A1>5;1)", "=NOT(1;2)", "=MOD(1;0)", "=IF(", "=1<", "=AND()", "=A1><1", "=IF"] {
        assert!(v(f).is_err(), "{f}");
    }
    for (f, _) in FORMULA_FUNCTIONS {
        assert!(v(&formula_sample(f)).is_ok(), "{f}");
    }
    // Zeilen einfügen zieht die Zellen in Bedingungen mit
    t.set_formula(0, 1, Some("=IF(A2>0;A1;0)"), None).unwrap();
    t.insert_row(1).unwrap();
    assert_eq!(t.fmt.cells[&(0, 1)].formula.as_deref(), Some("=IF(A3>0;A1;0)"));
}
