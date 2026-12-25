use super::super::buttons::Probe;
use super::*;
use egui::{Event, Modifiers, PointerButton};

/// Mitte › Ast A (A1, A2), Ast B (B1 › B1a), Beziehung A1 → B1; Leiste zu, 50 ms je Bild
fn probe() -> Probe {
    let mut p = Probe::new(0);
    p.app.show_panel = false;
    p.frames(vec![], 8);
    p.step = 0.05;
    p
}

fn id(p: &Probe, text: &str) -> NodeId {
    p.app.s.map.preorder().into_iter().find(|&i| p.app.s.map.nodes[i].text == text).unwrap()
}

fn at(p: &Probe, id: NodeId) -> Pos2 {
    let (x, y) = p.app.last_layout.as_ref().unwrap().get(id).unwrap().rect.center();
    p.app.canvas_rect.unwrap().center() + p.app.pan + vec2(x, y) * p.app.zoom
}

fn click(p: &mut Probe, pos: Pos2) {
    let button = |pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
    p.frame(vec![Event::PointerMoved(pos)]);
    p.frame(vec![button(true)]);
    p.frame(vec![button(false)]);
}

fn empty(p: &Probe) -> Pos2 {
    p.app.canvas_rect.unwrap().left_top() + vec2(40.0, 40.0)
}

#[test]
fn a_click_on_a_topic_shows_the_pane_and_the_map_stays() {
    let mut p = probe();
    let a = id(&p, "Ast A");
    let (pos, wide) = (at(&p, a), p.app.canvas_rect.unwrap().width());
    click(&mut p, pos);
    assert!(!p.app.show_panel, "erst abwarten, ob ein Doppelklick folgt");
    p.frames(vec![], 30);
    assert!(p.app.show_panel);
    assert!(p.app.canvas_rect.unwrap().width() < wide - 200.0);
    assert!(at(&p, a).distance(pos) < 1.0, "{pos} {}", at(&p, a));
    // geschlossen bleibt sie bis zum nächsten Klick, auch auf denselben Punkt
    p.app.show_panel = false;
    p.frames(vec![], 30);
    assert!(!p.app.show_panel);
    assert!(at(&p, a).distance(pos) < 1.0);
    click(&mut p, pos);
    p.frames(vec![], 30);
    assert!(p.app.show_panel);
}

#[test]
fn a_double_click_still_edits_the_text() {
    let mut p = probe();
    let a = id(&p, "Ast A");
    let pos = at(&p, a);
    click(&mut p, pos);
    click(&mut p, pos);
    p.frames(vec![], 30);
    assert_eq!(p.app.edit.as_ref().map(|e| e.id), Some(a));
    assert!(p.app.show_panel);
}

#[test]
fn a_topic_under_the_pane_moves_into_view() {
    let mut p = probe();
    let a = id(&p, "Ast A");
    let right = p.app.canvas_rect.unwrap().right();
    p.app.pan.x += right - 100.0 - at(&p, a).x;
    p.frames(vec![], 2);
    let pos = at(&p, a);
    click(&mut p, pos);
    p.frames(vec![], 30);
    let (r, area) = (p.app.last_layout.as_ref().unwrap().get(a).unwrap().rect, p.app.canvas_rect.unwrap());
    assert!(at(&p, a).x + r.w * p.app.zoom / 2.0 <= area.right() - GAP + 1.0);
}

#[test]
fn an_empty_spot_leaves_the_pane_closed() {
    let mut p = probe();
    let spot = empty(&p);
    click(&mut p, spot);
    p.frames(vec![], 30);
    assert!(!p.app.show_panel);
    // Punkt und gleich danach ins Leere: nichts mehr zu zeigen
    let pos = at(&p, id(&p, "Ast A"));
    click(&mut p, pos);
    click(&mut p, spot);
    p.frames(vec![], 30);
    assert!(!p.app.show_panel);
}

#[test]
fn it_waits_for_the_button_to_be_released() {
    let mut p = probe();
    let pos = at(&p, id(&p, "Ast A"));
    click(&mut p, pos);
    p.frame(vec![Event::PointerButton { pos, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE }]);
    p.frames(vec![], 20);
    assert!(!p.app.show_panel);
    p.frame(vec![Event::PointerButton { pos, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE }]);
    p.frames(vec![], 20);
    assert!(p.app.show_panel);
}

#[test]
fn switched_off_or_in_full_screen_nothing_opens() {
    let mut p = probe();
    p.app.beh.pane_on_click = false;
    let pos = at(&p, id(&p, "Ast A"));
    click(&mut p, pos);
    p.frames(vec![], 30);
    assert!(!p.app.show_panel);
    p.app.beh.pane_on_click = true;
    p.app.zen = true;
    p.frames(vec![], 10);
    let pos = at(&p, id(&p, "Ast B"));
    click(&mut p, pos);
    p.frames(vec![], 30);
    assert!(!p.app.show_panel);
}

#[test]
fn relation_and_title_block_show_theirs() {
    let mut p = probe();
    p.app.pick_arrow(0);
    let ctx = p.ctx.clone();
    p.app.show_pane_soon(&ctx);
    p.frames(vec![], 30);
    assert!(p.app.show_panel && p.app.picked_arrow().is_some());

    let mut p = probe();
    p.app.exec("style.paper", json!({"titleBlock": {"on": true}}));
    p.app.run("view.fit");
    p.step = 0.25;
    p.frames(vec![], 20);
    p.step = 0.05;
    let cell = p.app.tb_cells.first().expect("Schriftkopf gezeichnet").0.center();
    click(&mut p, cell);
    p.frames(vec![], 40);
    assert!(p.app.show_panel && p.app.tb_tools);
    let area = p.app.canvas_rect.unwrap();
    assert!(p.app.tb_cells.iter().all(|c| c.0.right() <= area.right()), "die Leiste verdeckt den Schriftkopf");
}

#[test]
fn a_row_in_the_outline_shows_the_pane() {
    let mut p = probe();
    p.app.view = View::Outline;
    p.frames(vec![], 20);
    let area = p.app.dev.center.unwrap();
    // eine Zeile suchen, ohne ihre Lage zu kennen
    let mut y = area.top() + 30.0;
    while !p.app.show_panel && y < area.bottom() {
        click(&mut p, pos2(area.center().x, y));
        p.frames(vec![], 10);
        y += 20.0;
    }
    assert!(p.app.show_panel);
}

#[test]
fn a_click_on_an_empty_spot_hides_the_pane_and_the_map_stays() {
    let mut p = probe();
    let (a, b) = (id(&p, "Ast A"), id(&p, "Ast B"));
    let pos = at(&p, a);
    click(&mut p, pos);
    p.frames(vec![], 30);
    assert!(p.app.show_panel);
    let (spot, before) = (empty(&p), at(&p, a));
    click(&mut p, spot);
    assert!(p.app.show_panel, "erst abwarten, ob ein Doppelklick folgt");
    p.frames(vec![], 30);
    assert!(!p.app.show_panel);
    assert!(at(&p, a).distance(before) < 1.0);
    // gleich danach etwas anderes angeklickt: die Leiste bleibt durchgehend offen
    click(&mut p, pos);
    p.frames(vec![], 30);
    let other = at(&p, b);
    click(&mut p, spot);
    click(&mut p, other);
    for _ in 0..30 {
        p.frame(vec![]);
        assert!(p.app.show_panel);
    }
}

#[test]
fn hiding_can_be_switched_off_and_spares_a_pane_opened_by_hand() {
    let mut p = probe();
    p.app.beh.pane_auto_hide = false;
    let pos = at(&p, id(&p, "Ast A"));
    click(&mut p, pos);
    p.frames(vec![], 30);
    let spot = empty(&p);
    click(&mut p, spot);
    p.frames(vec![], 30);
    assert!(p.app.show_panel && p.app.nothing_selected());
    // später eingeschaltet oder ohne Auswahl selbst geöffnet: sie bleibt
    p.app.beh.pane_auto_hide = true;
    p.frames(vec![], 30);
    assert!(p.app.show_panel);
    p.app.run("view.panel");
    p.frames(vec![], 10);
    p.app.run("view.panel");
    p.frames(vec![], 30);
    assert!(p.app.show_panel);
}

#[test]
fn leaving_a_relation_or_the_title_block_hides_the_pane() {
    let mut p = probe();
    p.app.show_panel = true;
    p.app.pick_arrow(0);
    p.frames(vec![], 30);
    assert!(p.app.show_panel);
    let spot = empty(&p);
    click(&mut p, spot);
    p.frames(vec![], 30);
    assert!(!p.app.show_panel);

    let mut p = probe();
    p.app.deselect();
    p.app.show_panel = true;
    p.app.tb_tools = true;
    p.frames(vec![], 30);
    assert!(p.app.show_panel);
    p.app.close_title_block();
    p.frames(vec![], 30);
    assert!(!p.app.show_panel);
}
