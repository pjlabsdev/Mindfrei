//! Beziehungen und Äste mit der Maus biegen, Beziehungen hinter die Themen legen.

use super::buttons::Probe;
use super::*;
use mindfrei_core::look::{ArrowLook, LineShape};

/// Beispiel-Map mit einer Beziehung ohne Beschriftung, die Beziehung ist ausgewählt.
fn probe(label: &str) -> Probe {
    let mut p = Probe::new(0);
    p.app.s.map.arrows[0].label = label.into();
    p.app.sel_arrow = Some(0);
    p.frames(vec![], 3);
    p
}

fn screen(p: &Probe, w: route::P) -> Pos2 {
    p.app.canvas_rect.unwrap().center() + p.app.pan + vec2(w.0, w.1) * p.app.zoom
}

fn layout(p: &Probe) -> Rc<Layout> {
    p.app.last_layout.clone().unwrap()
}

/// Biegepunkt in der Mitte der ausgewählten Linie, wie er gezeichnet ist.
fn grip(p: &mut Probe) -> Pos2 {
    // nur auf der Arbeitsfläche: der Knopf des Zoomreglers ist unter Windows gleich groß
    fn find(s: &egui::Shape, canvas: Rect) -> Option<Pos2> {
        match s {
            egui::Shape::Vec(v) => v.iter().find_map(|s| find(s, canvas)),
            egui::Shape::Circle(c) if c.radius == 5.5 && canvas.contains(c.center) => Some(c.center),
            _ => None,
        }
    }
    let shapes = p.frame(vec![egui::Event::PointerGone]).2;
    let canvas = p.app.canvas_rect.unwrap();
    shapes.iter().find_map(|s| find(s, canvas)).expect("kein Biegepunkt")
}

fn button(at: Pos2, pressed: bool, button: egui::PointerButton) -> egui::Event {
    egui::Event::PointerButton { pos: at, button, pressed, modifiers: Default::default() }
}

fn drag(p: &mut Probe, from: Pos2, by: Vec2) {
    p.frame(vec![egui::Event::PointerMoved(from)]);
    p.frame(vec![button(from, true, egui::PointerButton::Primary)]);
    for k in 1..=5 {
        p.frame(vec![egui::Event::PointerMoved(from + by * (k as f32 / 5.0))]);
    }
    p.frame(vec![button(from + by, false, egui::PointerButton::Primary)]);
    p.frames(vec![], 3);
}

#[test]
fn middle_grip_pulls_a_relation_through_the_pointer() {
    let mut p = probe("");
    let (g, undo) = (grip(&mut p), p.app.s.undo.len());
    let by = vec2(60.0, 90.0);
    drag(&mut p, g, by);
    assert_eq!(p.app.s.undo.len(), undo + 1);
    assert!(p.app.s.map.arrows[0].bend.is_some() && p.app.sel_arrow == Some(0));
    let c = route::arrow_curve(&layout(&p), &p.app.s.map, 0).unwrap();
    let on = screen(&p, route::at(&c, 0.5));
    assert!(on.distance(g + by) < 2.0, "{on:?} statt {:?}", g + by);
    p.app.exec("edit.undo", json!({}));
    assert_eq!(p.app.s.map.arrows[0].bend, None);
}

#[test]
fn middle_grip_bends_a_branch() {
    let mut p = probe("");
    p.app.sel_arrow = None;
    p.frames(vec![], 2);
    let id = p.app.s.sel;
    let (g, undo) = (grip(&mut p), p.app.s.undo.len());
    let by = vec2(5.0, -50.0);
    drag(&mut p, g, by);
    assert_eq!((p.app.s.sel, p.app.s.undo.len()), (id, undo + 1));
    let on = screen(&p, route::at(&layout(&p).curve(id).unwrap(), 0.5));
    assert!(on.distance(g + by) < 2.0, "{on:?} statt {:?}", g + by);
}

/// Eine gerade Beziehung wird beim Ziehen in der Mitte zur Kurve, in einem Schritt.
#[test]
fn straight_relation_becomes_a_curve() {
    let mut p = probe("");
    p.app.exec("arrow.style", json!({"index": 0, "shape": "straight"}));
    p.frames(vec![], 2);
    let (g, before) = (grip(&mut p), p.app.s.map.arrows[0].clone());
    let undo = p.app.s.undo.len();
    drag(&mut p, g, vec2(70.0, 60.0));
    let a = &p.app.s.map.arrows[0];
    assert!(ArrowLook::of(a).shape == LineShape::Curve && a.bend.is_some());
    assert_eq!((p.app.s.undo.len(), p.app.sel_arrow), (undo + 1, Some(0)));
    p.app.exec("edit.undo", json!({}));
    assert_eq!(p.app.s.map.arrows[0], before);
}

/// Mit Beschriftung in der Mitte bleiben beide Griffe einzeln zu fassen.
#[test]
fn grip_stays_clear_of_the_label() {
    for label in ["hängt ab", "eine sehr lange Beschriftung, die über die ganze Linie reicht und noch weiter"] {
        let mut p = probe(label);
        let g = grip(&mut p);
        drag(&mut p, g, vec2(40.0, 70.0));
        let a = &p.app.s.map.arrows[0];
        assert!(a.bend.is_some(), "{label}: nicht gebogen");
        assert_eq!(ArrowLook::of(a).label_at, 0.5, "{label}: Beschriftung verschoben");
    }
}

#[test]
fn right_click_sends_a_relation_behind_the_topics() {
    let mut p = probe("hängt ab");
    // Reihenfolge der Zeichnung: Beschriftung der Linie vor oder nach dem Text der Themen
    let label_first = |p: &mut Probe| {
        let canvas = p.app.canvas_rect.unwrap();
        let (_, texts, _) = p.frame(vec![]);
        let at = |s: &str| texts.iter().position(|(r, t)| t == s && canvas.contains(r.center())).unwrap_or_else(|| panic!("„{s}“ fehlt"));
        at("hängt ab") < at("Mitte")
    };
    assert!(!label_first(&mut p));
    let pts: Vec<Pos2> = route::arrow_path(&layout(&p), 0).unwrap().iter().flat_map(|c| route::sample(c, 24)).map(|w| screen(&p, w)).collect();
    let at = draw::polyline_at(&pts, 0.8);
    p.app.sel_arrow = None;
    for (entry, back) in [("In den Hintergrund", true), ("In den Vordergrund", false)] {
        p.frame(vec![egui::Event::PointerMoved(at)]);
        p.frame(vec![button(at, true, egui::PointerButton::Secondary)]);
        p.frame(vec![button(at, false, egui::PointerButton::Secondary)]);
        let (_, texts) = p.frames(vec![], 3);
        assert_eq!(p.app.sel_arrow, Some(0));
        let r = texts.iter().rev().find(|(_, t)| t.trim() == entry).unwrap_or_else(|| panic!("„{entry}“ fehlt im Menü")).0;
        p.click(r.center());
        p.frames(vec![], 3);
        assert_eq!(ArrowLook::of(&p.app.s.map.arrows[0]).back, back);
        assert_eq!(label_first(&mut p), back);
    }
}

/// Format weicht dem Register Linienformat, solange eine Beziehung ausgewählt ist.
#[test]
fn line_tab_follows_the_selected_relation() {
    let mut p = probe("");
    p.app.ribbon_tab = ribbon::PT_TAB;
    p.frames(vec![], 2);
    assert_eq!(p.app.ribbon_tab, ribbon::LN_TAB);
    p.app.run("arrow.back");
    assert!(ArrowLook::of(&p.app.s.map.arrows[0]).back && !p.app.command_enabled("arrow.back") && p.app.command_enabled("arrow.front"));
    p.app.sel_arrow = None;
    p.frames(vec![], 2);
    assert_eq!(p.app.ribbon_tab, ribbon::PT_TAB);
    let undo = p.app.s.undo.len();
    p.app.run("arrow.front");
    assert_eq!(p.app.s.undo.len(), undo);
}

/// Ein Wegpunkt wird gesetzt, mit der Maus verschoben und wieder entfernt.
#[test]
fn a_waypoint_is_added_dragged_and_removed() {
    let mut p = probe("");
    p.app.run("arrow.waypoint");
    p.frames(vec![], 3);
    let before = p.app.waypoints(0);
    assert_eq!(before.len(), 1);
    let (at, undo) = (screen(&p, before[0]), p.app.s.undo.len());
    drag(&mut p, at, vec2(30.0, 60.0));
    let after = p.app.waypoints(0);
    assert_eq!(p.app.s.undo.len(), undo + 1);
    assert!((after[0].1 - before[0].1 - 60.0 / p.app.zoom).abs() < 2.0, "{before:?} {after:?}");
    assert_eq!(p.app.waypoint_near(0, after[0], 5.0), Some(0));
    p.app.run("arrow.resetBend");
    p.frames(vec![], 2);
    assert!(p.app.waypoints(0).is_empty() && !p.app.command_enabled("arrow.waypointClear"));
}

/// Führt ein Wegpunkt mitten durch ein Thema, weist der Bereich darauf hin; Liniensprünge zeichnen.
#[test]
fn a_hand_drawn_line_through_a_topic_is_told() {
    let mut p = probe("");
    assert!(!p.app.line_through_topic(0));
    let a = p.app.s.map.arrows[0].clone();
    let root = layout(&p).get(p.app.s.map.root).unwrap().rect.center();
    p.app.add_waypoint(0, Some(root));
    p.frames(vec![], 3);
    assert!(a.from != p.app.s.map.root && a.to != p.app.s.map.root);
    assert!(p.app.line_through_topic(0));
    p.app.run("arrow.jump.arc");
    p.frames(vec![], 2);
    assert_eq!(ArrowLook::of(&p.app.s.map.arrows[0]).jump.id(), "arc");
}

fn double_click(p: &mut Probe, at: Pos2) {
    p.step = 0.05;
    p.frame(vec![egui::Event::PointerMoved(at)]);
    for pressed in [true, false, true, false] {
        p.frame(vec![button(at, pressed, egui::PointerButton::Primary)]);
    }
    p.frames(vec![], 4);
}

/// Nur ein Doppelklick ins Leere legt ein freies Thema an, nicht der auf eine Linie oder ein Klappzeichen.
#[test]
fn double_click_on_a_line_or_fold_mark_adds_no_topic() {
    let mut p = probe("hängt ab");
    let count = p.app.s.map.count();
    let pts: Vec<Pos2> = route::arrow_path(&layout(&p), 0).unwrap().iter().flat_map(|c| route::sample(c, 24)).map(|w| screen(&p, w)).collect();
    p.app.sel_arrow = None;
    p.app.show_panel = false;
    double_click(&mut p, draw::polyline_at(&pts, 0.8));
    assert_eq!(p.app.s.map.count(), count, "Linie");
    assert!(p.app.sel_arrow == Some(0) && p.app.show_panel && p.app.pane_page == inspector::Page::Content);
    p.frame(vec![egui::Event::Text("!".into())]);
    assert_eq!(p.app.s.map.arrows[0].label, "hängt ab!");

    let mut p = probe("");
    p.app.sel_arrow = None;
    p.frames(vec![], 2);
    let l = layout(&p);
    let (id, mark) = l.placed.iter().filter(|q| q.id != l.root && !p.app.s.map.nodes[q.id].children.is_empty()).map(|q| {
        let r = Rect::from_min_max(screen(&p, (q.rect.x, q.rect.y)), screen(&p, (q.rect.x + q.rect.w, q.rect.y + q.rect.h)));
        (q.id, draw::fold_button_pos(q, r, &p.app.s.map.style))
    }).next().unwrap();
    p.step = 0.05;
    p.frame(vec![egui::Event::PointerMoved(mark)]);
    p.frame(vec![button(mark, true, egui::PointerButton::Primary)]);
    p.frame(vec![button(mark, false, egui::PointerButton::Primary)]);
    assert!(p.app.s.map.nodes[id].folded, "das Klappzeichen ist getroffen");
    p.frame(vec![button(mark, true, egui::PointerButton::Primary)]);
    p.frame(vec![button(mark, false, egui::PointerButton::Primary)]);
    p.frames(vec![], 4);
    assert_eq!(p.app.s.map.count(), count, "Klappzeichen");

    // ins Leere geht es weiter
    let free = p.app.canvas_rect.unwrap().left_top() + vec2(40.0, 40.0);
    p.step = 0.25;
    p.frames(vec![], 30);
    double_click(&mut p, free);
    assert_eq!(p.app.s.map.count(), count + 1);
}
