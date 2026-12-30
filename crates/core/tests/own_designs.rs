//! Eigene Designs über die Befehle, wie sie Kommandozeile und MCP ausführen.

use mindfrei_core::engine::Session;
use mindfrei_core::model::Map;
use serde_json::json;

#[test]
fn designs_are_saved_exported_imported_and_applied_by_command() {
    let dir = std::env::temp_dir().join(format!("mindfrei-own-designs-{}", std::process::id()));
    std::env::set_var("MINDFREI_DESIGNS", dir.join("Designs"));
    let mut s = Session::new(Map::new("M"));
    let mut run = |id: &str, p| s.execute(id, p).unwrap_or_else(|e| panic!("{id}: {e}"));
    assert_eq!(run("inspect.ownDesigns", json!({})), json!([]));
    run("style.design", json!({"name": "Buntglas"}));
    run("style.save", json!({"name": "Fenster"}));
    let file = dir.join("f.mfdesign");
    run("style.export", json!({"own": "fenster", "path": file.to_string_lossy()}));
    let content = run("style.export", json!({"own": "Fenster"}));
    run("style.delete", json!({"name": "Fenster"}));
    assert_eq!(run("inspect.ownDesigns", json!({})), json!([]));
    run("style.design", json!({"name": "Modern"}));

    let r = run("style.import", json!({"path": file.to_string_lossy()}));
    assert_eq!((&r["name"], &r["missingFont"]), (&json!("Fenster"), &json!(null)));
    assert_eq!(run("inspect.ownDesigns", json!({}))[0]["name"], "Fenster");
    assert!(run("style.apply", json!({"name": "Fenster"}))["style"].as_str().unwrap().contains("design=1003"));
    run("style.design", json!({"name": "Modern"}));
    // der Inhalt genügt auch, und Anwenden ist ein Schritt zurück
    run("style.import", json!({"design": content, "apply": true}));
    assert_eq!(run("inspect.ownDesigns", json!({})).as_array().unwrap().len(), 1);
    assert_eq!(s.map.style.design, Some(1003));
    s.execute("edit.undo", json!({})).unwrap();
    assert_ne!(s.map.style.design, Some(1003));
    for (id, p) in [("style.save", json!({"name": "Fenster"})), ("style.apply", json!({"name": "Fehlt"})), ("style.apply", json!({})), ("style.import", json!({})), ("style.export", json!({"own": "Fehlt"}))] {
        assert!(s.execute(id, p).is_err(), "{id}");
    }
    std::fs::remove_dir_all(&dir).unwrap();
}
