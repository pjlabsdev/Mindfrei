use super::*;

#[test]
fn drag_limits_whole_branch_including_callouts() {
    let mut m = Map::new("Root");
    let a = m.add_child(m.root, "A");
    let b = m.add_child(a, "B");
    let mut l = compute(&m, LayoutKind::Mindmap, &|_, _| (50.0, 20.0));
    let index = l.index[b].unwrap();
    let rect = l.placed[index].rect;
    let sign = (rect.x - l.get(m.root).unwrap().rect.x).signum();
    l.placed[index].callout = Some(Rect { x: rect.x + sign * 80.0, ..rect });
    let obstacle = Rect { x: rect.x + sign * 180.0, ..rect };
    let to = |dx: f32| drag_delta(&m, &l, &[a], (sign * dx, 0.0), [obstacle].into_iter(), 0.0).unwrap().zug.versatz;
    let d = to(180.0);
    assert_eq!((d.0 as f32, d.1 as f32), (sign * 44.0, 0.0));
    // erst wenn auch die Sprechblase und der Punkt davor hinter dem Hindernis Platz haben, geht es weiter
    assert_eq!(to(600.0), (f64::from(sign * 600.0), 0.0));
    assert_eq!(drag_delta(&m, &l, &[a], (sign * 600.0, 0.0), std::iter::empty(), 0.0).unwrap().zug.versatz, (f64::from(sign * 600.0), 0.0));
}

#[test]
fn offset_moves_subtree() {
    let mut m = sample();
    let a = m.nodes[m.root].children[0];
    let a0 = m.nodes[a].children[0];
    let meas = |id: NodeId, _: usize| (60.0 + id as f32, 20.0);
    let l0 = compute(&m, LayoutKind::Mindmap, &meas);
    m.nodes[a].offset = Some((100.0, 50.0));
    let l1 = compute(&m, LayoutKind::Mindmap, &meas);
    let d = |l: &Layout, id| (l.get(id).unwrap().rect.x, l.get(id).unwrap().rect.y);
    assert_eq!(d(&l1, a), (d(&l0, a).0 + 100.0, d(&l0, a).1 + 50.0));
    assert_eq!(d(&l1, a0), (d(&l0, a0).0 + 100.0, d(&l0, a0).1 + 50.0));
    assert_eq!(d(&l1, m.root), d(&l0, m.root));
}

fn sample() -> Map {
    let mut m = Map::new("Root");
    for i in 0..6 {
        let b = m.add_child(m.root, &format!("Ast {i}"));
        for j in 0..3 {
            m.add_child(b, &format!("Punkt {i}.{j}"));
        }
    }
    m
}

#[test]
fn free_topic_avoids_the_tree() {
    let mut m = sample();
    let f = m.add_child(m.root, "Frei");
    m.nodes[f].free = Some((0.0, 0.0));
    let l = compute(&m, LayoutKind::Mindmap, &|_: NodeId, _: usize| (80.0, 30.0));
    let fr = l.get(f).unwrap().rect;
    for p in l.placed.iter().filter(|p| p.id != f) {
        assert!(!overlaps(&fr, &p.rect), "freies Thema liegt auf {}", p.id);
    }
    // weit weg bleibt es, wo es ist
    m.nodes[f].free = Some((2000.0, 2000.0));
    let l = compute(&m, LayoutKind::Mindmap, &|_: NodeId, _: usize| (80.0, 30.0));
    assert!((l.get(f).unwrap().rect.y - (2000.0 - 15.0)).abs() < 40.0);
}

#[test]
fn no_overlaps_mindmap() {
    let m = sample();
    for kind in LayoutKind::ALL {
        let l = compute(&m, kind, &|_, d| (if d == 0 { 160.0 } else { 90.0 }, 24.0));
        assert_eq!(l.placed.len(), m.count());
        for a in &l.placed {
            for b in &l.placed {
                if a.id == b.id {
                    continue;
                }
                let overlap = a.rect.x < b.rect.right()
                    && b.rect.x < a.rect.right()
                    && a.rect.y < b.rect.bottom()
                    && b.rect.y < a.rect.bottom();
                assert!(!overlap, "{kind:?}: {} überlappt {}", a.id, b.id);
            }
        }
    }
}

fn assert_no_overlap(l: &Layout, what: &str) {
    for (i, a) in l.placed.iter().enumerate() {
        for b in &l.placed[i + 1..] {
            let overlap = a.rect.x < b.rect.right() - 0.5 && b.rect.x < a.rect.right() - 0.5 && a.rect.y < b.rect.bottom() - 0.5 && b.rect.y < a.rect.bottom() - 0.5;
            assert!(!overlap, "{what}: {} überlappt {}", a.id, b.id);
        }
    }
}

#[test]
fn all_layouts_without_overlap_for_uneven_maps() {
    for n in [0usize, 1, 2, 3, 5, 7, 9, 13] {
        let mut m = Map::new("Mitte");
        for i in 0..n {
            let b = m.add_child(m.root, &format!("Hauptast {i}"));
            for j in 0..(i * 3 % 7) {
                let c = m.add_child(b, &format!("Punkt {i}.{j} mit längerem Text"));
                if j % 2 == 0 {
                    for k in 0..3 {
                        m.add_child(c, &format!("Tiefer {k}"));
                    }
                }
            }
            if i % 3 == 1 {
                m.nodes[b].summary = Some("Zusammenfassung".into());
            }
            if i % 2 == 1 {
                m.nodes[b].side = Side::Left;
            }
        }
        let meas = |id: NodeId, d: usize| (if d == 0 { 150.0 } else { 70.0 + (id % 5) as f32 * 17.0 }, if id.is_multiple_of(4) { 40.0 } else { 22.0 });
        for kind in LayoutKind::ALL {
            let l = compute(&m, kind, &meas);
            assert_eq!(l.placed.len(), m.count(), "{kind:?}");
            assert_no_overlap(&l, &format!("{kind:?} mit {n} Hauptästen"));
            for p in &l.placed {
                assert!(p.rect.x.is_finite() && p.rect.y.is_finite(), "{kind:?}");
            }
            // jeder Hauptast mit eigener Kantenführung endet an seinem Punkt
            for (id, pts) in &l.links {
                let r = l.get(*id).unwrap().rect;
                let (x, y) = *pts.last().unwrap();
                assert!(x >= r.x - 1.0 && x <= r.right() + 1.0 && y >= r.y - 1.0 && y <= r.bottom() + 1.0, "{kind:?}: Kante zu {id} endet daneben");
            }
        }
    }
}

#[test]
fn layout_ids_roundtrip() {
    for kind in LayoutKind::ALL {
        assert_eq!(LayoutKind::parse(kind.id()), Some(kind));
        assert_eq!(LayoutKind::parse(kind.label()), Some(kind));
    }
    assert_eq!(LayoutKind::ALL.len(), 31);
}

#[test]
fn folded_hides_children() {
    let mut m = sample();
    let b = m.nodes[m.root].children[0];
    m.nodes[b].folded = true;
    let l = compute(&m, LayoutKind::Mindmap, &|_, _| (80.0, 20.0));
    assert_eq!(l.placed.len(), m.count() - 3);
}

mod arrange;
mod harmony;
