use super::super::buttons::Probe;
use super::*;
use egui::Event;

fn press(p: &mut Probe, key: Key) {
    let modifiers = Modifiers::COMMAND | if cfg!(target_os = "macos") { Modifiers::MAC_CMD } else { Modifiers::CTRL };
    p.frame(vec![Event::ModifiersChanged(modifiers), Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers }]);
    p.frames(vec![Event::ModifiersChanged(Modifiers::NONE)], 3);
}

fn writing() -> (Probe, NodeId) {
    let mut p = Probe::new(0);
    let id = p.app.s.map.add_child(p.app.s.map.root, "Mein Text");
    p.frames(vec![], 6);
    p.app.start_edit(id, false, None);
    p.frames(vec![], 4);
    (p, id)
}

/// Wie in Word: Fett, Kursiv und Unterstrichen gehen beim Schreiben, der Text bleibt dabei stehen.
#[test]
fn bold_italic_and_underline_work_while_writing() {
    let (mut p, id) = writing();
    let before = p.app.s.map.nodes[id].clone();
    let bold = p.app.s.map.is_bold(id, p.app.s.map.depth(id));
    for k in [Key::B, Key::I, Key::U, Key::CloseBracket, Key::E] {
        press(&mut p, k);
        assert!(p.app.edit.is_some(), "{k:?}");
    }
    p.frames(vec![Event::Text("e".into())], 2);
    let m = &p.app.s.map;
    assert_eq!(p.app.edit.as_ref().map(|e| e.text.as_str()), Some("Mein Texte"));
    assert_ne!(m.is_bold(id, m.depth(id)), bold);
    assert!(m.nodes[id] != before);
    p.app.commit_edit();
    assert_eq!(p.app.s.map.nodes[id].text, "Mein Texte");
}

/// Strg+Umschalt+W wie in Word: nur Wörter unterstreichen, noch einmal nimmt es zurück; auch beim Schreiben.
#[test]
fn only_words_are_underlined_by_key() {
    use mindfrei_core::look::{underline, Underline};
    let (mut p, id) = writing();
    let key = |p: &mut Probe| press_with(p, Key::W, Modifiers::SHIFT, None);
    key(&mut p);
    assert_eq!(p.app.edit.as_ref().map(|e| e.text.as_str()), Some("Mein Text"));
    assert_eq!(underline(&p.app.s.map.nodes[id]), Some(Underline::Words));
    p.app.commit_edit();
    p.frames(vec![], 2);
    key(&mut p);
    assert_eq!(underline(&p.app.s.map.nodes[id]), None);
    press(&mut p, Key::U);
    assert_eq!(underline(&p.app.s.map.nodes[id]), Some(Underline::Single));
    key(&mut p);
    assert_eq!(underline(&p.app.s.map.nodes[id]), Some(Underline::Words));
}

/// Ein eben angelegter Punkt: Rückgängig nimmt erst die Schrift zurück, der Text bleibt.
#[test]
fn undoing_bold_keeps_the_text_of_a_new_topic() {
    let mut p = Probe::new(0);
    p.frames(vec![], 6);
    p.app.add_child();
    p.frames(vec![], 4);
    let id = p.app.edit.as_ref().unwrap().id;
    p.frames(vec![Event::Text("Neu".into())], 2);
    press(&mut p, Key::B);
    p.frames(vec![Event::Text("er".into())], 2);
    p.app.commit_edit();
    assert_eq!(p.app.s.map.nodes[id].text, "Neuer");
    p.app.undo();
    p.app.undo();
    assert_eq!(p.app.s.map.nodes[id].text, "Neu");
}

fn press_with(p: &mut Probe, key: Key, more: Modifiers, text: Option<&str>) {
    let modifiers = Modifiers::COMMAND | more | if cfg!(target_os = "macos") { Modifiers::MAC_CMD } else { Modifiers::CTRL };
    let mut events = vec![Event::ModifiersChanged(modifiers), Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers }];
    events.extend(text.map(|t| Event::Text(t.into())));
    p.frame(events);
    p.frames(vec![Event::ModifiersChanged(Modifiers::NONE)], 3);
}

/// ⇧⌘E schaltet wie in Word die Nachverfolgung um und zentriert nicht, auch mitten im Schreiben.
#[test]
fn changes_are_tracked_by_key() {
    let (mut p, id) = writing();
    p.frames(vec![Event::Text("e".into())], 2);
    let align = p.app.s.map.nodes[id].clone();
    press_with(&mut p, Key::E, Modifiers::SHIFT, None);
    assert!(p.app.s.map.tracking() && p.app.edit.is_some());
    assert!(!p.app.s.map.has_changes(), "vor dem Einschalten geschrieben");
    p.frames(vec![Event::Text("!".into())], 2);
    p.app.commit_edit();
    p.frames(vec![], 2);
    assert_eq!(p.app.s.map.nodes[id].text, "Mein Texte!");
    assert!(p.app.s.map.has_changes());
    press_with(&mut p, Key::E, Modifiers::SHIFT, None);
    assert!(!p.app.s.map.tracking());
    let now = mindfrei_core::model::Node { text: align.text.clone(), changes: align.changes.clone(), ..p.app.s.map.nodes[id].clone() };
    assert!(now == align, "sonst ist nichts geändert");
}

/// Strg+Alt+M (Mac: ⌥⌘A) schreibt auch mitten im Text einen Kommentar; AltGr+M bleibt ein Zeichen.
#[test]
fn a_comment_starts_while_writing() {
    let mac = cfg!(target_os = "macos");
    let (mut p, id) = writing();
    if !mac {
        press_with(&mut p, Key::M, Modifiers::ALT, Some("µ"));
        assert_eq!(p.app.edit.as_ref().map(|e| e.text.as_str()), Some("Mein Textµ"));
    }
    press_with(&mut p, if mac { Key::A } else { Key::M }, Modifiers::ALT, None);
    assert!(p.app.edit.is_none() && p.app.review.comments);
    p.frames(vec![Event::Text("Hallo".into())], 2);
    assert_eq!(p.app.new_comment_text(id), "Hallo");
}

#[test]
fn link_key_keeps_the_text_and_leads_to_the_link() {
    let (mut p, id) = writing();
    p.frames(vec![Event::Text("e".into())], 2);
    press(&mut p, Key::K);
    assert!(p.app.edit.is_none() && p.app.show_panel);
    assert_eq!(p.app.s.map.nodes[id].text, "Mein Texte");
}

/// Auch in den übrigen Feldern löscht Strg+U, Strg+K oder Strg+W nichts.
#[test]
fn no_shortcut_deletes_text_in_other_fields() {
    let (mut p, id) = writing();
    p.app.commit_edit();
    p.app.s.sel = id;
    p.app.replace = Some(("Mein Text".into(), String::new()));
    p.frames(vec![], 4);
    assert!(p.ctx.text_edit_focused(), "die Schreibmarke steht beim Öffnen im ersten Feld");
    for k in [Key::U, Key::K, Key::W] {
        press(&mut p, k);
    }
    assert_eq!(p.app.replace.as_ref().unwrap().0, "Mein Text");
    // der Text ist ausgewählt: Tippen ersetzt ihn
    p.frames(vec![Event::Text("Neu".into())], 2);
    assert_eq!(p.app.replace.as_ref().unwrap().0, "Neu");
}

fn plain(p: &mut Probe, key: Key, modifiers: Modifiers) {
    p.frame(vec![Event::ModifiersChanged(modifiers), Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers }]);
    p.frames(vec![Event::ModifiersChanged(Modifiers::NONE)], 4);
}

/// Umschalt+F10 und die Menütaste öffnen das Menü des Punkts; die Pfeiltasten gehen durch die Einträge
/// und nicht über die Map dahinter.
#[test]
fn the_menu_of_the_topic_opens_with_the_keyboard() {
    for (key, m) in [(Key::F10, Modifiers::SHIFT), (Key::Menu, Modifiers::NONE)] {
        let (mut p, id) = writing();
        p.app.commit_edit();
        p.app.s.sel = id;
        p.frames(vec![], 4);
        plain(&mut p, key, m);
        assert!(egui::Popup::is_any_open(&p.ctx) && !p.app.keytips.active(), "{key:?}");
        assert!(p.app.ctx_on_node);
        plain(&mut p, Key::ArrowDown, Modifiers::NONE);
        plain(&mut p, Key::ArrowDown, Modifiers::NONE);
        assert!(p.ctx.memory(|m| m.focused()).is_some());
        assert_eq!(p.app.s.sel, id);
        p.frames(vec![Event::Text("x".into())], 2);
        assert!(p.app.edit.is_none(), "Tippen bei offenem Menü ändert keinen Punkt");
        plain(&mut p, Key::Escape, Modifiers::NONE);
        assert!(!egui::Popup::is_any_open(&p.ctx));
        assert!(p.app.s.map.nodes[id].alive);
        // danach gehören die Tasten wieder der Map
        plain(&mut p, Key::F2, Modifiers::NONE);
        assert!(p.app.edit.is_some());
    }
}

/// „Hier“ im Menü der Tastatur ist die Stelle, an der das Menü steht: bei einer Beziehung die Mitte
/// ihrer Linie, sonst die Mitte der Arbeitsfläche.
#[test]
fn here_means_the_place_of_the_keyboard_menu() {
    let (mut p, a) = writing();
    p.app.commit_edit();
    let b = p.app.s.map.add_child(p.app.s.map.root, "Ziel");
    p.app.exec("arrow.add", serde_json::json!({"from": a, "to": b})).unwrap();
    p.frames(vec![], 6);
    p.app.pick_arrow(0);
    p.frames(vec![], 2);
    plain(&mut p, Key::F10, Modifiers::SHIFT);
    assert!(p.app.ctx_on_arrow && egui::Popup::is_any_open(&p.ctx));
    let (at, mid) = (p.app.ctx_world, p.app.line_middle(0).unwrap());
    assert!((at.0 - mid.x).hypot(at.1 - mid.y) < 1.0, "{at:?} {mid:?}");
    plain(&mut p, Key::Escape, Modifiers::NONE);
    p.app.deselect();
    p.frames(vec![], 2);
    plain(&mut p, Key::F10, Modifiers::SHIFT);
    assert!(!p.app.ctx_on_node && !p.app.ctx_on_arrow);
    assert_ne!(p.app.ctx_world, (0.0, 0.0));
}

/// Wo die Tastatur in einem Menü steht: Ebene, Fläche und der Text darauf.
fn at_item(p: &mut Probe) -> (egui::LayerId, Rect, String) {
    let id = p.ctx.memory(|m| m.focused()).expect("kein Eintrag gewählt");
    let r = p.ctx.read_response(id).unwrap();
    let (_, texts) = p.frames(vec![], 1);
    let text = texts.iter().rev().find(|(t, _)| r.rect.contains(t.center())).map(|t| t.1.trim().to_string()).unwrap_or_default();
    (r.layer_id, r.rect, text)
}

/// Wie in Word: ↓ und ↑ wandern durch das Menü, → öffnet das Untermenü, ← geht zurück, Enter wählt.
#[test]
fn arrows_walk_through_the_menu() {
    let (mut p, id) = writing();
    p.app.commit_edit();
    p.app.s.sel = id;
    p.frames(vec![], 4);
    plain(&mut p, Key::F10, Modifiers::SHIFT);
    let mut go = |k| {
        plain(&mut p, k, Modifiers::NONE);
        at_item(&mut p)
    };
    let first = go(Key::ArrowDown);
    assert_eq!((first.0.order, first.2.as_str()), (egui::Order::Foreground, "Ausschneiden"));
    assert_eq!(go(Key::ArrowDown).2, "Kopieren");
    assert_eq!(go(Key::ArrowUp).2, "Ausschneiden");
    assert_eq!(go(Key::ArrowUp).2, "Löschen");
    assert_eq!(go(Key::ArrowDown).2, "Ausschneiden");
    let sub = (0..6).map(|_| go(Key::ArrowDown)).find(|i| i.2.starts_with("Kopieren als")).expect("Untermenü");
    let inside = go(Key::ArrowRight);
    assert!(inside.0 != sub.0 && inside.1.left() > sub.1.left(), "{inside:?}");
    assert_eq!(go(Key::ArrowLeft).1, sub.1);
    assert_eq!(p.app.s.sel, id);
    while at_item(&mut p).2 != "Duplizieren" {
        plain(&mut p, Key::ArrowDown, Modifiers::NONE);
    }
    let before = p.app.s.map.preorder().len();
    plain(&mut p, Key::Enter, Modifiers::NONE);
    assert_eq!((p.app.s.map.preorder().len(), egui::Popup::is_any_open(&p.ctx)), (before + 1, false));
}

/// Ebenso in den Menüs des Menübands.
#[test]
fn arrows_walk_through_a_ribbon_menu() {
    let mut p = Probe::new(0);
    let (_, texts) = p.frames(vec![], 4);
    let at = texts.iter().find(|(_, s)| s == "Auswählen").unwrap().0.center();
    p.click(at);
    p.frames(vec![], 3);
    plain(&mut p, Key::ArrowDown, Modifiers::NONE);
    let a = at_item(&mut p);
    plain(&mut p, Key::ArrowDown, Modifiers::NONE);
    let b = at_item(&mut p);
    assert_eq!((a.0.order, a.0), (egui::Order::Foreground, b.0));
    assert!(b.1.top() >= a.1.bottom() - 1.0, "{a:?} {b:?}");
}

fn surface(name: &str) -> Probe {
    surfaces::start(surfaces::SURFACES.iter().find(|s| s.0 == name).unwrap_or_else(|| panic!("„{name}“ fehlt")).1)
}

/// Dialoge mit einem Textfeld öffnen wie in Word mit der Schreibmarke im ersten Feld.
#[test]
fn dialogs_open_with_the_cursor_in_the_first_field() {
    for name in ["Suchen und Ersetzen", "Mehrere Themen", "Inhalte einfügen", "Normblatt speichern", "Kennwort", "Makro speichern"] {
        assert!(surface(name).ctx.text_edit_focused(), "{name}");
    }
}

/// „Tabelle einfügen“ wie in Word nur mit der Tastatur: Spalten, Tabulator, Zeilen, Eingabetaste.
#[test]
fn a_table_is_inserted_by_typing_its_size() {
    let mut p = surface("Tabelle einfügen");
    p.frames(vec![], 2);
    p.frames(vec![Event::Text("3".into())], 2);
    plain(&mut p, Key::Tab, Modifiers::NONE);
    // die kleinen Pfeile am Feld sind kein eigener Halt, ↑ und ↓ gehen eine ganze Zeile weiter
    p.frames(vec![Event::Text("4".into())], 2);
    plain(&mut p, Key::ArrowUp, Modifiers::NONE);
    plain(&mut p, Key::ArrowUp, Modifiers::NONE);
    plain(&mut p, Key::ArrowDown, Modifiers::NONE);
    plain(&mut p, Key::Enter, Modifiers::NONE);
    p.frames(vec![], 4);
    let sizes: Vec<_> = p.app.s.map.nodes.iter().filter_map(|n| n.table.as_ref()).map(|t| (t[0].len(), t.len())).collect();
    assert!(sizes.contains(&(3, 5)), "{sizes:?}");
}

/// „Zoom“ wie in Word nur mit der Tastatur: Prozent tippen, Eingabetaste.
#[test]
fn a_zoom_is_typed_right_away() {
    let mut p = surface("Zoom");
    p.frames(vec![], 2);
    for c in ["1", "5", "0"] {
        p.frames(vec![Event::Text(c.into())], 2);
    }
    plain(&mut p, Key::Enter, Modifiers::NONE);
    p.frames(vec![], 60);
    assert!(!p.app.modal_open() && (p.app.zoom - 1.5).abs() < 0.001, "{}", p.app.zoom);
}

#[test]
fn enter_closes_the_word_count() {
    let mut p = surface("Wörter zählen");
    assert!(p.app.modal_open());
    plain(&mut p, Key::Enter, Modifiers::NONE);
    assert!(!p.app.modal_open() && !p.app.s.dirty);
}

/// Optionsfelder: ↓ geht zum nächsten und wählt es, Tab geht nur weiter.
#[test]
fn arrow_keys_choose_an_option() {
    let mut p = surface("Tabelle in Text");
    let picked = |p: &mut Probe| match &p.app.tbl.dlg {
        Some(table_ui::TableDlg::ToText { sep, .. }) => *sep,
        _ => panic!("Fenster fehlt"),
    };
    let start = picked(&mut p);
    plain(&mut p, Key::Tab, Modifiers::NONE);
    plain(&mut p, Key::Tab, Modifiers::NONE);
    assert_eq!(picked(&mut p), start);
    plain(&mut p, Key::ArrowDown, Modifiers::NONE);
    let after = picked(&mut p);
    assert_ne!(after, start);
    plain(&mut p, Key::ArrowUp, Modifiers::NONE);
    assert_ne!(picked(&mut p), after);
}

/// Zahlen im Fenster „Farben“ und das Feld neben einem Regler: ↑ und ↓ gehen einen ganzen Schritt.
#[test]
fn arrow_keys_step_every_number_field() {
    let mut p = surface("Farben");
    let near = |p: &mut Probe| {
        let texts = p.frames(vec![], 1).1;
        let label = texts.iter().find(|t| t.1 == "Rot").unwrap().0;
        let field = texts.iter().filter(|t| t.0.left() > label.right() && t.0.y_range().contains(label.center().y)).min_by(|a, b| a.0.left().total_cmp(&b.0.left())).unwrap();
        (field.0.center(), field.1.parse::<i32>().unwrap())
    };
    let (at, before) = near(&mut p);
    p.click(at);
    let (key, step) = if before < 255 { (Key::ArrowUp, 1) } else { (Key::ArrowDown, -1) };
    plain(&mut p, key, Modifiers::NONE);
    assert_eq!(near(&mut p).1, before + step);

    let ctx = egui::Context::default();
    let (mut v, mut field) = (40.0f32, None);
    let frame = |events: Vec<Event>, v: &mut f32| {
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(400.0, 200.0))), events, ..Default::default() };
        let mut changed = false;
        ctx.run_ui(input, |ui| changed = ui.add(syslook::Slider::new(v, 0.0..=100.0).step_by(5.0)).changed()).textures_delta.clear();
        changed
    };
    for _ in 0..8 {
        let key = |key| Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE };
        frame(vec![key(Key::Tab)], &mut v);
        frame(vec![], &mut v);
        if ctx.text_edit_focused() {
            field = Some(frame(vec![key(Key::ArrowUp)], &mut v));
            break;
        }
    }
    assert_eq!((field, v), (Some(true), 45.0));
}

/// Wer in den Einstellungen beim Klicken in ein Zahlenfeld verrutscht, verstellt es nicht, sondern schreibt darin.
#[test]
fn dragging_does_not_change_a_setting() {
    let mut p = Probe::new(0);
    p.app.backstage = Some(backstage::Page::Options);
    p.app.opt_cat = backstage::OptCat::Saving;
    p.app.backup_secs = 60;
    let texts = p.frames(vec![], 6).1;
    let at = texts.iter().find(|t| t.1 == "60").unwrap().0.center();
    let button = |pos, pressed| Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
    p.frames(vec![Event::PointerMoved(at)], 1);
    p.frames(vec![button(at, true)], 1);
    for dx in [8.0, 25.0, 49.0] {
        p.frames(vec![Event::PointerMoved(at - vec2(dx, 0.0))], 1);
        assert_eq!(p.app.backup_secs, 60);
    }
    p.frames(vec![button(at - vec2(49.0, 0.0), false)], 2);
    plain(&mut p, Key::A, Modifiers::COMMAND);
    p.frames(vec![Event::Text("120".into())], 2);
    plain(&mut p, Key::Enter, Modifiers::NONE);
    assert_eq!(p.app.backup_secs, 120);
}

/// Auch im Fenster „Farben“ und neben einem Regler: Ziehen lässt die Zahl stehen und setzt die Schreibmarke hinein.
#[test]
fn dragging_changes_no_other_number_field_either() {
    let button = |pos, pressed| Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
    let mut p = surface("Farben");
    let texts = p.frames(vec![], 1).1;
    for name in ["Rot", "Farbton"] {
        let label = texts.iter().find(|t| t.1 == name).unwrap().0;
        let row = |t: &&(Rect, String)| t.0.left() > label.right() && t.0.y_range().contains(label.center().y);
        let (rect, before) = texts.iter().filter(row).min_by(|a, b| a.0.left().total_cmp(&b.0.left())).unwrap().clone();
        let at = rect.center();
        p.frames(vec![Event::PointerMoved(at)], 1);
        p.frames(vec![button(at, true)], 1);
        for by in [vec2(20.0, 0.0), vec2(45.0, 0.0), vec2(-45.0, 0.0)] {
            p.frames(vec![Event::PointerMoved(at + by)], 1);
        }
        let texts = p.frames(vec![button(at - vec2(45.0, 0.0), false)], 2).1;
        assert!(texts.iter().any(|t| t.1 == before && t.0.expand(12.0).contains(at)), "{name}: {before}");
        assert!(p.ctx.text_edit_focused(), "{name}");
    }

    let ctx = egui::Context::default();
    let mut v = 40.0f32;
    let mut frame = |events: Vec<Event>| {
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(400.0, 200.0))), events, ..Default::default() };
        let mut out = None;
        ctx.run_ui(input, |ui| out = Some(ui.add(syslook::Slider::new(&mut v, 0.0..=100.0).step_by(5.0)))).textures_delta.clear();
        let r = out.unwrap();
        (r.rect, r.changed(), v)
    };
    frame(vec![]);
    let all = frame(vec![]).0;
    let at = pos2(all.right() - 15.0, all.center().y);
    frame(vec![Event::PointerMoved(at)]);
    frame(vec![button(at, true)]);
    for dx in [15.0, 60.0, -30.0] {
        let (_, changed, v) = frame(vec![Event::PointerMoved(at + vec2(dx, 0.0))]);
        assert_eq!((changed, v), (false, 40.0));
    }
    frame(vec![button(at, false)]);
    assert!(ctx.text_edit_focused());
}

/// Ist das Bild selbst 3:2, passt auch der ganze Ausschnitt zu 3:2; gewählt ist trotzdem nur eines.
#[test]
fn only_one_aspect_ratio_is_chosen() {
    let mut p = surface("Bild zuschneiden");
    let k = ribbon::Tok::of(p.app.theme());
    let (_, texts, shapes) = p.frame(vec![]);
    let names = ["Original", "1:1", "4:3", "3:2", "16:9", "3:4", "9:16"];
    let filled = names.iter().filter(|n| {
        let r = texts.iter().rev().find(|t| t.1 == **n).unwrap().0;
        shapes.iter().any(|s| matches!(s, egui::Shape::Rect(b) if b.rect.contains_rect(r) && b.rect.height() < 40.0 && b.rect.width() < r.width() + 30.0 && b.fill != Color32::TRANSPARENT && b.fill != k.card))
    });
    assert_eq!(filled.count(), 1);
}

/// Beim Einpassen gibt es keinen Maßstab: Das Feld daneben ist leer, und „1:1“ einzutippen schaltet um.
#[test]
fn a_typed_scale_ends_fitting() {
    let mut p = Probe::new(0);
    p.app.exec("style.paper", json!({"scale": 100.0}));
    p.app.exec("style.paper", json!({"fitOne": true, "canvas": true}));
    p.app.backstage = Some(backstage::Page::Print);
    p.frames(vec![], 6);
    let (_, texts) = p.frames(vec![], 1);
    assert!(!texts.iter().any(|t| t.1 == "1:1"), "{texts:?}");
    let label = texts.iter().find(|t| t.1 == "Auf eine Seite einpassen").unwrap().0;
    let mut right: Vec<Rect> = p.all_targets().iter().map(|t| t.rect).filter(|r| r.left() > label.right() && r.y_range().contains(label.center().y)).collect();
    right.sort_by(|a, b| a.left().total_cmp(&b.left()));
    p.click(right[0].center());
    p.frames(vec![Event::Text("1:1".into())], 2);
    plain(&mut p, Key::Enter, Modifiers::NONE);
    let ps = p.app.page_setup();
    assert!(!ps.fit_one && (ps.scale_pct - 100.0).abs() < 0.1);
}

#[test]
fn key_names_keep_the_minus_key() {
    if !cfg!(target_os = "macos") {
        assert_eq!(settings::keys("Verkleinern (⌘-)"), "Verkleinern (Strg+−)");
        assert_eq!(settings::keys("⌘-Klick / Umschalt-Klick"), "Strg+Klick / Umschalt-Klick");
    }
}

/// Wie in Word: Hinter dem Satzende kommt beim Einfügen ein Leerzeichen dazu, abschaltbar.
#[test]
fn pasting_after_a_sentence_adds_the_space() {
    let paste = |on: bool| {
        let (mut p, _) = writing();
        p.app.beh.paste_spacing = on;
        p.frames(vec![Event::Text(".".into())], 2);
        p.frames(vec![Event::Paste("Noch ein Satz.".into())], 3);
        p.app.edit.as_ref().unwrap().text.clone()
    };
    assert_eq!(paste(true), "Mein Text. Noch ein Satz.");
    assert_eq!(paste(false), "Mein Text.Noch ein Satz.");
}

/// Jede Taste steht nur einmal in der Übersicht; auf dem Mac hießen Kommentar und „Nächste Ebene“ beide ⌥⌘A.
#[test]
fn no_shortcut_is_listed_twice() {
    let mut seen = std::collections::HashMap::new();
    for (list, what) in settings::shortcuts() {
        for key in list.split(" / ").map(settings::keys_plain) {
            let other = seen.insert(key.clone(), what);
            assert!(other.is_none(), "{key}: {other:?} und {what}");
        }
    }
}
