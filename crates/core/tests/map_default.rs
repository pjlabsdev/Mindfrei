//! Eigenes Design und Punktformat für neue Maps, auch ohne Oberfläche (CLI/MCP).
//! Eigene Testdatei, weil die Umgebungsvariable für den ganzen Prozess gilt.

use mindfrei_core::engine::Session;
use mindfrei_core::model::Map;
use serde_json::json;

#[test]
fn new_maps_and_topics_start_with_the_own_default() {
    let dir = std::env::temp_dir().join(format!("mindfrei-map-default-{}", std::process::id()));
    std::env::set_var("MINDFREI_STANDARD", dir.join("Standard.json"));
    let mut s = Session::new(Map::new("x"));
    let mut run = |id: &str, p| s.execute(id, p).unwrap_or_else(|e| panic!("{e}"));

    // Design: Papier, Wasserzeichen und Nummerierung bleiben Sache der einzelnen Map
    let design = run("inspect.designs", json!({}))[3]["name"].clone();
    run("style.design", json!({"name": design}));
    run("style.set", json!({"font": "Lato", "watermark": "Entwurf", "numbering": true}));
    assert_eq!(run("style.setDefault", json!({}))["default"], "map");
    // Punktformat: gilt ab jetzt auch in dieser Map, aber nicht rückwirkend
    let old = run("node.addChild", json!({"path": "", "text": "Alt"}))["id"].clone();
    let a = run("node.addChild", json!({"path": "", "text": "A"}))["id"].clone();
    run("node.font", json!({"id": a, "bold": true, "color": "#112233"}));
    run("node.shape", json!({"id": a, "shape": "rounded"}));
    assert_eq!(run("format.setDefault", json!({"id": a}))["default"], "topic");
    let b = run("node.addSibling", json!({"id": a, "text": "B"}))["id"].as_u64().unwrap() as usize;
    let style = s.map.style.clone();
    let same = |s: &Session, i: usize| s.map.nodes[i].bold && s.map.nodes[i].text_color.as_deref() == Some("#112233") && s.map.nodes[i].prop("MINDFREI_SHAPE").is_some();
    assert!(same(&s, b));
    let old = old.as_u64().unwrap() as usize;
    assert!(!s.map.nodes[old].bold);
    // Anlegen bleibt ein einziger Schritt im Verlauf
    s.execute("edit.undo", json!({})).unwrap();
    assert!(!s.map.nodes.get(b).is_some_and(|n| n.alive));

    s.execute("file.new", json!({})).unwrap();
    assert!(!s.dirty);
    assert_eq!((s.map.style.design, s.map.style.font.as_deref()), (style.design, Some("Lato")));
    assert!(s.map.style.watermark.is_none() && !s.map.style.numbering);
    for &i in &s.map.nodes[s.map.root].children {
        assert!(same(&s, i));
    }
    assert!(!s.map.nodes[s.map.root].bold);
    // übersteht Speichern und Öffnen
    s.map = mindfrei_core::mm::parse(&mindfrei_core::mm::write(&s.map)).unwrap();
    s.sel = s.map.root;
    s.execute("edit.paste", json!({"path": "", "text": "Neu\n  Tiefer"})).unwrap();
    let id = s.sel;
    assert!(same(&s, id) && same(&s, s.map.nodes[id].children[0]));

    // andere Vorlagen und `defaults: false` bleiben, wie sie sind
    for (p, i) in [(json!({"template": 1}), 1), (json!({"defaults": false}), 0)] {
        s.execute("file.new", p).unwrap();
        let fresh = mindfrei_core::templates::template(i);
        assert_eq!((s.map.style.design, &s.map.style.font), (fresh.style.design, &fresh.style.font));
        assert!(s.map.nodes.iter().all(|n| !n.bold));
    }
    s.execute("style.setDefault", json!({"reset": true})).unwrap();
    s.execute("format.setDefault", json!({"reset": true})).unwrap();
    s.execute("file.new", json!({})).unwrap();
    assert_eq!(s.map.style, Session::default().map.style);
    let v = s.execute("inspect.defaults", json!({})).unwrap();
    assert!(v["design"].is_null() && v["topic"].is_null() && v["mapTopic"].is_null());
    let _ = std::fs::remove_dir_all(dir);
}
