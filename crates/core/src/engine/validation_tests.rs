use super::*;

#[test]
fn rejects_bad_input() {
    let mut s = Session::default();
    s.execute("node.addChild", json!({"text": "A"})).unwrap();
    assert!(s.execute("layout.direction", json!({"dir": "seitwärts"})).is_err());
    s.execute("style.set", json!({"layout": "tree"})).unwrap();
    s.execute("layout.direction", json!({"dir": "up"})).unwrap();
    assert_eq!(s.map.style.layout, LayoutKind::TreeUp);
    s.execute("layout.direction", json!({"dir": "left"})).unwrap();
    assert_eq!(s.map.style.layout, LayoutKind::Left);
    assert!(s.execute("style.set", json!({"theme": "gibtsnicht"})).is_err());
    assert!(s.execute("style.set", json!({"theme": "nacht"})).is_ok());
    assert!(s.execute("node.task", json!({"path": "0", "start": "2026-13-45"})).is_err());
    assert!(s.execute("node.task", json!({"path": "0", "start": "gestern"})).is_err());
    s.execute("node.task", json!({"path": "0", "start": "1.3.2026", "end": "2026-03-05"})).unwrap();
    assert_eq!(s.map.nodes[s.resolve_path("0").unwrap()].attr(TASK_START), Some("2026-03-01"));
    assert!(s.execute("node.task", json!({"path": "0", "end": "2026-02-01"})).is_err());
    assert!(s.execute("node.icon", json!({"path": "0", "icon": "quatsch"})).is_err());
    assert!(s.execute("node.icon", json!({"path": "0", "icon": "idea"})).is_ok());
    // Skalen schließen sich aus, freie Gruppen nicht
    for i in ["light-red", "light-green", "star-half", "flag", "flag-blue"] {
        s.execute("node.icon", json!({"path": "0", "icon": i})).unwrap();
    }
    let n = s.resolve_path("0").unwrap();
    assert_eq!(s.map.nodes[n].icons, vec!["idea", "light-green", "star-half", "flag", "flag-blue"]);
    assert!(s.execute("file.new", json!({"template": crate::templates::TEMPLATES.len()})).is_err());
}

#[test]
fn attribute_names_are_tidy() {
    let mut s = Session::default();
    let id = s.map.root;
    assert!(s.execute("node.attribute", json!({"id": id, "name": "\t\n", "value": "x"})).is_err());
    s.execute("track.set", json!({"on": true})).unwrap();
    s.execute("node.attribute", json!({"id": id, "name": " Ka\u{308}ufer\r", "value": "x"})).unwrap();
    assert_eq!(s.map.nodes[id].attr("Käufer"), Some("x"));
    s.execute("track.rejectAll", json!({})).unwrap();
    assert!(s.map.nodes[id].attributes.is_empty());
}
