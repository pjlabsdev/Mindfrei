use super::*;
use crate::app::headless::app;

pub(super) fn frame(a: &mut Mindfrei, mut events: Vec<egui::Event>) -> Vec<(Rect, String)> {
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

pub(super) fn click(a: &mut Mindfrei, at: Pos2) {
    frame(a, vec![egui::Event::PointerMoved(at)]);
    for pressed in [true, false] {
        frame(a, vec![egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() }]);
    }
    frame(a, vec![]);
}

pub(super) fn sample() -> (Mindfrei, NodeId, NodeId) {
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
    assert!(!app.results_open());
    app.search = "budget".into();
    app.run_search();
    assert_eq!((app.hits.clone(), app.review.found.len()), (vec![a, b], 3));
    frame(&mut app, vec![]);
    let all = frame(&mut app, vec![]);
    assert!(all.iter().any(|t| t.1 == "Ergebnisse"));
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
    assert!(!app.results_open());
    app.run("find");
    assert!(app.results_open());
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
    assert!(app.review.comments);
    frame(&mut app, vec![]);
    assert!(frame(&mut app, vec![]).iter().any(|t| t.1 == "drei"));
    app.run("comment.delete");
    assert_eq!(app.s.map.all_threads().len(), 2);
    app.run("comment.deleteAll");
    assert!(app.s.map.all_threads().is_empty());
    app.run("edit.undo");
    assert_eq!(app.s.map.all_threads().len(), 2);
}

/// Suche links und Kommentare rechts stehen nebeneinander.
#[test]
fn comments_and_results_are_open_together() {
    let (mut app, ..) = sample();
    app.search = "budget".into();
    app.run_search();
    app.run("view.comments");
    frame(&mut app, vec![]);
    let all = frame(&mut app, vec![]);
    let x = |t: &str| all.iter().find(|s| s.1 == t).unwrap_or_else(|| panic!("{t} fehlt")).0.left();
    assert!(x("Ergebnisse") < 300.0 && x("Die Map hat keine Kommentare.") > 700.0);
    app.run("view.comments");
    assert!(!app.review.comments);
}

/// Strg+F bietet das zuletzt Gesuchte ausgewählt an: Lostippen ersetzt es, Ersetzen fängt damit an.
#[test]
fn the_last_search_comes_back_selected() {
    let (mut app, ..) = sample();
    let write = |app: &mut Mindfrei, t: &str| {
        frame(app, vec![]);
        frame(app, vec![egui::Event::Text(t.into())]);
    };
    key(&mut app, Key::F, Modifiers::COMMAND);
    write(&mut app, "budget");
    key(&mut app, Key::F, Modifiers::COMMAND);
    write(&mut app, "plan");
    assert_eq!(app.search, "plan");
    // Esc verlässt erst das Feld und beendet dann die Suche
    for _ in 0..4 {
        key(&mut app, Key::Escape, Modifiers::NONE);
        frame(&mut app, vec![]);
    }
    assert_eq!(app.search, "");
    app.run("find.replace");
    assert_eq!(app.replace.take().map(|r| r.0).as_deref(), Some("plan"));
    key(&mut app, Key::F, Modifiers::COMMAND);
    assert_eq!(app.search, "plan");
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

fn show(a: &mut Mindfrei, n: usize) -> Vec<(Rect, String)> {
    (0..n).map(|_| frame(a, vec![])).last().unwrap_or_default()
}

fn find(all: &[(Rect, String)], t: &str) -> Pos2 {
    all.iter().rev().find(|x| x.1.trim() == t).unwrap_or_else(|| panic!("„{t}“ fehlt: {:?}", all.iter().map(|x| &x.1).collect::<Vec<_>>())).0.center()
}

fn write(a: &mut Mindfrei, t: &str) {
    show(a, 25);
    frame(a, vec![egui::Event::Text(t.into())]);
    show(a, 2);
}

fn send(a: &mut Mindfrei) {
    key(a, Key::Enter, Modifiers::COMMAND);
    show(a, 2);
}

fn texts(a: &Mindfrei, id: NodeId) -> Vec<Vec<String>> {
    a.s.map.threads(id).into_iter().map(|t| t.entries.into_iter().map(|c| c.text).collect()).collect()
}

/// Schreiben, antworten, ändern, auflösen: alles im Kommentarbereich.
#[test]
fn a_thread_is_written_answered_changed_and_resolved() {
    let (mut app, a, _) = sample();
    app.author = "Kim Berger".into();
    app.s.sel = a;
    app.run("node.commentEdit");
    write(&mut app, "Preis prüfen");
    send(&mut app);
    assert_eq!(texts(&app, a), [["Preis prüfen"]]);
    let c = app.s.map.nodes[a].comments().remove(0);
    assert!(c.author == "Kim Berger" && c.date.len() == 16, "{c:?}");
    assert_eq!(app.new_comment_text(a), "");
    // Antwort: Feld der Karte anklicken
    let all = show(&mut app, 3);
    click(&mut app, find(&all, "Antworten"));
    write(&mut app, "erledigt");
    send(&mut app);
    assert_eq!(texts(&app, a), [["Preis prüfen", "erledigt"]]);
    // die zuletzt geschriebene Antwort ist gewählt
    app.run("comment.edit");
    write(&mut app, "!");
    send(&mut app);
    assert_eq!(texts(&app, a), [["Preis prüfen", "erledigt!"]]);
    app.run("comment.resolve");
    assert!(app.s.map.threads(a)[0].resolved());
    assert!(!app.command_enabled("comment.reply") && !app.command_enabled("comment.edit") && app.command_enabled("comment.deleteResolved"));
    let all = show(&mut app, 3);
    find(&all, "Aufgelöst");
    click(&mut app, find(&all, "Preis prüfen"));
    let all = show(&mut app, 3);
    click(&mut app, find(&all, "Erneut öffnen"));
    assert!(!app.s.map.threads(a)[0].resolved());
}

/// Ein Klick auf die Sprechblase zeigt die Kommentare neben dem Punkt, dort lässt sich antworten.
#[test]
fn the_mark_opens_the_comments_beside_the_topic() {
    let (mut app, a, _) = sample();
    app.exec("node.comment", json!({"id": a, "text": "eins"}));
    show(&mut app, 3);
    let area = app.canvas_rect.unwrap();
    let mark = (0..area.width() as i32 * area.height() as i32 / 9)
        .map(|i| area.min + vec2((i % (area.width() as i32 / 3)) as f32 * 3.0, (i / (area.width() as i32 / 3)) as f32 * 3.0))
        .find(|&p| draw::icon_hit(p).is_some_and(|(_, n)| n == draw::COMMENT_MARK))
        .expect("Sprechblase");
    click(&mut app, mark);
    assert_eq!((app.review.balloon, app.s.sel, app.review.comments), (Some(a), a, false));
    let all = show(&mut app, 3);
    click(&mut app, find(&all, "Antworten"));
    write(&mut app, "zwei");
    send(&mut app);
    assert_eq!(texts(&app, a), [["eins", "zwei"]]);
    assert!(app.review.balloon == Some(a) && !app.review.comments);
    click(&mut app, mark);
    assert_eq!(app.review.balloon, None, "zweiter Klick schließt");
    // bei offenem Bereich steht er dort
    app.run("view.comments");
    show(&mut app, 3);
    app.comment_mark(a);
    assert_eq!((app.review.balloon, app.review.comment), (None, Some((a, 0))));
}

/// Angefangenes bleibt beim Punkt, folgt seinem Kommentar und geht beim Schließen nicht verloren.
#[test]
fn drafts_wait_and_are_not_lost() {
    let (mut app, a, b) = sample();
    for t in ["eins", "zwei"] {
        app.exec("node.comment", json!({"id": a, "text": t, "author": t}));
    }
    app.s.sel = b;
    app.run("node.commentEdit");
    write(&mut app, "angefangen");
    app.open_thread(a, 1);
    app.run("comment.reply");
    write(&mut app, "Antwort");
    // der Thread davor verschwindet: die Antwort gehört weiter zu „zwei“
    app.exec("node.commentRemove", json!({"id": a, "index": 0}));
    show(&mut app, 2);
    assert_eq!(app.new_comment_text(b), "angefangen");
    assert!(texts(&app, b).is_empty(), "noch nicht abgeschickt");
    // Speichern lässt Entwürfe stehen, Schließen schickt sie ab
    assert!(app.commit_document_edits() && texts(&app, b).is_empty());
    app.s.dirty = false;
    app.request(Pending::Close);
    assert_eq!((texts(&app, a), texts(&app, b)), (vec![vec!["zwei".to_string(), "Antwort".into()]], vec![vec!["angefangen".to_string()]]));
    assert!(app.confirm, "die Kommentare sind noch zu speichern");
}

/// Verschwindet der Kommentar, wird aus der angefangenen Antwort ein neuer Kommentar.
#[test]
fn an_answer_without_its_comment_becomes_a_new_one() {
    let (mut app, a, _) = sample();
    app.exec("node.comment", json!({"id": a, "text": "eins"}));
    app.s.sel = a;
    app.run("comment.reply");
    write(&mut app, "Antwort");
    app.run("edit.undo");
    show(&mut app, 2);
    assert_eq!(app.new_comment_text(a), "Antwort");
}

#[test]
fn the_filter_hides_and_steps_over_threads() {
    let (mut app, a, b) = sample();
    for (id, t) in [(a, "eins"), (a, "zwei"), (b, "drei")] {
        app.exec("node.comment", json!({"id": id, "text": t}));
    }
    app.exec("node.commentResolve", json!({"id": a, "index": 1}));
    app.review.filter = Filter::Open;
    app.s.sel = app.s.map.root;
    let mut seen = Vec::new();
    for _ in 0..3 {
        app.run("comment.next");
        seen.push(app.review.comment.unwrap());
    }
    assert_eq!(seen, [(a, 0), (b, 0), (a, 0)]);
    let all = show(&mut app, 3);
    assert!(all.iter().any(|t| t.1 == "drei") && !all.iter().any(|t| t.1 == "zwei"));
    app.run("comment.deleteResolved");
    assert_eq!((texts(&app, a), texts(&app, b)), (vec![vec!["eins".to_string()]], vec![vec!["drei".to_string()]]));
}
