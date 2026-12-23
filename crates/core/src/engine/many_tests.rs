//! Ein Befehl für viele Punkte und mehrere Befehle als einer.

use super::*;
use std::time::{Duration, Instant};

/// Map mit `n` Hauptästen.
fn session(n: usize) -> (Session, Vec<NodeId>) {
    let mut m = Map::new("Mitte");
    let ids = (0..n).map(|i| m.add_child(m.root, &format!("Thema {i}"))).collect();
    (Session::new(m), ids)
}

/// Eine Kopie der Map je Punkt macht aus „alles auswählen, fett“ bei Tausenden Punkten Sekunden.
#[test]
fn many_topics_need_one_copy() {
    let (mut s, ids) = session(3000);
    let t = Instant::now();
    let copy = s.map.clone();
    let one = t.elapsed();
    let most = (one * 300).max(Duration::from_secs(2));
    let t = Instant::now();
    assert_eq!(s.execute_many(&ids, "node.font", json!({"bold": true})), Ok(ids.len()));
    s.execute_batch("Schriftart", &ids, &[("node.font", json!({"italic": true})), ("node.set", json!({"note": "x"}))]).unwrap();
    assert!(t.elapsed() < most, "{:?}, eine Kopie dauert {one:?}", t.elapsed());
    assert!(ids.iter().all(|&i| s.map.nodes[i].bold && s.map.nodes[i].italic && s.map.nodes[i].note == "x"));
    assert_eq!(s.undo.len(), 2);
    s.execute("edit.undo", json!({"steps": 2})).unwrap();
    assert!(s.map == copy);
}

/// Was von vornherein nicht geht (gesperrt), bleibt aus; der Rest läuft.
#[test]
fn locked_topics_are_left_out() {
    let (mut s, ids) = session(3);
    s.execute("node.lock", json!({"id": ids[1]})).unwrap();
    assert_eq!(s.execute_many(&ids, "node.edit", json!({"newText": "neu"})), Ok(2));
    assert_eq!([0, 1, 2].map(|i| s.map.nodes[ids[i]].text.as_str()), ["neu", "Thema 1", "neu"]);
    let undo = s.undo.len();
    assert!(s.execute_many(&ids[1..2], "node.edit", json!({"newText": "neu"})).unwrap_err().contains("gesperrt"));
    assert_eq!(s.undo.len(), undo);
}

/// Auch in einem Stapel fällt eine Biegung weg, wenn der Punkt danach woanders hängt.
#[test]
fn a_batch_drops_stale_bends() {
    let (mut s, ids) = session(2);
    let [a, b] = [ids[0], ids[1]];
    let [stays, moves] = ["bleibt", "zieht um"].map(|t| s.map.add_child(a, t));
    for n in [stays, moves] {
        s.map.nodes[n].bend = Some([(10.0, 0.0), (-10.0, 0.0)]);
    }
    s.execute_batch("Umhängen", &[], &[("node.reparent", json!({"id": moves, "parent": b})), ("node.font", json!({"id": b, "bold": true}))]).unwrap();
    assert!(s.map.nodes[stays].bend.is_some() && s.map.nodes[moves].bend.is_none());
}

/// Was zu einem laufenden Schritt gehört, legt keinen eigenen an; geändert ist die Map trotzdem.
#[test]
fn quiet_changes_add_no_step() {
    for many in [false, true] {
        let (mut s, ids) = session(2);
        s.quiet = true;
        if many {
            s.execute_many(&ids, "node.font", json!({"bold": true})).unwrap();
        } else {
            s.execute_batch("Größe", &ids, &[("node.font", json!({"bold": true}))]).unwrap();
        }
        assert!(s.quiet && s.dirty && s.undo.is_empty() && ids.iter().all(|&i| s.map.nodes[i].bold));
    }
}
