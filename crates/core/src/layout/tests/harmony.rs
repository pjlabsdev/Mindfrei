//! Ruhiges Bild: gerade Äste, gemeinsame Spalten, gleiche Schritte, Flächen hinter ihren Punkten.

use super::*;

/// Hauptäste mit so vielen Unterpunkten, wie angegeben.
fn tree(leaves: &[usize]) -> Map {
    let mut m = Map::new("Mitte");
    for &n in leaves {
        let b = m.add_child(m.root, "Ast");
        for _ in 0..n {
            m.add_child(b, "Punkt");
        }
    }
    m
}

fn size(id: NodeId, d: usize) -> (f32, f32) {
    match d {
        0 => (150.0, 40.0),
        1 => (70.0 + (id % 3) as f32 * 20.0, 30.0),
        _ => (60.0, 22.0),
    }
}

#[test]
fn middle_branch_leaves_straight() {
    let m = tree(&[1, 3, 5]);
    for kind in [LayoutKind::Logic, LayoutKind::Left, LayoutKind::Mindmap, LayoutKind::Clockwise, LayoutKind::Radial, LayoutKind::BracketRight, LayoutKind::OrgChart, LayoutKind::OrgUp] {
        let l = compute(&m, kind, &size);
        for &b in &m.nodes[m.root].children {
            let kids = &m.nodes[b].children;
            if kids.len() == 5 && matches!(kind, LayoutKind::OrgChart | LayoutKind::OrgUp) {
                // so viele Blätter hängen als Liste
                continue;
            }
            let mid = l.get(kids[kids.len() / 2]).unwrap();
            if kind.brackets() {
                assert!((mid.rect.center().1 - l.get(b).unwrap().rect.center().1).abs() < 0.01, "{kind:?}");
                continue;
            }
            let (p, q) = crate::route::edge_points(l.get(b).unwrap(), mid, m.style.shape).unwrap();
            let off = if matches!(mid.dir, Dir::Down | Dir::Up) { p.0 - q.0 } else { p.1 - q.1 };
            assert!(off.abs() < 0.01, "{kind:?}: Ast mit {} Punkten knickt um {off}", kids.len());
        }
    }
}

#[test]
fn siblings_share_a_column() {
    let m = tree(&[2, 2, 2, 2]);
    let l = compute(&m, LayoutKind::Logic, &size);
    let x: Vec<f32> = m.nodes[m.root].children.iter().map(|&b| l.get(m.nodes[b].children[0]).unwrap().rect.x).collect();
    assert!(x.iter().all(|v| *v == x[0]), "{x:?}");
    // ein sehr langer Text schiebt die anderen nicht hinaus
    let long = m.nodes[m.root].children[1];
    let l = compute(&m, LayoutKind::Logic, &|id, d| if id == long { (600.0, 30.0) } else { size(id, d) });
    let first = m.nodes[m.root].children[0];
    assert!(l.get(m.nodes[first].children[0]).unwrap().rect.x < l.get(long).unwrap().rect.right());
    // Zeilen: die n-ten Unterpunkte stehen untereinander
    let l = compute(&m, LayoutKind::Rows, &size);
    for n in 0..2 {
        let x: Vec<f32> = m.nodes[m.root].children.iter().map(|&b| l.get(m.nodes[b].children[n]).unwrap().rect.x).collect();
        assert!(x.iter().all(|v| (v - x[0]).abs() < 0.01), "{x:?}");
    }
}

#[test]
fn last_level_of_the_org_chart_hangs() {
    let mut m = tree(&[2, 2]);
    let k = m.nodes[m.nodes[m.root].children[0]].children[0];
    for _ in 0..4 {
        m.add_child(k, "Blatt");
    }
    for (kind, list) in [(LayoutKind::OrgChart, Dir::List), (LayoutKind::OrgUp, Dir::ListUp)] {
        let l = compute(&m, kind, &size);
        assert!(m.nodes[k].children.iter().all(|&c| l.get(c).unwrap().dir == list), "{kind:?}");
        assert_ne!(l.get(k).unwrap().dir, list, "{kind:?}");
    }
}

#[test]
fn time_axes_step_evenly_and_carry_their_topics() {
    let m = tree(&[2, 3, 2, 3, 2, 3]);
    for kind in [LayoutKind::Timeline, LayoutKind::TimelineBelow, LayoutKind::TimelineLeft, LayoutKind::TimelineVertical] {
        let l = compute(&m, kind, &size);
        let down = kind == LayoutKind::TimelineVertical;
        let at: Vec<f32> = m.nodes[m.root].children.iter().map(|&b| l.get(b).unwrap().rect).map(|r| if down { r.center().1 } else { r.x }).collect();
        let step = at[1] - at[0];
        assert!(at.windows(2).all(|w| (w[1] - w[0] - step).abs() < 0.01), "{kind:?}: {at:?}");
        assert_eq!(l.axes.len(), 1, "{kind:?}");
    }
    // ein Ausreißer zieht die anderen Schritte nicht auseinander
    let wide = m.nodes[m.root].children[2];
    let l = compute(&m, LayoutKind::TimelineBelow, &|id, d| if id == wide { (900.0, 30.0) } else { size(id, d) });
    let x = |i: usize| l.get(m.nodes[m.root].children[i]).unwrap().rect.x;
    assert!(x(1) - x(0) < 300.0 && x(3) - x(2) > 900.0);
}

#[test]
fn moved_topic_stays_tied_to_the_time_axis() {
    let mut m = tree(&[2, 2, 2]);
    let b = m.nodes[m.root].children[1];
    m.nodes[b].offset = Some((0.0, 200.0));
    for kind in [LayoutKind::Timeline, LayoutKind::TimelineLeft, LayoutKind::TimelineWave] {
        let l = compute(&m, kind, &size);
        let line = l.link(b).unwrap();
        assert!((line[1].1 - line[0].1 - 200.0).abs() < 0.01, "{kind:?}: {line:?}");
    }
}

#[test]
fn panels_lie_behind_their_topics() {
    let m = tree(&[3, 0, 2, 5, 1]);
    for kind in [LayoutKind::Grid, LayoutKind::Matrix, LayoutKind::MatrixColumns, LayoutKind::TreeTable, LayoutKind::Sunburst] {
        let l = compute(&m, kind, &size);
        for p in l.placed.iter().filter(|p| kind != LayoutKind::Grid || p.depth > 0) {
            let r = p.rect;
            let inside = |q: &Panel| match q.ring {
                None => q.rect.contains(r.x, r.y) && q.rect.contains(r.right(), r.bottom()),
                Some([r0, r1, a0, a1]) => {
                    let (cx, cy) = q.rect.center();
                    [(r.x, r.y), (r.right(), r.y), (r.right(), r.bottom()), (r.x, r.bottom())].into_iter().all(|(x, y)| {
                        let (dx, dy) = (x - cx, y - cy);
                        let turn = (dy.atan2(dx) - a0).rem_euclid(std::f32::consts::TAU);
                        (r0..=r1).contains(&dx.hypot(dy)) && turn <= a1 - a0
                    })
                }
            };
            let own = l.panels.iter().filter(|q| inside(q)).count();
            assert_eq!(own, 1, "{kind:?}: Punkt {} liegt auf {own} Flächen", p.id);
        }
        // Flächen gehen mit, wenn die ganze Map verschoben ist, und fehlen für Verborgenes
        assert!(l.only(&m, &|id| id == m.root).panels.iter().all(|p| p.id == m.root));
    }
}
