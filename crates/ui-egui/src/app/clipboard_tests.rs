//! Kopieren und Einfügen über die Zwischenablage des Systems, Ziehen am zentralen Thema.

use super::behaviour::{CopyWhat, PasteImage, PasteOwn, PasteText, RootDrag};
use super::headless::app;
use super::*;

/// Ein Bild der Zeichenfläche samt Tastatur mit den gegebenen Ereignissen.
fn frame(a: &mut Mindfrei, events: Vec<egui::Event>, modifiers: Modifiers) -> Vec<egui::OutputCommand> {
    let ctx = a.ctx.clone().unwrap();
    let events = std::iter::once(egui::Event::ModifiersChanged(modifiers)).chain(events).collect();
    let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1200.0, 800.0))), events, ..Default::default() };
    let mut out = ctx.run_ui(input, |ui| {
        a.shortcuts(ui.ctx());
        a.canvas(ui);
    });
    out.textures_delta.clear();
    out.platform_output.commands
}

fn keys(a: &mut Mindfrei, e: egui::Event) -> Vec<egui::OutputCommand> {
    frame(a, vec![e], Modifiers::NONE)
}

fn copied(out: &[egui::OutputCommand]) -> Option<String> {
    out.iter().find_map(|c| match c {
        egui::OutputCommand::CopyText(t) => Some(t.clone()),
        _ => None,
    })
}

/// Mitte › Eins (Notiz, fett) › Zwei
fn sample() -> (Mindfrei, usize) {
    let mut map = Map::new("Mitte");
    let id = map.add_child(map.root, "Eins");
    map.add_child(id, "Zwei");
    map.nodes[id].note = "Notiz".into();
    map.nodes[id].bold = true;
    let mut a = app(map);
    a.fit_next = false;
    a.s.sel = id;
    (a, id)
}

fn last_child(a: &Mindfrei) -> usize {
    *a.s.map.nodes[a.s.map.root].children.last().unwrap()
}

#[test]
fn copy_and_paste_follow_the_settings() {
    let (mut a, id) = sample();
    let root = a.s.map.root;
    let text = copied(&keys(&mut a, egui::Event::Copy)).expect("Text in der Zwischenablage");
    assert_eq!(text.trim_end(), "Eins\n  Zwei");
    assert_eq!(super::clipboard_ui::last_html().as_deref(), Some("<ul><li><b>Eins</b><ul><li>Zwei</li></ul></li></ul>"));
    a.s.sel = root;
    keys(&mut a, egui::Event::Paste(text.clone()));
    let n = last_child(&a);
    assert_eq!((a.s.map.nodes[n].note.as_str(), a.s.map.nodes[n].bold, a.s.map.nodes[n].children.len()), ("Notiz", true, 1));

    a.beh.paste_own = PasteOwn::Target;
    a.s.sel = root;
    keys(&mut a, egui::Event::Paste(text.clone()));
    let n = last_child(&a);
    assert_eq!((a.s.map.nodes[n].note.as_str(), a.s.map.nodes[n].bold), ("Notiz", false));

    a.beh.paste_own = PasteOwn::Text;
    a.s.sel = root;
    keys(&mut a, egui::Event::Paste(text));
    let n = last_child(&a);
    assert_eq!((a.s.map.nodes[n].note.as_str(), a.s.map.nodes[n].bold, a.s.map.nodes[n].children.len()), ("", false, 1));

    a.beh.copy_what = CopyWhat::Topic;
    a.s.sel = id;
    let text = copied(&keys(&mut a, egui::Event::Copy)).unwrap();
    assert_eq!(text.trim_end(), "Eins", "ohne Unterpunkte");
}

#[test]
fn single_parts_and_several_topics() {
    let (mut a, id) = sample();
    a.copy(Some("note"));
    let out = keys(&mut a, egui::Event::PointerGone);
    assert_eq!(a.last_copy, "Notiz");
    drop(out);
    let b = a.s.map.add_child(a.s.map.root, "Drei");
    a.multi = [id, b].into_iter().collect();
    a.copy(Some("text"));
    assert!(a.last_copy.contains("Eins") && a.last_copy.contains("Drei"), "{}", a.last_copy);
    a.cut();
    assert!(!a.s.map.nodes[id].alive && !a.s.map.nodes[b].alive);
    assert!(a.multi.is_empty());
}

#[test]
fn ribbon_paste_asks_the_system_and_falls_back() {
    let (mut a, _) = sample();
    let root = a.s.map.root;
    // Antwort des Systems: fremder Text
    a.s.sel = root;
    a.run("edit.paste");
    keys(&mut a, egui::Event::Paste("Fremd".into()));
    assert_eq!(a.s.map.nodes[last_child(&a)].text, "Fremd");
    // keine Antwort: das selbst Kopierte
    a.s.sel = a.s.map.nodes[root].children[0];
    a.run("edit.copy");
    a.s.sel = root;
    let before = a.s.map.nodes[root].children.len();
    a.run("edit.paste.text");
    for _ in 0..6 {
        frame(&mut a, vec![], Modifiers::NONE);
    }
    assert_eq!(a.s.map.nodes[root].children.len(), before + 1);
    assert_eq!(a.s.map.nodes[last_child(&a)].note, "");
    // die Einstellung für fremden Text gilt auch hier
    a.beh.paste_text = PasteText::One;
    a.s.sel = root;
    a.run("edit.paste");
    keys(&mut a, egui::Event::Paste("A\nB".into()));
    assert_eq!(a.s.map.nodes[last_child(&a)].text, "A\nB");
}

#[test]
fn image_from_the_clipboard() {
    let (mut a, id) = sample();
    let img = std::sync::Arc::new(egui::ColorImage::filled([4, 3], Color32::RED));
    keys(&mut a, egui::Event::PasteImage(img.clone()));
    assert!(a.s.map.nodes[id].image.as_deref().is_some_and(|i| i.starts_with("data:image/")), "Bild im gewählten Thema");
    a.beh.paste_image = PasteImage::Child;
    a.s.sel = a.s.map.root;
    keys(&mut a, egui::Event::PasteImage(img));
    assert!(a.s.map.nodes[last_child(&a)].image.is_some(), "Bild als Unterpunkt");
    // wieder herauskopieren: als Bild, nicht als Text
    a.s.sel = id;
    a.copy(Some("image"));
    let out = keys(&mut a, egui::Event::PointerGone);
    assert!(a.clip.image == Some([4, 3]), "{:?}", out.len());
}

/// Zieht am zentralen Thema und liefert (Verschiebung Thema, Verschiebung Ast, Verschiebung Fläche).
fn drag_center(mode: RootDrag, free_move: bool, modifiers: Modifiers, locked: bool) -> (Vec2, Vec2, Vec2, Mindfrei) {
    let (mut a, id) = sample();
    a.beh.root_drag = mode;
    a.free_move = free_move;
    a.zoom = 1.25;
    a.pan = Vec2::ZERO;
    let root = a.s.map.root;
    if locked {
        a.exec("node.lock", json!({"id": root, "value": true}));
    }
    frame(&mut a, vec![], Modifiers::NONE);
    let at = |a: &Mindfrei, n: usize| a.last_layout.as_ref().unwrap().get(n).map(|p| Pos2::from(p.rect.center())).unwrap();
    let (r0, c0) = (at(&a, root), at(&a, id));
    let pan0 = a.pan;
    let start = pos2(600.0, 400.0) + a.pan + r0.to_vec2() * a.zoom;
    let end = start + vec2(-125.0, 100.0);
    let button = |pos, pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers };
    frame(&mut a, vec![egui::Event::PointerMoved(start), button(start, true)], modifiers);
    frame(&mut a, vec![egui::Event::PointerMoved(end)], modifiers);
    frame(&mut a, vec![button(end, false)], modifiers);
    frame(&mut a, vec![], Modifiers::NONE);
    (at(&a, root) - r0, at(&a, id) - c0, a.pan - pan0, a)
}

fn near(v: Vec2, x: f32, y: f32) -> bool {
    (v - vec2(x, y)).length() < 8.0
}

#[test]
fn dragging_the_center() {
    // Standard: nur das Thema
    let (root, branch, pan, mut a) = drag_center(RootDrag::Topic, true, Modifiers::NONE, false);
    assert!(near(root, -100.0, 80.0) && near(branch, 0.0, 0.0) && near(pan, 0.0, 0.0), "{root:?} {branch:?} {pan:?}");
    assert_eq!(a.s.undo.len(), 1);
    a.undo();
    assert!(a.s.map.nodes[a.s.map.root].offset.is_none());

    // Umschalt: die ganze Map, die Fläche bleibt
    for (mode, m) in [(RootDrag::Topic, Modifiers::SHIFT), (RootDrag::Map, Modifiers::NONE)] {
        let (root, branch, pan, a) = drag_center(mode, true, m, false);
        assert!(near(root, -100.0, 80.0) && near(branch, -100.0, 80.0) && near(pan, 0.0, 0.0), "{root:?} {branch:?} {pan:?}");
        assert!(a.s.map.shift() != (0.0, 0.0) && a.drag_map.is_none() && a.drag_node.is_none());
    }

    // wie früher: die Fläche
    let (root, branch, pan, a) = drag_center(RootDrag::Canvas, true, Modifiers::NONE, false);
    assert!(near(root, 0.0, 0.0) && near(branch, 0.0, 0.0) && near(pan, -125.0, 100.0), "{root:?} {branch:?} {pan:?}");
    assert!(a.s.undo.is_empty());

    // gesperrt: das Thema bleibt, die Fläche wandert wie bei jedem gesperrten Thema
    let (root, branch, _, a) = drag_center(RootDrag::Topic, true, Modifiers::NONE, true);
    assert!(near(root, 0.0, 0.0) && near(branch, 0.0, 0.0), "{root:?} {branch:?}");
    assert!(a.s.map.nodes[a.s.map.root].offset.is_none());
}

/// Ohne freie Lage bleibt das zentrale Thema fest; nur Umschalt + Ziehen verschiebt.
#[test]
fn center_stays_without_free_position() {
    for mode in [RootDrag::Topic, RootDrag::Map] {
        let (root, branch, pan, a) = drag_center(mode, false, Modifiers::NONE, false);
        assert!(root == Vec2::ZERO && branch == Vec2::ZERO && pan == Vec2::ZERO, "{root:?} {branch:?} {pan:?}");
        assert!(a.s.undo.is_empty() && a.drag_node.is_none() && a.drag_map.is_none() && !a.drag_moving);
        assert!(a.s.map.nodes[a.s.map.root].offset.is_none() && a.s.map.shift() == (0.0, 0.0));
    }
    let (root, branch, _, _) = drag_center(RootDrag::Topic, false, Modifiers::SHIFT, false);
    assert!(near(root, -100.0, 80.0) && near(branch, 0.0, 0.0), "{root:?} {branch:?}");
    let (root, branch, _, _) = drag_center(RootDrag::Map, false, Modifiers::SHIFT, false);
    assert!(near(root, -100.0, 80.0) && near(branch, -100.0, 80.0), "{root:?} {branch:?}");
    // die Arbeitsfläche ist eine eigene Wahl und hängt nicht an der freien Lage
    let (root, _, pan, _) = drag_center(RootDrag::Canvas, false, Modifiers::NONE, false);
    assert!(near(root, 0.0, 0.0) && near(pan, -125.0, 100.0), "{root:?} {pan:?}");
}

/// Text aus Word behält sein Aussehen; „Nur Text“ und die Einstellung lassen es weg.
#[test]
fn text_from_other_programs_keeps_its_look() {
    let mut a = app(Map::new("Mitte"));
    let root = a.s.map.root;
    let paste = |a: &mut Mindfrei| {
        clipboard_ui::set_html(Some("<p class=MsoNormal><b><span style='color:red'>Wichtig</span></b></p>"));
        a.s.sel = root;
        a.paste_text(Some("Wichtig".into()));
        a.s.map.nodes[last_child(a)].clone()
    };
    let n = paste(&mut a);
    assert!(n.bold && n.text_color.as_deref() == Some("#ff0000") && n.text == "Wichtig");
    a.paste_again("plain");
    let n = a.s.map.nodes[last_child(&a)].clone();
    assert!(!n.bold && n.text_color.is_none() && n.text == "Wichtig");
    a.beh.paste_format = false;
    assert!(!paste(&mut a).bold);
    clipboard_ui::set_html(None);
}

/// Eine Tabelle aus Word kommt mit dem Format ihrer Zellen, auch wenn eine Zelle mehrere Absätze hat.
#[test]
fn tables_from_other_programs_keep_their_look() {
    use mindfrei_core::table::Table;
    let mut a = app(Map::new("Mitte"));
    let root = a.s.map.root;
    let paste = |a: &mut Mindfrei| {
        clipboard_ui::set_html(Some("<table><tr><td style='background:#ffc000'><p>a</p><p>b</p></td><td><p align=right>c</p></td></tr></table>"));
        a.s.sel = root;
        a.paste_text(Some("a\r\nb\tc".into()));
        Table::of(&a.s.map.nodes[last_child(a)]).expect("Tabelle")
    };
    let t = paste(&mut a);
    assert_eq!((t.cells[0].clone(), t.fmt.fill(0, 0)), (vec!["a\nb".into(), "c".into()], Some("#ffc000")));
    a.paste_again("outline");
    a.paste_again("table");
    assert_eq!(Table::of(&a.s.map.nodes[last_child(&a)]).unwrap(), t);
    a.beh.paste_format = false;
    let plain = paste(&mut a);
    assert!(plain.cells == t.cells && plain.fmt.is_empty());
    clipboard_ui::set_html(None);
}
