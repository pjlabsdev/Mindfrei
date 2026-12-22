//! Alle Anordnungen mit Umrandungen, Sprechblasen und Zusammenfassungen, dazu die Fischgräte.

use super::*;
use crate::engine::Session;
use serde_json::json;

/// Zufällige, aber wiederholbare Map: verschieden breite Äste, geschachtelte Umrandungen.
fn dressed(seed: u32) -> Map {
    let mut x = seed.wrapping_mul(2_654_435_761).max(1);
    let mut r = move |n: u32| {
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        x % n
    };
    let mut m = Map::new("Mitte");
    let mut level = vec![m.root];
    for (d, most) in [7u32, 4, 3, 2].into_iter().enumerate() {
        let mut next = Vec::new();
        for &p in &level {
            for i in 0..(if d == 0 { 1 + r(most) } else { r(most) }) {
                let c = m.add_child(p, &"Punkt mit Text ".repeat(1 + r(3) as usize));
                if d == 0 && i % 2 == 1 {
                    m.nodes[c].side = Side::Left;
                }
                if r(4) == 0 {
                    m.nodes[c].boundary = Some("#3366ff".into());
                }
                if r(6) == 0 {
                    m.nodes[c].summary = Some("Zusammenfassung".into());
                }
                if r(8) == 0 {
                    m.nodes[c].callout = Some("Sprechblase".into());
                }
                next.push(c);
            }
        }
        level = next;
    }
    m
}

fn measure(id: NodeId, d: usize) -> (f32, f32) {
    (if d == 0 { 150.0 } else { 50.0 + (id * 37 % 90) as f32 }, if id.is_multiple_of(5) { 44.0 } else { 24.0 })
}

/// Schneidet das konvexe Vieleck das Rechteck? (Trennachsen)
fn poly_hits(poly: &[(f32, f32)], r: &Rect) -> bool {
    let rect = [(r.x, r.y), (r.right(), r.y), (r.right(), r.bottom()), (r.x, r.bottom())];
    let axes = (0..poly.len()).map(|i| {
        let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
        (b.1 - a.1, a.0 - b.0)
    });
    !axes.chain([(1.0, 0.0), (0.0, 1.0)]).any(|n| {
        let span = |pts: &[(f32, f32)]| pts.iter().map(|p| p.0 * n.0 + p.1 * n.1).fold((f32::MAX, f32::MIN), |(a, b), v| (a.min(v), b.max(v)));
        let ((a0, a1), (b0, b1)) = (span(poly), span(&rect));
        let eps = 0.5 * (n.0 * n.0 + n.1 * n.1).sqrt();
        a1 <= b0 + eps || b1 <= a0 + eps
    })
}

fn in_frame(f: &Frame, r: &Rect) -> bool {
    if f.outline.is_empty() { overlaps(&grow_rect(f.rect, -0.5), r) } else { poly_hits(&f.outline, r) }
}

/// Punkte, Sprechblasen und Beschriftungen mit dem Punkt, zu dem sie gehören.
fn areas(l: &Layout) -> Vec<(NodeId, Rect)> {
    let nodes = l.placed.iter().flat_map(|p| std::iter::once((p.id, p.rect)).chain(p.callout.map(|c| (p.id, c))));
    nodes.chain(l.summaries.iter().map(|s| (s.id, s.label))).collect()
}

fn foreign(m: &Map, frame: NodeId, id: NodeId) -> bool {
    frame != id && !m.is_ancestor(frame, id)
}

#[test]
fn nothing_foreign_inside_a_frame() {
    let mut bad: Vec<String> = Vec::new();
    for seed in 1..=60 {
        let m = dressed(seed);
        for kind in LayoutKind::ALL {
            let l = compute(&m, kind, &measure);
            let what = format!("{kind:?}, Map {seed}");
            let all = areas(&l);
            for (i, (a, ra)) in all.iter().enumerate() {
                for (b, rb) in &all[i + 1..] {
                    if overlaps(&grow_rect(*ra, -0.5), rb) {
                        bad.push(format!("{what}: {a} liegt auf {b}"));
                    }
                }
            }
            assert_eq!(l.frames.len(), m.nodes.iter().filter(|n| n.boundary.is_some()).count(), "{what}");
            for f in &l.frames {
                for (id, r) in all.iter().filter(|a| foreign(&m, f.id, a.0)) {
                    if in_frame(f, r) {
                        bad.push(format!("{what}: {id} liegt in der Umrandung von {}", f.id));
                    }
                }
                // Umrandungen liegen ineinander oder nebeneinander, nie halb übereinander
                for g in l.frames.iter().filter(|g| g.outline.is_empty() && foreign(&m, f.id, g.id) && foreign(&m, g.id, f.id)) {
                    if in_frame(f, &g.rect) {
                        bad.push(format!("{what}: Umrandungen {} und {} überschneiden sich", f.id, g.id));
                    }
                }
            }
        }
    }
    assert!(bad.is_empty(), "{} Stellen: {:#?}", bad.len(), &bad[..bad.len().min(40)]);
}

/// Auch fremde Linien laufen nicht durch eine Umrandung (Achsen tragen ihre Punkte und zählen nicht).
#[test]
fn no_foreign_line_through_a_frame() {
    let mut hits = Vec::new();
    for seed in 1..=60 {
        let m = dressed(seed);
        for kind in LayoutKind::ALL {
            let l = compute(&m, kind, &measure);
            for f in l.frames.iter().filter(|f| f.outline.is_empty()) {
                let inner = grow_rect(f.rect, -1.0);
                for p in l.placed.iter().filter(|p| foreign(&m, f.id, p.id)) {
                    let pts: Vec<(f32, f32)> = match (l.link(p.id), l.path(p.id)) {
                        (Some(k), _) => k.windows(2).flat_map(|w| (0..=20).map(move |i| (w[0].0 + (w[1].0 - w[0].0) * i as f32 / 20.0, w[0].1 + (w[1].1 - w[0].1) * i as f32 / 20.0))).collect(),
                        (_, Some(c)) => c.iter().flat_map(|c| crate::route::sample(c, 40)).collect(),
                        _ => continue,
                    };
                    if pts.iter().any(|q| inner.contains(q.0, q.1)) {
                        hits.push(format!("{kind:?}, Map {seed}: Linie zu {} durch {}", p.id, f.id));
                    }
                }
            }
        }
    }
    assert!(hits.is_empty(), "{} Linien: {:#?}", hits.len(), &hits[..hits.len().min(12)]);
}

#[test]
fn every_layout_shows_summaries_and_callouts() {
    for seed in 1..=30 {
        let m = dressed(seed);
        for kind in LayoutKind::ALL {
            let l = compute(&m, kind, &measure);
            for (id, n) in m.nodes.iter().enumerate().filter(|(_, n)| n.alive) {
                assert_eq!(l.get(id).unwrap().callout.is_some(), n.callout.is_some(), "{kind:?}: Sprechblase an {id}");
                let want = n.summary.is_some() && !n.children.is_empty();
                assert_eq!(l.summaries.iter().any(|s| s.id == id), want, "{kind:?}: Zusammenfassung an {id}");
            }
        }
    }
}

/// Punkte in einer Reihe bleiben in einer Reihe, auch wenn einer eine Umrandung hat.
#[test]
fn frames_keep_siblings_aligned() {
    let mut m = sample();
    let kids = m.nodes[m.root].children.clone();
    m.nodes[kids[1]].boundary = Some("#3366ff".into());
    let meas = |_: NodeId, _: usize| (80.0, 24.0);
    for kind in [LayoutKind::OrgChart, LayoutKind::OrgUp, LayoutKind::Tree, LayoutKind::TreeUp] {
        let l = compute(&m, kind, &meas);
        assert!(kids.iter().all(|&k| l.get(k).unwrap().rect.y == l.get(kids[0]).unwrap().rect.y), "{kind:?}");
    }
    let l = compute(&m, LayoutKind::Logic, &meas);
    assert!(kids.iter().all(|&k| l.get(k).unwrap().rect.x == l.get(kids[0]).unwrap().rect.x));
}

/// Wird ein Punkt einer Umrandung nach außen gezogen, weichen die Nachbaräste.
#[test]
fn moved_topic_pushes_neighbours_out_of_the_frame() {
    let mut m = sample();
    let kids = m.nodes[m.root].children.clone();
    m.nodes[kids[2]].boundary = Some("#3366ff".into());
    let inner = m.nodes[kids[2]].children[1];
    m.nodes[inner].offset = Some((0.0, 90.0));
    let l = compute(&m, LayoutKind::Logic, &|_, _| (80.0, 24.0));
    let f = &l.frames[0];
    for (id, r) in areas(&l).iter().filter(|a| foreign(&m, f.id, a.0)) {
        assert!(!in_frame(f, r), "{id} liegt in der Umrandung");
    }
    assert_no_overlap(&l, "verschoben");
}

/// Freie Themen bleiben außerhalb der Umrandung der Mitte, auch nach einer Verschiebung.
#[test]
fn free_topics_stay_outside_the_root_frame() {
    for seed in 1..=20 {
        let mut m = dressed(seed);
        m.nodes[m.root].boundary = Some("#3366ff".into());
        let kid = m.nodes[m.root].children[0];
        for (i, at) in [(160.0, 60.0), (-300.0, 10.0), (20.0, -90.0)].into_iter().enumerate() {
            let f = m.add_child(m.root, &format!("Frei {i}"));
            m.nodes[f].free = Some(at);
        }
        for offset in [None, Some((60.0, 500.0))] {
            m.nodes[kid].offset = offset;
            for kind in LayoutKind::ALL {
                let l = compute(&m, kind, &measure);
                let f = l.frames.iter().find(|f| f.id == m.root).unwrap();
                for p in l.placed.iter().filter(|p| m.nodes[p.id].free.is_some()) {
                    assert!(!in_frame(f, &p.rect), "{kind:?}, Map {seed}, {offset:?}: {} liegt in der Umrandung", p.id);
                }
            }
        }
    }
}

/// Präsentation Ast für Ast: die Umrandung umschließt nur, was schon zu sehen ist.
#[test]
fn frames_grow_with_the_presentation() {
    let mut m = sample();
    let a = m.nodes[m.root].children[0];
    m.nodes[a].boundary = Some("#3366ff".into());
    for kind in LayoutKind::ALL {
        let l = compute(&m, kind, &|_, _| (80.0, 24.0));
        let first = l.only(&m, &|id| id == m.root || id == a);
        assert_eq!(first.frames.len(), 1, "{kind:?}");
        assert_eq!(first.frames[0].rect, grow_rect(l.get(a).unwrap().rect, FRAME_PAD), "{kind:?}");
        assert_eq!(l.only(&m, &|_| true).frames, l.frames, "{kind:?}");
    }
}

/// Ringe: nur wer den Umriss selbst berührt, weicht aus, nicht wer in der Ecke seines Rechtecks liegt.
#[test]
fn ring_frames_use_their_outline() {
    let outline = vec![(50.0, 0.0), (100.0, 50.0), (50.0, 100.0), (0.0, 50.0)];
    let f = Frame { id: 0, rect: Rect { x: 0.0, y: 0.0, w: 100.0, h: 100.0 }, outline };
    let at = |x: f32, y: f32| Rect { x, y, w: 10.0, h: 10.0 };
    assert_eq!(f.way_out(&at(2.0, 2.0), false, true), 0.0);
    assert!((f.way_out(&at(20.0, 30.0), false, true) - 20.0).abs() < 0.01);
    assert!((f.way_out(&at(45.0, 45.0), true, false) - 55.0).abs() < 0.01);
    let tiles = f.tiles();
    assert!(tiles.iter().any(|r| r.contains(50.0, 50.0)) && !tiles.iter().any(|r| r.contains(10.0, 10.0)));
    assert!(tiles.iter().all(|r| poly_hits(&f.outline, r)));
}

/// Beziehungen gehen auch um die Umrisse der Ringanordnungen herum.
#[test]
fn arrows_avoid_ring_frames() {
    let mut hits = Vec::new();
    let mut total = 0;
    for seed in 1..=20 {
        for kind in [LayoutKind::Bubble, LayoutKind::Sunburst] {
            let mut m = dressed(seed);
            let kids = m.nodes[m.root].children.clone();
            for n in &mut m.nodes {
                n.boundary = None;
            }
            if kids.len() < 3 {
                continue;
            }
            m.nodes[kids[1]].boundary = Some("#3366ff".into());
            m.arrows.push(crate::model::Arrow { from: kids[0], to: kids[2], label: String::new(), color: None, bend: None, look: None });
            let l = compute(&m, kind, &measure);
            let tiles = l.frames[0].tiles();
            total += 1;
            if crate::route::arrow_path(&l, 0).unwrap().iter().flat_map(|c| crate::route::sample(c, 60)).any(|(x, y)| tiles.iter().any(|r| r.contains(x, y))) {
                hits.push(format!("{kind:?}, Map {seed}"));
            }
        }
    }
    // ein Fall bleibt: dort ist zwischen den Ringen kein Weg frei
    assert!(hits.len() <= 1, "{} von {total} Beziehungen laufen durch eine Umrandung: {hits:?}", hits.len());
}

#[test]
fn another_layout_drops_free_positions() {
    let mut s = Session::new(sample());
    let a = s.map.nodes[s.map.root].children[0];
    let f = s.map.add_child(s.map.root, "Frei");
    s.map.nodes[f].free = Some((900.0, 900.0));
    for (cmd, params, resets) in [
        ("style.set", json!({"spacing": 1.2}), false),
        ("style.set", json!({"layout": "mindmap"}), false),
        ("style.set", json!({"layout": "org"}), true),
        ("layout.direction", json!({"dir": "down"}), false),
        ("layout.direction", json!({"dir": "left"}), true),
        ("style.apply", json!({"style": "layout=tree;shape=rounded"}), true),
    ] {
        s.map.nodes[a].offset = Some((40.0, 30.0));
        s.execute(cmd, params.clone()).unwrap();
        assert_eq!(s.map.nodes[a].offset.is_none(), resets, "{cmd} {params}");
    }
    assert_eq!(s.map.nodes[f].free, Some((900.0, 900.0)), "freie Themen bleiben");
    s.execute("edit.undo", json!({})).unwrap();
    assert_eq!(s.map.nodes[a].offset, Some((40.0, 30.0)), "Rückgängig stellt die Lage wieder her");
}

/// Hin- und Herschalten: das Ergebnis hängt nie davon ab, welche Anordnung vorher galt.
#[test]
fn switching_layouts_leaves_nothing_behind() {
    let mut m = dressed(7);
    let ids: Vec<NodeId> = (1..m.nodes.len()).collect();
    m.arrows.push(crate::model::Arrow { from: ids[1], to: ids[ids.len() - 1], label: String::new(), color: None, bend: None, look: None });
    let fresh: Vec<Layout> = LayoutKind::ALL.into_iter().map(|k| std::thread::scope(|s| s.spawn(|| compute(&m, k, &measure)).join().unwrap())).collect();
    for (i, a) in LayoutKind::ALL.into_iter().enumerate() {
        for (j, b) in LayoutKind::ALL.into_iter().enumerate().filter(|(j, _)| (i + j) % 3 == 0) {
            compute(&m, a, &measure);
            let l = compute(&m, b, &measure);
            assert!(l.placed.iter().zip(&fresh[j].placed).all(|(p, q)| p.id == q.id && p.rect == q.rect), "{a:?} → {b:?}");
            assert_eq!(l.curves, fresh[j].curves, "{a:?} → {b:?}: Äste");
            assert_eq!(l.arrow_paths, fresh[j].arrow_paths, "{a:?} → {b:?}: Beziehungen");
        }
    }
}

#[test]
fn fishbone_in_four_directions() {
    let m = sample();
    let kids = m.nodes[m.root].children.clone();
    // Richtung vom Kopf zum Schwanz
    for (kind, away) in [(LayoutKind::Fishbone, (-1.0, 0.0)), (LayoutKind::FishboneLeft, (1.0, 0.0)), (LayoutKind::FishboneTop, (0.0, 1.0)), (LayoutKind::FishboneBottom, (0.0, -1.0))] {
        let l = compute(&m, kind, &|_, _| (90.0, 24.0));
        let along = |p: (f32, f32)| p.0 * away.0 + p.1 * away.1;
        let across = |p: (f32, f32)| p.0 * away.1 + p.1 * away.0;
        let mut joints = Vec::new();
        for (i, &k) in kids.iter().enumerate() {
            let rib = l.link(k).unwrap();
            assert!(across(rib[0]).abs() < 0.01, "{kind:?}: Gelenk liegt auf dem Rückgrat");
            assert!(along(rib[1]) > along(rib[0]) + 10.0, "{kind:?}: Gräte zeigt vom Kopf weg");
            assert_eq!(across(rib[1]) > 0.0, across(l.link(kids[i % 2]).unwrap()[1]) > 0.0, "{kind:?}: abwechselnd auf beiden Seiten");
            joints.push(along(rib[0]));
            // Ursachen: waagrecht, beginnen auf der Gräte
            for &c in &m.nodes[k].children {
                let line = l.link(c).unwrap();
                let t = (line[0].1 - rib[0].1) / (rib[1].1 - rib[0].1);
                assert!((0.0..=1.0).contains(&t) && (line[0].0 - (rib[0].0 + (rib[1].0 - rib[0].0) * t)).abs() < 0.5, "{kind:?}: Ursache hängt an der Gräte");
                assert_eq!(line[0].1, line[1].1, "{kind:?}: Ursache liegt waagrecht");
            }
        }
        assert!(joints.chunks(2).all(|p| p[0] == p[1]), "{kind:?}: Gräten paarweise am selben Gelenk");
        assert!(joints.windows(3).all(|w| w[2] > w[0]), "{kind:?}: der Reihe nach vom Kopf zum Schwanz");
        assert_eq!(kind.with_direction(kind.direction().unwrap()), kind);
    }
}
