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
    // „ß“ übersteht die Runde
    text = "Große Straße".into();
    for _ in 0..3 {
        text = crate::engine::change_case(&text, next_case(&text)).unwrap();
    }
    assert_eq!(text, "Große Straße".to_string());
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

/// Mitte › a (a1, a2), b
fn plan() -> (Mindfrei, [NodeId; 4]) {
    let mut m = Map::new("Plan");
    let a = m.add_child(m.root, "a");
    let ids = [a, m.add_child(a, "a1"), m.add_child(a, "a2"), m.add_child(m.root, "b")];
    let mut app = app(m);
    press(&mut app, Key::F20, None, Modifiers::NONE);
    (app, ids)
}

#[test]
fn f4_and_redo_repeat_the_last_step() {
    let (mut app, [a, a1, a2, b]) = plan();
    let ctrl = Modifiers { ctrl: !cfg!(target_os = "macos"), ..Modifiers::COMMAND };
    app.s.sel = a;
    press(&mut app, Key::I, None, ctrl);
    assert!(app.s.map.nodes[a].italic);
    app.s.sel = a1;
    app.multi = [a2].into();
    press(&mut app, Key::F4, None, Modifiers::NONE);
    assert_eq!([a1, a2].map(|i| app.s.map.nodes[i].italic), [true; 2]);
    assert_eq!((app.s.sel, app.multi.len()), (a1, 1), "die Auswahl bleibt");
    app.multi.clear();
    app.s.sel = b;
    press(&mut app, Key::Y, None, ctrl);
    assert!(app.s.map.nodes[b].italic);
    // gibt es etwas wiederherzustellen, geht das vor
    press(&mut app, Key::Z, None, ctrl);
    app.s.sel = a1;
    press(&mut app, Key::Y, None, ctrl);
    assert!(app.s.map.nodes[b].italic);
    assert_eq!(app.s.undo.len(), 3);
}

#[test]
fn shift_and_arrows_grow_and_shrink_the_selection() {
    let (mut app, [a, a1, a2, _]) = plan();
    app.view = View::Outline;
    app.s.sel = a;
    let sorted = |app: &Mindfrei| {
        let mut t = app.targets();
        t.sort_unstable();
        t
    };
    press(&mut app, Key::ArrowDown, None, Modifiers::SHIFT);
    press(&mut app, Key::ArrowDown, None, Modifiers::SHIFT);
    assert_eq!((sorted(&app), app.s.sel), (vec![a, a1, a2], a));
    press(&mut app, Key::ArrowUp, None, Modifiers::SHIFT);
    assert_eq!(sorted(&app), [a, a1]);
    press(&mut app, Key::ArrowUp, None, Modifiers::SHIFT);
    assert_eq!(sorted(&app), [a]);
    // eine andere Auswahl beginnt von vorn
    press(&mut app, Key::ArrowDown, None, Modifiers::SHIFT);
    app.multi.clear();
    app.s.sel = a2;
    press(&mut app, Key::ArrowUp, None, Modifiers::SHIFT);
    assert_eq!(sorted(&app), [a1, a2]);
    press(&mut app, Key::ArrowUp, None, Modifiers::NONE);
    assert_eq!(app.targets(), [a1], "ohne Umschalt bleibt nur der nächste Punkt");
    // auf der Map geht es nach der Lage
    app.view = View::Map;
    app.s.sel = a;
    press(&mut app, Key::ArrowRight, None, Modifiers::SHIFT);
    assert_eq!(app.targets().len(), 2);
}

#[test]
fn styles_spacing_and_the_ends_of_the_map() {
    let (mut app, [a, .., b]) = plan();
    let ctrl = Modifiers { ctrl: !cfg!(target_os = "macos"), ..Modifiers::COMMAND };
    app.s.sel = a;
    let style = |app: &Mindfrei| mindfrei_core::topic_styles::current(&app.s.map.nodes[a]).map(|s| s.id);
    press(&mut app, Key::Num1, None, ctrl | Modifiers::ALT);
    assert_eq!(style(&app), Some("title"));
    press(&mut app, Key::Num2, None, ctrl | Modifiers::ALT);
    assert_eq!(style(&app), Some("heading"));
    press(&mut app, Key::N, None, ctrl | Modifiers::SHIFT);
    assert_eq!(style(&app), Some("standard"));
    let plain = app.s.map.nodes[a].clone();
    press(&mut app, Key::Num5, None, ctrl);
    assert!(app.s.map.nodes[a] != plain && app.edit.is_none());
    press(&mut app, Key::End, None, ctrl);
    assert_eq!(app.s.sel, b);
    press(&mut app, Key::Home, None, ctrl);
    assert_eq!(app.s.sel, app.s.map.root);
    // die letzte Suche ohne Fenster
    app.last_find = "a".into();
    press(&mut app, Key::F4, None, Modifiers::SHIFT);
    assert_eq!(app.s.sel, a);
}

/// Eine Zusatztaste mehr ist ein anderes Kürzel: Strg+Umschalt+P öffnet „Schriftart“ statt zu drucken,
/// Strg+Umschalt+Pfeil wählt aus statt zu verschieben.
#[test]
fn an_extra_modifier_is_another_shortcut() {
    let both = Modifiers::COMMAND | Modifiers::SHIFT;
    let (mut app, [_, a1, a2, _]) = plan();
    press(&mut app, Key::F20, None, Modifiers::NONE);
    app.s.sel = a1;
    let before = app.s.revision();
    for k in [Key::ArrowDown, Key::ArrowUp, Key::ArrowDown] {
        press(&mut app, k, None, both);
    }
    assert!(app.s.sel == a1 && app.multi.contains(&a2), "{:?}", app.multi);
    for k in [Key::L, Key::K, Key::R, Key::U, Key::O, Key::H, Key::I, Key::Enter] {
        press(&mut app, k, Some(k), both);
    }
    assert!(app.s.revision() == before && !app.modal_open() && app.edit.is_none(), "{}", app.status);
    press(&mut app, Key::P, Some(Key::P), both);
    assert!(app.modal_open() && !app.show_help);
}
