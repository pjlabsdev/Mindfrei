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

fn why(a: &mut Mindfrei) -> String {
    a.notice.take().map(|n| n.why).unwrap_or_default()
}

/// Zwei Punkte übereinander, so nah wie das Ziehen sie zusammenlässt.
fn stacked() -> (Mindfrei, NodeId, NodeId) {
    let (mut a, ids) = sample();
    let (low, high) = ids.iter().flat_map(|&l| ids.iter().map(move |&h| (l, h))).find(|&(l, h)| l != h && a.s.map.nodes[l].side == a.s.map.nodes[h].side && (at(&a, l).x - at(&a, h).x).abs() < 40.0 && at(&a, l).y > at(&a, h).y).unwrap();
    let gap = at(&a, high) - at(&a, low);
    drag(&mut a, low, vec2(0.0, gap.y), Modifiers::NONE, &[low]);
    a.notice = None;
    (a, low, high)
}

#[test]
fn a_blocked_drag_says_what_is_in_the_way() {
    let (mut a, low, high) = stacked();
    let steps = a.s.undo.len();
    let d = drag(&mut a, low, vec2(0.0, -30.0), Modifiers::NONE, &[low, high]);
    assert!(d.iter().all(|v| v.length() < 0.01), "{d:?}");
    assert_eq!(a.s.undo.len(), steps, "nichts bewegt, kein Schritt");
    assert_eq!(why(&mut a), "Ein anderer Punkt ist im Weg.");
    // wer nur ein wenig wackelt, wollte klicken
    drag(&mut a, low, vec2(0.0, -7.0), Modifiers::NONE, &[low]);
    assert_eq!(why(&mut a), "");
}

#[test]
fn without_free_position_a_drop_in_the_open_says_how_to_move() {
    let (mut a, [one, .., kid]) = sample();
    a.free_move = false;
    for id in [kid, one] {
        let out = if at(&a, id).x < 0.0 { -200.0 } else { 200.0 };
        let map = a.s.map.clone();
        drag(&mut a, id, vec2(out, -300.0), Modifiers::NONE, &[id]);
        assert_eq!(a.s.map, map);
        assert!(why(&mut a).starts_with("Dafür auf einem anderen Punkt loslassen"), "{}", a.status);
    }
    // auf die andere Seite geht es weiter ohne Hinweis
    let other = -2.0 * at(&a, one).x;
    let side = a.s.map.nodes[one].side;
    drag(&mut a, one, vec2(other, -300.0), Modifiers::NONE, &[one]);
    assert_ne!(a.s.map.nodes[one].side, side);
    assert_eq!(why(&mut a), "");
}

#[test]
fn a_dragged_topic_continues_behind_another() {
    for grid in [false, true] {
        let (mut a, low, high) = stacked();
        a.s.map.style.grid_setup.snap = grid;
        let step = a.s.map.style.grid_setup.step();
        let up = at(&a, high).y - at(&a, low).y;
        // der Zeiger steht auf dem anderen Punkt: davor anhalten
        let d = drag(&mut a, low, vec2(0.0, up), Modifiers::NONE, &[low, high]);
        assert!(d[0].length() < step && d[1].length() < 0.01, "{grid} {d:?}");
        // weiter oben ist frei: Der Punkt kommt dort an, wo der Zeiger ist, der andere bleibt liegen
        let far = up - 400.0;
        let d = drag(&mut a, low, vec2(0.0, far), Modifiers::NONE, &[low, high]);
        assert!((d[0].y - far).abs() <= if grid { step } else { 8.0 } && d[1].length() < 0.01, "{grid} {d:?}");
        a.undo();
        frame(&mut a, vec![], Modifiers::NONE);
        assert!(at(&a, low).y > at(&a, high).y);
    }
}

/// Taste, mit der das Ziehen kopiert
const COPY: Modifiers = if cfg!(target_os = "macos") { Modifiers::ALT } else { Modifiers { ctrl: true, ..Modifiers::COMMAND } };

#[test]
fn dragging_with_the_copy_key_leaves_the_originals() {
    let (mut a, [one, two, three, four, kid]) = sample();
    select(&mut a, &[one, two]);
    let was = [one, two].map(|i| at(&a, i));
    let nodes = a.s.map.preorder().len();
    drag(&mut a, one, UP, COPY, &[one, two, three, four]);
    assert_eq!(a.s.map.preorder().len(), nodes + 3, "zwei Punkte und ein Unterpunkt");
    assert!([one, two, kid].iter().all(|&i| a.s.map.nodes[i].offset.is_none()));
    let new = a.targets_in_order();
    assert!(new.len() == 2 && !new.contains(&one) && !new.contains(&two), "die Kopien sind ausgewählt");
    for (&n, was) in new.iter().zip(was) {
        assert!((at(&a, n) - was - UP).length() < 12.0, "{:?} statt {:?}", at(&a, n), was + UP);
    }
    assert_eq!(a.s.undo.len(), 1);
    a.undo();
    assert_eq!(a.s.map.preorder().len(), nodes);
}

#[test]
fn without_free_places_the_copy_hangs_under_the_target() {
    let (mut a, [one, two, ..]) = sample();
    a.free_move = false;
    let by = at(&a, two) - at(&a, one);
    drag(&mut a, one, by, COPY, &[]);
    assert_eq!(a.s.map.nodes[one].parent, Some(a.s.map.root));
    let copy = a.s.map.nodes[two].children[0];
    assert_eq!((a.s.map.nodes[copy].text.as_str(), a.s.sel), ("Eins", copy));
}

#[test]
fn the_center_exists_only_once() {
    let (mut a, _) = sample();
    let nodes = a.s.map.preorder().len();
    let root = a.s.map.root;
    drag(&mut a, root, UP, COPY, &[]);
    assert_eq!(a.s.map.preorder().len(), nodes);
}

#[test]
fn shift_keeps_the_line() {
    let (mut a, [one, ..]) = sample();
    assert!(a.free_move);
    frame(&mut a, vec![], Modifiers::NONE);
    select(&mut a, &[one]);
    let d = drag(&mut a, one, vec2(20.0, 130.0), Modifiers::SHIFT, &[one]);
    assert!(d[0].x.abs() < 0.5 && d[0].y > 100.0, "{d:?}");
}
