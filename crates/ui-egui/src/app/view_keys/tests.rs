//! Tasten und Eingabe an Ort und Stelle in Gantt, Kanban und Gliederung, wie mit der Tastatur.

use super::*;
use crate::app::headless::app;

struct Rig {
    a: Mindfrei,
    t: f64,
    h: f32,
    ids: Vec<NodeId>,
}

fn key(key: Key, modifiers: Modifiers) -> egui::Event {
    egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers }
}

impl Rig {
    /// Offen (A, B mit Unterpunkt B1) und Fertig (C); A und C haben Termine.
    fn new(view: View) -> Rig {
        let mut m = Map::new("Mitte");
        let open = m.add_child(m.root, "Offen");
        let done = m.add_child(m.root, "Fertig");
        let (a, b, c) = (m.add_child(open, "A"), m.add_child(open, "B"), m.add_child(done, "C"));
        let b1 = m.add_child(b, "B1");
        for (id, s, e) in [(a, "2026-01-05", "2026-01-09"), (c, "2026-01-12", "2026-01-16")] {
            m.nodes[id].set_attr(TASK_START, Some(s));
            m.nodes[id].set_attr(TASK_END, Some(e));
        }
        let mut a_ = app(m);
        a_.mini_toolbar = false;
        a_.show_panel = false;
        a_.view = view;
        let mut r = Rig { a: a_, t: 0.0, h: 900.0, ids: vec![open, done, a, b, c, b1] };
        r.frame(vec![]);
        r.frame(vec![]);
        r
    }

    fn frame(&mut self, events: Vec<egui::Event>) {
        self.t += 0.1;
        let ctx = self.a.ctx.clone().unwrap();
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1500.0, self.h))), time: Some(self.t), events, ..Default::default() };
        let a = &mut self.a;
        let mut out = ctx.run_ui(input, |ui| a.frame_ui(ui));
        out.textures_delta.clear();
    }

    fn press(&mut self, k: Key) {
        self.frame(vec![key(k, Modifiers::NONE)]);
        self.frame(vec![]);
    }

    fn write(&mut self, t: &str) {
        self.frame(vec![egui::Event::Text(t.into())]);
    }

    fn find(&self, t: &str) -> Option<NodeId> {
        self.a.s.map.nodes.iter().position(|n| n.alive && n.text == t)
    }
}

#[test]
fn arrows_on_the_board_stay_on_visible_cards() {
    let mut r = Rig::new(View::Kanban);
    let (open, done, a, b, c, b1) = (r.ids[0], r.ids[1], r.ids[2], r.ids[3], r.ids[4], r.ids[5]);
    r.a.s.sel = r.a.s.map.root;
    let mut seen = Vec::new();
    for k in [Key::ArrowDown, Key::ArrowDown, Key::ArrowDown, Key::ArrowDown, Key::ArrowRight, Key::ArrowUp, Key::ArrowLeft] {
        r.press(k);
        seen.push(r.a.s.sel);
    }
    assert_eq!(seen, [open, a, b, b, c, done, open]);
    // ein Unterpunkt steht nicht auf der Tafel: Entf rührt ihn nicht an
    r.a.s.sel = b1;
    r.press(Key::Delete);
    assert!(r.a.s.map.nodes[b1].alive);
}

#[test]
fn enter_writes_a_new_card_in_place_as_one_step() {
    let mut r = Rig::new(View::Kanban);
    r.a.s.sel = r.ids[2];
    let steps = r.a.s.undo.len();
    r.press(Key::Enter);
    assert!(r.a.board.edit.is_some() && r.a.edit.is_none(), "das Feld steht auf der Karte");
    r.write("Neu");
    r.press(Key::Enter);
    let id = r.find("Neu").unwrap();
    assert_eq!(r.a.s.map.nodes[r.ids[0]].children, [r.ids[2], id, r.ids[3]]);
    assert_eq!(r.a.s.undo.len(), steps + 1);
    assert!(r.a.view == View::Kanban);
    // Esc lässt keine leere Karte zurück
    let count = r.a.s.map.count();
    r.press(Key::Enter);
    r.press(Key::Escape);
    assert_eq!(r.a.s.map.count(), count);
    // F2 ändert den Text, Entf löscht die Karte
    r.a.s.sel = id;
    r.press(Key::F2);
    r.write("er");
    r.press(Key::Enter);
    assert!(r.a.s.map.nodes[id].text.contains("er"));
    r.press(Key::Delete);
    assert!(!r.a.s.map.nodes[id].alive);
}

#[test]
fn an_unfinished_card_survives_changing_the_view() {
    let mut r = Rig::new(View::Kanban);
    r.a.s.sel = r.ids[2];
    r.press(Key::Enter);
    r.write("Halb");
    r.a.view = View::Outline;
    r.frame(vec![]);
    assert!(r.find("Halb").is_some() && r.a.board.edit.is_none());
}

#[test]
fn gantt_keys_add_name_and_fold_tasks() {
    let mut r = Rig::new(View::Gantt);
    let (open, a) = (r.ids[0], r.ids[2]);
    r.a.s.sel = a;
    r.press(Key::Enter);
    assert!(r.a.edit.is_some(), "der Name wird in der Zeile geschrieben");
    r.write("Danach");
    r.press(Key::Enter);
    let id = r.find("Danach").unwrap();
    assert!(r.a.edit.is_none());
    // eine Arbeitswoche ab dem nächsten Arbeitstag nach A
    let n = &r.a.s.map.nodes[id];
    assert_eq!((n.attr(TASK_START), n.attr(TASK_END)), (Some("2026-01-12"), Some("2026-01-16")));
    r.a.undo();
    assert!(r.find("Danach").is_none(), "Anlegen, Termin und Name sind ein Schritt");
    // Pfeile: nur Zeilen des Diagramms, links klappt zu
    r.a.s.sel = a;
    r.press(Key::ArrowUp);
    assert_eq!(r.a.s.sel, open);
    r.press(Key::ArrowLeft);
    assert!(r.a.gantt_view.closed.contains(&open));
    r.press(Key::ArrowDown);
    assert_eq!(r.a.s.sel, r.ids[1]);
    // Einfügen unter dem zugeklappten Balken klappt ihn auf, Esc nimmt alles zurück
    r.a.s.sel = open;
    let count = r.a.s.map.count();
    r.a.run("node.child");
    r.frame(vec![]);
    assert!(!r.a.gantt_view.closed.contains(&open) && r.a.edit.is_some());
    r.press(Key::Escape);
    assert_eq!(r.a.s.map.count(), count);
}

/// Punktnummern gelten je Seite: Zugeklapptes und der Fokus wandern nicht auf die nächste mit.
#[test]
fn another_page_starts_unfolded() {
    let mut r = Rig::new(View::Gantt);
    r.a.gantt_toggle(r.ids[0]);
    (r.a.view_root, r.a.format_clip) = (Some(r.ids[0]), Some(r.a.format_of(r.ids[0])));
    r.a.exec("page.add", json!({"copy": true, "source": 0}));
    assert!(r.a.gantt_view.closed.is_empty() && r.a.view_root.is_none() && r.a.format_clip.is_none());
    r.a.gantt_toggle(r.ids[0]);
    r.a.after_document_change();
    assert!(r.a.gantt_view.closed.is_empty(), "andere Datei");
}

#[test]
fn a_click_in_the_outline_drops_an_old_selection() {
    let mut r = Rig::new(View::Outline);
    let rows = r.a.visible_order();
    // in der Map war alles markiert
    r.a.s.sel = r.ids[2];
    r.a.run("edit.selectAll");
    r.a.select_row(r.ids[4], &rows, Modifiers::NONE);
    assert!(r.a.multi.is_empty());
    assert_eq!(r.a.targets(), [r.ids[4]]);
    // Umschalt: alles dazwischen, Strg: einzeln dazu
    r.a.select_row(r.ids[2], &rows, Modifiers::NONE);
    r.a.select_row(r.ids[5], &rows, Modifiers::SHIFT);
    assert_eq!(r.a.targets().len(), 3);
    r.a.select_row(r.ids[4], &rows, Modifiers::COMMAND);
    assert_eq!(r.a.targets().len(), 4);
}

#[test]
fn five_workdays_skip_the_weekend() {
    let day = |d| crate::app::draw::day_number(2026, 1, d);
    assert_eq!(workday(day(5), 5), day(9));
    assert_eq!(workday(day(10), 1), day(12), "Samstag");
    assert_eq!(workday(day(7), 5), day(13));
}

#[test]
fn presentation_ends_on_a_closing_slide() {
    let mut r = Rig::new(View::Map);
    r.a.run("view.present");
    r.press(Key::B);
    assert_eq!(r.a.ink.cover, views::Cover::Black);
    r.press(Key::ArrowRight);
    assert_eq!((r.a.ink.cover, r.a.present), (views::Cover::None, Some(0)));
    r.press(Key::End);
    assert_eq!(r.a.present, Some(2));
    r.press(Key::ArrowRight);
    assert_eq!((r.a.ink.cover, r.a.present), (views::Cover::End, Some(2)));
    r.press(Key::ArrowLeft);
    assert_eq!((r.a.ink.cover, r.a.present), (views::Cover::None, Some(2)));
    r.press(Key::Home);
    assert_eq!(r.a.present, Some(0));
    // Zahl und Eingabetaste, das Mausrad
    r.press(Key::Num2);
    r.press(Key::Enter);
    assert_eq!(r.a.present, Some(1));
    let wheel = |y| vec![egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Line, delta: vec2(0.0, y), phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Wheel, modifiers: Modifiers::NONE }];
    r.frame(wheel(-1.0));
    assert_eq!(r.a.present, Some(2));
    r.frame(wheel(1.0));
    r.press(Key::Enter);
    assert_eq!(r.a.present, Some(2), "ohne Zahl blättert die Eingabetaste");
    r.press(Key::Num1);
    r.press(Key::Num0);
    r.press(Key::Enter);
    assert_eq!((r.a.present, r.a.ink.cover), (Some(2), views::Cover::None), "höchstens die letzte Folie");
    r.press(Key::Space);
    r.press(Key::Space);
    assert_eq!(r.a.present, None);
}

#[test]
fn a_cancelled_topic_leaves_the_slide_pictures_intact() {
    let mut r = Rig::new(View::Map);
    r.a.run("view.slides");
    r.a.s.sel = r.ids[0];
    for _ in 0..4 {
        r.frame(vec![]);
    }
    r.a.run("node.child");
    r.frame(vec![]);
    r.frame(vec![]);
    let count = r.a.s.map.nodes.len();
    r.press(Key::Escape);
    r.frame(vec![]);
    assert_eq!(r.a.s.map.nodes.len(), count - 1);
}

/// Eine neue Karte ohne Text verschwindet, und die Auswahl steht wieder auf der Karte davor: Wer
/// gleich noch eine anlegt, bekommt sie in derselben Spalte, nicht als neue Spalte.
#[test]
fn an_empty_new_topic_leads_back_to_where_it_came_from() {
    for view in [View::Kanban, View::Map, View::Outline] {
        let mut r = Rig::new(view);
        let (open, a, b) = (r.ids[0], r.ids[2], r.ids[3]);
        r.a.pick_topic(a);
        r.a.run("node.sibling");
        r.frame(vec![]);
        r.frame(vec![]);
        r.press(Key::Escape);
        assert_eq!((r.a.s.sel, r.a.s.map.nodes[open].children.clone()), (a, vec![a, b]), "{}", view as usize);
    }
    let mut r = Rig::new(View::Kanban);
    let (open, a, b) = (r.ids[0], r.ids[2], r.ids[3]);
    let columns = r.a.s.map.nodes[r.a.s.map.root].children.len();
    r.a.pick_topic(a);
    for _ in 0..2 {
        r.a.run("node.sibling");
        r.frame(vec![]);
        r.frame(vec![]);
    }
    r.write("Neu");
    r.press(Key::Enter);
    let new = r.find("Neu").unwrap();
    assert_eq!(r.a.s.map.nodes[open].children, [a, new, b]);
    assert_eq!(r.a.s.map.nodes[r.a.s.map.root].children.len(), columns);
}

/// Menütaste und Umschalt+F10 öffnen das Menü wie in Word an der Auswahl, auch wenn sie außerhalb
/// des Bildes liegt; Esc schließt es, und die Auswahl bleibt.
#[test]
fn the_menu_opens_by_key_in_every_view() {
    // je nach Höhe fallen beim Rollen andere Zeilen weg; das Menü bleibt trotzdem offen
    for (k, m, h) in [(Key::Menu, Modifiers::NONE, 900.0), (Key::F10, Modifiers::SHIFT, 1200.0), (Key::Menu, Modifiers::NONE, 500.0)] {
        for (name, view) in [("Gliederung", View::Outline), ("Gantt", View::Gantt), ("Kanban", View::Kanban), ("Brainstorming", View::Brainstorm)] {
            let mut r = Rig::new(view);
            r.h = h;
            let open = r.ids[0];
            for i in 0..60 {
                let id = r.a.s.map.add_child(open, &format!("K{i}"));
                r.a.s.map.nodes[id].set_attr(TASK_START, Some("2026-01-05"));
                r.a.s.map.nodes[id].set_attr(TASK_END, Some("2026-01-09"));
            }
            r.frame(vec![]);
            let mut picks = vec![r.ids[0], r.ids[4]];
            picks.extend(r.find("K55"));
            for id in picks {
                r.a.s.sel = id;
                r.frame(vec![key(k, m)]);
                r.press(Key::ArrowDown);
                let ctx = r.a.ctx.clone().unwrap();
                assert!(egui::Popup::is_any_open(&ctx), "{name} {k:?} {id}");
                assert_eq!(r.a.s.sel, id, "{name}: die Pfeiltaste gehört dem Menü");
                assert!(ctx.memory(|m| m.focused()).is_some(), "{name}");
                r.press(Key::Escape);
                assert!(!egui::Popup::is_any_open(&ctx), "{name}");
                assert_eq!(r.a.s.sel, id);
            }
        }
    }
}

#[test]
fn home_and_end_stay_on_what_the_view_shows() {
    let (cmd, home, end) = (Modifiers::COMMAND, Key::Home, Key::End);
    for view in [View::Gantt, View::Kanban, View::Brainstorm] {
        let mut r = Rig::new(view);
        let [open, _, _, b, c, _] = r.ids[..] else { unreachable!() };
        let first = if view == View::Gantt { r.a.gantt_rows()[0].id } else { open };
        let last = if view == View::Gantt { r.a.gantt_rows().last().unwrap().id } else { c };
        for (m, k, want) in [(cmd, end, last), (cmd, home, first), (cmd, end, last), (Modifiers::NONE, home, first)] {
            r.a.pick_shown(b);
            r.frame(vec![key(k, m)]);
            r.frame(vec![]);
            assert_eq!(r.a.s.sel, want, "{} {k:?}", view as u8);
        }
    }
    let mut r = Rig::new(View::Outline);
    r.frame(vec![key(end, cmd)]);
    assert_eq!(r.a.s.sel, r.ids[4]);
    r.frame(vec![key(home, cmd)]);
    assert_eq!(r.a.s.sel, r.a.s.map.root);
}

#[test]
fn moving_freely_by_key_needs_the_map() {
    for view in [View::Outline, View::Gantt, View::Kanban, View::Brainstorm, View::Map] {
        let mut r = Rig::new(view);
        r.a.pick_shown(r.ids[2]);
        let before = r.a.s.map.nodes[r.ids[2]].clone();
        r.frame(vec![key(Key::ArrowRight, Modifiers::COMMAND | Modifiers::ALT)]);
        r.frame(vec![]);
        assert_eq!(r.a.s.map.nodes[r.ids[2]] != before, view == View::Map, "{}", view as u8);
    }
}

#[test]
fn moving_up_passes_tasks_the_view_leaves_out() {
    let mut m = Map::new("Mitte");
    let ids: Vec<NodeId> = ["A", "ohne", "B", "C"].iter().map(|t| m.add_child(m.root, t)).collect();
    for i in [0, 2, 3] {
        m.nodes[ids[i]].set_attr(TASK_START, Some("2026-01-05"));
        m.nodes[ids[i]].set_attr(TASK_END, Some("2026-01-09"));
    }
    let start = |multi: bool| {
        let mut a = app(m.clone());
        a.view = View::Gantt;
        a.pick_shown(ids[2]);
        if multi {
            a.multi.insert(ids[3]);
        }
        a
    };
    let texts = |a: &Mindfrei| a.s.map.nodes[a.s.map.root].children.iter().map(|&c| a.s.map.nodes[c].text.clone()).collect::<Vec<_>>().join(" ");
    let mut a = start(false);
    a.run("node.up");
    assert_eq!(texts(&a), "B A ohne C");
    a.run("node.up");
    assert_eq!(texts(&a), "B A ohne C", "weiter oben geht es nicht");
    a.run("node.down");
    a.run("node.down");
    assert_eq!(texts(&a), "A ohne C B");
    a.undo();
    a.undo();
    a.undo();
    assert_eq!(texts(&a), "A ohne B C", "je Taste ein Schritt");
    let mut a = start(true);
    a.run("node.up");
    assert_eq!(texts(&a), "B C A ohne");
    let mut a = start(true);
    a.run("node.indent");
    assert_eq!(a.s.map.nodes[ids[0]].children, [ids[2], ids[3]], "unter dem Nachbarn, den man sieht");
}

#[test]
fn select_all_takes_only_what_the_view_shows() {
    let chosen = |a: &Mindfrei| {
        let mut v: Vec<String> = a.targets().iter().map(|&i| a.s.map.nodes[i].text.clone()).collect();
        v.sort();
        v.join(" ")
    };
    let mut r = Rig::new(View::Kanban);
    r.a.run("edit.selectAll");
    assert_eq!(chosen(&r.a), "A B C Fertig Offen");
    let card = r.ids[2];
    r.a.s.map.nodes[card].text = "Angebot".into();
    // gefiltert: Löschen trifft nur die Karten, die man sieht
    r.a.board.filter = "Angebot".into();
    r.a.run("edit.selectAll");
    assert_eq!(chosen(&r.a), "Angebot");
    r.a.run("node.delete");
    assert!(r.find("Angebot").is_none());
    assert!(["Offen", "B", "B1", "Fertig", "C"].iter().all(|t| r.find(t).is_some()));
    r.a.board.filter = "gibt es nicht".into();
    let before = chosen(&r.a);
    r.a.run("edit.selectAll");
    assert_eq!(chosen(&r.a), before);

    let mut r = Rig::new(View::Gantt);
    r.a.run("edit.selectAll");
    let rows = r.a.gantt_rows().len();
    assert_eq!(r.a.targets().len(), rows);
    assert!(!chosen(&r.a).contains('B'), "ohne Termin nicht im Diagramm: {}", chosen(&r.a));
}

#[test]
fn inverting_and_home_leave_unseen_topics_alone() {
    for view in [View::Gantt, View::Kanban, View::Brainstorm] {
        let mut r = Rig::new(view);
        r.a.pick_shown(r.ids[2]);
        r.a.run("select.invert");
        let shown = r.a.topics_shown();
        let got = r.a.targets();
        assert_eq!(got.len(), shown.len() - 1, "{}", view as u8);
        assert!(got.iter().all(|i| shown.contains(i)));
        r.a.run("node.home");
        assert_eq!(r.a.targets(), [shown[0]], "auch als Befehl");
    }
}

#[test]
fn folding_everything_leaves_nothing_hidden_selected() {
    for view in [View::Map, View::Outline, View::Kanban] {
        for id in ["view.collapseAll", "view.level.1"] {
            let mut r = Rig::new(view);
            let [open, _, a, b, _, _] = r.ids[..] else { unreachable!() };
            r.a.pick_shown(a);
            r.a.multi.insert(b);
            r.a.run(id);
            let mut got = r.a.targets();
            got.sort();
            // die Karten der Tafel bleiben sichtbar, in der Mindmap geht die Auswahl auf den Ast über
            assert_eq!(got, if view == View::Kanban { vec![a, b] } else { vec![open] }, "{} {id}", view as u8);
        }
    }
}

#[test]
fn jumping_to_a_topic_always_shows_it() {
    for view in [View::Map, View::Outline, View::Gantt, View::Kanban, View::Brainstorm] {
        for how in ["suchen", "ersetzen", "Bearbeitung", "Link"] {
            let mut r = Rig::new(view);
            let [_, done, a, _, _, b1] = r.ids[..] else { unreachable!() };
            r.a.exec("node.set", json!({"id": b1, "note": "neu"}));
            r.a.pick_shown(done);
            if view == View::Map || view == View::Outline {
                // im Fokus auf einen anderen Ast
                r.a.view_root = Some(done);
            }
            match how {
                "suchen" => {
                    r.a.search = "B1".into();
                    r.a.run_search();
                    r.a.run("find.next");
                }
                "ersetzen" => r.a.go_to_text("B1"),
                "Link" => {
                    r.a.s.map.nodes[b1].uid = "ziel".into();
                    assert!(r.a.jump_to_uid("ziel"));
                }
                _ => r.a.run("view.lastEdit"),
            }
            r.frame(vec![]);
            assert_eq!(r.a.s.sel, b1, "{how} {}", view as u8);
            assert!(r.a.topics_shown().contains(&b1), "{how} {}: zu sehen", view as u8);
            assert!(r.a.view == if view == View::Outline { View::Outline } else { View::Map });
            // was die Ansicht zeigt, bleibt in ihr
            r.a.view = view;
            r.a.go_to(a);
            assert!(r.a.view == view);
        }
    }
}

#[test]
fn pasted_topics_are_seen_in_every_view() {
    for view in [View::Outline, View::Gantt, View::Kanban, View::Brainstorm] {
        for how in ["outline", "one", "table", "eigene"] {
            let mut r = Rig::new(view);
            let [open, _, a, b, _, _] = r.ids[..] else { unreachable!() };
            r.a.pick_shown(a);
            let n = r.a.s.map.nodes.len();
            let steps = r.a.s.undo.len();
            if how == "eigene" {
                r.a.exec("edit.copy", json!({"id": b}));
                r.a.paste_text(None);
            } else {
                r.a.paste_foreign("eins\tx\nzwei\ty".into(), how, true);
            }
            r.frame(vec![]);
            let at = format!("{how} {}", view as u8);
            assert_eq!(r.a.s.undo.len(), steps + 1, "{at}: ein Schritt");
            let shown = r.a.topics_shown();
            assert!(r.a.s.sel >= n && shown.contains(&r.a.s.sel), "{at}: ausgewählt und zu sehen");
            if view != View::Outline {
                let kids = &r.a.s.map.nodes[open].children;
                assert!(kids[0] == a && kids[1] >= n, "{at}: hinter A");
                assert!(kids.iter().all(|k| *k < n || shown.contains(k)), "{at}");
            }
            r.a.undo();
            assert_eq!(r.a.s.map.nodes[open].children, [a, b], "{at}");
        }
    }
}

#[test]
fn several_new_topics_are_seen_in_every_view() {
    for view in [View::Outline, View::Gantt, View::Kanban, View::Brainstorm] {
        for (cmd, how) in [("edit.addMultiple", ""), ("edit.pasteSpecial", "lines"), ("edit.pasteSpecial", "plain")] {
            let mut r = Rig::new(view);
            r.a.pick_shown(r.ids[2]);
            r.a.insert_into_view(cmd, json!({"text": "eins\nzwei", "as": how})).unwrap();
            assert!(r.a.topics_shown().contains(&r.a.s.sel), "{cmd} {how} {}", view as u8);
            if how != "plain" {
                assert!(["eins", "zwei"].iter().all(|t| r.a.topics_shown().contains(&r.find(t).unwrap())), "{cmd} {how} {}", view as u8);
            }
        }
    }
}

#[test]
fn something_seen_stays_selected() {
    let day = |r: &mut Rig, i: NodeId| {
        r.a.s.map.nodes[i].set_attr(TASK_START, Some("2026-01-07"));
        r.a.s.map.nodes[i].set_attr(TASK_END, Some("2026-01-08"));
    };
    for cmd in ["node.delete", "edit.cut"] {
        // im Gantt-Diagramm folgt auf A nur B ohne Termin: ausgewählt ist die Zeile darüber
        let mut r = Rig::new(View::Gantt);
        r.a.pick_shown(r.ids[2]);
        r.a.run(cmd);
        assert!(r.a.topics_shown().contains(&r.a.s.sel), "{cmd}");
        let mut r = Rig::new(View::Gantt);
        let d = r.a.s.map.add_child(r.ids[0], "D");
        day(&mut r, d);
        r.a.pick_shown(r.ids[2]);
        r.a.run(cmd);
        assert_eq!(r.a.s.sel, d, "{cmd}: die nächste Aufgabe derselben Reihe");
    }
    for view in [View::Kanban, View::Brainstorm] {
        // B rückt unter A und ist keine Karte mehr
        let mut r = Rig::new(view);
        r.a.pick_shown(r.ids[3]);
        r.a.run("node.indent");
        assert_eq!((r.a.s.map.nodes[r.ids[3]].parent, r.a.s.sel), (Some(r.ids[2]), r.ids[2]), "{}", view as u8);
        assert!(r.a.view == view && r.a.multi.is_empty());
    }
    // gefilterte Tafel: nicht auf eine ausgeblendete Karte
    let mut r = Rig::new(View::Kanban);
    r.a.s.map.nodes[r.ids[2]].text = "Angebot".into();
    r.a.board.filter = "Angebot".into();
    r.a.pick_shown(r.ids[2]);
    r.a.run("node.delete");
    assert!(r.a.topics_shown().contains(&r.a.s.sel));
}

#[test]
fn what_only_the_map_draws_opens_the_map() {
    for view in [View::Outline, View::Gantt, View::Kanban, View::Brainstorm] {
        for cmd in ["node.boundary", "node.summary", "node.callout"] {
            let mut r = Rig::new(view);
            r.a.pick_shown(r.ids[0]);
            r.a.multi = [r.ids[1]].into();
            r.a.run(cmd);
            assert!(r.a.view == View::Map && r.a.s.sel == r.ids[0] && r.a.multi == [r.ids[1]].into(), "{cmd} {}", view as u8);
            // Ausschalten braucht die Mindmap nicht
            r.a.view = view;
            r.a.run(cmd);
            assert!(r.a.view == view, "{cmd} {}", view as u8);
        }
    }
}

#[test]
fn showing_on_the_map_leaves_a_foreign_focus() {
    let mut r = Rig::new(View::Kanban);
    r.a.view_root = Some(r.ids[1]);
    r.a.show_on_map(r.ids[2]);
    assert!(r.a.view == View::Map && r.a.view_root.is_none() && r.a.s.sel == r.ids[2]);
}

#[test]
fn back_on_the_map_the_selection_is_seen() {
    for from in [View::Kanban, View::Gantt, View::Brainstorm] {
        for to in [View::Map, View::Outline] {
            // die Karte steckt dort in einem eingeklappten Ast
            let mut r = Rig::new(from);
            r.a.s.map.nodes[r.ids[0]].folded = true;
            r.a.pick_shown(r.ids[2]);
            r.frame(vec![]);
            r.a.view = to;
            r.frame(vec![]);
            assert_eq!(r.a.s.sel, r.ids[0]);
            assert!(r.a.s.map.nodes[r.ids[0]].folded, "der Ast bleibt eingeklappt");
            // oder außerhalb des Fokus
            let mut r = Rig::new(from);
            r.a.view_root = Some(r.ids[1]);
            r.a.pick_shown(r.ids[2]);
            r.frame(vec![]);
            r.a.view = to;
            r.frame(vec![]);
            assert!(r.a.view_root.is_none() && r.a.topics_shown().contains(&r.a.s.sel));
        }
        // eine Beziehung beginnt an der Karte selbst, dafür klappt der Ast auf
        let mut r = Rig::new(from);
        r.a.s.map.nodes[r.ids[0]].folded = true;
        r.a.pick_shown(r.ids[2]);
        r.frame(vec![]);
        r.a.run("arrow.start");
        r.frame(vec![]);
        assert_eq!((r.a.link_from, r.a.s.sel), (Some(r.ids[2]), r.ids[2]));
        assert!(r.a.topics_shown().contains(&r.ids[2]));
    }
}

#[test]
fn folding_rests_where_nothing_folds() {
    for view in [View::Gantt, View::Kanban, View::Brainstorm] {
        let mut r = Rig::new(view);
        r.a.pick_shown(r.ids[0]);
        for cmd in ["node.fold", "view.collapseAll", "view.expandAll", "view.level.1"] {
            assert!(!r.a.gate(cmd).open(), "{cmd}");
            r.a.run(cmd);
        }
        assert!(r.a.s.map.nodes.iter().all(|n| !n.folded));
    }
}

#[test]
fn filter_voice_and_sources_choose_what_is_seen() {
    for view in [View::Gantt, View::Kanban] {
        let mut r = Rig::new(view);
        r.a.pick_shown(r.ids[2]);
        // vorgelesen wird auch, was nicht auf der Tafel steht: die Karte, die es enthält, ist ausgewählt
        assert_eq!(r.a.seen_at(r.ids[5]), Some(if view == View::Kanban { r.ids[3] } else { r.ids[0] }));
        r.a.select_seen("filter.select", vec![r.ids[5], r.ids[4]]);
        assert_eq!((r.a.s.sel, r.a.multi.len()), (r.ids[4], 0), "{}", view as u8);
    }
    // das neue Quellenverzeichnis hat keinen Termin: Die Mindmap zeigt es
    let mut r = Rig::new(View::Gantt);
    r.a.pick_shown(r.ids[2]);
    let key = r.a.exec("source.add", json!({"title": "Buch", "authors": ["Autor, Ada"], "year": "2020"})).unwrap()["key"].clone();
    r.a.exec("node.cite", json!({"key": key})).unwrap();
    let before = r.a.s.sel;
    r.a.run("source.bibliography");
    assert!(r.a.s.sel != before && r.a.topics_shown().contains(&r.a.s.sel));
}

#[test]
fn a_comment_is_written_where_it_can_be_seen() {
    let mut r = Rig::new(View::Map);
    r.a.pick_shown(r.ids[2]);
    r.a.exec("node.comment", json!({"text": "Bitte prüfen"})).unwrap();
    r.a.comment_mark(r.ids[2]);
    r.frame(vec![]);
    assert!(r.a.review.balloon.is_some() && !r.a.review.comments);
    // die Sprechblase gibt es nur in der Mindmap: auf der Tafel öffnet sich der Bereich
    r.a.view = View::Kanban;
    r.frame(vec![]);
    r.a.run("node.commentEdit");
    assert!(r.a.review.comments && r.a.review.balloon.is_none());
}

#[test]
fn new_cards_are_seen_on_a_filtered_board() {
    let start = || {
        let mut r = Rig::new(View::Kanban);
        r.a.s.map.nodes[r.ids[2]].text = "Angebot".into();
        r.a.board.filter = "Angebot".into();
        r.a.pick_shown(r.ids[2]);
        r
    };
    let mut r = start();
    r.a.insert_into_view("edit.paste", json!({"text": "Neu"})).unwrap();
    assert!(r.a.topics_shown().contains(&r.a.s.sel) && r.a.board.filter.is_empty());
    let mut r = start();
    r.a.run("node.sibling");
    r.frame(vec![]);
    r.write("Neu");
    r.press(Key::Enter);
    assert!(r.a.topics_shown().contains(&r.find("Neu").unwrap()));
    // passt das Neue zum Filter, bleibt er
    let mut r = start();
    r.a.insert_into_view("edit.paste", json!({"text": "Angebot 2"})).unwrap();
    assert_eq!(r.a.board.filter, "Angebot");
}

#[test]
fn switches_of_the_gantt_chart_show_it() {
    for cmd in ["view.ganttToday", "view.ganttYear", "view.ganttWeeks", "view.ganttWeekLabel", "view.ganttCritical", "view.ganttOverdue", "view.ganttSummary"] {
        let mut r = Rig::new(View::Map);
        let on = r.a.command_on(cmd);
        r.a.run(cmd);
        assert!(r.a.view == View::Gantt && r.a.command_on(cmd) != on, "{cmd}");
    }
}
