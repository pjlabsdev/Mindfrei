use super::*;

/// Mo 4.1.2027 ist der Bezugstag.
fn plan(tasks: &[(&str, &str, &str)]) -> (Session, Vec<NodeId>) {
    let mut s = Session::new(Map::new("Plan"));
    let mut ids = Vec::new();
    for (t, a, b) in tasks {
        let id = s.map.add_child(s.map.root, t);
        s.map.nodes[id].set_attr(TASK_START, Some(a));
        s.map.nodes[id].set_attr(TASK_END, Some(b));
        ids.push(id);
    }
    (s, ids)
}

fn dates(s: &Session, id: NodeId) -> (String, String) {
    let g = |k| s.map.nodes[id].attr(k).unwrap_or("").to_string();
    (g(TASK_START), g(TASK_END))
}

fn d(a: &str, b: &str) -> (String, String) {
    (a.into(), b.into())
}

#[test]
fn iso_roundtrip() {
    for t in ["1900-01-01", "1969-12-31", "1970-01-01", "2024-02-29", "2026-12-31", "2200-12-31"] {
        assert_eq!(day_iso(date_day(t).unwrap()), t);
    }
}

#[test]
fn followers_move_and_keep_workdays() {
    let (mut s, i) = plan(&[("A", "2027-01-04", "2027-01-08"), ("B", "2027-01-11", "2027-01-15"), ("C", "2027-01-20", "2027-01-21")]);
    s.execute("task.link", json!({"from": i[0], "to": i[1]})).unwrap();
    s.execute("task.link", json!({"from": i[1], "to": i[2]})).unwrap();
    assert_eq!(dates(&s, i[1]), d("2027-01-11", "2027-01-15"), "passt schon");
    let undo = s.undo.len();
    // A endet am Dienstag statt Freitag: B rückt auf Mittwoch und dauert weiter 5 Arbeitstage, C hat noch Luft
    let r = s.execute("node.task", json!({"id": i[0], "end": "2027-01-12"})).unwrap();
    assert_eq!(dates(&s, i[1]), d("2027-01-13", "2027-01-19"));
    assert_eq!(dates(&s, i[2]), d("2027-01-20", "2027-01-21"));
    assert_eq!(r["moved"], json!([i[1]]));
    // noch ein Tag: jetzt auch C
    s.execute("node.task", json!({"id": i[0], "end": "2027-01-13"})).unwrap();
    assert_eq!(dates(&s, i[1]), d("2027-01-14", "2027-01-20"));
    assert_eq!(dates(&s, i[2]), d("2027-01-21", "2027-01-22"));
    // nach vorne rückt nichts; je Befehl ein Schritt im Verlauf
    s.execute("node.task", json!({"id": i[0], "end": "2027-01-05"})).unwrap();
    assert_eq!(dates(&s, i[1]), d("2027-01-14", "2027-01-20"));
    assert_eq!(s.undo.len(), undo + 3);
}

#[test]
fn link_shifts_across_weekend_and_with_lag() {
    let (mut s, i) = plan(&[("A", "2027-01-04", "2027-01-08"), ("B", "2027-01-04", "2027-01-05")]);
    s.execute("task.link", json!({"from": i[0], "to": i[1]})).unwrap();
    assert_eq!(dates(&s, i[1]), d("2027-01-11", "2027-01-12"));
    s.execute("task.link", json!({"from": i[0], "to": i[1], "lag": 2})).unwrap();
    assert_eq!(dates(&s, i[1]), d("2027-01-13", "2027-01-14"));
    assert_eq!(links(&s.map), [Link { from: i[0], to: i[1], lag: 2 }]);
    // bleibt beim Speichern erhalten
    let back = crate::mm::parse(&crate::mm::write(&s.map)).unwrap();
    assert_eq!(links(&back).len(), 1);
    assert_eq!(links(&back)[0].lag, 2);
    s.execute("task.unlink", json!({"to": i[1]})).unwrap();
    assert!(links(&s.map).is_empty());
    assert!(s.execute("task.unlink", json!({"to": i[1]})).is_err());
}

#[test]
fn own_change_respects_predecessor() {
    let (mut s, i) = plan(&[("A", "2027-01-04", "2027-01-08"), ("B", "2027-01-11", "2027-01-15")]);
    s.execute("task.link", json!({"from": i[0], "to": i[1]})).unwrap();
    s.execute("node.task", json!({"id": i[1], "start": "2027-01-06", "end": "2027-01-12"})).unwrap();
    assert_eq!(dates(&s, i[1]), d("2027-01-11", "2027-01-15"));
    s.execute("node.task", json!({"id": i[1], "start": "2027-01-06"})).unwrap();
    assert_eq!(dates(&s, i[1]), d("2027-01-11", "2027-01-15"), "nur der Start: Ende bleibt");
}

#[test]
fn circles_and_missing_dates_are_refused() {
    let (mut s, i) = plan(&[("A", "2027-01-04", "2027-01-05"), ("B", "2027-01-06", "2027-01-07"), ("C", "2027-01-08", "2027-01-08")]);
    s.execute("task.link", json!({"from": i[0], "to": i[1]})).unwrap();
    s.execute("task.link", json!({"from": i[1], "to": i[2]})).unwrap();
    assert!(s.execute("task.link", json!({"from": i[2], "to": i[0]})).unwrap_err().contains("Kreis"));
    assert!(s.execute("task.link", json!({"from": i[0], "to": i[0]})).is_err());
    let e = s.map.add_child(s.map.root, "Ohne");
    assert!(s.execute("task.link", json!({"from": i[0], "to": e})).unwrap_err().contains("Datum"));
    assert!(s.execute("task.link", json!({"from": i[0]})).is_err());
    // Kreis aus einer fremden Datei: kein Hänger
    let c = s.map.ensure_uid(i[2]);
    s.map.nodes[i[0]].set_prop(P_AFTER, Some(&c));
    s.execute("node.task", json!({"id": i[0], "end": "2027-02-05"})).unwrap();
    slack(&tasks(&s.map), &links(&s.map));
}

#[test]
fn critical_path_and_slack() {
    // A → B → D bestimmt das Ende, C (parallel, kurz) hat Puffer
    let (mut s, i) = plan(&[("A", "2027-01-04", "2027-01-08"), ("B", "2027-01-11", "2027-01-15"), ("C", "2027-01-11", "2027-01-12"), ("D", "2027-01-18", "2027-01-19")]);
    for (a, b) in [(0, 1), (0, 2), (1, 3), (2, 3)] {
        s.execute("task.link", json!({"from": i[a], "to": i[b]})).unwrap();
    }
    let sl = slack(&tasks(&s.map), &links(&s.map));
    assert_eq!((sl[&i[0]], sl[&i[1]], sl[&i[2]], sl[&i[3]]), (0, 0, 3, 0));
    let t = s.execute("inspect.tasks", json!({})).unwrap();
    assert_eq!(t["tasks"][2]["slack"], 3);
    assert_eq!(t["tasks"][3]["critical"], true);
    assert_eq!(t["tasks"][3]["after"].as_array().unwrap().len(), 2);
}

#[test]
fn copies_link_to_copies_and_deleted_tasks_do_not_count() {
    let (mut s, i) = plan(&[("Phase", "2027-01-04", "2027-01-04")]);
    let a = s.map.add_child(i[0], "A");
    let b = s.map.add_child(i[0], "B");
    for (n, t) in [(a, "2027-01-05"), (b, "2027-01-06")] {
        s.map.nodes[n].set_attr(TASK_START, Some(t));
        s.map.nodes[n].set_attr(TASK_END, Some(t));
    }
    s.execute("task.link", json!({"from": a, "to": b})).unwrap();
    s.execute("edit.duplicate", json!({"id": i[0]})).unwrap();
    let l = links(&s.map);
    assert_eq!(l.len(), 2);
    assert!(l.iter().any(|l| l.from != a && l.to != b && s.map.nodes[l.from].parent == s.map.nodes[l.to].parent), "{l:?}");
    s.execute("node.delete", json!({"id": a})).unwrap();
    assert_eq!(links(&s.map).len(), 1);
}

#[test]
fn kept_plan_shows_delay() {
    let (mut s, i) = plan(&[("A", "2027-01-04", "2027-01-08"), ("B", "2027-01-11", "2027-01-15")]);
    assert_eq!(delay(&s.map.nodes[i[0]]), None);
    s.execute("task.keepPlan", json!({})).unwrap();
    assert_eq!(delay(&s.map.nodes[i[0]]), Some(0));
    // Freitag → Dienstag: zwei Arbeitstage später
    s.execute("node.task", json!({"id": i[0], "end": "2027-01-12"})).unwrap();
    s.execute("node.task", json!({"id": i[1], "end": "2027-01-13"})).unwrap();
    let t = s.execute("inspect.tasks", json!({})).unwrap();
    assert_eq!(t["tasks"][0]["delay"], 2);
    assert_eq!(t["tasks"][0]["planned"]["end"], "2027-01-08");
    assert_eq!(t["tasks"][1]["delay"], -2);
    let back = crate::mm::parse(&crate::mm::write(&s.map)).unwrap();
    assert_eq!(back.nodes.iter().filter(|n| baseline(n).is_some()).count(), 2);
    s.execute("task.dropPlan", json!({})).unwrap();
    assert!(baseline(&s.map.nodes[i[0]]).is_none());
}

#[test]
fn a_mistyped_year_does_not_stall_the_plan() {
    let day = |d: &str| crate::model::date_day(d);
    let mut tasks: Vec<(usize, Dates)> = (1..2000).map(|i| (i, (day("2027-01-04"), day("2027-01-08")))).collect();
    tasks.push((0, (day("2027-01-04"), day("2199-12-31"))));
    let began = std::time::Instant::now();
    let left = slack(&tasks, &[]);
    assert_eq!((left[&0], left[&1]), (0, workdays_after(day("2027-01-08").unwrap(), day("2199-12-31").unwrap())));
    assert!(left[&1] > 40_000 && began.elapsed().as_secs() < 2);
}

#[test]
fn merged_and_typed_dates_keep_the_order() {
    let (mut s, t) = plan(&[("A", "2026-03-02", "2026-03-03"), ("B", "2026-03-04", "2026-03-05"), ("C", "2026-03-06", "2026-03-09")]);
    s.execute("task.link", json!({"from": t[0], "to": t[1]})).unwrap();
    s.execute("task.link", json!({"from": t[1], "to": t[2]})).unwrap();
    let start = s.clone();
    // als Attribut eingetragen rückt der Rest ebenso nach
    s.execute("node.attribute", json!({"id": t[0], "name": "Ende", "value": "2026-03-04"})).unwrap();
    assert_eq!((dates(&s, t[1]), dates(&s, t[2])), (d("2026-03-05", "2026-03-06"), d("2026-03-09", "2026-03-10")));
    // A und C in einem: B wartet weiter auf A, aber A nicht auf B
    let mut s = start;
    s.execute("node.mergeDuplicates", json!({"ids": [t[0], t[2]]})).unwrap();
    let left = links(&s.map);
    assert_eq!(left, [Link { from: t[0], to: t[1], lag: 0 }]);
}
