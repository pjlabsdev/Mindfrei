use super::*;

fn plan() -> (Session, [NodeId; 3]) {
    let mut m = Map::new("Plan");
    let ids = ["a", "b", "c"].map(|t| m.add_child(m.root, t));
    (Session::new(m), ids)
}

fn run(s: &mut Session, cmd: &str, p: Json) -> Json {
    s.execute(cmd, p).unwrap_or_else(|e| panic!("{cmd}: {e}"))
}

#[test]
fn the_last_format_goes_to_the_next_topics() {
    let (mut s, [a, b, c]) = plan();
    assert!(s.execute("edit.repeat", json!({})).is_err(), "noch nichts geschehen");
    run(&mut s, "node.font", json!({"id": a, "bold": true}));
    // die Auswahl, das Suchen und die ganze Map zählen nicht
    run(&mut s, "node.select", json!({"id": b}));
    run(&mut s, "view.expandAll", json!({}));
    let steps = s.undo.len();
    let v = run(&mut s, "edit.repeat", json!({"ids": [b, c]}));
    assert_eq!(v["topics"], 2);
    assert!(s.map.nodes[b].bold && s.map.nodes[c].bold);
    assert_eq!((s.undo.len(), s.sel), (steps + 1, b));
    run(&mut s, "edit.undo", json!({}));
    assert!(s.map.nodes[a].bold && !s.map.nodes[b].bold && !s.map.nodes[c].bold);
    // nach dem Wiederholen bleibt es derselbe Schritt
    run(&mut s, "edit.repeat", json!({"id": c}));
    assert!(s.map.nodes[c].bold);
    assert_eq!(s.last_step().unwrap().label(), find_command("node.font").unwrap().label);
}

#[test]
fn a_new_topic_comes_with_its_text() {
    let (mut s, [a, b, _]) = plan();
    let new = run(&mut s, "node.addChild", json!({"id": a}))["id"].as_u64().unwrap() as usize;
    s.map.nodes[new].text = "Neu".into();
    s.rec_append("node.edit", new, json!({"newText": "Neu"}));
    run(&mut s, "edit.repeat", json!({"id": b}));
    let kid = s.map.nodes[b].children[0];
    assert_eq!((s.map.nodes[kid].text.as_str(), s.sel), ("Neu", kid));
    // getippter Text in einem vorhandenen Thema ist ein eigener Schritt
    s.rec_typed("node.set", a, json!({"note": "N"}));
    run(&mut s, "edit.repeat", json!({"id": b}));
    assert_eq!((s.map.nodes[b].note.as_str(), s.map.nodes[b].children.len()), ("N", 1));
}

#[test]
fn many_topics_are_one_step_and_targets_stay() {
    let (mut s, [a, b, c]) = plan();
    s.execute_many(&[a, b], "node.font", json!({"italic": true})).unwrap();
    run(&mut s, "edit.repeat", json!({"id": c}));
    assert!(s.map.nodes[c].italic);
    run(&mut s, "node.reparent", json!({"id": b, "parent": a}));
    run(&mut s, "edit.repeat", json!({"id": c}));
    assert_eq!(s.map.nodes[c].parent, Some(a));
    s.execute_batch("Schriftart", &[a, c], &[("node.font", json!({"bold": true})), ("node.font", json!({"italic": false}))]).unwrap();
    run(&mut s, "edit.repeat", json!({"id": b}));
    assert!(s.map.nodes[b].bold && !s.map.nodes[b].italic);
}

#[test]
fn what_fails_leaves_everything_as_it_was() {
    let (mut s, [a, b, c]) = plan();
    run(&mut s, "node.font", json!({"id": a, "bold": true}));
    run(&mut s, "node.lock", json!({"id": c, "locked": true}));
    run(&mut s, "node.edit", json!({"id": a, "newText": "neu"}));
    let before = s.map.clone();
    assert!(s.execute("edit.repeat", json!({"ids": [b, c]})).is_err());
    assert_eq!(s.map, before);
}

/// F4 gilt überall in der Datei; ein genanntes Thema bleibt das auf seiner Seite.
#[test]
fn a_step_repeats_on_another_page() {
    let (mut s, [a, b, _]) = plan();
    run(&mut s, "page.add", json!({"title": "Zweite"}));
    let far = s.map.add_child(0, "Fern");
    run(&mut s, "page.switch", json!({"index": 0}));
    run(&mut s, "node.font", json!({"id": a, "italic": true}));
    run(&mut s, "page.switch", json!({"index": 1}));
    run(&mut s, "edit.repeat", json!({"id": far}));
    assert!(s.map.nodes[far].italic);
    run(&mut s, "page.switch", json!({"index": 0}));
    run(&mut s, "node.set", json!({"id": a, "background": "#ffcc00"}));
    run(&mut s, "format.copyFrom", json!({"id": b, "from": a}));
    run(&mut s, "page.switch", json!({"index": 1}));
    run(&mut s, "edit.repeat", json!({"id": far}));
    assert_eq!(s.map.nodes[far].background.as_deref(), Some("#ffcc00"));
    // ein neues Elternthema gibt es dort nicht
    run(&mut s, "page.switch", json!({"index": 0}));
    run(&mut s, "node.reparent", json!({"id": b, "parent": a}));
    run(&mut s, "page.switch", json!({"index": 1}));
    assert!(s.execute("edit.repeat", json!({"id": far})).is_err());
}
