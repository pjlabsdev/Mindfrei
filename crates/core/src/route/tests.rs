use super::*;

#[test]
fn extreme_grid_spans_are_bounded_on_both_axes() {
    assert!(Grid::bounded((0, 0), (63, 63)));
    assert!(!Grid::bounded((i32::MIN, 0), (i32::MAX, 0)));
    assert!(!Grid::bounded((0, i32::MIN), (0, i32::MAX)));
    assert!(!Grid::bounded((i32::MIN, i32::MIN), (i32::MAX, i32::MAX)));
    let mut grid = Grid::new(60.0, r(0.0, 0.0, 600.0, 600.0));
    grid.insert(r(-1e15, 0.0, 2e15, 1.0), 0);
    assert!(grid.cells.is_empty() && grid.entries.is_empty());
}

/// Gruppen als Ganzes zu überspringen lässt genau dieselben Einträge übrig, in derselben Reihenfolge.
#[test]
fn skipping_a_group_keeps_the_others() {
    // zwei Zeilen im dichten Bereich, eine weit draußen in der Streutabelle
    for y in [0.0, 90.0, 5000.0] {
        let mut grid = Grid::new(60.0, r(0.0, 0.0, 600.0, 200.0));
        let groups = [1, 1, 2, 1, 3, 3, 3, 1, 1];
        for (v, g) in groups.iter().enumerate() {
            let same = |other: u32| groups[other as usize] == *g;
            grid.insert_grouped(r(v as f32 * 20.0, y, 100.0, 1.0), v as u32, same);
        }
        for x in 0..6 {
            let at = (x, floor_i32(y / 60.0));
            for g in 0..4 {
                let of = |v: u32| groups[v as usize] == g;
                let want: Vec<u32> = grid.cell(at.0, at.1).filter(|&v| !of(v)).collect();
                assert_eq!(grid.each_other(at.0, at.1, of).collect::<Vec<_>>(), want, "Zelle {at:?}, Gruppe {g}");
            }
        }
    }
}

/// Tausende Unterpunkte an einem Ast: Jede Linie prüfte früher alle anderen, das dauerte Minuten.
#[test]
fn thousands_of_children_share_one_branch() {
    let mut m = Map::new("Mitte");
    let hub = m.add_child(m.root, "Liste");
    for i in 0..4000 {
        m.add_child(hub, &format!("Eintrag {i}"));
    }
    let start = std::time::Instant::now();
    let l = crate::layout::compute(&m, m.style.layout, &|_, _| (80.0, 30.0));
    assert_eq!(l.placed.len(), 4002);
    assert!(start.elapsed().as_secs() < 20, "{:?}", start.elapsed());
}

fn r(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect { x, y, w, h }
}

/// Wie im Bild aus der Rückmeldung: ein weit nach unten rechts verschobener Unterpunkt
/// darf mit seinem Ast nicht durch die Geschwister laufen.
#[test]
fn moved_child_avoids_siblings() {
    let mut m = Map::new("Mitte");
    m.style.shape = Shape::Underline;
    let hub = m.add_child(m.root, "Loslegen");
    let mut kids = Vec::new();
    for t in ["Tab – Unterpunkt anlegen", "Enter – Nachbarpunkt anlegen", "Lostippen, F2 oder Doppelklick – Text ändern", "Leertaste – ein- und ausklappen", "Entf – Punkt löschen"] {
        kids.push(m.add_child(hub, t));
    }
    let last = *kids.last().unwrap();
    m.nodes[last].offset = Some((130.0, 60.0));
    let widths: Vec<f32> = m.nodes.iter().map(|n| crate::layout::estimate_text_width(&n.text) + 16.0).collect();
    let measure = |id: NodeId, _d: usize| (widths[id], 26.0);
    let l = crate::layout::compute(&m, crate::model::LayoutKind::Logic, &measure);
    let c = l.curve(last).unwrap();
    let pts = sample(&c, 60);
    for &k in &kids[..4] {
        let r = l.get(k).unwrap().rect;
        assert!(!pts.iter().any(|&(x, y)| r.contains(x, y)), "Ast kreuzt „{}“", m.nodes[k].text);
    }
    // ohne Ausweichen läge die Standardkurve durch die Geschwister
    let def = default_curve(c[0], c[3], false);
    assert!(kids[..4].iter().any(|&k| sample(&def, 60).iter().any(|&(x, y)| l.get(k).unwrap().rect.contains(x, y))));
    // von Hand gebogen: genau diese Form
    m.nodes[last].bend = Some([(5.0, 80.0), (-40.0, 0.0)]);
    let l = crate::layout::compute(&m, crate::model::LayoutKind::Logic, &measure);
    let c = l.curve(last).unwrap();
    assert_eq!(bend_of(&c), [(5.0, 80.0), (-40.0, 0.0)]);
}

#[test]
fn many_nodes_route_fast() {
    let mut m = Map::new("R");
    for i in 0..60 {
        let a = m.add_child(m.root, &format!("A{i}"));
        for j in 0..50 {
            let b = m.add_child(a, &format!("B{j}"));
            if j % 7 == 0 {
                m.nodes[b].offset = Some((40.0, 90.0));
            }
        }
    }
    let measure = |_: NodeId, _d: usize| (80.0, 22.0);
    let limit = if cfg!(debug_assertions) { 30_000 } else { 3000 };
    // die schnellste von drei Messungen: Nebenan laufen andere Tests und nehmen Rechenzeit weg
    let mut best = u128::MAX;
    for _ in 0..3 {
        let t = std::time::Instant::now();
        let l = crate::layout::compute(&m, crate::model::LayoutKind::Mindmap, &measure);
        best = best.min(t.elapsed().as_millis());
        assert_eq!(l.curves.iter().filter(|c| c.is_some()).count(), 3060);
        if best < limit {
            return;
        }
    }
    panic!("{best} ms");
}

/// Ein gewöhnlicher Baum hat nichts zum Ausweichen: Nachbarpunkte dicht an der Linie und
/// Punkte am Linienende sind kein Hindernis (sonst würde jede Linie teuer neu geführt).
#[test]
fn plain_tree_keeps_default_curves() {
    let mut m = Map::new("R");
    for i in 0..6 {
        let a = m.add_child(m.root, &format!("A{i}"));
        for j in 0..8 {
            let b = m.add_child(a, &format!("B{j}"));
            for k in 0..6 {
                m.add_child(b, &format!("C{k}"));
            }
        }
    }
    let measure = |_: NodeId, d: usize| if d < 2 { (90.0, 30.0) } else { (110.0, 20.0) };
    let l = crate::layout::compute(&m, crate::model::LayoutKind::Mindmap, &measure);
    let obs = {
        let mut o = Obstacles::new(&l.placed.iter().collect::<Vec<_>>());
        for (i, p) in l.placed.iter().enumerate() {
            if let (Some(path), Some(par)) = (&l.curves[i], m.nodes[p.id].parent) {
                for c in path.iter() {
                    o.add_curve(par, p.id, c);
                }
            }
        }
        o
    };
    let busy = l.placed.iter().enumerate().filter(|(i, p)| match (&l.curves[*i], m.nodes[p.id].parent) {
        (Some(path), Some(par)) => path_cost(&obs, path, par, p.id, &m) > 0.0,
        _ => false,
    });
    assert_eq!(busy.count(), 0);
}

/// Beziehung zwischen Unterpunkten zweier Äste läuft um alle Punkte herum.
/// Nur betroffene Linien neu führen ergibt genau dasselbe wie alles neu führen –
/// auch wenn das Budget der Wegsuche erschöpft ist und Punkte sich verschieben.
#[test]
fn incremental_routing_matches_full() {
    let mut m = Map::new("R");
    let mut leaves = Vec::new();
    for i in 0..8 {
        let a = m.add_child(m.root, &format!("A{i}"));
        for j in 0..18 {
            let b = m.add_child(a, &format!("B{j}"));
            if j % 2 == 0 {
                m.nodes[b].offset = Some((50.0, 70.0 + j as f32));
            }
            leaves.push(b);
        }
    }
    for k in 0..6 {
        let (f, t) = (leaves[k * 3], leaves[k * 3 + 15]);
        m.arrows.push(crate::model::Arrow { from: f, to: t, label: String::new(), color: None, bend: None, look: None });
    }
    let measure = |_: NodeId, _d: usize| (80.0, 22.0);
    let full = |m: &Map| {
        let l = crate::layout::compute(m, crate::model::LayoutKind::Mindmap, &measure);
        let (key, sig) = route_keys(&l, m);
        let memo = route_memo(&l, m, None, key, sig, false);
        (l, memo)
    };
    let (_, mut memo) = full(&m);
    let wants = memo.edges.iter().filter(|e| e.wants).count();
    assert!(wants > ENGINE_BUDGET, "Budget wird erschöpft: {wants}");
    type Step<'a> = Box<dyn Fn(&mut Map) + 'a>;
    let steps: Vec<Step> = vec![
        Box::new(|m| m.nodes[leaves[5]].bend = Some([(30.0, -40.0), (-20.0, 10.0)])),
        Box::new(|m| m.nodes[leaves[5]].bend = Some([(60.0, -90.0), (-20.0, 40.0)])),
        Box::new(|m| m.nodes[leaves[90]].bend = Some([(10.0, 120.0), (-50.0, -20.0)])),
        Box::new(|m| m.arrows[3].bend = Some([(80.0, -60.0), (-30.0, 50.0)])),
        Box::new(|m| m.arrows[3].bend = Some([(120.0, -20.0), (-30.0, 90.0)])),
        Box::new(|m| m.arrows[1].bend = Some([(-150.0, 40.0), (150.0, -60.0)])),
        Box::new(|m| m.nodes[leaves[9]].bend = Some([(-200.0, 80.0), (100.0, -120.0)])),
        Box::new(|m| m.nodes[leaves[5]].bend = None),
        Box::new(|m| m.nodes[leaves[40]].offset = Some((10.0, 200.0))),
        Box::new(|m| m.nodes[leaves[41]].text = "ein viel längerer Text".into()),
        Box::new(|m| m.arrows[3].bend = None),
        // einen Punkt mitten auf eine Beziehung schieben: sie muss neu ausweichen
        Box::new(|m| {
            let l = crate::layout::compute(m, crate::model::LayoutKind::Mindmap, &measure);
            let Some(path) = arrow_path(&l, 2) else { return };
            let mid = at(&path[path.len() / 2], 0.5);
            let id = leaves[60];
            let Some(p) = l.get(id) else { return };
            let c = p.rect.center();
            let o = m.nodes[id].offset.unwrap_or((0.0, 0.0));
            m.nodes[id].offset = Some((o.0 + mid.0 - c.0, o.1 + mid.1 - c.1));
        }),
        // Punkte kommen dazu, ziehen um, klappen zu und verschwinden
        Box::new(|m| _ = m.add_child(leaves[7], "neu")),
        Box::new(|m| _ = m.add_child(1, "noch einer")),
        Box::new(|m| {
            let (old, id) = (m.nodes[leaves[30]].parent.unwrap(), leaves[30]);
            m.nodes[old].children.retain(|&c| c != id);
            m.nodes[leaves[70]].children.push(id);
            m.nodes[id].parent = Some(leaves[70]);
        }),
        Box::new(|m| m.nodes[leaves[70]].folded = true),
        Box::new(|m| m.nodes[leaves[70]].folded = false),
        Box::new(|m| {
            let id = leaves[50];
            let old = m.nodes[id].parent.unwrap();
            m.nodes[old].children.retain(|&c| c != id);
        }),
        Box::new(|m| _ = m.arrows.remove(2)),
        Box::new(|m| m.arrows.push(crate::model::Arrow { from: leaves[80], to: leaves[3], label: String::new(), color: None, bend: None, look: None })),
    ];
    for (k, step) in steps.iter().enumerate() {
        step(&mut m);
        let (l, want) = full(&m);
        let (key, sig) = route_keys(&l, &m);
        assert_eq!(sig == memo.sig, k < 12, "Schritt {k}: Aufbau");
        let start = memo.start(&l, &m, sig, false);
        // ein Ast weniger oder mehr: der Rest bleibt Ausgangspunkt
        assert!(start.is_some() && start.as_ref().is_some_and(|s| s.fresh.len() < 200), "Schritt {k}: Ausgangspunkt");
        let got = route_memo(&l, &m, start.as_ref(), key, sig, false);
        for (i, (g, w)) in got.edges.iter().zip(&want.edges).enumerate() {
            assert!(g.path == w.path, "Schritt {k}: Ast {i} weicht ab");
        }
        assert!(got.arrows == want.arrows, "Schritt {k}: Beziehungen weichen ab");
        memo = got;
    }
    // Schnellmodus zwischendurch: die genaue Führung danach gleicht der vollen
    for (k, step) in steps.iter().enumerate() {
        step(&mut m);
        set_quick(true);
        let mut l = crate::layout::compute(&m, crate::model::LayoutKind::Mindmap, &measure);
        set_quick(false);
        if l.provisional && k % 2 == 0 {
            // auf einem anderen Thread, mit den Wegen dieses Threads als Ausgangspunkt
            let job = Job::new(&l, &m);
            std::thread::spawn(move || job.run()).join().unwrap().keep();
            assert!(is_exact(&l, &m), "Schritt {k}: Ergebnis gilt für diese Lage");
        }
        if l.provisional {
            crate::layout::reroute(&mut l, &m);
        }
        assert!(!l.provisional, "Schritt {k}: genau geführt");
        let (_, want) = full(&m);
        for (i, (g, w)) in l.curves.iter().zip(&want.edges).enumerate() {
            assert!(g.as_deref() == w.path.as_deref(), "Schnell, Schritt {k}: Ast {i} weicht ab");
        }
        assert!(*l.arrow_paths == *want.arrows, "Schnell, Schritt {k}: Beziehungen weichen ab");
    }
}

#[test]
fn relationship_avoids_topics() {
    let mut m = Map::new("Projekt");
    let a = m.add_child(m.root, "Planung");
    let a1 = m.add_child(a, "Ziele festlegen");
    m.add_child(a, "Budget klären");
    let b = m.add_child(m.root, "Umsetzung");
    m.add_child(b, "Tests");
    let b2 = m.add_child(b, "Rückmeldung einholen");
    let c = m.add_child(m.root, "Team");
    m.nodes[c].side = crate::model::Side::Left;
    let c1 = m.add_child(c, "Entwicklung");
    m.arrows.push(crate::model::Arrow { from: b2, to: a1, label: String::new(), color: None, bend: None, look: None });
    m.arrows.push(crate::model::Arrow { from: c1, to: b2, label: String::new(), color: None, bend: None, look: None });
    let widths: Vec<f32> = m.nodes.iter().map(|n| crate::layout::estimate_text_width(&n.text) + 16.0).collect();
    let measure = |id: NodeId, _d: usize| (widths[id], 26.0);
    let l = crate::layout::compute(&m, crate::model::LayoutKind::Mindmap, &measure);
    for (i, ar) in m.arrows.iter().enumerate() {
        let path = arrow_path(&l, i).expect("Weg");
        for p in &l.placed {
            if p.id == ar.from || p.id == ar.to {
                continue;
            }
            let r = p.rect;
            let hit = path.iter().any(|c| sample(c, 40).iter().any(|&(x, y)| r.contains(x, y)));
            assert!(!hit, "Beziehung {i} läuft durch „{}“", m.nodes[p.id].text);
        }
    }
}

#[test]
fn bend_roundtrip() {
    let c = with_bend((0.0, 0.0), (100.0, 50.0), [(10.0, 5.0), (-20.0, 3.0)]);
    assert_eq!(bend_of(&c), [(10.0, 5.0), (-20.0, 3.0)]);
}

#[test]
fn crossing() {
    assert!(cross((0.0, 0.0), (10.0, 10.0), (0.0, 10.0), (10.0, 0.0)));
    assert!(!cross((0.0, 0.0), (10.0, 0.0), (0.0, 5.0), (10.0, 5.0)));
}

#[test]
fn border() {
    let p = port(r(0.0, 0.0, 100.0, 20.0), (1.0, 0.0), (200.0, 10.0), 4.0);
    assert!((p.0 - 104.0).abs() < 0.01 && (p.1 - 10.0).abs() < 0.01);
}

/// Einfacher Bogen zwischen zwei Punkten ohne Hindernisse.
fn default_arrow(a: Rect, b: Rect, busy_a: [bool; 4], busy_b: [bool; 4]) -> Curve {
    use crate::router::{connect, End, Scene};
    let end = |rect, busy, gap| End { rect, busy, used: Vec::new(), gap, round: false, corner: 0.0, fixed: None };
    connect(&Scene { rects: &[], frames: &[], lines: &[] }, &end(a, busy_a, 0.0), &end(b, busy_b, 4.0), true).unwrap()[0]
}

/// Beziehungen treten in der Seitenmitte senkrecht aus und senkrecht wieder ein,
/// nie an einer Ecke.
#[test]
fn arrows_leave_and_enter_square() {
    let (a, b) = (r(0.0, 0.0, 120.0, 30.0), r(400.0, 200.0, 120.0, 30.0));
    let f = [false; 4];
    for c in [default_arrow(a, b, f, f), default_arrow(b, a, f, f), default_arrow(a, r(30.0, 300.0, 80.0, 26.0), f, f)] {
        // Ziehpunkte liegen senkrecht vor den Anschlussstellen
        for (p, q) in [(c[0], c[1]), (c[3], c[2])] {
            assert!((q.0 - p.0).abs() < 0.01 || (q.1 - p.1).abs() < 0.01, "{c:?}");
        }
    }
    // nicht an der Ecke: oben/unten im mittleren Bereich
    // belegte Seite wird gemieden, auch wenn sie die kürzeste wäre
    let c = default_arrow(a, b, [false, true, false, false], f);
    assert!(c[0].0 < 120.0 - 0.01 || c[0].1 < 0.0 || c[0].1 > 30.0, "{c:?}");
    let c = default_arrow(a, r(0.0, 300.0, 120.0, 30.0), f, f);
    assert!((c[0].0 - 60.0).abs() <= 30.0 && (c[3].0 - 60.0).abs() <= 30.0, "{c:?}");
    assert!(c[0].1 >= 30.0 - 0.01 && c[3].1 <= 300.0, "{c:?}");
}

/// Hin- und Rückweg zwischen zwei Punkten liegen nicht aufeinander.
#[test]
fn there_and_back_are_separate() {
    let mut m = Map::new("Mitte");
    let (a, b) = (m.add_child(m.root, "Hin"), m.add_child(m.root, "Zurück"));
    m.nodes[b].side = crate::model::Side::Left;
    for (from, to) in [(a, b), (b, a)] {
        m.arrows.push(crate::model::Arrow { from, to, label: String::new(), color: None, bend: None, look: None });
    }
    let l = crate::layout::compute(&m, crate::model::LayoutKind::Mindmap, &|_, _| (80.0, 30.0));
    let pts = |i: usize| arrow_path(&l, i).unwrap().iter().flat_map(|c| sample(c, 30)).collect::<Vec<P>>();
    let (there, back) = (pts(0), pts(1));
    let near = there.iter().filter(|p| back.iter().any(|q| (p.0 - q.0).hypot(p.1 - q.1) < 5.0)).count();
    assert!(near * 5 < there.len(), "{near} von {}", there.len());
}

/// Sehr große Map: das erste Bild bekommt für jede Beziehung einen vorläufigen Bogen zwischen ihren
/// Punkten, die genaue Führung danach ist dieselbe wie ohne ihn.
#[test]
fn large_maps_start_with_simple_arcs() {
    let mut m = Map::new("Mitte");
    let mut ids = Vec::new();
    for i in 0..12 {
        let a = m.add_child(m.root, &format!("Ast {i}"));
        ids.extend((0..60).map(|j| m.add_child(a, &format!("Punkt {i}.{j}"))));
    }
    for i in 0..30 {
        m.arrows.push(crate::model::Arrow { from: ids[i * 7], to: ids[719 - i * 11], label: String::new(), color: None, bend: None, look: None });
    }
    let measure = |id: NodeId, _: usize| (crate::layout::estimate_text_width(&m.nodes[id].text) + 16.0, 26.0);
    let compute = || crate::layout::compute(&m, m.style.layout, &measure);
    forget();
    let full = compute();
    forget();
    set_quick(true);
    let mut quick = compute();
    set_quick(false);
    assert!(quick.provisional);
    for (i, a) in m.arrows.iter().enumerate() {
        let p = arrow_path(&quick, i).expect("Bogen");
        let near = |id: NodeId, p: P| grow(quick.get(id).unwrap().rect, 6.0).contains(p.0, p.1);
        assert!(p.len() == 1 && near(a.from, p[0][0]) && near(a.to, p[0][3]), "Beziehung {i}");
    }
    crate::layout::reroute(&mut quick, &m);
    assert!((0..m.arrows.len()).all(|i| arrow_path(&quick, i) == arrow_path(&full, i)));
}

/// Ist ein Ende eingeklappt, endet die Linie am sichtbaren Oberthema.
#[test]
fn folded_ends_move_to_the_visible_parent() {
    let mut m = Map::new("R");
    let a = m.add_child(m.root, "Planung");
    let a1 = m.add_child(a, "Ziele");
    let a2 = m.add_child(a, "Budget");
    let b = m.add_child(m.root, "Umsetzung");
    let arrow = |from, to| crate::model::Arrow { from, to, label: String::new(), color: None, bend: Some([(40.0, -60.0), (-40.0, -60.0)]), look: None };
    m.arrows.push(arrow(b, a1));
    // beide Enden im selben eingeklappten Zweig: nichts zu zeigen
    m.arrows.push(arrow(a1, a2));
    let measure = |_: NodeId, _d: usize| (90.0, 26.0);
    let compute = |m: &Map| crate::layout::compute(m, crate::model::LayoutKind::Mindmap, &measure);
    let open = compute(&m);
    assert_eq!(arrow_ends(&open, &m, &m.arrows[0]), Some((b, a1)));
    m.nodes[a].folded = true;
    let l = compute(&m);
    assert_eq!(arrow_ends(&l, &m, &m.arrows[0]), Some((b, a)));
    assert_eq!(arrow_ends(&l, &m, &m.arrows[1]), None);
    assert!(arrow_path(&l, 1).is_none());
    let end = arrow_path(&l, 0).expect("Weg").last().unwrap()[3];
    let r = l.get(a).unwrap().rect;
    let near = end.0 > r.x - 8.0 && end.0 < r.right() + 8.0 && end.1 > r.y - 8.0 && end.1 < r.bottom() + 8.0;
    assert!(near, "{end:?}");
}

/// Gerade und gewinkelte Beziehungen laufen um Punkte herum statt hindurch.
#[test]
fn straight_and_elbow_relations_avoid_topics() {
    use crate::look::{ArrowLook, LineShape};
    let mut m = Map::new("Projekt");
    let a = m.add_child(m.root, "Planung");
    let a1 = m.add_child(a, "Ziele festlegen");
    m.add_child(a, "Budget klären");
    let b = m.add_child(m.root, "Umsetzung");
    m.add_child(b, "Tests");
    let b2 = m.add_child(b, "Rückmeldung einholen");
    let widths: Vec<f32> = m.nodes.iter().map(|n| crate::layout::estimate_text_width(&n.text) + 16.0).collect();
    let measure = |id: NodeId, _d: usize| (widths[id], 26.0);
    for shape in [LineShape::Straight, LineShape::Elbow] {
        let look = ArrowLook { shape, ..Default::default() }.encode();
        m.arrows = vec![crate::model::Arrow { from: b2, to: a1, label: String::new(), color: None, bend: None, look: Some(look) }];
        let l = crate::layout::compute(&m, crate::model::LayoutKind::Mindmap, &measure);
        let path = arrow_path(&l, 0).expect("Weg");
        for p in l.placed.iter().filter(|p| p.id != a1 && p.id != b2) {
            assert!(!path.iter().any(|c| sample(c, 200).iter().any(|&(x, y)| p.rect.contains(x, y))), "{shape:?} läuft durch „{}“", m.nodes[p.id].text);
        }
        for c in path {
            let square = (c[0].0 - c[3].0).abs() < 0.01 || (c[0].1 - c[3].1).abs() < 0.01;
            assert!(shape == LineShape::Straight || square, "{c:?}");
        }
        assert!(shape == LineShape::Elbow || path.len() == 1);
    }
}

/// Wegpunkte, feste Ansatzseiten und Liniensprung: per Befehl gesetzt, gespeichert und geführt.
#[test]
fn waypoints_and_fixed_sides_are_followed() {
    use crate::engine::Session;
    use crate::look::{ArrowLook, Jump};
    let mut s = Session::new(Map::new("Projekt"));
    let a = s.map.add_child(s.map.root, "Planung");
    let b = s.map.add_child(s.map.root, "Umsetzung");
    s.map.arrows = vec![crate::model::Arrow { from: a, to: b, label: String::new(), color: None, bend: Some([(10.0, 80.0), (10.0, 80.0)]), look: None }];
    let measure = |_: NodeId, _: usize| (100.0, 26.0);
    let layout = |m: &Map| crate::layout::compute(m, crate::model::LayoutKind::Mindmap, &measure);
    for shape in ["curve", "straight", "elbow"] {
        s.execute("arrow.style", serde_json::json!({"index": 0, "shape": shape, "via": [[0.0, 150.0], [60.0, 190.0]], "fromSide": "bottom", "toSide": "top", "jump": "arc"})).unwrap();
        let look = ArrowLook::of(&s.map.arrows[0]);
        assert_eq!((look.sides, look.jump, look.via.points().len()), ([Some(3), Some(2)], Jump::Arc, 2));
        assert!(s.map.arrows[0].bend.is_none(), "Wegpunkte heben die Biegung auf");
        assert_eq!(ArrowLook::decode(&look.encode()), look);
        let l = layout(&s.map);
        let path = arrow_path(&l, 0).unwrap();
        let o = via_origin(&l, &s.map, 0).unwrap();
        for p in [(o.0, o.1 + 150.0), (o.0 + 60.0, o.1 + 190.0)] {
            assert!(path.iter().any(|c| sample(c, 100).iter().any(|q| (q.0 - p.0).abs() < 1.5 && (q.1 - p.1).abs() < 1.5)), "{shape}: {p:?} {path:?}");
        }
        let (from, to) = (l.get(a).unwrap().rect, l.get(b).unwrap().rect);
        assert!((path[0][0].1 - from.bottom()).abs() < 1.0, "{shape}: unten hinaus");
        assert!((path[path.len() - 1][3].1 - (to.y - 4.0)).abs() < 1.0, "{shape}: oben hinein");
    }
    // ohne Wegpunkte gilt die Seite auch für die Wegsuche
    for shape in ["curve", "straight", "elbow"] {
        s.execute("arrow.style", serde_json::json!({"index": 0, "shape": shape, "via": null, "fromSide": "top", "toSide": "auto"})).unwrap();
        let l = layout(&s.map);
        let from = l.get(a).unwrap().rect;
        assert!((arrow_path(&l, 0).unwrap()[0][0].1 - from.y).abs() < 1.0, "{shape}");
    }
    assert!(s.execute("arrow.style", serde_json::json!({"fromSide": "vorn"})).is_err());
    assert!(s.execute("arrow.style", serde_json::json!({"via": [[1.0]]})).is_err());
}
