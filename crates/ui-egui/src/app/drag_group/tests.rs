use super::super::headless::app;
use super::*;

const SCREEN: Vec2 = vec2(1600.0, 1200.0);

fn frame(a: &mut Mindfrei, events: Vec<egui::Event>, modifiers: Modifiers) {
    let ctx = a.ctx.clone().unwrap();
    let events = std::iter::once(egui::Event::ModifiersChanged(modifiers)).chain(events).collect();
    let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, SCREEN)), events, ..Default::default() };
    ctx.run_ui(input, |ui| a.canvas(ui)).textures_delta.clear();
}

/// Mitte › Eins (Unter), Zwei, Drei, Vier
fn sample() -> (Mindfrei, [NodeId; 5]) {
    let mut map = Map::new("Mitte");
    let ids = ["Eins", "Zwei", "Drei", "Vier"].map(|t| map.add_child(map.root, t));
    let kid = map.add_child(ids[0], "Unter");
    let mut a = app(map);
    (a.fit_next, a.zoom, a.pan) = (false, 1.0, Vec2::ZERO);
    a.free_move = true;
    frame(&mut a, vec![], Modifiers::NONE);
    (a, [ids[0], ids[1], ids[2], ids[3], kid])
}

fn at(a: &Mindfrei, id: NodeId) -> Pos2 {
    a.last_layout.as_ref().unwrap().get(id).map(|p| Pos2::from(p.rect.center())).unwrap()
}

fn select(a: &mut Mindfrei, ids: &[NodeId]) {
    a.s.sel = ids[0];
    a.multi = ids[1..].iter().copied().collect();
}

/// Zieht an `id` um `by` und liefert, wie weit jeder Punkt aus `watch` gewandert ist.
fn drag(a: &mut Mindfrei, id: NodeId, by: Vec2, modifiers: Modifiers, watch: &[NodeId]) -> Vec<Vec2> {
    let was: Vec<Pos2> = watch.iter().map(|&i| at(a, i)).collect();
    let start = (SCREEN / 2.0).to_pos2() + a.pan + at(a, id).to_vec2() * a.zoom;
    let button = |pos, pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers };
    frame(a, vec![egui::Event::PointerMoved(start), button(start, true)], modifiers);
    frame(a, vec![egui::Event::PointerMoved(start + by / 2.0)], modifiers);
    frame(a, vec![egui::Event::PointerMoved(start + by)], modifiers);
    frame(a, vec![button(start + by, false)], modifiers);
    frame(a, vec![], Modifiers::NONE);
    assert!(a.drag_node.is_none() && a.drag_map.is_none());
    watch.iter().zip(was).map(|(&i, p)| at(a, i) - p).collect()
}

fn near(v: Vec2, to: Vec2) -> bool {
    (v - to).length() < 8.0
}

const UP: Vec2 = vec2(0.0, -260.0);

#[test]
fn the_whole_selection_follows_the_mouse() {
    let (mut a, [one, two, three, four, kid]) = sample();
    // angefasst wird nicht der zuletzt gewählte
    select(&mut a, &[one, two, kid]);
    let d = drag(&mut a, two, UP, Modifiers::NONE, &[one, two, kid, three, four]);
    assert!(d[..3].iter().all(|&v| near(v, UP)), "{d:?}");
    assert!(d[3..].iter().all(|&v| near(v, Vec2::ZERO)), "{d:?}");
    let mut all = a.targets();
    all.sort_unstable();
    assert_eq!(all, [one, two, kid], "die Auswahl bleibt");
    assert_eq!(a.s.undo.len(), 1);
    a.undo();
    assert!(a.s.map.nodes.iter().all(|n| n.offset.is_none()));
}

#[test]
fn a_child_takes_its_selected_parent_along() {
    let (mut a, [one, .., kid]) = sample();
    select(&mut a, &[one, kid]);
    let d = drag(&mut a, kid, UP, Modifiers::NONE, &[one, kid]);
    assert!(d.iter().all(|&v| near(v, UP)), "{d:?}");
    assert!(a.s.map.nodes[kid].offset.is_none());
}

#[test]
fn an_unselected_topic_moves_alone() {
    let (mut a, [one, two, three, ..]) = sample();
    select(&mut a, &[one, two]);
    let d = drag(&mut a, three, -UP, Modifiers::NONE, &[one, two, three]);
    assert!(near(d[0], Vec2::ZERO) && near(d[1], Vec2::ZERO) && near(d[2], -UP), "{d:?}");
    assert_eq!(a.targets(), [three]);
}

#[test]
fn everything_with_the_center() {
    for kind in [crate::model::LayoutKind::Mindmap, crate::model::LayoutKind::Timeline] {
        for mode in [behaviour::RootDrag::Topic, behaviour::RootDrag::Map, behaviour::RootDrag::Canvas] {
            for by_center in [true, false] {
                let (mut a, ids) = sample();
                a.s.map.style.layout = kind;
                a.beh.root_drag = mode;
                frame(&mut a, vec![], Modifiers::NONE);
                let root = a.s.map.root;
                let all: Vec<NodeId> = ids.into_iter().chain([root]).collect();
                select(&mut a, &all);
                let d = drag(&mut a, if by_center { root } else { ids[2] }, vec2(90.0, 120.0), Modifiers::NONE, &all);
                assert!(d.iter().all(|&v| near(v, vec2(90.0, 120.0))), "{kind:?} {by_center} {d:?}");
                assert_eq!((a.pan, a.s.undo.len()), (Vec2::ZERO, 1));
            }
        }
    }
}

#[test]
fn locked_ones_stay() {
    let (mut a, [one, two, three, ..]) = sample();
    a.exec("node.lock", json!({"id": two, "locked": true}));
    frame(&mut a, vec![], Modifiers::NONE);
    select(&mut a, &[one, two, three]);
    let d = drag(&mut a, one, UP, Modifiers::NONE, &[one, two, three]);
    assert!(near(d[0], UP) && near(d[1], Vec2::ZERO) && near(d[2], UP), "{d:?}");
}

#[test]
fn reattaching_takes_all() {
    for free in [true, false] {
        let (mut a, [one, two, three, four, _]) = sample();
        a.free_move = free;
        select(&mut a, &[one, two, three]);
        let by = at(&a, four) - at(&a, two);
        drag(&mut a, two, by, if free { Modifiers::ALT } else { Modifiers::NONE }, &[]);
        assert_eq!(a.s.map.nodes[four].children, [one, two, three], "{free}");
        assert_eq!(a.s.undo.len(), 1);
    }
}

#[test]
fn without_free_position_only_free_topics_move() {
    let (mut a, [one, two, three, ..]) = sample();
    a.free_move = false;
    a.s.map.nodes[two].free = Some((0.0, 250.0));
    a.s.map.nodes[three].free = Some((200.0, 250.0));
    frame(&mut a, vec![], Modifiers::NONE);
    select(&mut a, &[one, two, three]);
    let by = vec2(60.0, 90.0);
    let d = drag(&mut a, two, by, Modifiers::NONE, &[one, two, three]);
    assert!(near(d[0], Vec2::ZERO) && near(d[1], by) && near(d[2], by), "{d:?}");
    // mit Umschalt alles
    let d = drag(&mut a, two, by, Modifiers::SHIFT, &[one, two, three]);
    assert!(d.iter().all(|&v| near(v, by)), "{d:?}");
}
