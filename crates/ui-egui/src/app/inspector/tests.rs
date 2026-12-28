use super::*;
use crate::app::headless::app;

const SCREEN: Vec2 = vec2(1360.0, 1000.0);

pub(super) fn frame(app: &mut Mindfrei, events: Vec<egui::Event>) -> Vec<egui::epaint::ClippedShape> {
    let ctx = app.ctx.clone().unwrap();
    let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, SCREEN)), events, ..Default::default() };
    let mut out = ctx.run_ui(input, |ui| app.frame_ui(ui));
    out.textures_delta.clear();
    out.shapes
}

/// Mitte des Textes `t` in der Seitenleiste.
pub(super) fn at(app: &mut Mindfrei, t: &str) -> Option<Pos2> {
    fn find(s: &egui::Shape, t: &str) -> Option<Pos2> {
        match s {
            egui::Shape::Text(x) if x.galley.text() == t && x.pos.x > 1000.0 => Some(x.pos + x.galley.size() / 2.0),
            egui::Shape::Vec(v) => v.iter().find_map(|s| find(s, t)),
            _ => None,
        }
    }
    frame(app, vec![]).iter().find_map(|c| find(&c.shape, t))
}

fn button(pos: Pos2, pressed: bool) -> egui::Event {
    egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE }
}

pub(super) fn click(app: &mut Mindfrei, pos: Pos2) {
    for ev in [vec![egui::Event::PointerMoved(pos)], vec![button(pos, true)], vec![button(pos, false)], vec![]] {
        frame(app, ev);
    }
}

pub(super) fn start() -> Mindfrei {
    let mut m = Map::new("Mitte");
    let a = m.add_child(m.root, "A");
    m.add_child(m.root, "B");
    let mut app = app(m);
    app.show_panel = true;
    app.pane_page = Page::Content;
    app.s.sel = a;
    frame(&mut app, vec![]);
    app
}

#[test]
fn sections_fold_for_every_topic_and_open_for_commands() {
    let mut app = start();
    assert!(at(&mut app, "Fortschritt").is_some());
    let head = at(&mut app, "Aufgabe").unwrap();
    click(&mut app, head);
    assert!(at(&mut app, "Fortschritt").is_none(), "zugeklappt");
    app.s.sel = app.s.map.root;
    assert!(at(&mut app, "Fortschritt").is_none(), "gilt auch für den nächsten Punkt");
    app.focus_task = true;
    frame(&mut app, vec![]);
    assert!(!app.focus_task && at(&mut app, "Fortschritt").is_some(), "Befehl „Aufgabe“ klappt auf");
}

/// Mit der Systemschrift war das Zahlenfeld bei „100 %“ breiter als sein Platz: die Leiste wuchs mit jedem Bild.
#[test]
fn pane_keeps_its_width_at_every_progress() {
    let mut app = start();
    let id = app.s.sel;
    // so viel Platz wie mit der breiteren Schrift des Mac
    app.ctx.as_ref().unwrap().all_styles_mut(|s| s.spacing.button_padding.x += 6.0);
    frame(&mut app, vec![]);
    let left = at(&mut app, "Fortschritt").unwrap().x;
    for p in [0, 5, 50, 95, 100] {
        app.exec("node.task", json!({"id": id, "progress": p}));
        for _ in 0..10 {
            frame(&mut app, vec![]);
        }
        assert_eq!(at(&mut app, "Fortschritt").map(|p| p.x), Some(left), "Breite bei {p} %");
    }
    // auch beim Eintippen einer langen Zahl
    let field = at(&mut app, "100").expect("Zahlenfeld");
    click(&mut app, field);
    frame(&mut app, vec![egui::Event::Text("100000000000".into())]);
    for _ in 0..10 {
        frame(&mut app, vec![]);
    }
    assert_eq!(at(&mut app, "Fortschritt").map(|p| p.x), Some(left), "Breite beim Eintippen");
}

#[test]
fn empty_comments_stay_folded_until_there_is_one() {
    let mut app = start();
    let id = app.s.sel;
    assert!(at(&mut app, "Kommentare").is_some() && at(&mut app, "Neuer Kommentar").is_none());
    app.exec("node.comment", json!({"id": id, "text": "Hallo", "author": "Ben", "date": "2026-01-05 09:12"}));
    // Platz schaffen: der Bereich rollt sonst
    let p = at(&mut app, "Text und Notiz").unwrap();
    click(&mut app, p);
    assert!(at(&mut app, "Ben (05.01.2026 09:12): Hallo").is_some() && at(&mut app, "Neuer Kommentar").is_some());
}

#[test]
fn font_size_is_picked_from_the_list() {
    let mut app = start();
    app.pane_page = Page::Font;
    let id = app.s.sel;
    let p = at(&mut app, "16").expect("Schriftgröße");
    let steps = app.s.undo.len();
    click(&mut app, p + vec2(30.0, 0.0));
    let entry = at(&mut app, "28").expect("Liste der Größen offen");
    click(&mut app, entry);
    assert_eq!(16.0 * app.s.map.nodes[id].font_scale.unwrap_or(1.0), 28.0);
    assert_eq!(app.s.undo.len(), steps + 1);
    assert!(at(&mut app, "72").is_none(), "Liste ist wieder zu");
}

#[test]
fn dragging_a_number_does_not_change_it() {
    let mut app = start();
    let (from, to) = (app.s.map.root, app.s.sel);
    app.exec("arrow.add", json!({"from": from, "to": to}));
    app.sel_arrow = Some(0);
    let width = |app: &Mindfrei| mindfrei_core::look::ArrowLook::of(&app.s.map.arrows[0]).width;
    let before = width(&app);
    let shown = crate::i18n::number(before.into(), 1);
    let p = at(&mut app, &shown).expect("Stärke der Beziehung");
    let steps = app.s.undo.len();
    frame(&mut app, vec![egui::Event::PointerMoved(p)]);
    frame(&mut app, vec![button(p, true)]);
    for i in 1..=5 {
        frame(&mut app, vec![egui::Event::PointerMoved(p + vec2(10.0 * i as f32, 0.0))]);
    }
    frame(&mut app, vec![button(p + vec2(50.0, 0.0), false)]);
    frame(&mut app, vec![]);
    assert_eq!((width(&app), app.s.undo.len()), (before, steps));
    // die Zahl ist jetzt ausgewählt: Tippen ersetzt sie, in einem Schritt
    frame(&mut app, vec![egui::Event::Text("5".into())]);
    frame(&mut app, vec![]);
    assert_eq!((width(&app), app.s.undo.len()), (5.0, steps + 1));
}

#[test]
fn close_button_hides_the_panel() {
    let mut app = start();
    let title = at(&mut app, "Eigenschaften").unwrap();
    click(&mut app, pos2(SCREEN.x - 34.0, title.y));
    assert!(!app.show_panel);
}

/// Vom Punkt ohne Datum zum Meilenstein: umschalten, das Datum ist gleich dran, ein Feld für Start und Ende.
#[test]
fn milestone_is_switched_and_dated_in_the_pane() {
    let mut app = start();
    let id = app.s.sel;
    let dates = |app: &Mindfrei| {
        let n = &app.s.map.nodes[id];
        (n.attr(crate::model::TASK_START).map(String::from), n.attr(crate::model::TASK_END).map(String::from))
    };
    assert!(at(&mut app, "Start").is_some() && at(&mut app, "Datum").is_none());
    let to = at(&mut app, "Meilenstein").unwrap();
    click(&mut app, to);
    assert!(crate::more::is_milestone(&app.s.map.nodes[id]));
    assert!(at(&mut app, "Start").is_none() && at(&mut app, "Datum").is_some());
    frame(&mut app, vec![egui::Event::Text("30.12.2027".into())]);
    frame(&mut app, vec![]);
    let day = Some("2027-12-30".to_string());
    assert_eq!(dates(&app), (day.clone(), day.clone()));
    assert_eq!(draw::task_line(&app.s.map, id).as_deref(), Some("◆ 30.12."));
    // ohne Jahr: nahe am bisherigen Tag, beim Verlassen übernommen
    app.focus_task = true;
    frame(&mut app, vec![]);
    let all = egui::Event::Key { key: egui::Key::A, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::COMMAND };
    frame(&mut app, vec![all, egui::Event::Text("3.1".into())]);
    assert_eq!(dates(&app).0, day, "noch nicht fertig getippt");
    app.flush_date();
    let day = Some("2028-01-03".to_string());
    assert_eq!(dates(&app), (day.clone(), day.clone()));
    // zurück zur Aufgabe: Balken von einem Tag, Datum bleibt
    let line = at(&mut app, "Datum").unwrap();
    // „Aufgabe“ steht auch über dem Abschnitt; gemeint ist der Knopf in der Zeile über dem Datum
    let kind = at(&mut app, "Art").unwrap();
    assert!(kind.y < line.y);
    let to = pos2(at(&mut app, "Meilenstein").unwrap().x - 80.0, kind.y);
    click(&mut app, to);
    assert!(!crate::more::is_milestone(&app.s.map.nodes[id]));
    assert_eq!(dates(&app), (day.clone(), day));
    assert!(at(&mut app, "Ende").is_some());
}

/// Regler mit der Maus bis 100 % ziehen: die Leiste bleibt in jedem Bild gleich breit, auch auf Bildschirmen mit doppelter Auflösung.
#[test]
fn pane_keeps_its_width_while_dragging_progress() {
    for (pixels, padding) in [(1.0, 0.0), (1.25, 3.0), (2.0, 6.0)] {
        let mut app = start();
        let ctx = app.ctx.clone().unwrap();
        ctx.set_pixels_per_point(pixels);
        ctx.all_styles_mut(|s| s.spacing.button_padding.x += padding);
        frame(&mut app, vec![]);
        frame(&mut app, vec![]);
        let label = at(&mut app, "Fortschritt").unwrap();
        // Anfasser ganz links im Regler, die Felder beginnen hinter der Beschriftung
        let from = at(&mut app, "Festlegen …").map(|p| pos2(p.x - 30.0, label.y)).unwrap();
        frame(&mut app, vec![egui::Event::PointerMoved(from)]);
        frame(&mut app, vec![button(from, true)]);
        for i in 1..=60 {
            frame(&mut app, vec![egui::Event::PointerMoved(from + vec2(4.0 * i as f32, 0.0))]);
            assert_eq!(at(&mut app, "Fortschritt").map(|p| p.x), Some(label.x), "Bild {i} bei {pixels}");
        }
        frame(&mut app, vec![button(from + vec2(240.0, 0.0), false)]);
        for _ in 0..30 {
            frame(&mut app, vec![]);
        }
        assert_eq!(app.s.map.nodes[app.s.sel].attr(crate::model::TASK_PROGRESS), Some("100"));
        assert_eq!(at(&mut app, "Fortschritt").map(|p| p.x), Some(label.x), "nach dem Loslassen bei {pixels}");
    }
}
