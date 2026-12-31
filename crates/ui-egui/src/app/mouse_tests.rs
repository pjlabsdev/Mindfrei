//! Auswählen, Ziehen und Tippen auf der Map, wie man es aus Word und PowerPoint kennt.

use super::buttons::Probe;
use super::*;
use egui::{Event, Key, Modifiers, PointerButton};

fn key(key: Key, modifiers: Modifiers) -> Event {
    Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers }
}

/// Mitte › Ast A (A1, A2), Ast B (B1 › B1a), Beziehung A1 → B1
fn probe() -> Probe {
    let mut p = Probe::new(0);
    p.app.show_panel = false;
    p.app.free_move = true;
    p.app.marquee_select = true;
    p.frames(vec![], 6);
    p
}

fn id(p: &Probe, text: &str) -> NodeId {
    p.app.s.map.preorder().into_iter().find(|&i| p.app.s.map.nodes[i].text == text).unwrap()
}

fn at(p: &Probe, id: NodeId) -> Pos2 {
    let r = p.app.last_layout.as_ref().unwrap().get(id).unwrap().rect;
    let (x, y) = r.center();
    p.app.canvas_rect.unwrap().center() + p.app.pan + vec2(x, y) * p.app.zoom
}

fn empty(p: &Probe) -> Pos2 {
    p.app.canvas_rect.unwrap().left_top() + vec2(40.0, 40.0)
}

fn button(pos: Pos2, pressed: bool, modifiers: Modifiers) -> Event {
    Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers }
}

fn click(p: &mut Probe, pos: Pos2, m: Modifiers) {
    p.frame(vec![Event::ModifiersChanged(m), Event::PointerMoved(pos)]);
    p.frame(vec![button(pos, true, m)]);
    p.frame(vec![button(pos, false, m)]);
    p.frame(vec![Event::ModifiersChanged(Modifiers::NONE)]);
    // sonst zählt der nächste Klick als Doppelklick
    p.frames(vec![], 4);
}

/// Drücken und ziehen, ohne loszulassen.
fn pull(p: &mut Probe, from: Pos2, to: Pos2) {
    p.frame(vec![Event::PointerMoved(from)]);
    p.frame(vec![button(from, true, Modifiers::NONE)]);
    for i in 1..=4 {
        p.frame(vec![Event::PointerMoved(from + (to - from) * (i as f32 / 4.0))]);
    }
}

fn release(p: &mut Probe, pos: Pos2) {
    p.frame(vec![button(pos, false, Modifiers::NONE)]);
    p.frames(vec![], 4);
}

fn chosen(p: &Probe) -> Vec<NodeId> {
    let mut v = if p.app.no_topic() { vec![] } else { p.app.targets() };
    v.sort_unstable();
    v
}

#[test]
fn adding_to_an_empty_selection_leaves_the_center_out() {
    for m in [Modifiers::COMMAND, Modifiers::SHIFT] {
        let mut p = probe();
        let (a1, b) = (id(&p, "A1"), id(&p, "Ast B"));
        let spot = empty(&p);
        click(&mut p, spot, Modifiers::NONE);
        assert!(chosen(&p).is_empty());
        let (q, r) = (at(&p, a1), at(&p, b));
        click(&mut p, q, m);
        assert_eq!(chosen(&p), [a1], "{m:?}");
        click(&mut p, r, m);
        assert_eq!(chosen(&p).len(), 2);
    }
}

#[test]
fn a_frame_selects_topics_instead_of_the_relation() {
    let mut p = probe();
    p.app.pick_arrow(0);
    p.frames(vec![], 2);
    let a = p.app.canvas_rect.unwrap();
    let (from, to) = (a.left_top() + vec2(8.0, 8.0), a.right_bottom() - vec2(30.0, 30.0));
    pull(&mut p, from, to);
    release(&mut p, to);
    assert_eq!(chosen(&p).len(), p.app.s.map.count());
    assert!(p.app.sel_arrow.is_none());
    // ein leerer Rahmen hebt die Auswahl auf
    pull(&mut p, from, from + vec2(20.0, 15.0));
    release(&mut p, from + vec2(20.0, 15.0));
    assert!(chosen(&p).is_empty());
}

#[test]
fn select_all_after_a_relation_means_the_topics() {
    let mut p = probe();
    p.app.pick_arrow(0);
    p.frames(vec![], 2);
    p.app.run("edit.selectAll");
    assert!(p.app.picked_arrow().is_none());
    assert_eq!(chosen(&p).len(), p.app.s.map.count());
}

#[test]
fn arrow_keys_and_hits_leave_one_topic_selected() {
    let mut p = probe();
    p.app.run("edit.selectAll");
    p.frame(vec![key(Key::ArrowDown, Modifiers::NONE)]);
    assert_eq!(p.app.targets().len(), 1);
    p.app.run("edit.selectAll");
    p.app.search = "B1".into();
    p.app.run_search();
    p.app.run("find.next");
    assert_eq!(p.app.targets(), [id(&p, "B1")]);
}

#[test]
fn escape_puts_a_dragged_topic_back() {
    let mut p = probe();
    let a1 = id(&p, "A1");
    let from = at(&p, a1);
    let (map, steps, sel) = (p.app.s.map.clone(), p.app.s.undo.len(), a1);
    for free in [true, false] {
        p.app.free_move = free;
        pull(&mut p, from, from + vec2(60.0, 130.0));
        assert!(p.app.drag_node.is_some());
        p.frame(vec![key(Key::Escape, Modifiers::NONE)]);
        assert!(!p.app.dragging());
        p.frame(vec![Event::PointerMoved(from + vec2(90.0, 150.0))]);
        release(&mut p, from + vec2(90.0, 150.0));
        assert_eq!(p.app.s.undo.len(), steps);
        assert!(p.app.s.map.nodes[a1].offset == map.nodes[a1].offset && p.app.s.map.nodes[a1].parent == map.nodes[a1].parent);
        assert_eq!(p.app.s.sel, sel);
    }
}

#[test]
fn a_dragged_topic_replaces_the_picked_relation() {
    let mut p = probe();
    p.app.pick_arrow(0);
    p.frames(vec![], 2);
    let a2 = id(&p, "A2");
    let from = at(&p, a2);
    pull(&mut p, from, from + vec2(40.0, 90.0));
    release(&mut p, from + vec2(40.0, 90.0));
    p.app.run("node.delete");
    assert!(!p.app.s.map.nodes[a2].alive && p.app.s.map.arrows.len() == 1);
}

#[test]
fn escape_puts_a_bent_line_back() {
    let mut p = probe();
    p.app.pick_arrow(0);
    p.frames(vec![], 4);
    let before = (p.app.s.map.arrows[0].bend, p.app.s.map.arrows[0].look.clone());
    // Biegepunkt in der Mitte der Beziehung
    let layout = p.app.last_layout.clone().unwrap();
    let c = route::arrow_curve(&layout, &p.app.s.map, 0).unwrap();
    let screen = p.app.canvas_rect.unwrap().center() + p.app.pan;
    let mut hit = false;
    for t in (2..=18).map(|i| i as f32 / 20.0) {
        let u = 1.0 - t;
        let w = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
        let (x, y) = c.iter().zip(w).fold((0.0, 0.0), |a, (p, w)| (a.0 + p.0 * w, a.1 + p.1 * w));
        let q = screen + vec2(x, y) * p.app.zoom;
        pull(&mut p, q, q + vec2(30.0, 60.0));
        hit = p.app.drag_bend.is_some();
        if hit {
            break;
        }
        p.frame(vec![key(Key::Escape, Modifiers::NONE)]);
        release(&mut p, q);
        p.app.pick_arrow(0);
        p.frames(vec![], 2);
    }
    assert!(hit, "kein Biegepunkt gefunden");
    assert_ne!(before.0, p.app.s.map.arrows[0].bend);
    p.frame(vec![key(Key::Escape, Modifiers::NONE)]);
    assert_eq!(before, (p.app.s.map.arrows[0].bend, p.app.s.map.arrows[0].look.clone()));
    assert_eq!(p.app.sel_arrow, Some(0), "die Beziehung bleibt ausgewählt");
}

/// Tippen auf einem ausgewählten Punkt schreibt in der getippten Reihenfolge, auch wenn die
/// Schreibmarke im vorigen Punkt am Anfang stand.
#[test]
fn typing_starts_behind_the_first_letter() {
    let mut p = probe();
    let (a1, a2) = (id(&p, "A1"), id(&p, "A2"));
    p.app.start_edit(a1, false, None);
    p.frames(vec![], 3);
    p.frame(vec![key(Key::Home, Modifiers::NONE)]);
    p.frame(vec![key(Key::Enter, Modifiers::NONE)]);
    assert!(p.app.edit.is_none());
    p.app.s.sel = a2;
    p.frames(vec![], 2);
    for t in ["N", "e", "u"] {
        p.frame(vec![Event::Text(t.into())]);
    }
    p.frame(vec![key(Key::Enter, Modifiers::NONE)]);
    assert_eq!(p.app.s.map.nodes[a2].text, "Neu");
    // beim Bearbeiten steht sie am Ende
    p.frames(vec![], 2);
    p.frame(vec![key(Key::F2, Modifiers::NONE)]);
    p.frames(vec![], 2);
    p.frame(vec![Event::Text("!".into())]);
    p.frame(vec![key(Key::Enter, Modifiers::NONE)]);
    assert_eq!(p.app.s.map.nodes[a2].text, "Neu!");
}

/// Doppelklick auf ein Register blendet das Menüband aus und wieder ein, auch auf dem offenen Register.
#[test]
fn double_click_on_a_tab_toggles_the_ribbon() {
    for name in ["Start", "Ansicht"] {
        let mut p = probe();
        for collapsed in [true, false] {
            let (_, texts) = p.frames(vec![], 6);
            let at = texts.iter().find(|(r, t)| t == name && r.top() < 80.0).unwrap().0.center();
            p.step = 0.05;
            p.frame(vec![Event::PointerMoved(at)]);
            for pressed in [true, false, true, false] {
                p.frame(vec![button(at, pressed, Modifiers::NONE)]);
            }
            p.step = 0.25;
            assert_eq!(p.app.ribbon_collapsed, collapsed, "{name}");
        }
    }
}

/// „Suchen und Ersetzen“ wie in Word: Ersetzen geht danach zum nächsten Treffer.
#[test]
fn replace_moves_on_to_the_next_match() {
    let mut p = probe();
    let (a1, a2) = (id(&p, "A1"), id(&p, "A2"));
    p.app.replace_case = true;
    p.app.s.sel = id(&p, "Ast B");
    p.app.replace = Some(("Ast".into(), "Zweig".into()));
    p.frames(vec![], 4);
    let press = |p: &mut Probe, name: &str| {
        let (_, texts) = p.frames(vec![], 3);
        let at = texts.iter().rev().find(|(_, t)| t == name).unwrap().0.center();
        click(p, at, Modifiers::NONE);
    };
    let name = |p: &Probe| p.app.s.map.nodes[p.app.s.sel].text.clone();
    press(&mut p, "Weitersuchen");
    assert_eq!(name(&p), "Ast A", "nach dem letzten Treffer wieder von vorn");
    press(&mut p, "Ersetzen");
    assert_eq!(name(&p), "Ast B");
    press(&mut p, "Ersetzen");
    assert_eq!(name(&p), "Zweig B", "kein Treffer mehr: der Punkt bleibt ausgewählt");
    assert!(p.app.s.map.nodes[a1].text == "A1" && p.app.s.map.nodes[a2].text == "A2");
    assert_eq!(p.app.s.map.preorder().into_iter().filter(|&i| p.app.s.map.nodes[i].text.starts_with("Zweig")).count(), 2);
}

/// Wie in Word: Über den Rand gezogen läuft die Fläche mit, der Punkt bleibt am Zeiger.
#[test]
fn dragging_over_the_edge_scrolls() {
    let mut p = probe();
    let a = id(&p, "Ast A");
    let from = at(&p, a);
    let area = p.app.canvas_rect.unwrap();
    let to = pos2(area.right() + 20.0, from.y + 150.0);
    pull(&mut p, from, to);
    let pan = p.app.pan;
    p.frames(vec![], 20);
    assert!(p.app.pan.x < pan.x - 50.0, "{pan:?} → {:?}", p.app.pan);
    assert!((p.app.pan.y - pan.y).abs() < 1.0);
    assert!((at(&p, a) - to).length() < 25.0, "{:?} statt {to:?}", at(&p, a));
    release(&mut p, to);
    let rest = p.app.pan;
    p.frames(vec![], 10);
    assert_eq!(p.app.pan, rest);
}

/// Der Auswahlrahmen beginnt nach dem Mitlaufen noch an derselben Stelle der Map.
#[test]
fn a_selection_frame_grows_while_scrolling() {
    let mut p = probe();
    let from = empty(&p);
    let area = p.app.canvas_rect.unwrap();
    let pan = p.app.pan;
    let to = area.center_bottom() + vec2(0.0, 30.0);
    pull(&mut p, from, to);
    p.frames(vec![], 10);
    assert!(p.app.pan.y < pan.y - 20.0);
    assert!((p.app.marquee.unwrap() - from - (p.app.pan - pan)).length() < 1.0);
}

/// In einem Fenster, in dem von der Arbeitsfläche kaum etwas bleibt, stürzte das Ziehen ab.
#[test]
fn dragging_works_on_a_sliver_of_canvas() {
    let mut p = probe();
    let from = empty(&p);
    pull(&mut p, from, from + vec2(30.0, 30.0));
    let ctx = p.ctx.clone();
    for (w, h) in [(20.0, 300.0), (300.0, 20.0), (4.0, 4.0), (0.0, 0.0)] {
        p.app.scroll_at_edge(&ctx, Rect::from_min_size(from, vec2(w, h)));
    }
}

fn right(p: &mut Probe, pos: Pos2) {
    p.frame(vec![Event::PointerMoved(pos)]);
    for pressed in [true, false] {
        p.frame(vec![Event::PointerButton { pos, button: PointerButton::Secondary, pressed, modifiers: Modifiers::NONE }]);
    }
    p.frames(vec![], 4);
}

/// Mitten im Schreiben an einen anderen Punkt, ins Leere oder auf eine Beziehung mit rechts: Der
/// Text gehört dem alten Punkt, das Menü dem angeklickten.
#[test]
fn a_right_click_elsewhere_ends_writing_first() {
    let mut p = probe();
    let (a1, b) = (id(&p, "A1"), id(&p, "Ast B"));
    for (n, spot) in [at(&p, b), empty(&p)].into_iter().enumerate() {
        p.app.s.sel = a1;
        p.app.start_edit(a1, false, None);
        p.frames(vec![], 3);
        p.frame(vec![Event::Text(format!("neu{n}"))]);
        let spot = if n == 0 { at(&p, b) } else { spot };
        right(&mut p, spot);
        assert!(p.app.edit.is_none() && p.app.s.map.nodes[a1].text.contains(&format!("neu{n}")));
        assert!(egui::Popup::is_any_open(&p.ctx));
        if n == 0 {
            assert_eq!(p.app.s.sel, b);
        }
        p.frames(vec![key(Key::Escape, Modifiers::NONE)], 4);
        assert!(!egui::Popup::is_any_open(&p.ctx));
    }
}

/// Ein Rechtsklick mitten im Ziehen oder im Auswahlrahmen lässt nichts Halbes zurück.
#[test]
fn a_right_click_while_dragging_leaves_nothing_behind() {
    let mut p = probe();
    let a1 = id(&p, "A1");
    let from = at(&p, a1);
    pull(&mut p, from, from + vec2(60.0, 40.0));
    right(&mut p, from + vec2(60.0, 40.0));
    release(&mut p, from + vec2(60.0, 40.0));
    assert!(p.app.drag_node.is_none() && p.app.drag_group.is_empty());
    p.frames(vec![key(Key::Escape, Modifiers::NONE)], 4);
    let e = empty(&p);
    pull(&mut p, e, e + vec2(80.0, 60.0));
    right(&mut p, e + vec2(80.0, 60.0));
    release(&mut p, e + vec2(80.0, 60.0));
    assert!(p.app.marquee.is_none());
}

/// Ein eben angelegter Punkt ohne Text verschwindet, gleich mit welcher Taste man wohin klickt.
#[test]
fn an_empty_new_topic_goes_when_clicking_elsewhere() {
    for (left, topic) in [(true, true), (false, true), (true, false), (false, false)] {
        let mut p = probe();
        let (a1, b) = (id(&p, "A1"), id(&p, "Ast B"));
        p.app.s.sel = a1;
        let count = p.app.s.map.count();
        p.app.run("node.child");
        p.frames(vec![], 6);
        assert!(p.app.edit.is_some() && p.app.s.map.count() == count + 1);
        let spot = if topic { at(&p, b) } else { empty(&p) };
        if left {
            click(&mut p, spot, Modifiers::NONE);
        } else {
            right(&mut p, spot);
        }
        assert!(p.app.edit.is_none() && p.app.s.map.count() == count, "links {left}, Punkt {topic}");
        if topic {
            assert_eq!(p.app.s.sel, b);
        } else if left {
            assert!(chosen(&p).is_empty());
        }
    }
}

/// Dasselbe in Gliederung und Gantt: Der angeklickte Punkt ist danach ausgewählt, der neue ohne Text
/// weg und Geschriebenes übernommen.
#[test]
fn a_click_on_another_row_while_writing() {
    for view in [View::Outline, View::Gantt] {
        for (left, text) in [(true, ""), (false, ""), (true, "neu"), (false, "neu")] {
            let mut p = probe();
            let (a1, b) = (id(&p, "A1"), id(&p, "Ast B"));
            for (i, n) in [a1, b].into_iter().enumerate() {
                p.app.exec("node.task", json!({"id": n, "start": format!("2026-03-0{}", i + 2), "end": "2026-03-20"}));
            }
            p.app.view = view;
            p.app.s.sel = a1;
            p.frames(vec![], 6);
            let count = p.app.s.map.count();
            p.app.run("node.sibling");
            p.frames(vec![], 6);
            assert!(p.app.edit.is_some());
            if !text.is_empty() {
                p.frame(vec![Event::Text(text.into())]);
            }
            let row = p.app.dropped.spots.iter().find(|s| s.0 == b).expect("Zeile").1;
            let spot = pos2(row.left() + 60.0, row.center().y);
            if left {
                click(&mut p, spot, Modifiers::NONE);
            } else {
                right(&mut p, spot);
            }
            let written = p.app.s.map.nodes.iter().any(|n| n.alive && n.text == "neu");
            assert_eq!((p.app.edit.is_some(), p.app.s.sel, p.app.s.map.count(), written), (false, b, count + text.len().min(1), !text.is_empty()), "Gliederung {}, links {left} {text}", view == View::Outline);
        }
    }
}

/// Eine Beschriftung (Callout) wird geschrieben und ein anderer Punkt angeklickt: Er bleibt ausgewählt.
#[test]
fn a_click_on_another_topic_while_writing_a_callout() {
    for left in [true, false] {
        let mut p = probe();
        let (a1, b) = (id(&p, "A1"), id(&p, "Ast B"));
        p.app.exec("node.callout", json!({"id": a1, "text": "alt"}));
        p.frames(vec![], 4);
        p.app.start_label_edit(a1, label_edit::LabelKind::Callout);
        p.frames(vec![], 3);
        p.frame(vec![Event::Text("neu".into())]);
        let spot = at(&p, b);
        if left {
            click(&mut p, spot, Modifiers::NONE);
        } else {
            right(&mut p, spot);
        }
        assert_eq!((p.app.label_edit.is_none(), p.app.s.sel), (true, b), "links {left}");
        assert!(p.app.s.map.nodes[a1].callout.as_deref().is_some_and(|t| t.contains("neu")));
    }
}
