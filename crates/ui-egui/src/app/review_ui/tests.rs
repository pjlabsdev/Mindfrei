use super::*;
use crate::app::headless::app;

fn frame(a: &mut Mindfrei, mut events: Vec<egui::Event>) -> Vec<(Rect, String)> {
    let ctx = a.ctx.clone().unwrap();
    let t = ctx.input(|i| i.time) + 0.3;
    let modifiers = events.iter().find_map(|e| if let egui::Event::Key { modifiers, .. } = e { Some(*modifiers) } else { None }).unwrap_or_default();
    events.insert(0, egui::Event::ModifiersChanged(modifiers));
    let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1360.0, 850.0))), time: Some(t), events, ..Default::default() };
    let mut out = ctx.run_ui(raw, |ui| a.frame_ui(ui));
    out.textures_delta.clear();
    fn texts(s: &egui::Shape, out: &mut Vec<(Rect, String)>) {
        match s {
            egui::Shape::Vec(v) => v.iter().for_each(|s| texts(s, out)),
            egui::Shape::Text(t) => out.push((Rect::from_min_size(t.pos, t.galley.size()), t.galley.job.text.clone())),
            _ => {}
        }
    }
    let mut v = Vec::new();
    out.shapes.iter().for_each(|s| texts(&s.shape, &mut v));
    v
}

fn key(a: &mut Mindfrei, key: Key, modifiers: Modifiers) {
    frame(a, vec![egui::Event::Key { key, physical_key: Some(key), pressed: true, repeat: false, modifiers }]);
    frame(a, vec![]);
}

fn click(a: &mut Mindfrei, at: Pos2) {
    frame(a, vec![egui::Event::PointerMoved(at)]);
    for pressed in [true, false] {
        frame(a, vec![egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() }]);
    }
    frame(a, vec![]);
}

fn sample() -> (Mindfrei, NodeId, NodeId) {
    let mut m = Map::new("Projekt");
    let a = m.add_child(m.root, "Budget planen");
    let b = m.add_child(a, "Angebote zum Budget");
    m.nodes[b].note = "Das Budget steht".into();
    let mut app = app(m);
    app.auto_update = false;
    app.mini_toolbar = false;
    frame(&mut app, vec![]);
    (app, a, b)
}

#[test]
fn results_are_listed_and_a_click_goes_there() {
    let (mut app, a, b) = sample();
    assert_eq!(app.review_pane(), None);
    app.search = "budget".into();
    app.run_search();
    assert_eq!((app.hits.clone(), app.review.found.len()), (vec![a, b], 3));
    frame(&mut app, vec![]);
    let all = frame(&mut app, vec![]);
    assert!(all.iter().any(|t| t.1 == "Suchergebnisse"));
    let note = all.iter().find(|t| t.1.contains("Notiz · Angebote zum Budget")).expect("Fundstelle in der Notiz").0;
    // eingeklappt: der Klick klappt auf und wählt den Punkt aus
    app.s.map.nodes[a].folded = true;
    click(&mut app, note.center());
    assert_eq!(app.s.sel, b);
    assert!(!app.s.map.nodes[a].folded);
    // vor und zurück, am Ende wieder von vorn
    app.next_hit();
    assert_eq!(app.s.sel, a);
    app.prev_hit();
    assert_eq!(app.s.sel, b);
    app.run("find.prev");
    assert_eq!(app.s.sel, a);
    app.review.results_closed = true;
    assert_eq!(app.review_pane(), None);
    app.run("find");
    assert_eq!(app.review_pane(), Some(Pane::Results));
}

#[test]
fn comments_step_in_reading_order_and_delete() {
    let (mut app, a, b) = sample();
    for (id, t) in [(a, "eins"), (a, "zwei"), (b, "drei")] {
        app.exec("node.comment", json!({"id": id, "text": t}));
    }
    app.s.sel = app.s.map.root;
    let mut seen = Vec::new();
    for _ in 0..4 {
        app.run("comment.next");
        seen.push(app.review.comment.unwrap());
    }
    assert_eq!(seen, [(a, 0), (a, 1), (b, 0), (a, 0)]);
    app.run("comment.prev");
    assert_eq!(app.review.comment, Some((b, 0)));
    assert_eq!(app.review_pane(), Some(Pane::Comments));
    frame(&mut app, vec![]);
    assert!(frame(&mut app, vec![]).iter().any(|t| t.1.contains("drei\nAngebote")));
    app.run("comment.delete");
    assert_eq!(app.s.map.all_comments().len(), 2);
    app.run("comment.deleteAll");
    assert!(app.s.map.all_comments().is_empty());
    app.run("edit.undo");
    assert_eq!(app.s.map.all_comments().len(), 2);
}

#[test]
fn comments_button_makes_room_for_the_list() {
    let (mut app, ..) = sample();
    app.search = "budget".into();
    app.run_search();
    app.run("view.comments");
    assert_eq!(app.review_pane(), Some(Pane::Comments));
    app.run("view.comments");
    assert_eq!(app.review_pane(), None);
}

#[test]
fn shortcuts_follow_word() {
    let (mut app, a, b) = sample();
    let (cmd, shift) = (Modifiers::COMMAND, Modifiers::COMMAND | Modifiers::SHIFT);
    app.s.sel = b;
    for (m, k) in [(cmd, Key::D), (shift, Key::F)] {
        key(&mut app, k, m);
        assert!(app.details.take().is_some(), "{k:?} öffnet Schriftart");
        frame(&mut app, vec![]);
        // auch aus einem Feld heraus, und ohne die Suche zu öffnen
        app.focus_search = true;
        frame(&mut app, vec![]);
        frame(&mut app, vec![]);
        assert!(app.ctx.as_ref().unwrap().memory(|m| m.focused().is_some()));
        key(&mut app, k, m);
        assert!(app.details.take().is_some(), "{k:?} öffnet Schriftart aus dem Suchfeld");
        app.ctx.as_ref().unwrap().memory_mut(|m| m.stop_text_input());
        frame(&mut app, vec![]);
    }
    let n = app.s.map.count();
    key(&mut app, Key::D, shift);
    assert_eq!(app.s.map.count(), n + 1);
    app.s.sel = a;
    key(&mut app, Key::F, cmd | Modifiers::ALT);
    assert_eq!(app.view_root, Some(a));
    key(&mut app, Key::Enter, cmd | Modifiers::ALT);
    assert!(app.tools.open(), "Mehrere Themen");
}

#[test]
fn page_numbers_move_and_keep_own_text() {
    let (mut app, ..) = sample();
    app.exec("style.paper", json!({"header": ["Plan", "", "Seite {seite} von {seiten}"]}));
    let p = app.page_number_params(Some((true, 1)), false);
    app.exec("style.paper", p);
    let ps = app.page_setup();
    assert_eq!((ps.header, ps.footer), (["Plan".into(), String::new(), String::new()], [String::new(), "{seite}".into(), String::new()]));
    app.run("paper.pageNumberNone");
    assert!(!app.page_setup().has_footer() && app.page_setup().has_header());
}

#[test]
fn count_window_and_password_open() {
    let (mut app, ..) = sample();
    app.run("words.count");
    frame(&mut app, vec![]);
    let all = frame(&mut app, vec![]);
    assert!(all.iter().any(|t| t.1 == "6"), "Wörter: Projekt, Budget planen, Angebote zum Budget");
    app.review.count = false;
    app.run("file.protect");
    assert!(app.password_dlg.is_some());
}
