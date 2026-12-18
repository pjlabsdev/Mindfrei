//! Standard-Normblatt bei Datei › Neu, auch ohne Oberfläche (CLI/MCP).
//! Eigene Testdatei, weil die Umgebungsvariable für den ganzen Prozess gilt.

use mindfrei_core::engine::Session;
use mindfrei_core::model::Map;
use serde_json::json;

#[test]
fn file_new_uses_default_sheet() {
    let dir = std::env::temp_dir().join(format!("mindfrei-sheet-default-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::env::set_var("MINDFREI_NORMBLATT_DIR", &dir);
    mindfrei_core::sheet::set_default_template(&dir, Some("iso7200")).unwrap();

    let mut s = Session::new(Map::new("x"));
    let r = s.execute("file.new", json!({})).unwrap();
    assert_eq!(r["sheet"], "iso7200");
    let page = s.map.style.page.clone().expect("Seiteneinrichtung gesetzt");
    assert!(page.contains("norm"), "{page}");

    // abschaltbar
    s.execute("file.new", json!({"sheet": false})).unwrap();
    assert!(s.map.style.page.is_none());
    let _ = std::fs::remove_dir_all(&dir);
}
