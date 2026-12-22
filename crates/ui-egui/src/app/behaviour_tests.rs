//! Einstellbares Verhalten: Einfügen von fremdem Text, Doppelklick ins Leere, zuletzt verwendet.

use super::behaviour::{EmptyDoubleClick, PasteText};
use super::headless::app;
use super::*;

#[test]
fn foreign_text_follows_the_paste_option() {
    let mut a = app(Map::new("Mitte"));
    let root = a.s.map.root;
    a.s.sel = root;
    a.paste_text(Some("A\nB".into()));
    assert_eq!(a.s.map.nodes[root].children.len(), 2, "Standard: als Gliederung");

    a.beh.paste_text = PasteText::One;
    a.s.sel = root;
    a.paste_text(Some("C\nD".into()));
    assert_eq!(a.s.map.nodes[root].children.len(), 3, "als ein Punkt");

    a.beh.paste_text = PasteText::Ask;
    a.s.sel = root;
    a.paste_text(Some("E\nF".into()));
    assert_eq!(a.s.map.nodes[root].children.len(), 3, "erst nach der Rückfrage");
    assert_eq!(a.paste_ask.as_deref(), Some("E\nF"));
    // eine Zeile: nichts zu fragen
    a.paste_ask = None;
    a.paste_text(Some("G".into()));
    assert!(a.paste_ask.is_none());
}

#[test]
fn empty_double_click_can_be_switched_off() {
    let mut a = app(Map::new("Mitte"));
    let before = a.s.map.count();
    a.beh.empty_dblclick = EmptyDoubleClick::Nothing;
    a.empty_double_click((300.0, 200.0));
    assert_eq!(a.s.map.count(), before);
    a.beh.empty_dblclick = EmptyDoubleClick::Fit;
    a.fit_next = false;
    a.empty_double_click((300.0, 200.0));
    assert!(a.fit_next);
    assert_eq!(a.s.map.count(), before);
    a.beh.empty_dblclick = EmptyDoubleClick::Topic;
    a.empty_double_click((300.0, 200.0));
    assert_eq!(a.s.map.count(), before + 1);
}

#[test]
fn recent_list_and_old_settings() {
    // alte Einstellungen ohne Verhalten: alles wie bisher
    let s: Settings = serde_json::from_str(r#"{"theme": 0}"#).unwrap();
    assert!(s.behaviour == behaviour::Behaviour::default());
    assert_eq!(s.behaviour.recent_max, 8);
    let mut a = app(Map::new("Mitte"));
    a.beh.recent_max = 3;
    for i in 0..6 {
        a.remember(std::path::Path::new(&format!("/tmp/karte-{i}.mm")));
    }
    assert_eq!(a.recent.len(), 3);
    assert!(a.recent[0].ends_with("karte-5.mm"));
}

#[test]
fn recent_list_can_be_switched_off() {
    let mut a = app(Map::new("Mitte"));
    a.remember(std::path::Path::new("/tmp/a.mm"));
    assert_eq!(a.recent_files().len(), 1);
    a.beh.recent_on = false;
    a.remember(std::path::Path::new("/tmp/b.mm"));
    assert!(a.recent_files().is_empty() && !a.command_enabled("file.recent"));
    a.open_recent(0);
    assert!(a.s.path.is_none());
    // wieder an: die alte Liste ist noch da, die Datei von vorhin nicht
    a.beh.recent_on = true;
    assert_eq!(a.recent_files().len(), 1);
    assert!(a.recent[0].ends_with("a.mm"));
    // früher bedeutete 0 Einträge „aus“
    let old: behaviour::Behaviour = serde_json::from_str(r#"{"recent_max": 0}"#).unwrap();
    let old = old.checked();
    assert_eq!((old.recent_on, old.recent_max), (false, 8));
}

#[test]
fn recent_entries_open_and_imports_count() {
    let dir = std::env::temp_dir().join(format!("mindfrei-recent-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let (mm, md) = (dir.join("Plan.mm"), dir.join("Notizen.md"));
    Session::new(Map::new("Plan")).save_to(mm.clone()).unwrap();
    std::fs::write(&md, "# Notizen\n\n- Eins\n").unwrap();
    let mut a = app(Map::new("Mitte"));
    a.load(mm.clone());
    a.load(md);
    assert_eq!(recent::labels(a.recent_files()), ["Notizen.md", "Plan.mm"]);
    a.s.dirty = false;
    a.open_recent(1);
    assert_eq!(a.s.path.as_deref(), Some(mm.as_path()));
    assert!(a.recent[0].ends_with("Plan.mm"), "geöffnet steht oben");
    // gleiche Namen: der Ordner unterscheidet sie
    let l = recent::labels(&["/x/Plan.mm".into(), "/y/Plan.mm".into(), "/y/Ziel.mm".into()]);
    assert!(l[0].starts_with("Plan.mm – ") && l[0] != l[1] && l[2] == "Ziel.mm");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn recent_files_show_when_they_were_opened() {
    let mut a = app(Map::new("Mitte"));
    a.beh.recent_max = 1;
    a.remember(std::path::Path::new("/tmp/a.mm"));
    a.remember(std::path::Path::new("/tmp/b.mm"));
    assert_eq!(a.recent_times.keys().collect::<Vec<_>>(), a.recent.iter().collect::<Vec<_>>(), "nur Zeiten der gezeigten Dateien");
    use chrono::TimeZone as _;
    let t = chrono::Local.with_ymd_and_hms(2026, 12, 22, 9, 5, 0).unwrap();
    let on = |d: i64| recent::opened_at(t.timestamp(), t.naive_local() + chrono::Duration::days(d));
    assert_eq!((on(0), on(1), on(6)), ("Heute, 09:05".into(), "Gestern, 09:05".into(), "22.12.2026".into()));
    a.clear_recent();
    assert!(a.recent.is_empty() && a.recent_times.is_empty());
}

#[test]
fn the_toolbar_button_drops_the_list_down() {
    let ctx = egui::Context::default();
    let mut a = Mindfrei::with_settings(&ctx, Settings { auto_update: false, ..Settings::default() });
    a.quick.items = vec!["file.recent".into()];
    a.recent = vec!["/tmp/Einmalig.mm".into()];
    fn texts(s: &egui::Shape, out: &mut Vec<String>) {
        match s {
            egui::Shape::Text(t) => out.push(t.galley.text().to_string()),
            egui::Shape::Vec(v) => v.iter().for_each(|s| texts(s, out)),
            _ => {}
        }
    }
    let mut frame = |events: Vec<egui::Event>| {
        let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1600.0, 1000.0))), events, ..Default::default() };
        let mut out = ctx.run_ui(raw, |ui| a.frame_ui(ui));
        out.textures_delta.clear();
        let mut t = Vec::new();
        out.shapes.iter().for_each(|s| texts(&s.shape, &mut t));
        t
    };
    let press = |pos, pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
    frame(vec![]);
    // die Schaltfläche steht links in der Titelleiste, am Mac neben den Fensterknöpfen
    let shown = (0..40).any(|i| {
        let at = pos2(8.0 + 8.0 * i as f32, 19.0);
        frame(vec![egui::Event::PointerMoved(at)]);
        frame(vec![press(at, true)]);
        frame(vec![press(at, false)]);
        (0..3).any(|_| frame(vec![]).iter().any(|t| t == "Einmalig.mm"))
    });
    assert!(shown, "Liste klappt auf");
}
