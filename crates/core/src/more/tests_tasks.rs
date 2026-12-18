use super::*;

#[test]
fn kanban_sort_milestone_workdays_csv() {
    let mut s = Session::new(Map::new("Board"));
    let col = s.execute("node.addChild", json!({"id": 0, "text": "Offen"})).unwrap()["id"].as_u64().unwrap() as usize;
    for (t, end, prio) in [("Zeta", "2026-03-10", "full-3"), ("Alpha", "2026-03-02", "full-1"), ("Mitte", "2026-03-05", "full-2")] {
        let id = s.execute("node.addChild", json!({"id": col, "text": t})).unwrap()["id"].as_u64().unwrap() as usize;
        s.map.nodes[id].set_attr(crate::model::TASK_START, Some("2026-03-02"));
        s.map.nodes[id].set_attr(crate::model::TASK_END, Some(end));
        s.map.nodes[id].icons.push(prio.into());
    }
    let names = |s: &Session| s.map.nodes[col].children.iter().map(|&c| s.map.nodes[c].text.clone()).collect::<Vec<_>>();
    s.execute("kanban.sort", json!({"by": "text"})).unwrap();
    assert_eq!(names(&s), ["Alpha", "Mitte", "Zeta"]);
    s.execute("kanban.sort", json!({"by": "due", "desc": true})).unwrap();
    assert_eq!(names(&s), ["Zeta", "Mitte", "Alpha"]);
    s.execute("kanban.sort", json!({"by": "priority", "column": "Offen"})).unwrap();
    assert_eq!(names(&s), ["Alpha", "Mitte", "Zeta"]);
    assert!(s.execute("kanban.sort", json!({"by": "farbe"})).is_err());
    // Alpha: Start = Ende → Meilenstein; 2.–10. März 2026 (Mo–Di der übernächsten Woche) = 7 Arbeitstage
    let enc = "layout=sunburst;shape=rect;line=straight;numbering=true;rainbow=false;coloredLines=true";
    s.execute("style.apply", json!({"style": enc})).unwrap();
    assert_eq!(s.map.style.layout, crate::model::LayoutKind::Sunburst);
    assert!(s.map.style.numbering);
    assert!(s.execute("style.apply", json!({"style": "quatsch"})).is_err());
    let alpha = s.map.nodes[col].children[0];
    assert!(is_milestone(&s.map.nodes[alpha]));
    assert_eq!(workdays(day_number("2026-03-02").unwrap(), day_number("2026-03-10").unwrap()), 7);
    assert_eq!(day_number("1970-01-01"), Some(0));
    let zeta = s.map.nodes[col].children[2];
    s.execute("task.milestone", json!({"id": zeta})).unwrap();
    assert!(is_milestone(&s.map.nodes[zeta]));
    let t = s.execute("inspect.tasks", json!({})).unwrap();
    assert_eq!(t["tasks"].as_array().unwrap().len(), 3);
    let csv = tasks_csv(&s.map);
    assert!(csv.contains("\"Zeta\";2;2026-03-02;2026-03-10;7;;\"\";ja"), "{csv}");
    let bytes = crate::export::document(&s.map, "csv", crate::export::Scope::Current, None).unwrap();
    assert!(String::from_utf8(bytes).unwrap().starts_with('\u{feff}'));
}
