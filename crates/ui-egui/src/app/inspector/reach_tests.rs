//! Notiz, Link, Kommentar, Aufgabe und Tags: der Befehl führt aus jeder Lage ins sichtbare Feld, und Tippen landet dort.

use super::tests::{at, frame, start};
use super::*;

fn show(app: &mut Mindfrei, n: usize) {
    for _ in 0..n {
        frame(app, vec![]);
    }
}

fn check(name: &str, prepare: impl Fn(&mut Mindfrei)) -> Vec<String> {
    let mut bad = Vec::new();
    for cmd in ["node.note", "node.link", "node.commentEdit", "node.taskEdit", "node.tagsEdit"] {
        let typed = if cmd == "node.taskEdit" { "30.12.2027" } else { "xyz" };
        let mut app = start();
        prepare(&mut app);
        show(&mut app, 3);
        let id = app.s.sel;
        let text = app.s.map.nodes[id].text.clone();
        app.run(cmd);
        show(&mut app, if motion::on() { 40 } else { 25 });
        frame(&mut app, vec![egui::Event::Text(typed.into())]);
        show(&mut app, 3);
        app.flush_date();
        let ctx = app.ctx.clone().unwrap();
        let seen = ctx.memory(|m| m.focused()).and_then(|f| ctx.read_response(f)).map(|r| (r.rect, r.interact_rect));
        let n = &app.s.map.nodes[id];
        let got = match cmd {
            "node.note" => n.note.clone(),
            "node.link" => n.link.clone().unwrap_or_default(),
            "node.commentEdit" => app.new_comment_text(id),
            "node.tagsEdit" => n.tags().join(","),
            _ => n.attr(crate::model::TASK_START).map_or(String::new(), |d| if d == "2027-12-30" { typed.into() } else { d.into() }),
        };
        let visible = seen.is_some_and(|(r, i)| i.height() > r.height() - 2.0);
        if got != typed || !visible || n.text != text {
            bad.push(format!("{name} {cmd}: „{got}“, Feld {seen:?}, Punkt „{}“", n.text));
        }
    }
    bad
}

fn all_reached(name: &str, prepare: impl Fn(&mut Mindfrei)) {
    let bad = check(name, prepare);
    assert!(bad.is_empty(), "\n{}", bad.join("\n"));
}

#[test]
fn fields_are_reached_with_the_pane_open_or_closed() {
    all_reached("offen", |_| {});
    all_reached("Leiste zu", |a| a.show_panel = false);
}

#[test]
fn fields_are_reached_while_editing_a_topic() {
    all_reached("beim Tippen im Punkt", |a| a.start_edit(a.s.sel, false, None));
}

#[test]
fn fields_are_reached_from_title_block_and_full_screen() {
    all_reached("Schriftkopf-Werkzeuge", |a| a.tb_tools = true);
    all_reached("Vollbild", |a| a.zen = true);
}

#[test]
fn fields_are_reached_from_every_view() {
    for (name, v) in [("Gliederung", View::Outline), ("Gantt", View::Gantt), ("Brainstorming", View::Brainstorm), ("Kanban", View::Kanban)] {
        all_reached(name, |a| a.view = v);
    }
}

#[test]
fn fields_are_reached_when_folded_or_scrolled_away() {
    all_reached("zugeklappt", |a| {
        for t in ["Kommentare", "Tags", "Aufgabe", "Text und Notiz"] {
            if let Some(p) = at(a, t) {
                super::tests::click(a, p);
            }
        }
    });
    all_reached("nach unten gerollt", |a| {
        let over = egui::Event::PointerMoved(pos2(1200.0, 700.0));
        let wheel = egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: vec2(0.0, -3000.0), phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Wheel, modifiers: Modifiers::NONE };
        frame(a, vec![over, wheel]);
        show(a, 10);
    });
}

#[test]
fn fields_are_reached_with_animations() {
    motion::set(true);
    let bad = check("mit Animationen", |a| a.show_panel = false);
    motion::set(false);
    assert!(bad.is_empty(), "\n{}", bad.join("\n"));
}

/// Bereiche, die es im Vollbild nicht gibt, beenden es, statt unsichtbar zu bleiben.
#[test]
fn panes_and_file_pages_end_full_screen() {
    for cmd in ["find", "view.comments", "view.slides", "help.manual", "file.recent"] {
        let mut app = start();
        app.zen = true;
        show(&mut app, 2);
        app.run(cmd);
        show(&mut app, 2);
        assert!(!app.zen, "{cmd}");
    }
}

/// Mitte der Beschriftung `t` im Menüband oder (`menu`) im Kontextmenü (dort eingerückt).
fn label(app: &mut Mindfrei, t: &str, menu: bool) -> Option<Pos2> {
    fn find(s: &egui::Shape, t: &str, menu: bool) -> Option<Pos2> {
        match s {
            egui::Shape::Text(x) if x.galley.text().trim() == t => Some(x.visual_bounding_rect().center()).filter(|p| if menu { x.galley.text().starts_with("   ") } else { p.y < 200.0 }),
            egui::Shape::Vec(v) => v.iter().find_map(|s| find(s, t, menu)),
            _ => None,
        }
    }
    frame(app, vec![]).iter().rev().find_map(|c| find(&c.shape, t, menu))
}

/// Mit echten Klicks: Menüband und Kontextmenü.
#[test]
fn clicks_on_the_buttons_reach_the_fields() {
    let mut bad = Vec::new();
    let got = |app: &Mindfrei, id: usize| {
        let n = &app.s.map.nodes[id];
        [n.note.clone(), n.link.clone().unwrap_or_default(), app.new_comment_text(id)]
    };
    for (tab, name, field) in [(1, "Notiz", 0), (1, "Link", 1), (1, "Kommentar", 2), (4, "Neuer", 2)] {
        for (menu, moving) in [(false, false), (true, true)] {
            if menu && tab != 1 {
                continue;
            }
            motion::set(moving);
            let mut app = start();
            app.show_panel = !moving;
            app.ribbon_tab = tab;
            show(&mut app, 5);
            let id = app.s.sel;
            if menu {
                let p = {
                    let area = app.canvas_rect.unwrap();
                    let (x, y) = app.last_layout.as_ref().unwrap().get(id).unwrap().rect.center();
                    area.center() + app.pan + vec2(x, y) * app.zoom
                };
                let b = |pressed| egui::Event::PointerButton { pos: p, button: egui::PointerButton::Secondary, pressed, modifiers: Modifiers::NONE };
                for ev in [vec![egui::Event::PointerMoved(p)], vec![b(true)], vec![b(false)], vec![], vec![]] {
                    frame(&mut app, ev);
                }
            }
            if menu {
                let sub = label(&mut app, "Hinzufügen", true).expect("Untermenü");
                super::tests::click(&mut app, sub);
                show(&mut app, 20);
            }
            let Some(p) = label(&mut app, name, menu) else {
                bad.push(format!("{name} Menü {menu} Animation {moving}: Knopf fehlt"));
                continue;
            };
            super::tests::click(&mut app, p);
            show(&mut app, 30);
            frame(&mut app, vec![egui::Event::Text("xyz".into())]);
            show(&mut app, 3);
            if got(&app, id)[field] != "xyz" {
                bad.push(format!("{name} Menü {menu} Animation {moving} bei {p:?}: {:?} edit {}", got(&app, id), app.edit.is_some()));
            }
        }
    }
    motion::set(false);
    assert!(bad.is_empty(), "\n{}", bad.join("\n"));
}

/// Vom Befehl bis zum fertigen Kommentar: das Feld ist ohne Rollen zu sehen, ⌘Enter sendet.
#[test]
fn a_comment_is_written_without_scrolling() {
    let mut app = start();
    let id = app.s.sel;
    app.run("node.commentEdit");
    show(&mut app, 25);
    frame(&mut app, vec![egui::Event::Text("Preis prüfen".into())]);
    let ctx = app.ctx.clone().unwrap();
    let field = ctx.memory(|m| m.focused()).and_then(|f| ctx.read_response(f)).expect("Feld im Kommentarbereich").rect;
    assert!(field.max.y < 945.0, "Feld bei {field:?}");
    let enter = egui::Event::Key { key: Key::Enter, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::COMMAND };
    frame(&mut app, vec![enter]);
    show(&mut app, 3);
    assert_eq!(app.s.map.nodes[id].comments().first().map(|c| c.text.as_str()), Some("Preis prüfen"));
}
