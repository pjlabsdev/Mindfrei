use super::*;

#[test]
fn save_preserves_siblings_and_session_on_failure() {
    let dir = std::env::temp_dir().join(format!("mindfrei-save-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let other = dir.join("plan.mm.speichern");
    std::fs::write(&other, "bestehende Datei").unwrap();
    let mut s = Session::new(Map::new("Plan"));
    s.save_to(dir.join("plan")).unwrap();
    let target = dir.join("plan.mm");
    assert_eq!(s.path.as_ref(), Some(&target));
    assert_eq!(std::fs::read_to_string(other).unwrap(), "bestehende Datei");
    s.execute("node.addChild", json!({"text":"Neu"})).unwrap();
    let blocked = dir.join("Ordner.mm");
    std::fs::create_dir(&blocked).unwrap();
    assert!(s.save_to(blocked).is_err());
    assert!(s.save_to(dir.join("fremd.md")).is_err());
    assert_eq!(s.path.as_ref(), Some(&target));
    assert!(s.dirty);
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 3);
    assert_eq!(Session::open(&target).unwrap().map.count(), 1);
    s.save_to(target.clone()).unwrap();
    assert_eq!(Session::open(&target).unwrap().map.count(), 2);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn file_and_find_params_are_not_node_paths() {
    let dir = std::env::temp_dir().join(format!("mindfrei-path-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut s = Session::default();
    s.execute("node.addChild", json!({"text": "Alpha"})).unwrap();
    let out = dir.join("plan.mm");
    s.execute("file.saveAs", json!({"path": out.to_string_lossy()})).unwrap();
    assert!(out.exists());
    let md = dir.join("plan.md");
    s.execute("file.export", json!({"format": "md", "path": md.to_string_lossy()})).unwrap();
    assert!(md.exists());
    s.execute("edit.replace", json!({"find": "Alpha", "replace": "Beta", "all": true})).unwrap();
    assert!(s.map.nodes.iter().any(|n| n.alive && n.text == "Beta"));
    let _ = std::fs::remove_dir_all(&dir);
}
