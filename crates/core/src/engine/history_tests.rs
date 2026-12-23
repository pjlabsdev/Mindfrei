use super::*;
use serde_json::json;

/// Jeder Stand kommt beim Zurücknehmen und Wiederholen genau zurück, auch über Seitenwechsel,
/// Löschen und direkte Änderungen ohne Befehl hinweg.
#[test]
fn every_step_comes_back_exactly() {
    let mut s = Session::new(crate::templates::template(3));
    let a = s.map.nodes[s.map.root].children[0];
    let steps = [
        ("node.addChild", json!({"id": a, "text": "neu"})),
        ("node.edit", json!({"id": a, "newText": "anders"})),
        ("page.add", json!({"title": "Zwei"})),
        ("node.addMain", json!({"text": "auf Seite 2"})),
        ("page.switch", json!({"index": 0})),
        ("node.delete", json!({"id": a})),
        ("style.set", json!({"layout": "org"})),
        ("edit.undo", json!({})),
        ("node.addMain", json!({"text": "danach"})),
    ];
    let mut states = vec![s.map.clone()];
    for (id, p) in steps {
        let n = s.undo.len();
        s.execute(id, p).unwrap();
        // direkte Änderung ohne eigenen Schritt, wie beim ersten Text eines neuen Punkts
        let root = s.map.root;
        s.map.nodes[root].note.push('x');
        match s.undo.len().cmp(&n) {
            std::cmp::Ordering::Greater => states.push(s.map.clone()),
            std::cmp::Ordering::Less => {
                states.pop();
                *states.last_mut().unwrap() = s.map.clone();
            }
            std::cmp::Ordering::Equal => *states.last_mut().unwrap() = s.map.clone(),
        }
    }
    assert_eq!(s.undo.len() + 1, states.len());
    for want in states.iter().rev().skip(1) {
        s.execute("edit.undo", json!({})).unwrap();
        assert!(s.map == *want);
    }
    assert!(s.undo.is_empty());
    for want in states.iter().skip(1) {
        s.execute("edit.redo", json!({})).unwrap();
        assert!(s.map == *want);
    }
}

/// Ein kleiner Schritt hält nur die geänderten Punkte fest, nicht die ganze Map samt Bildern.
#[test]
fn small_steps_stay_small() {
    let mut s = Session::new(Map::new("Mitte"));
    let root = s.map.root;
    for i in 0..500 {
        let id = s.map.add_child(root, &format!("Punkt {i}"));
        s.map.nodes[id].image = Some("data:image/png;base64,AAAA".into());
    }
    for i in 0..50 {
        s.execute("node.edit", json!({"id": 7, "newText": format!("neu {i}")})).unwrap();
    }
    assert_eq!(s.undo.len(), 50);
    assert_eq!(s.undo.stored_nodes(), 49);
    s.trim_undo_to(10);
    assert_eq!((s.undo.len(), s.undo.stored_nodes()), (10, 9));
    assert_eq!(s.undo.labels().count(), 10);
    s.execute("edit.undo", json!({"steps": 10})).unwrap();
    assert_eq!(s.map.nodes[7].text, "neu 39");
}

/// Eingebettete Fotos werden geteilt: weder ein Befehl noch der Verlauf legt sie noch einmal an.
#[test]
fn pictures_are_shared_not_copied() {
    let mut s = Session::new(Map::new("Mitte"));
    let id = s.map.add_child(s.map.root, "Foto");
    let photo: crate::model::Picture = format!("data:image/png;base64,{}", "A".repeat(100_000)).into();
    s.map.nodes[id].image = Some(photo.clone());
    s.execute("node.edit", json!({"id": id, "newText": "neu"})).unwrap();
    s.execute("edit.undo", json!({})).unwrap();
    assert!(s.map.nodes[id].image.as_ref().is_some_and(|k| std::sync::Arc::ptr_eq(k, &photo)));
}
