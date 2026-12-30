//! Einstellungen exportieren und importieren.

use super::headless::app;
use super::settings_io::{merge, read};
use super::*;
use serde_json::Value;

/// Ändert jeden einfachen Wert so, dass er gültig bleibt.
fn changed(v: &Value) -> Value {
    match v {
        Value::Bool(b) => json!(!b),
        Value::Object(o) => Value::Object(o.iter().map(|(k, v)| (k.clone(), changed(v))).collect()),
        v => v.clone(),
    }
}

fn plain(s: &Settings) -> Value {
    serde_json::to_value(s).unwrap()
}

#[test]
fn every_setting_survives_export_and_import() {
    // jede Einstellung, auch künftige: ausgeführt, übernommen und wieder dieselbe
    let a = app(Map::new("Mitte"));
    let set: Settings = serde_json::from_value(changed(&plain(&a.current_settings()))).unwrap();
    let ctx = a.ctx.clone().unwrap();
    let src = Mindfrei::with_settings(&ctx, set);
    let file = src.settings_json();
    let mut exported = file["settings"].as_object().unwrap().clone();
    // eigene Designs sind Dateien (own_designs/tests.rs)
    exported.remove("designs");

    let mut b = app(Map::new("Offen"));
    b.pan = vec2(11.0, 7.0);
    b.zoom = 1.5;
    let (s, skipped) = merge(&b.current_settings(), &exported);
    assert!(skipped.is_empty(), "{skipped:?}");
    b.adopt_settings(&ctx, s);
    let now = plain(&b.current_settings());
    for (k, v) in &exported {
        assert_eq!(&now[k], v, "Einstellung {k}");
    }
    // das Dokument und die Ansicht bleiben
    assert_eq!(b.s.map.nodes[b.s.map.root].text, "Offen");
    assert_eq!((b.pan, b.zoom, b.fit_next), (vec2(11.0, 7.0), 1.5, false));
}

#[test]
fn export_leaves_out_what_belongs_to_this_computer() {
    let mut a = app(Map::new("Mitte"));
    a.remember(std::path::Path::new("/tmp/geheim.mm"));
    let text = a.settings_json().to_string();
    assert!(!text.contains("geheim"), "{text}");
    assert!(!a.settings_json()["settings"].as_object().unwrap().contains_key("recent"));
    assert!(!a.settings_json()["settings"].as_object().unwrap().contains_key("recent_times"));
}

#[test]
fn import_skips_what_does_not_fit() {
    let cur = Settings::default();
    let new = json!({"free_move": false, "autosave": "vielleicht", "recent": ["/x.mm"], "gibt_es_nicht": 1, "behaviour": {"recent_max": 3, "root_drag": "Nirgends", "copy_what": "Text"}});
    let (s, skipped) = merge(&cur, new.as_object().unwrap());
    assert!(!s.free_move);
    assert_eq!(s.behaviour.recent_max, 3);
    assert!(s.behaviour.copy_what == behaviour::CopyWhat::Text && s.behaviour.root_drag == behaviour::RootDrag::Topic);
    assert!(s.recent.is_empty(), "fremde Dateiliste nicht übernehmen");
    for k in ["autosave", "gibt_es_nicht", "behaviour.root_drag"] {
        assert!(skipped.iter().any(|s| s == k), "{k} in {skipped:?}");
    }
}

#[test]
fn only_settings_files_are_read() {
    let dir = std::env::temp_dir().join(format!("mindfrei-settings-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let p = dir.join("e.mfs");
    for bad in ["", "kein json", "{}", r#"{"format":"mindfrei-settings"}"#, r#"{"format":"mindfrei-settings","settings":[]}"#] {
        std::fs::write(&p, bad).unwrap();
        assert!(read(&p).is_err(), "{bad}");
    }
    std::fs::write(&p, app(Map::new("Mitte")).settings_json().to_string()).unwrap();
    assert!(read(&p).is_ok());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn numbers_stay_in_their_limits() {
    let mut a = app(Map::new("Mitte"));
    let ctx = a.ctx.clone().unwrap();
    let mut s = a.current_settings();
    s.behaviour.undo_max = 0;
    s.behaviour.image_edge = 1;
    s.behaviour.recent_max = 9999;
    a.adopt_settings(&ctx, s);
    assert_eq!((a.beh.undo_max, a.beh.image_edge, a.beh.recent_max), (10, 200, 50));
}

#[test]
fn own_colors_travel_with_the_settings() {
    use mindfrei_core::colors;
    let _guard = super::headless::COLOR_FILE.lock().unwrap_or_else(|e| e.into_inner());
    let mut a = app(Map::new("Mitte"));
    let ctx = a.ctx.clone().unwrap();
    let file = colors::file().unwrap();
    colors::save(&file, "Exportblau", "#1a4f8b", true).unwrap();
    let p = std::env::temp_dir().join(format!("mindfrei-farben-export-{}.mfs", std::process::id()));
    let mut v = a.settings_json();
    // eigene Wörter und Normblätter des angemeldeten Benutzers nicht anfassen
    v["words"] = json!([]);
    v["sheetTemplates"] = json!([]);
    std::fs::write(&p, v.to_string()).unwrap();
    colors::delete(&file, "Exportblau").unwrap();
    let inc = read(&p).unwrap();
    std::fs::remove_file(&p).unwrap();
    a.take_settings(&ctx, inc);
    assert!(colors::load(&file).unwrap().iter().any(|c| c.name == "Exportblau" && c.color == "#1a4f8b"));
    let _ = colors::delete(&file, "Exportblau");
}

#[test]
fn settings_files_end_in_mfs_and_old_ones_still_open() {
    let dir = std::env::temp_dir().join(format!("mindfrei-mfs-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut a = app(Map::new("Mitte"));
    native::take_requests();
    // ohne Endung eingetippt: `.mfs` kommt dazu
    native::answer(Some(vec![dir.join("Meine")]), false);
    a.export_settings();
    let file = dir.join("Meine.mfs");
    assert!(file.is_file());
    let old = dir.join("Alt.json");
    std::fs::copy(&file, &old).unwrap();
    for p in [file, old] {
        native::answer(Some(vec![p.clone()]), false);
        a.settings_import = None;
        a.pick_settings();
        assert!(a.settings_import_open(), "{}", p.display());
    }
    native::answer(None, false);
    let asked = native::take_requests();
    assert_eq!(asked[0].file_name, "Mindfrei-Einstellungen.mfs");
    assert_eq!(asked[0].filters, ["Einstellungsdatei: mfs"]);
    assert_eq!(asked[1].filters, ["Einstellungsdatei: mfs,json"]);
    std::fs::remove_dir_all(&dir).unwrap();
}
