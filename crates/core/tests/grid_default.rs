//! Eigenes Raster für neue Maps, auch ohne Oberfläche (CLI/MCP).
//! Eigene Testdatei, weil die Umgebungsvariable für den ganzen Prozess gilt.

use mindfrei_core::engine::Session;
use mindfrei_core::model::Map;
use serde_json::json;

#[test]
fn file_new_uses_default_grid() {
    let file = std::env::temp_dir().join(format!("mindfrei-grid-default-{}", std::process::id())).join("Raster.txt");
    std::env::set_var("MINDFREI_RASTER", &file);
    let mut s = Session::new(Map::new("x"));
    assert_eq!(s.execute("inspect.grid", json!({})).unwrap()["is_default"], true);

    s.execute("grid.set", json!({"preset": "squared", "snap": true, "show": false})).unwrap();
    assert_eq!(s.execute("inspect.grid", json!({})).unwrap()["is_default"], false);
    assert_eq!(s.execute("grid.setDefault", json!({})).unwrap()["default"], "map");
    let want = s.map.style.grid_setup.clone();

    s.execute("file.new", json!({})).unwrap();
    assert!(!s.map.style.grid && !s.dirty);
    assert_eq!(s.map.style.grid_setup, want);
    // abschaltbar
    s.execute("file.new", json!({"grid": false})).unwrap();
    assert_eq!(s.map.style.grid_setup, Default::default());

    assert_eq!(s.execute("grid.setDefault", json!({"reset": true})).unwrap()["default"], "factory");
    s.execute("file.new", json!({})).unwrap();
    assert_eq!(s.map.style.grid_setup, Default::default());
    let _ = std::fs::remove_dir_all(file.parent().unwrap());
}
