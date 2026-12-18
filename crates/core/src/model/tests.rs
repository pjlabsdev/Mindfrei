use super::*;

#[test]
fn every_direction_reaches_its_direction() {
    for kind in LayoutKind::ALL {
        for dir in Direction::ALL {
            assert_eq!(kind.with_direction(dir).direction(), Some(dir), "{kind:?} → {dir:?}");
        }
        if let Some(d) = kind.direction() {
            assert_eq!(kind.with_direction(d), kind, "{kind:?} bleibt");
        }
    }
    assert_eq!(LayoutKind::TreeUp.with_direction(Direction::Down), LayoutKind::Tree);
    assert_eq!(LayoutKind::Mindmap.with_direction(Direction::Up), LayoutKind::OrgUp);
}

#[test]
fn add_remove_and_compact() {
    let mut m = Map::new("Root");
    let a = m.add_child(m.root, "A");
    let b = m.add_child(m.root, "B");
    assert_ne!(m.nodes[a].side, m.nodes[b].side);
    let a1 = m.add_child(a, "A1");
    let _a2 = m.add_sibling(a1, "A2").unwrap();
    assert_eq!(m.count(), 5);
    m.remove(a);
    assert_eq!(m.count(), 2);
    m.compact();
    assert_eq!(m.nodes.len(), 2);
    assert_eq!(m.nodes[1].text, "B");
}

#[test]
fn reparent_rejects_cycles() {
    let mut m = Map::new("Root");
    let a = m.add_child(m.root, "A");
    let a1 = m.add_child(a, "A1");
    assert!(!m.reparent(a, a1));
    let b = m.add_child(m.root, "B");
    assert!(m.reparent(a1, b));
    assert_eq!(m.nodes[b].children, vec![a1]);
}
