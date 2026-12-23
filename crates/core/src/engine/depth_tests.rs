use super::*;

fn chain(n: usize) -> Map {
    let mut m = Map::new("Wurzel");
    let mut cur = m.root;
    for i in 0..n {
        cur = m.add_child(cur, &format!("Ebene {i}"));
    }
    m
}

#[test]
fn deep_maps_are_safe_on_a_small_stack() {
    // 3000 Ebenen auf 1 MB Stapel (Hauptthread unter Windows); Debug-Build verbraucht am meisten
    std::thread::Builder::new()
        .stack_size(1 << 20)
        .spawn(|| {
            let m = chain(3000);
            let meas = |_: NodeId, _: usize| (80.0, 20.0);
            for k in [crate::model::LayoutKind::Mindmap, crate::model::LayoutKind::OrgChart, crate::model::LayoutKind::Tree, crate::model::LayoutKind::Fishbone, crate::model::LayoutKind::Timeline] {
                let l = crate::layout::compute(&m, k, &meas);
                assert_eq!(l.placed.len(), m.count());
            }
            let xml = crate::mm::write(&m);
            crate::mm::parse(&xml).unwrap();
            let _ = crate::export::markdown(&m);
            let _ = crate::export::html(&m);
            let _ = crate::export::opml(&m);
            #[cfg(not(target_arch = "wasm32"))]
            {
                crate::office::docx(&m).unwrap();
                crate::office::xmind(&m).unwrap();
                crate::office::mmap(&m).unwrap();
                crate::office::pptx(&m, None).unwrap();
                crate::office::xlsx(&m).unwrap();
            }
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn too_deep_is_refused() {
    std::thread::Builder::new().stack_size(8 << 20).spawn(too_deep_inner).unwrap().join().unwrap();
}

fn too_deep_inner() {
    let m = chain(crate::model::MAX_DEPTH + 5);
    assert!(crate::mm::parse(&crate::mm::write(&m)).is_err());
    let mut s = Session { map: chain(crate::model::MAX_DEPTH), ..Default::default() };
    let leaf = s.map.nodes.len() - 1;
    s.sel = leaf;
    assert!(s.execute("node.addChild", json!({"text": "zu tief"})).is_err());
    assert_eq!(s.map.max_depth(), crate::model::MAX_DEPTH);
    // Unter mehreren Punkten scheitert nur dieser, und zwar erst, nachdem der neue schon angelegt war.
    let (a, b) = (s.map.add_child(s.map.root, "A"), s.map.add_child(s.map.root, "B"));
    let before = s.map.clone();
    assert_eq!(s.execute_many(&[a, leaf, b], "node.addChild", json!({"text": "neu"})), Ok(2));
    assert_eq!([a, leaf, b].map(|n| s.map.nodes[n].children.len()), [1, 0, 1]);
    assert_eq!((s.map.nodes.len(), s.undo.len(), s.quiet, s.bundled), (before.nodes.len() + 2, 1, false, false));
    s.execute("edit.undo", json!({})).unwrap();
    assert!(s.map == before);
}
