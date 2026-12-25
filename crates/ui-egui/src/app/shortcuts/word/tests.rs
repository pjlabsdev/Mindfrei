use super::*;
use crate::app::headless::app;

fn press(a: &mut Mindfrei, key: Key, physical_key: Option<Key>, modifiers: Modifiers) {
    let ctx = a.ctx.clone().unwrap();
    for events in [vec![egui::Event::ModifiersChanged(modifiers), egui::Event::Key { key, physical_key, pressed: true, repeat: false, modifiers }], vec![]] {
        let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1360.0, 850.0))), events, ..Default::default() };
        ctx.run_ui(raw, |ui| a.frame_ui(ui)).textures_delta.clear();
    }
}

#[test]
fn case_cycles_like_word() {
    let mut text = "angebot für bau".to_string();
    let mut seen = Vec::new();
    for _ in 0..4 {
        text = crate::engine::change_case(&text, next_case(&text)).unwrap();
        seen.push(text.clone());
    }
    assert_eq!(seen, ["Angebot Für Bau", "ANGEBOT FÜR BAU", "angebot für bau", "Angebot Für Bau"]);
    assert_eq!(next_case("12 %"), "upper");
}

#[test]
fn outline_keys_move_fold_and_show_levels() {
    let mut m = Map::new("Plan");
    let top = m.add_child(m.root, "oben");
    let a = m.add_child(top, "a");
    let b = m.add_child(top, "b");
    let c = m.add_child(b, "c");
    m.add_child(c, "d");
    let mut app = app(m);
    press(&mut app, Key::F20, None, Modifiers::NONE);
    app.s.sel = b;
    // auf deutschen Tastaturen ergibt Umschalt+1 ein „!“
    press(&mut app, Key::Exclamationmark, Some(Key::Num1), OUTLINE);
    assert!(app.s.map.nodes[top].folded && app.edit.is_none());
    press(&mut app, Key::A, Some(Key::A), OUTLINE);
    assert!(!app.s.map.nodes.iter().any(|n| n.folded));
    press(&mut app, Key::A, Some(Key::A), OUTLINE);
    assert!(app.s.map.nodes[top].folded);
    press(&mut app, Key::A, Some(Key::A), OUTLINE);
    app.s.sel = b;
    press(&mut app, Key::ArrowRight, None, OUTLINE);
    assert_eq!(app.s.map.nodes[b].parent, Some(a));
    press(&mut app, Key::ArrowLeft, None, OUTLINE);
    assert_eq!(app.s.map.nodes[b].parent, Some(top));
    press(&mut app, Key::F3, None, Modifiers::SHIFT);
    assert_eq!(app.s.map.nodes[b].text, "B");
}
