//! Designgruppen über die Befehle, wie sie Kommandozeile und MCP ausführen.

use mindfrei_core::design_groups;
use mindfrei_core::engine::Session;
use mindfrei_core::model::Map;
use serde_json::{json, Value};

#[test]
fn groups_are_hidden_and_folded_by_command() {
    let file = std::env::temp_dir().join(format!("mindfrei-designgruppen-{}", std::process::id())).join("Designgruppen.json");
    std::env::set_var("MINDFREI_DESIGNGRUPPEN", &file);
    std::env::set_var("MINDFREI_DESIGNS", file.with_file_name("Designs"));
    let mut s = Session::new(Map::new("M"));
    let of = |v: &Value, name: &str| v.as_array().unwrap().iter().find(|g| g["name"] == name).cloned().unwrap();
    let first = s.execute("inspect.designGroups", json!({})).unwrap();
    assert!(first.as_array().unwrap().iter().all(|g| g["shown"] == true && g["open"] == true));

    let v = s.execute("style.designGroups", json!({"name": "klassisch", "shown": false, "open": false})).unwrap();
    assert_eq!((&of(&v, "Klassisch")["shown"], &of(&v, "Klassisch")["open"]), (&json!(false), &json!(false)));
    assert_eq!(of(&v, "Business")["shown"], true);
    assert!(design_groups::visible().iter().all(|d| d.group != "Klassisch"));
    // die Vorlagen selbst bleiben anwendbar, die Map ist unverändert
    assert!(!s.dirty);
    let hidden = mindfrei_core::theme::designs().into_iter().find(|d| d.group == "Klassisch").unwrap().name;
    s.execute("style.design", json!({"name": hidden})).unwrap();
    assert!(std::fs::read_to_string(&file).unwrap().contains("Klassisch"));

    let v = s.execute("style.designGroups", json!({"shown": true, "open": true})).unwrap();
    assert_eq!(v, first);
    for bad in [json!({"name": "Gibt es nicht", "shown": true}), json!({"name": "Tiere"}), json!({"name": "Eigene Designs", "shown": false})] {
        assert!(s.execute("style.designGroups", bad).is_err());
    }
    std::fs::remove_dir_all(file.parent().unwrap()).unwrap();
}

#[test]
fn favorites_are_set_by_command() {
    let mut s = Session::new(Map::new("M"));
    design_groups::keep_to_this_thread();
    let names = |v: &Value| v.as_array().unwrap().iter().map(|p| p["name"].clone()).collect::<Vec<_>>();
    let set = |s: &mut Session, p: Value| s.execute("style.designFavorite", p);
    set(&mut s, json!({"name": "sternbild", "position": 2})).unwrap();
    let v = set(&mut s, json!({"name": "Buntglas"})).unwrap();
    assert_eq!(names(&v), [json!("Buntglas"), json!("Sternbild"), json!(null)]);
    assert_eq!(s.execute("inspect.designFavorites", json!({})).unwrap(), v);
    set(&mut s, json!({"name": "Platine"})).unwrap();
    assert!(set(&mut s, json!({"name": "Pinnwand"})).is_err(), "alle Plätze belegt");
    let v = set(&mut s, json!({"name": "Pinnwand", "position": 1})).unwrap();
    assert_eq!(names(&v), [json!("Pinnwand"), json!("Sternbild"), json!("Platine")]);
    let v = set(&mut s, json!({"name": "Sternbild", "on": false})).unwrap();
    assert_eq!(names(&v), [json!("Pinnwand"), json!(null), json!("Platine")]);
    for bad in [json!({}), json!({"name": "Gibt es nicht"}), json!({"name": "Pinnwand", "position": 4}), json!({"name": "Sternbild", "on": false}), json!({"name": "Pinnwand", "own": true})] {
        assert!(set(&mut s, bad.clone()).is_err(), "{bad}");
    }
    assert!(!s.dirty);
    assert_eq!(names(&set(&mut s, json!({"clear": true})).unwrap()), [json!(null), json!(null), json!(null)]);
}

#[test]
fn color_favorites_are_set_by_command() {
    let mut s = Session::new(Map::new("M"));
    design_groups::keep_to_this_thread();
    s.execute("style.colorFavorite", json!({"name": "buntglas"})).unwrap();
    s.execute("style.colorFavorite", json!({"name": "Platine"})).unwrap();
    let v = s.execute("style.colorFavorite", json!({"name": "Buntglas"})).unwrap();
    assert_eq!(v, json!(["Buntglas", "Platine"]), "behält seinen Platz");
    assert_eq!(s.execute("inspect.colorFavorites", json!({})).unwrap(), v);
    assert_eq!(s.execute("style.colorFavorite", json!({"name": "Buntglas", "on": false})).unwrap(), json!(["Platine"]));
    assert!(s.execute("style.colorFavorite", json!({"name": "Gibt es nicht"})).is_err());
    assert_eq!(s.execute("style.colorFavorite", json!({"clear": true})).unwrap(), json!([]));
    assert!(!s.dirty);
    // jede Gruppe der Galerie kommt auch bei den Farben vor
    let all = s.execute("inspect.palettes", json!({})).unwrap();
    for g in design_groups::GROUPS {
        assert!(all.as_array().unwrap().iter().any(|p| p["group"] == g), "{g}");
    }
}
