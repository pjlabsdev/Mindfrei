use super::super::super::buttons::Probe;
use super::*;
use egui::Event;

/// Schreibt an „Mein Text“, Schreibmarke hinter „Mein“.
fn writing(view: View) -> (Probe, NodeId) {
    let mut p = Probe::new(0);
    let id = p.app.s.map.add_child(p.app.s.map.root, "Mein Text");
    p.app.view = view;
    p.app.s.sel = id;
    p.frames(vec![], 6);
    p.app.start_edit(id, false, None);
    if view == View::Map {
        p.app.edit_sel = Some(4..4);
    }
    p.frames(vec![], 4);
    (p, id)
}

/// Klickt oben auf die Schaltfläche, deren Text oder Hinweis mit `name` beginnt („F“ ist Fett).
fn press(p: &mut Probe, name: &str) {
    let texts = p.frames(vec![], 2).1;
    let bars = objects::bars_bottom(&p.ctx);
    let all: Vec<_> = p.all_targets().into_iter().filter(|t| t.rect.bottom() <= bars).collect();
    let at = all.iter().find(|t| p.name_of(t, &texts) == name || name.len() > 1 && p.name_of(t, &texts).starts_with(name)).unwrap_or_else(|| panic!("„{name}“ fehlt")).rect.center();
    p.click(at);
    p.frames(vec![], 4);
}

fn typed(p: &mut Probe, text: &str) -> Option<String> {
    p.frames(vec![Event::Text(text.into())], 3);
    p.app.edit.as_ref().map(|e| e.text.clone()).or(p.app.board.edit.as_ref().map(|e| e.1.clone()))
}

#[test]
fn a_click_on_bold_only_interrupts_writing() {
    let (mut p, id) = writing(View::Map);
    let bold = |p: &Probe| p.app.s.map.is_bold(id, p.app.s.map.depth(id));
    let before = bold(&p);
    assert_eq!(typed(&mut p, "er").as_deref(), Some("Meiner Text"));
    press(&mut p, "F");
    assert_ne!(bold(&p), before);
    assert_eq!(typed(&mut p, "!").as_deref(), Some("Meiner! Text"));
    // Rückgängig nimmt erst die Schrift zurück, geschrieben wird weiter
    press(&mut p, "F");
    press(&mut p, "Rückgängig");
    assert!(bold(&p) != before && p.app.edit.is_some());
}

/// Auch ein anderes Register unterbricht nur, ebenso in Gliederung und Gantt-Diagramm.
#[test]
fn another_tab_only_interrupts_writing() {
    for view in [View::Map, View::Outline] {
        let (mut p, _) = writing(view);
        press(&mut p, "Einfügen");
        assert!(typed(&mut p, "x").is_some_and(|t| t.contains("Mein") && t.contains("Text") && t.contains('x')));
    }
}

#[test]
fn writing_ends_with_a_click_beside_or_a_deleted_topic() {
    let (mut p, id) = writing(View::Map);
    press(&mut p, "Einfügen");
    let spot = p.app.canvas_rect.unwrap().left_top() + vec2(40.0, 40.0);
    p.click(spot);
    p.frames(vec![], 4);
    assert!(p.app.edit.is_none() && p.app.write_again.is_none() && p.app.no_topic());
    p.app.pick_topic(id);
    p.app.start_edit(id, false, None);
    p.frames(vec![], 4);
    p.app.write_again = Some(Again { id, sel: 0..0, document: p.app.document, view: p.app.view, field: None, label: None });
    p.app.commit_edit();
    p.app.run("node.delete");
    p.frames(vec![], 4);
    assert!(p.app.edit.is_none() && p.app.write_again.is_none());
}

/// Neuer Punkt, erst „Fett“, dann schreiben: Er bleibt. Klickt man statt dessen daneben, geht er.
#[test]
fn a_new_topic_survives_choosing_its_font() {
    for beside in [false, true] {
        let mut p = Probe::new(0);
        p.frames(vec![], 6);
        let count = p.app.s.map.count();
        p.app.add_child();
        p.frames(vec![], 4);
        let id = p.app.edit.as_ref().unwrap().id;
        press(&mut p, "F");
        assert!(p.app.s.map.is_bold(id, p.app.s.map.depth(id)));
        if beside {
            let spot = p.app.canvas_rect.unwrap().left_top() + vec2(40.0, 40.0);
            p.click(spot);
            p.frames(vec![], 4);
            assert_eq!((p.app.edit.as_ref().map(|e| (e.id, e.created, e.focus)), p.app.s.map.count(), p.app.write_again.is_some()), (None, count, false));
        } else {
            assert_eq!(typed(&mut p, "neu").as_deref(), Some("neu"));
            p.app.commit_edit();
            assert_eq!((p.app.s.map.nodes[id].text.as_str(), p.app.s.map.count()), ("neu", count + 1));
        }
    }
}

/// Karten der Tafeln ebenso; der geschriebene Text ist dabei schon übernommen.
#[test]
fn a_card_is_written_on_too() {
    for view in [View::Kanban, View::Brainstorm] {
        let mut p = Probe::new(0);
        p.app.view = view;
        p.frames(vec![], 6);
        let m = &p.app.s.map;
        let id = m.preorder().into_iter().find(|&i| m.depth(i) == 2).unwrap();
        let old = m.nodes[id].text.clone();
        p.app.pick_topic(id);
        p.app.board.edit = Some((id, old.clone(), true));
        p.frames(vec![], 4);
        let first = typed(&mut p, "a").unwrap();
        assert_ne!(first, old);
        press(&mut p, "F");
        assert_eq!(p.app.s.map.nodes[id].text, first);
        assert!(p.app.s.map.is_bold(id, 2));
        assert_eq!(typed(&mut p, "b"), Some(format!("{first}b")));
    }
}

/// Führt der Befehl in ein eigenes Feld, schreibt man dort und nicht über den Text des Punkts.
#[test]
fn commands_with_a_field_take_the_keyboard() {
    for view in [View::Map, View::Outline] {
        for name in ["Notiz", "Link", "Tags", "Kommentar"] {
            let (mut p, id) = writing(view);
            press(&mut p, "Einfügen");
            typed(&mut p, "er");
            let written = p.app.edit.as_ref().unwrap().text.clone();
            press(&mut p, name);
            assert_eq!(typed(&mut p, "x"), None, "{name}");
            assert!(p.ctx.memory(|m| m.focused()).is_some(), "{name}");
            assert_eq!(p.app.s.map.nodes[id].text, written, "{name}");
        }
    }
}

/// Ein neuer Punkt aus dem Menüband nimmt das nächste Zeichen an, in jeder Ansicht.
#[test]
fn a_new_topic_from_the_ribbon_takes_the_next_letter() {
    for view in [View::Map, View::Outline] {
        for name in ["Unterpunkt", "Nachbarpunkt", "Thema davor", "Hauptast", "Freies Thema"] {
            let (mut p, id) = writing(view);
            press(&mut p, "Einfügen");
            press(&mut p, name);
            assert_eq!(typed(&mut p, "x").as_deref(), Some("x"), "{name}");
            assert!(p.app.s.sel != id && p.app.s.map.nodes[id].text == "Mein Text", "{name}");
        }
    }
}

/// Wechselt die Ansicht zwischen Map und Gliederung, auch durch „Callout“, schreibt man dort weiter.
#[test]
fn writing_goes_on_in_the_other_view() {
    for (view, tab, name) in [(View::Outline, "Einfügen", "Callout"), (View::Outline, "Einfügen", "Umrandung"), (View::Map, "Ansicht", "Gliederung"), (View::Outline, "Ansicht", "Mindmap")] {
        let (mut p, _) = writing(view);
        press(&mut p, tab);
        press(&mut p, name);
        assert!(p.app.view != view, "{name}");
        let t = typed(&mut p, "y");
        assert!(t.as_ref().is_some_and(|t| t.replace('y', "") == "Mein Text"), "{name}: {t:?} {:?}", p.app.s.sel);
    }
}

/// Callout mit „Blase“, daran wird geschrieben: „Neu“.
fn in_a_callout() -> (Probe, NodeId) {
    let mut p = Probe::new(0);
    let id = p.app.s.map.add_child(p.app.s.map.root, "Mein Text");
    p.app.s.sel = id;
    p.app.exec("node.callout", json!({"id": id, "text": "Blase"}));
    p.app.start_label_edit(id, LabelKind::Callout);
    p.frames(vec![], 6);
    p.frames(vec![Event::Text("Neu".into())], 3);
    (p, id)
}

fn callout_text(p: &mut Probe, text: &str) -> Option<String> {
    p.frames(vec![Event::Text(text.into())], 3);
    p.app.label_edit.as_ref().map(|e| e.text.clone())
}

/// Wie in einem Textfeld von Word: „Fett“ gilt dem Text der Beschriftung, danach schreibt man weiter.
#[test]
fn the_font_of_a_label_and_writing_on() {
    let (mut p, id) = in_a_callout();
    let look = |p: &Probe| mindfrei_core::textfmt::callout(&p.app.s.map.nodes[id]);
    let topic = p.app.s.map.is_bold(id, p.app.s.map.depth(id));
    press(&mut p, "F");
    assert!(look(&p).bold && p.app.is_on("node.bold"));
    assert_eq!(p.app.s.map.is_bold(id, p.app.s.map.depth(id)), topic, "der Punkt bleibt, wie er war");
    assert_eq!(callout_text(&mut p, "er").as_deref(), Some("Neuer"));
    press(&mut p, "Einfügen");
    assert_eq!(callout_text(&mut p, "!").as_deref(), Some("Neuer!"));
    // Tasten: das Schreiben läuft weiter
    let ctrl = Modifiers { ctrl: !cfg!(target_os = "macos"), ..Modifiers::COMMAND };
    let key = |key, modifiers| Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers };
    let was = p.app.shown_size();
    p.frames(vec![key(Key::I, ctrl), key(Key::Period, ctrl | Modifiers::SHIFT)], 2);
    assert!(look(&p).italic && p.app.shown_size() > was);
    assert_eq!(callout_text(&mut p, "?").as_deref(), Some("Neuer!?"));
    assert_eq!(p.app.s.map.nodes[id].text, "Mein Text");
}

#[test]
fn a_removed_label_ends_writing() {
    let (mut p, id) = in_a_callout();
    press(&mut p, "Einfügen");
    press(&mut p, "Callout");
    assert!(p.app.s.map.nodes[id].callout.is_none() && p.app.label_edit.is_none() && p.app.write_again.is_none());
    let (mut p, id) = in_a_callout();
    press(&mut p, "Einfügen");
    press(&mut p, "Notiz");
    assert_eq!(callout_text(&mut p, "x"), None);
    assert_eq!((p.app.s.map.nodes[id].text.as_str(), p.app.s.map.nodes[id].callout.as_deref()), ("Mein Text", Some("Neu")));
}

fn stroke(p: &mut Probe, key: Key, modifiers: Modifiers) {
    p.frames(vec![Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers }], 4);
}

/// Strg+S unterbricht das Schreiben nicht, die Schreibmarke bleibt, wo sie ist.
#[test]
fn saving_by_key_does_not_end_writing() {
    let ctrl = Modifiers { ctrl: !cfg!(target_os = "macos"), ..Modifiers::COMMAND };
    let dir = std::env::temp_dir().join(format!("pj-weiter-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for (n, view) in [View::Map, View::Outline].into_iter().enumerate() {
        let (mut p, id) = writing(view);
        p.app.s.path = Some(dir.join(format!("plan{n}.mm")));
        typed(&mut p, "er");
        stroke(&mut p, Key::ArrowLeft, Modifiers::NONE);
        stroke(&mut p, Key::S, ctrl);
        assert!(!p.app.s.dirty, "gespeichert");
        let saved = p.app.s.map.nodes[id].text.clone();
        let after = typed(&mut p, "y").unwrap();
        assert_eq!(after.replace('y', ""), saved);
        assert!(after.contains("eyr"), "{after}");
    }
    let _ = std::fs::remove_dir_all(dir);
}

/// Wechselt das Feld seinen Platz, behält es die Tastatur; Strg+Umschalt+H löscht kein Zeichen.
#[test]
fn keys_that_must_not_cost_text() {
    let ctrl = Modifiers { ctrl: !cfg!(target_os = "macos"), ..Modifiers::COMMAND };
    for view in [View::Map, View::Outline] {
        for (key, m) in [(Key::F11, Modifiers::NONE), (Key::H, ctrl | Modifiers::SHIFT), (Key::F, ctrl | Modifiers::ALT)] {
            let (mut p, _) = writing(view);
            stroke(&mut p, key, m);
            let t = typed(&mut p, "y");
            assert!(t.as_ref().is_some_and(|t| t.replace('y', "") == "Mein Text" && t.contains('y')), "{key:?}: {t:?}");
        }
    }
}

/// Auf einer Karte gelten die Tasten beim Schreiben wie auf der Map, und der Druck zeigt den neuen Text.
#[test]
fn a_card_knows_the_keys_of_a_topic() {
    let ctrl = Modifiers { ctrl: !cfg!(target_os = "macos"), ..Modifiers::COMMAND };
    let mut p = Probe::new(0);
    p.app.view = View::Kanban;
    p.frames(vec![], 6);
    let m = &p.app.s.map;
    let id = m.preorder().into_iter().find(|&i| m.depth(i) == 2).unwrap();
    p.app.s.map.nodes[id].text = "Mein Text".into();
    p.app.pick_topic(id);
    p.app.board.edit = Some((id, "Mein Text".into(), true));
    p.frames(vec![], 4);
    typed(&mut p, "er");
    let bold = p.app.s.map.is_bold(id, 2);
    stroke(&mut p, Key::B, ctrl);
    stroke(&mut p, Key::F3, Modifiers::SHIFT);
    assert_ne!(p.app.s.map.is_bold(id, 2), bold);
    assert_eq!(typed(&mut p, "y").as_deref(), Some("Mein TEXTERy"));
    stroke(&mut p, Key::P, ctrl);
    assert!(p.app.backstage.is_some() && p.app.board.edit.is_none());
    assert_eq!(p.app.s.map.nodes[id].text, "Mein TEXTERy");
}
