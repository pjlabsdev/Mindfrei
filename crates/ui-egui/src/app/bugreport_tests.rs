//! Abnahmetests der Oberfläche zum Fehlerbericht vom 18.12.2026 (Sperre, Stapelexport).

use super::headless::app;
use super::*;

/// Ein Thema bei 125 % ziehen; `shift` hält Umschalt gedrückt.
fn drag(a: &mut Mindfrei, id: NodeId, by: Vec2, shift: bool) {
    a.fit_next = false;
    a.zoom = 1.25;
    a.pan = Vec2::ZERO;
    let ctx = a.ctx.clone().unwrap();
    let mods = if shift { Modifiers::SHIFT } else { Modifiers::NONE };
    let frame = |a: &mut Mindfrei, mut events: Vec<egui::Event>| {
        events.insert(0, egui::Event::ModifiersChanged(mods));
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1200.0, 800.0))), events, ..Default::default() };
        ctx.run_ui(input, |ui| a.canvas(ui)).textures_delta.clear();
    };
    frame(a, vec![]);
    let (x, y) = a.last_layout.as_ref().unwrap().get(id).unwrap().rect.center();
    let start = pos2(600.0, 400.0) + a.pan + vec2(x, y) * a.zoom;
    let end = start + by;
    let button = |pos, pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: mods };
    frame(a, vec![egui::Event::PointerMoved(start), button(start, true)]);
    frame(a, vec![egui::Event::PointerMoved(start + by * 0.5)]);
    frame(a, vec![egui::Event::PointerMoved(end)]);
    frame(a, vec![button(end, false)]);
    frame(a, vec![]);
}

#[test]
fn edit_locked_between_start_and_commit_is_dropped() {
    let mut a = app(Map::new("Alpha"));
    let id = a.s.map.root;
    a.start_edit(id, false, Some("Changed".into()));
    a.s.execute("node.lock", json!({"id": id, "locked": true})).unwrap();
    let undo = a.s.undo.len();
    a.commit_edit();
    assert_eq!(a.s.map.nodes[id].text, "Alpha");
    assert_eq!(a.s.undo.len(), undo);
}

#[test]
fn normal_edit_is_one_undo_step_and_new_topic_keeps_one_step() {
    let mut a = app(Map::new("Alpha"));
    let id = a.s.map.root;
    a.start_edit(id, false, Some("Beta".into()));
    a.commit_edit();
    assert_eq!(a.s.map.nodes[id].text, "Beta");
    assert_eq!(a.s.undo.len(), 1);
    // neues Thema: Anlegen und erster Text sind ein Schritt
    a.add_child();
    let new = a.s.sel;
    if let Some(e) = a.edit.as_mut() {
        e.text = "Kind".into();
    }
    a.commit_edit();
    assert_eq!(a.s.map.nodes[new].text, "Kind");
    assert_eq!(a.s.undo.len(), 2);
    a.undo();
    assert!(!a.s.map.nodes.get(new).is_some_and(|n| n.alive));
}

#[test]
fn locked_branch_does_not_move_with_shift_or_change_side() {
    let mut map = Map::new("Mitte");
    let id = map.add_child(map.root, "Ast");
    let mut a = app(map);
    a.s.execute("node.lock", json!({"id": id, "locked": true})).unwrap();
    let (map, undo) = (a.s.map.clone(), a.s.undo.len());
    drag(&mut a, id, vec2(-700.0, 120.0), true);
    drag(&mut a, id, vec2(-700.0, 0.0), false);
    assert!(a.s.map == map, "Lage, Seite oder Elternpunkt geändert");
    assert_eq!(a.s.undo.len(), undo);
    assert_eq!(a.s.sel, id, "gesperrt bleibt auswählbar");
}

#[test]
fn free_unlocked_topic_still_drags() {
    let mut map = Map::new("Mitte");
    let id = map.add_child(map.root, "Frei");
    map.nodes[id].free = Some((-400.0, 0.0));
    let mut a = app(map);
    drag(&mut a, id, vec2(0.0, 150.0), false);
    assert_ne!(a.s.map.nodes[id].free, Some((-400.0, 0.0)));
    assert_eq!(a.s.undo.len(), 1);
}

#[test]
#[cfg(not(target_arch = "wasm32"))]
fn batch_pdf_with_two_pages_is_one_file() {
    register_renderer();
    let d = std::env::temp_dir().join(format!("mf-abnahme-pdf-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    let mut s = Session::new(Map::new("One"));
    s.execute("page.add", json!({"title": "Two"})).unwrap();
    let p = d.join("Plan.mm");
    s.save_to(p.clone()).unwrap();
    let out = d.join("out");
    let r = Session::default().execute("file.exportBatch", json!({"files": [p], "format": "pdf", "dir": out, "pages": "all"})).unwrap();
    let files = std::fs::read_dir(&out).unwrap().count();
    let _ = std::fs::remove_dir_all(&d);
    assert_eq!(r["written"], json!([out.join("Plan.pdf").display().to_string()]), "{r}");
    assert_eq!(files, 1);
}

/// Ein neues Thema, das mit Esc wieder verschwindet, ist keine Änderung. Was vorher ungespeichert war,
/// bleibt es.
#[test]
fn a_cancelled_new_topic_is_no_change() {
    let mut a = app(Map::new("Plan"));
    for before in [false, true] {
        a.s.dirty = before;
        for cmd in ["node.child", "node.main"] {
            a.run(cmd);
            assert!(a.edit.is_some() && a.s.dirty, "{cmd}");
            a.cancel_edit();
            assert_eq!((a.s.map.count(), a.s.dirty), (1, before), "{cmd}");
        }
    }
    // getippt und bestätigt ist es eine
    a.s.dirty = false;
    a.run("node.child");
    a.edit.as_mut().unwrap().text = "Neu".into();
    a.commit_edit();
    assert!(a.s.dirty && a.s.map.count() == 2);
}
