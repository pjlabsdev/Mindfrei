//! „Nach oben/unten“ und „Eine Ebene tiefer“ gehen nach dem, was man sieht: in der Zeichnung nach
//! der Reihe auf derselben Seite, in der Gliederung nach den Zeilen.

use super::*;

/// Zentrales Thema mit A und C rechts, B und D links; dazu ein freies Thema dazwischen.
fn session() -> (Session, [NodeId; 5]) {
    let mut m = Map::new("Mitte");
    let ids = ["A", "B", "frei", "C", "D"].map(|t| m.add_child(m.root, t));
    for (id, side) in ids.into_iter().zip([Side::Right, Side::Left, Side::Right, Side::Right, Side::Left]) {
        m.nodes[id].side = side;
    }
    m.nodes[ids[2]].free = Some((300.0, -200.0));
    (Session::new(m), ids)
}

fn texts(s: &Session, of: NodeId) -> String {
    s.map.nodes[of].children.iter().map(|&c| s.map.nodes[c].text.as_str()).collect::<Vec<_>>().join(" ")
}

#[test]
fn a_main_branch_moves_within_its_side() {
    let (mut s, [a, b, _, c, d]) = session();
    s.execute("node.moveUp", json!({"id": c})).unwrap();
    assert_eq!(texts(&s, s.map.root), "C B frei A D");
    s.execute("node.moveDown", json!({"id": c})).unwrap();
    assert_eq!(texts(&s, s.map.root), "A B frei C D", "wieder wie am Anfang");
    s.execute("node.moveUp", json!({"id": d})).unwrap();
    assert_eq!(texts(&s, s.map.root), "A D frei C B");
    // am Ende der Reihe bleibt alles, wie es ist
    s.execute("node.moveDown", json!({"id": b})).unwrap();
    s.execute("node.moveUp", json!({"id": a})).unwrap();
    assert_eq!(texts(&s, s.map.root), "A D frei C B");
}

#[test]
fn in_the_outline_it_is_one_line() {
    let (mut s, [_, b, _, c, d]) = session();
    s.execute("node.moveUp", json!({"id": d, "list": true})).unwrap();
    assert_eq!(texts(&s, s.map.root), "A B frei D C");
    s.execute("node.moveDown", json!({"id": b, "list": true})).unwrap();
    assert_eq!(texts(&s, s.map.root), "A frei B D C");
    s.execute("node.indent", json!({"id": c, "list": true})).unwrap();
    assert_eq!((texts(&s, s.map.root).as_str(), texts(&s, d).as_str()), ("A frei B D", "C"));
}

#[test]
fn indent_goes_below_the_neighbour_you_see() {
    let (mut s, [a, b, _, c, _]) = session();
    s.execute("node.indent", json!({"id": c})).unwrap();
    assert_eq!(s.map.nodes[c].parent, Some(a), "A steht auf derselben Seite darüber");
    // alle Äste auf einer Seite: dann zählt die Reihenfolge allein
    let (mut s, _) = session();
    s.execute("style.set", json!({"layout": "right"})).unwrap();
    s.execute("node.indent", json!({"id": c})).unwrap();
    assert_eq!(s.map.nodes[c].parent, Some(b));
    // links steht B ganz oben
    let (mut s, _) = session();
    assert!(s.execute("node.indent", json!({"id": b})).is_err());
}

#[test]
fn the_reason_for_left_out_topics_is_kept() {
    let (mut s, [a, b, _, c, _]) = session();
    s.execute("node.lock", json!({"id": b})).unwrap();
    let (n, why) = s.execute_each(&[a, b, c], "node.edit", json!({"newText": "neu"})).unwrap();
    assert_eq!(n, 2);
    assert!(why.unwrap().contains("gesperrt"));
    assert_eq!(s.execute_each(&[a, c], "node.edit", json!({"newText": "x"})), Ok((2, None)));
}

/// Umhängen mit Platz: unter einem anderen Punkt oder unter demselben neu gereiht; frei bleibt frei.
#[test]
fn reparent_takes_a_place() {
    let mut m = Map::new("Mitte");
    let [a, b, c] = ["A", "B", "C"].map(|t| m.add_child(m.root, t));
    let (root, a1) = (m.root, m.add_child(a, "A1"));
    m.nodes[c].free = Some((10.0, 10.0));
    let mut s = Session::new(m);
    s.execute("node.reparent", json!({"id": b, "parent": a, "index": 0})).unwrap();
    assert_eq!(s.map.nodes[a].children, [b, a1]);
    s.execute("node.reparent", json!({"id": c, "parent": root, "index": 0})).unwrap();
    assert!(s.map.nodes[root].children == [c, a] && s.map.nodes[c].free.is_some());
    s.execute("node.reparent", json!({"id": a1, "parent": root, "index": 99})).unwrap();
    assert_eq!(s.map.nodes[root].children, [c, a, a1]);
    for bad in [json!(-1), json!("1")] {
        assert!(s.execute("node.reparent", json!({"id": b, "parent": root, "index": bad})).is_err());
    }
    assert!(s.execute("node.reparent", json!({"id": a, "parent": b, "index": 0})).is_err());
}
