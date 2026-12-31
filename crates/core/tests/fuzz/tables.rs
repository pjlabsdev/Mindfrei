//! Regeln für Tabellen: Was zu einer Zelle gehört, wandert mit ihr, und Gegenstücke heben sich auf.

use super::*;
use mindfrei_core::table::{Merge, Table};
use serde_json::Value;
use std::collections::BTreeMap;

/// Angaben für den Gegenschritt aus dem Ergebnis des Schritts.
type Back = Box<dyn Fn(&Value) -> Value>;

/// Tabelle, in der jeder Text einmalig ist und seine Farbe, Größe und Linien an ihm erkennbar sind.
fn table(r: &mut R) -> (Session, usize) {
    let mut s = Session::default();
    let id = s.map.add_child(s.map.root, "Tabelle");
    let (rows, cols) = (2 + r.u(5), 2 + r.u(4));
    let cells: Vec<Vec<String>> = (0..rows).map(|y| (0..cols).map(|x| format!("{}", (y * 37 + x * 11) % 100 + 100 * (y * cols + x))).collect()).collect();
    s.execute("node.table", json!({"id": id, "cells": cells})).unwrap();
    for y in 0..rows {
        for x in 0..cols {
            let n = y * cols + x;
            if r.u(3) > 0 {
                s.execute("table.fill", json!({"id": id, "row": y, "col": x, "color": format!("#0000{n:02x}")})).unwrap();
            }
            if r.u(3) == 0 {
                s.execute("table.format", json!({"id": id, "row": y, "col": x, "bold": true, "size": 8 + n})).unwrap();
            }
        }
    }
    if r.u(2) == 0 {
        s.execute("table.border", json!({"id": id, "row": r.u(rows), "col": r.u(cols), "which": "outside", "line": "double", "color": "#112233"})).unwrap();
    }
    for _ in 0..r.u(3) {
        let _ = s.execute("table.merge", json!({"id": id, "row": r.u(rows), "col": r.u(cols), "rows": 1 + r.u(3), "cols": 1 + r.u(3)}));
    }
    (s, id)
}

fn of(s: &Session, id: usize) -> Table {
    Table::of(&s.map.nodes[id]).expect("Tabelle")
}

/// Text jeder sichtbaren Zelle mit allem, was mitwandern muss.
fn owned(t: &Table) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for (y, row) in t.cells.iter().enumerate() {
        for (x, text) in row.iter().enumerate().filter(|c| !c.1.is_empty()) {
            let fill = t.fmt.fills.iter().find(|f| (f.0, f.1) == (y, x)).map(|f| f.2.clone());
            out.insert(text.clone(), format!("{fill:?} {:?}", t.fmt.cells.get(&(y, x))));
        }
    }
    out
}

fn tidy(t: &Table) -> Table {
    let mut t = t.clone();
    t.fmt.fills.sort();
    t.fmt.merges.sort_by_key(|m: &Merge| (m.row, m.col));
    t.fmt.widths.sort_by_key(|w| w.0);
    t.fmt.heights.sort_by_key(|w| w.0);
    t
}

#[test]
fn tables_keep_what_belongs_together() {
    let (from, count) = (setting("FUZZ_SEED", 1), setting("FUZZ_COUNT", 40) * 10);
    let mut wrong = 0;
    let mut ran: BTreeMap<&str, u32> = BTreeMap::new();
    for seed in from..from + count {
        let mut r = R(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        let (s, id) = table(&mut r);
        let start = of(&s, id);
        let (rows, cols) = (start.rows(), start.cols());
        let mut note = |what: &str, p: &Value, a: &str, b: &str| {
            wrong += 1;
            if wrong <= 12 {
                println!("FUND {what}, Startwert {seed}: {p}\n  vorher  {a}\n  nachher {b}");
            }
        };
        let row = r.u(2) == 0;
        let (axis, n) = if row { ("row", rows) } else { ("col", cols) };
        let at = r.u(n + 1);
        let k = 1 + r.u(2);
        // Gegenstücke heben sich auf
        let mv = json!({"id": id, "row": r.u(rows), "rows": 1 + r.u(2), "up": r.u(2) == 0});
        let pairs: Vec<(&str, Value, &str, Back)> = vec![
            ("table.insert", json!({"id": id, axis: at, "count": k}), "table.delete", Box::new(move |_| json!({"id": id, axis: at, "count": k}))),
            ("table.transpose", json!({"id": id}), "table.transpose", Box::new(move |_| json!({"id": id}))),
            ("table.moveRows", mv.clone(), "table.moveRows", Box::new({
                let mv = mv.clone();
                move |v| json!({"id": id, "row": v["row"], "rows": mv["rows"], "up": !mv["up"].as_bool().unwrap()})
            })),
        ];
        for (cmd, p, back, q) in pairs {
            let mut t = s.clone();
            let Ok(v) = t.execute(cmd, p.clone()) else { continue };
            *ran.entry(cmd).or_default() += 1;
            let (a, b) = (owned(&start), owned(&of(&t, id)));
            if a != b {
                note(cmd, &p, &format!("{a:?}"), &format!("{b:?}"));
            }
            if cmd == "table.moveRows" && v["row"] == p["row"] {
                continue;
            }
            match t.execute(back, q(&v)) {
                Err(e) => note(&format!("{cmd} zurück"), &p, "", &e),
                Ok(_) => {
                    let (a, b) = (tidy(&start), tidy(&of(&t, id)));
                    if a != b {
                        note(&format!("{cmd} hin und zurück"), &p, &format!("{a:?}"), &format!("{b:?}"));
                    }
                }
            }
        }
        // Sortieren nimmt jede Zeile ganz mit
        let p = json!({"id": id, "keys": [{"col": r.u(cols), "type": r.of(&["text", "number"]), "desc": r.u(2) == 0}], "header": r.u(2) == 0});
        let mut t = s.clone();
        if t.execute("table.sort", p.clone()).is_ok() {
            *ran.entry("table.sort").or_default() += 1;
            let (a, b) = (owned(&start), owned(&of(&t, id)));
            let line = |t: &Table| { let mut v: Vec<_> = t.cells.clone(); v.sort(); v };
            if a != b || line(&start) != line(&of(&t, id)) {
                note("table.sort", &p, &format!("{a:?}"), &format!("{b:?}"));
            }
        }
    }
    // sonst prüft der Test nichts
    assert!(ran.len() == 4 && ran.values().all(|&n| u64::from(n) > count / 4), "{ran:?}");
    assert_eq!(wrong, 0, "{wrong} Funde");
}

/// Formeln zeigen nach jedem Umbau auf dieselben Zellen: Neu berechnet bleibt jedes Ergebnis, wie es war.
#[test]
fn formulas_follow_their_cells() {
    let (from, count) = (setting("FUZZ_SEED", 1), setting("FUZZ_COUNT", 40) * 10);
    let mut wrong = 0;
    let mut ran: BTreeMap<&str, u32> = BTreeMap::new();
    for seed in from..from + count {
        let mut r = R(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        let mut s = Session::default();
        let id = s.map.add_child(s.map.root, "Tabelle");
        let (rows, cols) = (2 + r.u(5), 2 + r.u(4));
        let cells: Vec<Vec<String>> = (0..rows).map(|y| (0..cols).map(|x| format!("{}", 1 + (y * 37 + x * 11) % 100)).collect()).collect();
        s.execute("node.table", json!({"id": id, "cells": cells})).unwrap();
        let name = |y: usize, x: usize| format!("{}{}", (b'A' + x as u8) as char, y + 1);
        // eine Farbe je Formel: Daran ist sie nach dem Umbau zu erkennen
        for n in 0..1 + r.u(3) {
            // nur aus Zeilen darüber: Formeln im Kreis haben kein festes Ergebnis
            let (y, x) = (1 + r.u(rows - 1), r.u(cols));
            let (a, b) = ((r.u(y), r.u(cols)), (r.u(y), r.u(cols)));
            let f = match r.u(4) {
                0 => format!("={}+{}*2", name(a.0, a.1), name(b.0, b.1)),
                1 => format!("=SUM({}:{})", name(a.0.min(b.0), a.1.min(b.1)), name(a.0.max(b.0), a.1.max(b.1))),
                2 => format!("=MAX({};{})", name(a.0, a.1), name(b.0, b.1)),
                _ => format!("=IF({}>50;{};0)", name(a.0, a.1), name(b.0, b.1)),
            };
            if s.execute("table.formula", json!({"id": id, "row": y, "col": x, "formula": f})).is_ok() {
                s.execute("table.fill", json!({"id": id, "row": y, "col": x, "color": format!("#0000{:02x}", n + 1)})).unwrap();
            }
        }
        let results = |s: &Session| -> BTreeMap<String, String> {
            let t = of(s, id);
            // neue Zeilen übernehmen die Farbe, aber keine Formel
            let own = |f: &&(usize, usize, String)| t.fmt.cells.get(&(f.0, f.1)).is_some_and(|c| c.formula.is_some());
            t.fmt.fills.iter().filter(own).map(|f| (f.2.clone(), t.cells[f.0][f.1].clone())).collect()
        };
        for _ in 0..3 {
            let _ = s.execute("table.recalc", json!({"id": id}));
        }
        let start = results(&s);
        let show = |s: &Session| { let t = of(s, id); format!("{:?} {:?}", t.cells, t.fmt.cells.iter().filter_map(|(at, c)| Some((name(at.0, at.1), c.formula.clone()?))).collect::<Vec<_>>()) };
        for (cmd, p) in [
            ("table.insert", json!({"id": id, "row": r.u(rows + 1), "count": 1 + r.u(2)})),
            ("table.insert", json!({"id": id, "col": r.u(cols + 1), "count": 1 + r.u(2)})),
            ("table.transpose", json!({"id": id})),
            ("table.moveRows", json!({"id": id, "row": r.u(rows), "rows": 1 + r.u(2), "up": r.u(2) == 0})),
            ("table.sort", json!({"id": id, "keys": [{"col": r.u(cols), "type": "number", "desc": r.u(2) == 0}], "header": r.u(2) == 0})),
            ("table.insertCells", json!({"id": id, "row": r.u(rows), "col": r.u(cols), "shift": r.of(&["right", "down"])})),
            ("table.delete", json!({"id": id, r.of(&["row", "col"]): r.u(2)})),
        ] {
            let mut t = s.clone();
            // ein Bereich fasst nach dem Umstellen andere Zeilen
            if !matches!(cmd, "table.insert" | "table.transpose") && show(&s).contains(':') || t.execute(cmd, p.clone()).is_err() {
                continue;
            }
            *ran.entry(cmd).or_default() += 1;
            for _ in 0..3 {
                let _ = t.execute("table.recalc", json!({"id": id}));
            }
            let mut then = results(&t);
            // mit einer gelöschten Zelle geht jede Formel, die sie brauchte
            if cmd == "table.delete" {
                then.extend(start.iter().filter(|(k, _)| !then.contains_key(*k)).map(|(k, v)| (k.clone(), v.clone())).collect::<Vec<_>>());
            }
            if then != start {
                wrong += 1;
                if wrong <= 12 {
                    println!("FUND {cmd}, Startwert {seed}: {p}\n  vorher  {}\n  nachher {}", show(&s), show(&t));
                }
            }
        }
    }
    assert!(ran.len() == 6, "{ran:?}");
    assert_eq!(wrong, 0, "{wrong} Funde");
}
