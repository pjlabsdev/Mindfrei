//! Karten in der Kanban-Ansicht ziehen: Karte und Zielstelle sind schon vor dem Loslassen zu sehen.

use super::*;
use crate::app::headless::app;

struct Board3 {
    a: Mindfrei,
    ctx: egui::Context,
    t: f64,
    cols: [NodeId; 2],
    cards: [NodeId; 3],
}

fn button(pos: Pos2, pressed: bool) -> egui::Event {
    egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE }
}

impl Board3 {
    fn new() -> Self {
        let mut map = Map::new("Mitte");
        let left = map.add_child(map.root, "Offen");
        let right = map.add_child(map.root, "Fertig");
        let cards = ["Karte eins", "Karte zwei", "Karte drei"].map(|s| map.add_child(left, s));
        let mut a = app(map);
        a.mini_toolbar = false;
        a.view = View::Kanban;
        let ctx = a.ctx.clone().unwrap();
        let mut b = Board3 { a, ctx, t: 0.0, cols: [left, right], cards };
        for _ in 0..3 {
            b.frame(vec![]);
        }
        b
    }

    /// Ein Bild; gibt alle Texte mit ihrer Lage zurück.
    fn frame(&mut self, events: Vec<egui::Event>) -> Vec<(Pos2, String)> {
        self.t += 0.1;
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1600.0, 1000.0))), time: Some(self.t), events, ..Default::default() };
        let a = &mut self.a;
        let mut out = self.ctx.run_ui(input, |ui| a.frame_ui(ui));
        out.textures_delta.clear();
        out.shapes.iter().filter_map(|s| if let egui::Shape::Text(t) = &s.shape { Some((t.pos, t.galley.text().to_string())) } else { None }).collect()
    }

    fn at(&mut self, text: &str) -> Pos2 {
        // weit rechts liegt der Eigenschaftenbereich, der denselben Text zeigen kann
        let all = self.frame(vec![]);
        all.iter().find(|(p, s)| s.trim() == text && p.y > 150.0 && p.x < 1000.0).unwrap_or_else(|| panic!("{text} fehlt")).0
    }

    /// Karte greifen und in Schritten zum Ziel führen, ohne loszulassen.
    fn lift(&mut self, text: &str, by: egui::Vec2) -> (Pos2, Pos2) {
        let from = self.at(text) + vec2(20.0, 8.0);
        self.frame(vec![egui::Event::PointerMoved(from)]);
        self.frame(vec![button(from, true)]);
        for i in 1..=4 {
            self.frame(vec![egui::Event::PointerMoved(from + by * (i as f32 / 4.0))]);
        }
        // die Nachbarn gleiten in ihre Lage
        for _ in 0..4 {
            self.frame(vec![]);
        }
        (from, from + by)
    }

    fn order(&self, col: usize) -> Vec<NodeId> {
        self.a.s.map.nodes[self.cols[col]].children.clone()
    }
}

#[test]
fn dragged_card_and_target_show_before_release() {
    let mut b = Board3::new();
    let [one, two, three] = b.cards;
    let home = b.at("Karte eins");
    let below = b.at("Karte zwei");
    // weit unter die kurze, leere Spalte rechts: sie nimmt die Karte trotzdem an
    let by = vec2(290.0, 300.0);
    let (_, end) = b.lift("Karte eins", by);
    assert_eq!(b.a.board.drag.and_then(|d| d.to), Some((b.cols[1], None)), "Zielstelle steht vor dem Loslassen fest");
    let shown = b.at("Karte eins");
    assert!((shown - (home + by)).length() < 2.0, "Karte liegt unter dem Zeiger: {shown:?}");
    assert!((b.at("Karte zwei") - home).length() < 2.0, "die übrigen Karten rücken nach");
    assert_eq!(b.order(0), [one, two, three], "noch nichts verschoben");
    b.frame(vec![button(end, false)]);
    assert_eq!((b.order(0), b.order(1)), (vec![two, three], vec![one]));
    assert!(b.a.board.drag.is_none());
    assert!(below.y > home.y);
}

#[test]
fn sorting_in_a_column_opens_a_gap() {
    let mut b = Board3::new();
    let [one, two, three] = b.cards;
    let step = b.at("Karte zwei").y - b.at("Karte eins").y;
    let (_, end) = b.lift("Karte eins", vec2(0.0, step * 1.1));
    assert_eq!(b.a.board.drag.and_then(|d| d.to), Some((b.cols[0], Some(three))));
    let (y2, y3) = (b.at("Karte zwei").y, b.at("Karte drei").y);
    assert!((y3 - y2 - 2.0 * step).abs() < 2.0, "Lücke zwischen zwei und drei: {}", y3 - y2);
    b.frame(vec![button(end, false)]);
    assert_eq!(b.order(0), [two, one, three]);
}

#[test]
fn small_move_and_escape_change_nothing() {
    let mut b = Board3::new();
    let before = b.order(0);
    let undo = b.a.s.undo.len();
    let (_, end) = b.lift("Karte zwei", vec2(12.0, 6.0));
    assert!(b.a.board.drag.is_some());
    b.frame(vec![button(end, false)]);
    assert_eq!(b.order(0), before);
    let (_, end) = b.lift("Karte zwei", vec2(290.0, 0.0));
    b.frame(vec![egui::Event::Key { key: Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }]);
    assert!(b.a.board.drag.is_none(), "Esc bricht ab");
    b.frame(vec![button(end, false)]);
    assert_eq!(b.order(0), before);
    assert!(b.a.view == View::Kanban);
    assert_eq!(b.a.s.undo.len(), undo, "kein leerer Schritt im Verlauf");
}

#[test]
fn enter_adds_the_named_column() {
    let mut b = Board3::new();
    let plus = b.at(crate::i18n::tr("+ Spalte")) + vec2(8.0, 6.0);
    b.frame(vec![egui::Event::PointerMoved(plus)]);
    b.frame(vec![button(plus, true)]);
    b.frame(vec![button(plus, false)]);
    b.frame(vec![]);
    b.frame(vec![egui::Event::Text("Prüfen".into())]);
    let enter = |pressed| egui::Event::Key { key: Key::Enter, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE };
    b.frame(vec![enter(true)]);
    b.frame(vec![enter(false)]);
    let m = &b.a.s.map;
    assert_eq!(m.nodes[*m.nodes[m.root].children.last().unwrap()].text, "Prüfen");
    assert!(b.a.board.new_col.is_none());
    // ebenso der Name einer Seite: ein Klick daneben übernimmt ihn
    b.a.page_rename = Some((0, "Plan".into()));
    b.frame(vec![]);
    b.frame(vec![]);
    let away = pos2(900.0, 700.0);
    b.frame(vec![egui::Event::PointerMoved(away)]);
    b.frame(vec![button(away, true)]);
    b.frame(vec![button(away, false)]);
    b.frame(vec![]);
    assert!(b.a.page_rename.is_none());
    assert_eq!(b.a.s.map.page_titles()[0], "Plan");
}

/// „Rückgängig“ im Menüband nimmt den eben getippten Namen zurück, nicht den Schritt davor.
#[test]
fn undo_takes_back_the_name_just_typed() {
    for what in 0..3 {
        let mut b = Board3::new();
        let (root, card) = (b.a.s.map.root, b.cards[0]);
        b.a.exec("node.edit", json!({"id": root, "newText": "Vorher"}));
        match what {
            0 => b.a.page_rename = Some((0, "Plan".into())),
            1 => b.a.board.new_col = Some("Prüfen".into()),
            _ => b.a.board.edit = Some((card, "Neu".into(), true)),
        }
        for _ in 0..3 {
            b.frame(vec![]);
        }
        let undo = b.frame(vec![]).into_iter().find(|(p, s)| p.y < 200.0 && s.contains("gängig")).unwrap().0 + vec2(4.0, 4.0);
        b.frame(vec![egui::Event::PointerMoved(undo)]);
        b.frame(vec![button(undo, true)]);
        b.frame(vec![button(undo, false)]);
        b.frame(vec![]);
        let m = &b.a.s.map;
        assert!(b.a.page_rename.is_none() && b.a.board.new_col.is_none(), "{what}");
        // auf der Karte geht das Schreiben mit dem alten Text weiter
        assert_eq!(b.a.board.edit.as_ref().map(|e| e.1.as_str()), (what == 2).then_some("Karte eins"), "{what}");
        assert_eq!((m.nodes[root].text.as_str(), m.nodes[root].children.len(), m.nodes[card].text.as_str()), ("Vorher", 2, "Karte eins"), "{what}");
        assert_eq!((b.a.s.undo.len(), b.a.s.redo.len()), (1, 1), "{what}");
    }
}

/// Rechtsklick auf eine von mehreren markierten Karten: „Löschen“ gilt allen, in einem Schritt.
#[test]
fn the_card_menu_deletes_every_marked_card() {
    let mut b = Board3::new();
    b.a.s.sel = b.cards[0];
    b.a.multi.insert(b.cards[1]);
    let at = b.at("Karte zwei") + vec2(4.0, 4.0);
    let right = |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Secondary, pressed, modifiers: Modifiers::NONE };
    b.frame(vec![egui::Event::PointerMoved(at)]);
    b.frame(vec![right(true)]);
    b.frame(vec![right(false)]);
    for _ in 0..3 {
        b.frame(vec![]);
    }
    let entry = b.at("2 Punkte löschen") + vec2(4.0, 4.0);
    b.frame(vec![egui::Event::PointerMoved(entry)]);
    b.frame(vec![button(entry, true)]);
    b.frame(vec![button(entry, false)]);
    let map = &b.a.s.map;
    assert_eq!(map.nodes[b.cols[0]].children, vec![b.cards[2]]);
    assert_eq!(b.a.s.undo.len(), 1);
}

/// Eine von mehreren markierten Karten gezogen: alle kommen mit, in ihrer Reihenfolge, als ein Schritt.
#[test]
fn marked_cards_move_together() {
    let mut b = Board3::new();
    let [one, two, three] = b.cards;
    b.a.s.sel = three;
    b.a.multi.insert(one);
    let (_, end) = b.lift("Karte drei", vec2(290.0, 60.0));
    assert!(b.a.board.carried == [one, three] && b.a.board.drag.is_some());
    assert!(!b.frame(vec![]).iter().any(|(p, t)| t == "Karte eins" && p.x < 1000.0), "die andere Karte ist mit aufgenommen");
    b.at("2");
    let undo = b.a.s.undo.len();
    b.frame(vec![button(end, false)]);
    assert_eq!((b.order(0), b.order(1)), (vec![two], vec![one, three]));
    assert_eq!(b.a.s.undo.len(), undo + 1);
    assert!(b.a.targets().len() == 2 && b.a.board.carried.is_empty(), "die Auswahl bleibt");
    // an derselben Stelle losgelassen: nichts passiert
    b.frame(vec![]);
    let (_, end) = b.lift("Karte drei", vec2(8.0, 4.0));
    b.frame(vec![button(end, false)]);
    assert_eq!((b.order(1), b.a.s.undo.len()), (vec![one, three], undo + 1));
    // eine nicht markierte Karte geht allein
    let (_, end) = b.lift("Karte zwei", vec2(290.0, 400.0));
    b.frame(vec![button(end, false)]);
    assert_eq!((b.order(0), b.order(1), b.a.targets()), (vec![], vec![one, three, two], vec![two]));
}

/// Das Menü einer Spalte gilt wie das einer Karte der ganzen Auswahl und beginnt mit der Zwischenablage.
#[test]
fn the_column_menu_means_every_selected_column() {
    let mut b = Board3::new();
    b.a.pick_shown(b.cols[0]);
    b.a.multi = [b.cols[1]].into();
    let head = b.at("Fertig") + vec2(4.0, 6.0);
    b.frame(vec![egui::Event::PointerMoved(head)]);
    for pressed in [true, false] {
        b.frame(vec![egui::Event::PointerButton { pos: head, button: egui::PointerButton::Secondary, pressed, modifiers: Modifiers::NONE }]);
    }
    for t in ["Ausschneiden", "Kopieren", "Einfügen"] {
        b.at(t);
    }
    let del = b.at("2 Punkte löschen") + vec2(4.0, 6.0);
    b.frame(vec![egui::Event::PointerMoved(del)]);
    b.frame(vec![button(del, true)]);
    b.frame(vec![button(del, false)]);
    b.frame(vec![]);
    assert!(b.cols.iter().all(|&c| !b.a.s.map.nodes[c].alive));
}

/// Klick auf eine andere Karte mitten im Schreiben, links oder rechts: Danach ist sie ausgewählt.
#[test]
fn a_click_on_another_card_while_writing() {
    for which in [egui::PointerButton::Primary, egui::PointerButton::Secondary] {
        let mut b = Board3::new();
        let cards: Vec<_> = b.a.s.map.nodes[b.cols[0]].children.clone();
        let (first, second) = (cards[0], cards[1]);
        b.a.pick_shown(first);
        b.a.board.edit = Some((first, "neuer Text".into(), true));
        for _ in 0..4 {
            b.frame(vec![]);
        }
        let name = b.a.s.map.nodes[second].text.clone();
        let spot = b.at(&name) + vec2(4.0, 6.0);
        b.frame(vec![egui::Event::PointerMoved(spot)]);
        for pressed in [true, false] {
            b.frame(vec![egui::Event::PointerButton { pos: spot, button: which, pressed, modifiers: Modifiers::NONE }]);
        }
        for _ in 0..4 {
            b.frame(vec![]);
        }
        assert_eq!((b.a.s.map.nodes[first].text.as_str(), b.a.s.sel), ("neuer Text", second), "{which:?}");
    }
}
