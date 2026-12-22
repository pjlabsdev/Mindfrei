//! Zentrales Thema allein verschieben und ganze Map verschieben.

use super::*;
use crate::layout::{compute, Layout};

fn sample() -> (Session, NodeId, NodeId) {
    let mut m = Map::new("Mitte");
    let a = m.add_child(m.root, "A");
    m.add_child(a, "A1");
    let f = m.add_child(m.root, "Frei");
    m.nodes[f].free = Some((300.0, 200.0));
    m.nodes[a].summary = Some("Summe".into());
    (Session::new(m), a, f)
}

fn lay(s: &Session) -> Layout {
    compute(&s.map, s.map.style.layout, &|_, _| (80.0, 30.0))
}

fn at(l: &Layout, id: NodeId) -> (f32, f32) {
    let r = l.get(id).unwrap().rect;
    (r.x, r.y)
}

#[test]
fn center_moves_without_its_branches() {
    let (mut s, a, f) = sample();
    let root = s.map.root;
    let before = lay(&s);
    s.execute("node.move", json!({"id": root, "dx": -120.0, "dy": -90.0})).unwrap();
    let after = lay(&s);
    assert_eq!(at(&after, root), (at(&before, root).0 - 120.0, at(&before, root).1 - 90.0));
    assert_eq!((at(&after, a), at(&after, f)), (at(&before, a), at(&before, f)));
    assert_eq!(after.anchor, before.anchor, "freie Themen behalten ihren Bezugspunkt");
    assert!(after.bounds.x <= at(&after, root).0);
    // die Lage übersteht Speichern und Laden
    let again = crate::mm::parse(&crate::mm::write(&s.map)).unwrap();
    assert_eq!(again.nodes[again.root].offset, Some((-120.0, -90.0)));
    s.execute("node.resetPosition", json!({"id": root, "only": true})).unwrap();
    assert_eq!(at(&lay(&s), root), at(&before, root));
}

#[test]
fn whole_map_moves_together() {
    let (mut s, a, f) = sample();
    let root = s.map.root;
    let before = lay(&s);
    s.execute("map.move", json!({"dx": 50.0, "dy": 20.0})).unwrap();
    s.execute("map.move", json!({"dx": 10.0, "dy": 0.0})).unwrap();
    let after = lay(&s);
    for id in [root, a, f] {
        let (x, y) = at(&before, id);
        assert_eq!(at(&after, id), (x + 60.0, y + 20.0));
    }
    assert_eq!((after.anchor.0 - before.anchor.0, after.anchor.1 - before.anchor.1), (60.0, 20.0));
    assert_eq!(after.summaries[0].at - before.summaries[0].at, 60.0);
    assert_eq!(after.summaries[0].span.0 - before.summaries[0].span.0, 20.0);
    let again = crate::mm::parse(&crate::mm::write(&s.map)).unwrap();
    assert_eq!(again.shift(), (60.0, 20.0));
    // eine Kopie des zentralen Themas nimmt die Verschiebung nicht mit
    s.execute("edit.copy", json!({"id": root})).unwrap();
    let id = s.execute("edit.paste", json!({"id": a})).unwrap()["id"].as_u64().unwrap() as usize;
    assert!(s.map.nodes[id].prop(crate::model::P_MAP_SHIFT).is_none());
    s.execute("node.resetPosition", json!({"all": true})).unwrap();
    assert_eq!(s.map.shift(), (0.0, 0.0));
}

#[test]
fn center_belongs_to_axis_layouts() {
    for k in LayoutKind::ALL {
        let (mut s, a, _) = sample();
        s.map.style.layout = k;
        let root = s.map.root;
        let before = lay(&s);
        s.execute("node.move", json!({"id": root, "dx": 40.0, "dy": -30.0})).unwrap();
        let after = lay(&s);
        let (r, b) = (at(&before, root), at(&before, a));
        assert_eq!(at(&after, root), (r.0 + 40.0, r.1 - 30.0), "{}", k.id());
        let want = if k.center_moves_alone() { b } else { (b.0 + 40.0, b.1 - 30.0) };
        assert_eq!(at(&after, a), want, "{}", k.id());
    }
}
