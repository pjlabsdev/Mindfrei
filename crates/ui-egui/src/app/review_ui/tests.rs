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

/// Der getippte Text ist als Entwurf zu erkennen; abgeschickt trägt er Datum und Uhrzeit, und
/// Auflösen und Löschen stehen ohne Umweg an der Karte.
#[test]
fn a_draft_is_marked_and_a_comment_shows_date_and_tools() {
    let (mut app, a, _) = sample();
    app.s.sel = a;
    app.run("node.commentEdit");
    frame(&mut app, vec![]);
    frame(&mut app, vec![egui::Event::Text("Preis klären".into())]);
    let all = frame(&mut app, vec![]);
    assert!(all.iter().any(|t| t.1.starts_with("Entwurf · ")));
    let send = all.iter().find(|t| t.1 == "Kommentieren").expect("Schaltfläche").0;
    click(&mut app, send.center());
    let c = app.s.map.nodes[a].comments().remove(0);
    assert_eq!((c.text.as_str(), c.date.len()), ("Preis klären", 16));
    let date = crate::i18n::date(&c.date);
    // auch wenn weder die Karte gewählt noch der Zeiger darüber ist
    app.s.sel = app.s.map.root;
    app.review.comment = None;
    frame(&mut app, vec![egui::Event::PointerMoved(pos2(5.0, 400.0))]);
    let all = frame(&mut app, vec![]);
    assert!(!all.iter().any(|t| t.1.starts_with("Entwurf")));
    let line = all.iter().find(|t| t.1 == date).expect("Datum und Uhrzeit").0;
    // Schaltflächen in der Zeile mit dem Namen, von rechts: „…“, Papierkorb, Haken
    let mut row: Vec<Rect> = app.ctx.clone().unwrap().viewport(|v| {
        let all = v.prev_pass.widgets.layers().flat_map(|(_, w)| w).map(|w| w.rect);
        all.filter(|r| r.width() < 40.0 && r.height() < 40.0 && r.left() > line.left() && (line.top() - 24.0..line.top()).contains(&r.center().y)).collect()
    });
    row.sort_by(|a, b| b.left().total_cmp(&a.left()));
    row.dedup();
    let done = row.get(2).expect("Haken").center();
    click(&mut app, done);
    assert!(app.s.map.threads(a)[0].resolved());
    assert!(frame(&mut app, vec![]).iter().any(|t| t.1 == date), "auch aufgelöst mit Datum");
}

/// Kommentartext lässt sich markieren und kopieren; sonst kopiert ⌘C weiter den Punkt.
#[test]
fn marked_comment_text_is_copied() {
    let (mut app, a, b) = sample();
    app.exec("node.comment", json!({"id": a, "text": "Preis bitte klären"}));
    app.run("view.comments");
    frame(&mut app, vec![]);
    let at = |app: &mut Mindfrei| frame(app, vec![]).iter().find(|t| t.1 == "Preis bitte klären").expect("Text").0;
    let copied = |app: &mut Mindfrei| {
        let ctx = app.ctx.clone().unwrap();
        let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1360.0, 850.0))), time: Some(ctx.input(|i| i.time) + 0.3), events: vec![egui::Event::Copy], ..Default::default() };
        let mut out = ctx.run_ui(raw, |ui| app.frame_ui(ui));
        out.textures_delta.clear();
        out.platform_output.commands.into_iter().find_map(|c| if let egui::OutputCommand::CopyText(t) = c { Some(t) } else { None }).unwrap_or_default()
    };
    // ein Klick wählt die Karte, markiert ist damit nichts
    app.s.sel = b;
    let r = at(&mut app);
    click(&mut app, r.center());
    assert_eq!(app.review.comment, Some((a, 0)));
    assert!(copied(&mut app).starts_with("Budget planen"));
    // von links nach rechts gezogen
    let r = at(&mut app);
    let press = |pos, pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
    let (from, to) = (r.left_center() + vec2(1.0, 0.0), r.right_center() - vec2(0.5, 0.0));
    for e in [egui::Event::PointerMoved(from), press(from, true), egui::Event::PointerMoved(r.center()), egui::Event::PointerMoved(to), press(to, false)] {
        frame(&mut app, vec![e]);
    }
    assert_eq!(copied(&mut app), "Preis bitte klären");
    // woanders hingeklickt: wieder der Punkt
    click(&mut app, pos2(40.0, 700.0));
    app.s.sel = b;
    app.deselected = None;
    assert!(copied(&mut app).starts_with("Angebote zum Budget"));
}

#[test]
fn a_command_keeps_the_place_in_the_search() {
    let mut m = Map::new("Mitte");
    let ids: Vec<NodeId> = (1..=4).map(|i| m.add_child(m.root, &format!("Rohr {i}"))).collect();
    let mut app = app(m);
    app.search = "rohr".into();
    app.run_search();
    app.next_hit();
    app.next_hit();
    assert_eq!(app.s.sel, ids[1]);
    app.exec("format.bold", json!({"id": ids[1]}));
    app.next_hit();
    assert_eq!(app.s.sel, ids[2]);
    // der gezeigte Treffer ist keiner mehr: weiter mit dem danach
    app.exec("node.edit", json!({"id": ids[2], "newText": "Ventil"}));
    app.next_hit();
    assert_eq!(app.s.sel, ids[3]);
    app.search = "roh".into();
    app.run_search();
    app.next_hit();
    assert_eq!(app.s.sel, ids[0]);
}

/// Wie in Word zählt markierter Text für sich, auch wenn der Knopf im Menüband das Schreiben beendet.
#[test]
fn marked_text_and_cells_are_counted_on_their_own() {
    let numbers = |app: &mut Mindfrei| {
        frame(app, vec![]);
        let all: Vec<String> = frame(app, vec![]).into_iter().map(|t| t.1).collect();
        let at = |name: &str| all.iter().position(|t| t == name).and_then(|i| all.get(i + 1)).cloned();
        app.review.count = false;
        frame(app, vec![]);
        (all.iter().find(|t| t.starts_with("Statistik")).cloned().unwrap_or_default(), at("Punkte"), at("Wörter"))
    };
    let some = |s: &str| Some(s.to_string());
    let shift_cmd = Modifiers { ctrl: !cfg!(target_os = "macos"), mac_cmd: cfg!(target_os = "macos"), ..Modifiers::COMMAND | Modifiers::SHIFT };
    let (mut app, a, _) = sample();
    app.s.sel = a;
    for click_it in [false, true] {
        app.start_edit(a, false, None);
        app.edit_sel = Some(7..13);
        for _ in 0..3 {
            frame(&mut app, vec![]);
        }
        if click_it {
            app.ribbon_tab = 4;
            let all = frame(&mut app, vec![]);
            let at = all.iter().find(|t| t.1 == "Wörter zählen").expect("Knopf").0.center();
            click(&mut app, at);
        } else {
            key(&mut app, Key::G, shift_cmd);
        }
        assert_eq!(numbers(&mut app), ("Statistik (Markierter Text):".into(), None, some("1")), "Klick: {click_it}");
    }
    // nach dem Fenster geht das Schreiben weiter, die Markierung steht noch
    assert!(app.edit.is_some());
    app.commit_edit();
    frame(&mut app, vec![]);
    // ohne Markierung die ganze Map
    app.run("words.count");
    assert_eq!(numbers(&mut app), ("Statistik (Ganze Map):".into(), some("3"), some("6")));
    // markierte Zellen
    app.s.map.nodes[a].table = Some(vec![vec!["eins zwei".into(), "drei".into()], vec!["vier".into(), "fünf".into()]]);
    app.select_cells(a, (0, 0), (0, 1));
    frame(&mut app, vec![]);
    app.run("words.count");
    assert_eq!(numbers(&mut app), ("Statistik (Markierte Zellen):".into(), None, some("3")));
}

/// „Alle Kommentare am Punkt löschen“ geht auch, wenn nur ein anderer der ausgewählten Punkte einen hat.
#[test]
fn comments_of_any_selected_topic_can_be_deleted() {
    let (mut app, a, b) = sample();
    app.exec("node.comment", json!({"id": a, "text": "Hallo"}));
    assert!(app.s.map.nodes[a].has_comments());
    app.s.sel = b;
    assert!(!app.gate("comment.deleteTopic").open());
    app.multi = [a, b].into_iter().collect();
    assert!(app.gate("comment.deleteTopic").open());
    app.run("comment.deleteTopic");
    assert!(!app.s.map.nodes[a].has_comments());
}

/// Klick auf einen Kommentar, dann Entf: Das Thema mit seinen Unterpunkten bleibt stehen.
#[test]
fn delete_after_a_click_on_a_comment_keeps_the_topic() {
    let (mut app, a, _) = sample();
    app.s.execute("node.comment", json!({"id": a, "text": "Preis prüfen"})).unwrap();
    app.review.comments = true;
    let count = app.s.map.count();
    for back in [Key::Delete, Key::Backspace] {
        let all = show(&mut app, 25);
        click(&mut app, find(&all, "Preis prüfen"));
        assert_eq!(app.s.sel, a);
        key(&mut app, back, Modifiers::NONE);
        assert!(app.s.map.count() == count && app.notice.is_some());
    }
    // zurück auf der Arbeitsfläche gilt Entf wieder dem Thema
    let c = app.canvas_rect.unwrap().left_bottom() + vec2(40.0, -40.0);
    click(&mut app, c);
    app.pick_topic(a);
    key(&mut app, Key::Delete, Modifiers::NONE);
    assert_eq!(app.s.map.count(), count - 2);
}
