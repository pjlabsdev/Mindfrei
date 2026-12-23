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

/// Die Formel zählt wie der Kalender, auch über Jahrhunderte und vor 1970.
#[test]
fn workdays_match_the_calendar() {
    let slow = |a: i64, b: i64| (a..=b).filter(|d| (d + 3).rem_euclid(7) < 5).count() as i64;
    for a in -20..20 {
        for b in a..a + 30 {
            assert_eq!(workdays(a, b), slow(a, b), "{a} bis {b}");
            assert_eq!(workdays(b, a), slow(a, b));
        }
    }
    assert_eq!(workdays(day_number("1900-01-01").unwrap(), day_number("2200-12-31").unwrap()), slow(-25567, 84370));
}

/// AutoSpeichern legt nicht bei jedem Speichern eine Fassung an.
#[test]
fn recent_versions_are_noticed() {
    let d = std::env::temp_dir().join(format!("mindfrei-fassung-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    let f = d.join("plan.mm");
    Session::default().save_to(f.clone()).unwrap();
    assert!(!version_within(&f, 600));
    backup(&f, 50).unwrap();
    assert!(version_within(&f, 600));
    assert!(!version_within(&f, 0));
    std::fs::remove_dir_all(versions_dir(&f)).unwrap();
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn one_day_task_can_stay_a_bar() {
    let mut s = Session::new(Map::new("Plan"));
    let id = s.execute("node.addChild", json!({"id": 0, "text": "Abnahme"})).unwrap()["id"].as_u64().unwrap() as usize;
    s.execute("node.task", json!({"id": id, "start": "2026-03-02", "end": "2026-03-02"})).unwrap();
    assert!(is_milestone(&s.map.nodes[id]), "ein Tag gilt von selbst als Meilenstein");
    // Umschalten macht den Balken, nochmal wieder die Raute
    s.execute("task.milestone", json!({"id": id})).unwrap();
    assert!(!is_milestone(&s.map.nodes[id]));
    s.execute("task.milestone", json!({"id": id})).unwrap();
    assert!(is_milestone(&s.map.nodes[id]));
    // bei mehreren Tagen bleibt keine Markierung zurück
    s.execute("node.task", json!({"id": id, "end": "2026-03-05"})).unwrap();
    s.execute("task.milestone", json!({"id": id, "on": false})).unwrap();
    assert_eq!(s.map.nodes[id].prop(P_MILESTONE), None);
    // „Aufgabe entfernen“ nimmt die Markierung mit
    s.execute("task.milestone", json!({"id": id, "on": true})).unwrap();
    s.execute("node.task", json!({"id": id, "owner": null})).unwrap();
    assert!(is_milestone(&s.map.nodes[id]));
    s.execute("node.task", json!({"id": id, "start": null, "end": null, "owner": null, "progress": null})).unwrap();
    assert!(!is_milestone(&s.map.nodes[id]));
}
