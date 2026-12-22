use super::*;
use crate::app::headless::app;

fn setup() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let f = std::env::temp_dir().join(format!("mindfrei-makros-ui-{}", std::process::id())).join("Makros.json");
        let _ = std::fs::remove_file(&f);
        macros::set_file(f);
    });
}

/// Wie mit Tastatur und Maus: Unterpunkt anlegen, tippen, fett; dann auf zwei andere Themen.
#[test]
fn record_by_hand_and_play_on_a_selection() {
    setup();
    let mut m = Map::new("Mitte");
    let ids: Vec<_> = ["A", "B", "C"].iter().map(|t| m.add_child(m.root, t)).collect();
    let mut a = app(m);
    a.s.sel = ids[0];
    a.run("macro.record");
    a.run("node.child");
    a.edit.as_mut().unwrap().text = "Nächster Schritt".into();
    a.commit_edit();
    a.run("node.bold");
    // angelegt und mit Esc abgebrochen: gehört nicht ins Makro
    a.run("node.sibling");
    a.cancel_edit();
    let steps = a.s.recorder.as_ref().unwrap().steps();
    assert_eq!(steps.iter().map(|s| s.cmd.as_str()).collect::<Vec<_>>(), ["node.addChild", "node.edit", "node.font"], "{steps:?}");
    a.s.execute("macro.stop", json!({"name": "Von Hand (Test)"})).unwrap();

    a.s.sel = ids[1];
    a.multi.insert(ids[2]);
    a.run("macro.run:Von Hand (Test)");
    for &t in &ids[1..] {
        let kids = &a.s.map.nodes[t].children;
        assert_eq!(kids.len(), 1);
        assert_eq!(a.s.map.nodes[kids[0]].text, "Nächster Schritt");
        assert!(a.s.map.is_bold(kids[0], 2));
    }
    assert!(a.edit.is_none(), "ein Makro öffnet kein Eingabefeld");
    a.run("edit.undo");
    assert!(ids[1..].iter().all(|&t| a.s.map.nodes[t].children.is_empty()), "ein Schritt im Verlauf");
}

/// Eine andere Datei zu öffnen beendet die Aufnahme nicht.
#[test]
fn recording_survives_opening_a_file() {
    setup();
    let mut a = app(Map::new("Eins"));
    a.run("macro.record");
    a.exec("node.addMain", json!({"text": "x"}));
    let mut m = Map::new("Zwei");
    let b = m.add_child(m.root, "B");
    a.opened(Session::new(m), std::path::Path::new("zwei.mm"));
    a.exec("node.font", json!({"id": b, "bold": true}));
    assert_eq!(a.s.recorder.as_ref().map(|r| r.len()), Some(2));
}

/// Alle Fenster zeichnen und mit der Eingabetaste bestätigen, ohne Absturz.
#[test]
fn windows_open_and_close() {
    setup();
    for dlg in MacroUi::samples() {
        let mut a = app(Map::new("Mitte"));
        a.macros = dlg;
        a.s.recorder = Some(macros::Recorder::new(a.s.map.root));
        let ctx = egui::Context::default();
        for enter in [false, false, true, false] {
            let mut raw = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(1300.0, 900.0))), ..Default::default() };
            if enter {
                raw.events.push(egui::Event::Key { key: egui::Key::Enter, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() });
            }
            let mut out = ctx.run_ui(raw, |ui| a.frame_ui(ui));
            out.textures_delta.clear();
        }
    }
}
