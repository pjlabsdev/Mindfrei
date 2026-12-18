use super::*;

#[test]
fn before_and_parent() {
    let mut s = Session::default();
    s.execute("node.addChild", json!({"text": "A"})).unwrap();
    s.execute("node.addChild", json!({"path": "0", "text": "A1"})).unwrap();
    s.execute("node.addBefore", json!({"path": "0/0", "text": "A0"})).unwrap();
    let a = s.resolve_path("0").unwrap();
    let names: Vec<_> = s.map.nodes[a].children.iter().map(|&c| s.map.nodes[c].text.clone()).collect();
    assert_eq!(names, vec!["A0", "A1"]);
    s.execute("node.addParent", json!({"path": "0/1", "text": "Gruppe"})).unwrap();
    let g = s.resolve_path("0/1").unwrap();
    assert_eq!(s.map.nodes[g].text, "Gruppe");
    assert_eq!(s.map.nodes[s.map.nodes[g].children[0]].text, "A1");
    assert!(s.execute("node.addParent", json!({"path": ""})).is_err());
    assert_eq!(s.map.count(), 5);
}
