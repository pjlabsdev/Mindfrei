use super::*;

#[test]
fn bad_numeric_id_is_an_error_not_the_selection() {
    let mut s = Session::default();
    let a = s.execute("node.addChild", json!({"path": "", "text": "A"})).unwrap();
    let a = a["id"].as_u64().unwrap() as usize;
    s.sel = a;
    assert!(s.execute("node.delete", json!({"id": -1})).is_err());
    assert!(s.execute("node.delete", json!({"id": 2.5})).is_err());
    assert!(s.map.nodes[a].alive);
}

#[test]
fn page_index_from_file_is_clamped() {
    let m = mm::parse(r#"<map><node TEXT="A" MINDFREI_PAGE_INDEX="3"><node TEXT="b"/></node></map>"#).unwrap();
    assert_eq!(m.page_index, 0);
    let mut s = Session::new(m);
    s.execute("page.add", json!({})).unwrap();
    let _ = s.execute("file.embedImages", json!({}));
}

#[test]
fn save_as_refuses_foreign_extension_and_coords_stay_finite() {
    let mut s = Session::default();
    assert!(s.execute("file.saveAs", json!({"path": "/tmp/mindfrei-audit-plan.md"})).is_err());
    let a = s.execute("node.addChild", json!({"path": "", "text": "A"})).unwrap()["id"].as_u64().unwrap();
    s.execute("node.move", json!({"id": a, "dx": 1e39, "dy": 0})).unwrap();
    s.execute("node.move", json!({"id": a, "dx": -1e39, "dy": 0})).unwrap();
    let off = s.map.nodes[a as usize].offset.unwrap_or((0.0, 0.0));
    assert!(off.0.is_finite() && off.1.is_finite());
    assert!(s.execute("node.set", json!({"id": a, "background": "blau"})).is_err());
}

#[test]
fn paste_at_root_balances_sides() {
    let mut s = Session::default();
    for t in ["R1", "L1", "R2"] {
        s.execute("node.addChild", json!({"path": "", "text": t})).unwrap();
    }
    let kids = s.map.nodes[s.map.root].children.clone();
    s.map.nodes[kids[0]].side = Side::Right;
    s.map.nodes[kids[1]].side = Side::Left;
    s.map.nodes[kids[2]].side = Side::Right;
    s.sel = kids[1];
    s.execute("edit.copy", json!({})).unwrap();
    s.sel = s.map.root;
    s.execute("edit.paste", json!({})).unwrap();
    let new = *s.map.nodes[s.map.root].children.last().unwrap();
    assert_eq!(s.map.nodes[new].side, Side::Left);
}

/// Ein verschobenes Thema, das frei gelegt wird, liegt genau am Ziel und nach dem Öffnen auch.
#[test]
fn free_topics_keep_their_place() {
    let mut s = Session::default();
    let id = s.execute("node.addMain", json!({"text": "A"})).unwrap()["id"].as_u64().unwrap() as usize;
    s.map.nodes[id].offset = Some((30.0, -20.0));
    s.execute("node.float", json!({"id": id, "x": 400, "y": 120})).unwrap();
    assert_eq!((s.map.nodes[id].free, s.map.nodes[id].offset), (Some((400.0, 120.0)), None));
    // eine Verschiebung aus älteren Sitzungen geht beim Speichern nicht verloren
    s.map.nodes[id].offset = Some((10.0, 5.0));
    let back = crate::mm::parse(&crate::mm::write(&s.map)).unwrap();
    let n = back.nodes.iter().find(|n| n.text == "A").unwrap();
    assert_eq!((n.free, n.offset), (Some((410.0, 125.0)), None));
}

/// Unsinnig große Zahlen ergeben eine Meldung statt eines Absturzes.
#[test]
fn huge_numbers_are_refused() {
    let mut s = Session::default();
    let max = u64::MAX;
    for (cmd, p) in [("page.delete", json!({"index": max})), ("page.rename", json!({"index": max, "title": "x"})), ("page.move", json!({"to": max})), ("spell.replace", json!({"word": "abc", "with": "x", "at": max}))] {
        assert!(s.execute(cmd, p).is_err(), "{cmd}");
    }
    s.execute("table.insert", json!({"rows": 2, "cols": 2})).ok();
    s.execute("table.width", json!({"col": max, "cols": 3, "width": 50})).ok();
    s.execute("table.height", json!({"row": max, "rows": 3, "height": 50})).ok();
}
