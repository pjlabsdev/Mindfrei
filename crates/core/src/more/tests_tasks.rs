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
    let csv = tasks_csv(&[&s.map]);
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

/// Mehrere Seiten sind ein Kalender und eine Tabelle; kein Termin überschreibt einen anderen.
#[test]
fn pages_share_one_calendar_and_one_table() {
    let page = |title: &str| {
        let mut s = Session::new(Map::new(title));
        s.execute("node.addMain", json!({"text": "Prüfung mit einem recht langen Namen, der über eine Zeile der Kalenderdatei hinausgeht – ä ö ü"})).unwrap();
        s.execute("node.task", json!({"path": "0", "end": "2026-12-31"})).unwrap();
        s.map
    };
    let (a, b, other) = (page("Plan"), page("Plan"), page("Anderer"));
    let cal = ics(&[&a, &b], 0);
    assert_eq!(cal.matches("BEGIN:VCALENDAR").count(), 1);
    assert_eq!(cal.matches("DTSTAMP:").count(), 2);
    assert!(cal.lines().all(|l| l.len() <= 75), "{cal}");
    let uids = |c: &str| c.replace("\r\n ", "").lines().filter(|l| l.starts_with("UID:")).map(String::from).collect::<Vec<_>>();
    let (own, foreign) = (uids(&cal), uids(&ics(&[&other], 0)));
    assert!(own[0] != own[1] && !own.contains(&foreign[0]));
    assert_eq!(uids(&ics(&[&a], 0)), own[..1], "beim nächsten Export dieselbe Kennung");
    let csv = tasks_csv(&[&a, &b]);
    assert_eq!((csv.matches('\u{feff}').count(), csv.matches("Thema;").count(), csv.lines().count()), (1, 1, 3));
}

/// Auch wer nur den Beginn einträgt, findet die Aufgabe im Kalender.
#[test]
fn a_task_with_only_a_start_is_an_appointment() {
    let mut m = Map::new("Plan");
    m.nodes[m.root].set_attr(crate::model::TASK_START, Some("2026-12-31"));
    let cal = ics(&[&m], 0);
    assert!(cal.contains("DTSTART;VALUE=DATE:20261231\r\n") && cal.contains("DTEND;VALUE=DATE:20270101\r\n"), "{cal}");
}

/// Dateien anderer Programme nennen manchmal erst das Ende und dann den Beginn.
#[test]
fn swapped_dates_still_make_an_appointment() {
    let mut m = Map::new("Plan");
    m.nodes[m.root].set_attr(crate::model::TASK_START, Some("2026-12-31"));
    m.nodes[m.root].set_attr(crate::model::TASK_END, Some("2026-12-28"));
    let cal = ics(&[&m], 0);
    assert!(cal.contains("DTSTART;VALUE=DATE:20261228\r\n") && cal.contains("DTEND;VALUE=DATE:20270101\r\n"), "{cal}");
}

/// Word-Dokument und Webseite schreiben Daten wie die deutsche Beschriftung; zurück gelesen sind sie wieder gleich.
#[test]
fn documents_show_readable_dates() {
    let mut s = Session::new(Map::new("Plan"));
    s.execute("node.addMain", json!({"text": "Bau"})).unwrap();
    s.execute("node.task", json!({"path": "0", "start": "2026-01-05", "end": "2026-02-06", "progress": 40})).unwrap();
    let doc = |format| crate::export::document(&s.map, format, crate::export::Scope::Current, None).unwrap();
    let html = String::from_utf8(doc("html")).unwrap();
    assert!(html.contains("Start: 05.01.2026 · Ende: 06.02.2026 · Fortschritt: 40 %"), "{html}");
    let back = from_docx(&doc("docx"), "Plan").unwrap();
    let n = &back.nodes[back.nodes[back.root].children[0]];
    let got = ["Start", "Ende", "Fortschritt"].map(|k| n.attr(k).unwrap_or("").to_string());
    assert_eq!((n.text.as_str(), got), ("Bau", ["2026-01-05", "2026-02-06", "40"].map(String::from)));
}

/// Webseite und Markdown schreiben Aufgabe, Tags und Kommentare in Worten; beim Öffnen sind es wieder Angaben.
#[test]
fn web_pages_and_markdown_bring_tasks_back() {
    let mut m = Map::new("Plan");
    let id = m.add_child(m.root, "Bau");
    let leaf = m.add_child(id, "Keller");
    for i in [m.root, id, leaf] {
        let n = &mut m.nodes[i];
        n.note = "Start: Montag\nZweite Zeile".into();
        n.link = Some("https://a.de/x_(y)".into());
        for (k, v) in [(crate::model::TASK_START, "2026-01-05"), (crate::model::TASK_END, "2026-02-06"), (crate::model::TASK_OWNER, "Kim"), (crate::model::TASK_PROGRESS, "40"), (crate::model::TAGS, "eilig, groß")] {
            n.set_attr(k, Some(v));
        }
        n.attributes.push((crate::model::COMMENT.into(), "Kim (2026-12-27 06:13): Stimmt das?\nWirklich?".into()));
        n.attributes.push(("Raum".into(), "12".into()));
    }
    m.nodes[leaf].formula = Some("\\frac{a}{2}".into());
    let doc = |format| String::from_utf8(crate::export::document(&m, format, crate::export::Scope::Current, None).unwrap()).unwrap();
    for back in [from_html(&doc("html"), "x"), crate::import::markdown(&doc("md"), "x")] {
        assert_eq!(back.count(), 3);
        for (n, was) in back.nodes.iter().zip(&m.nodes) {
            assert_eq!((&n.text, &n.link), (&was.text, &was.link));
            assert_eq!(n.note, "Start: Montag\nZweite Zeile\nRaum: 12");
            let sorted = |n: &crate::model::Node| {
                let mut a = n.attributes.clone();
                a.retain(|x| x.0 != "Raum");
                a.sort();
                a
            };
            assert_eq!((sorted(n), &n.formula), (sorted(was), &was.formula));
        }
    }
    // die Webseite trägt auch das Bild in sich
    m.nodes[id].image = Some(crate::media::embed_bytes(&crate::media::photo()).unwrap().into());
    let page = String::from_utf8(crate::export::document(&m, "html", crate::export::Scope::Current, None).unwrap()).unwrap();
    assert_eq!(from_html(&page, "x").nodes[id].image, m.nodes[id].image);
    let back = from_docx(&crate::export::document(&m, "docx", crate::export::Scope::Current, None).unwrap(), "x").unwrap();
    assert_eq!(back.nodes.iter().find(|n| n.text == "Keller").unwrap().tags(), m.nodes[leaf].tags());
}

/// Was KityMinder und das eigene JSON kennen, kommt aus ihnen auch wieder zurück.
#[test]
fn json_formats_keep_what_they_know() {
    let mut m = Map::new("Plan");
    let id = m.add_child(m.root, "Bau");
    m.add_child(id, "Keller");
    let n = &mut m.nodes[id];
    n.icons = vec!["full-2".into()];
    n.folded = true;
    n.set_attr(crate::model::TASK_PROGRESS, Some("50"));
    n.set_attr(crate::model::TAGS, Some("eilig, groß"));
    let km = from_km(&serde_json::from_str(&km(&m)).unwrap()).unwrap();
    for back in [km, from_json_tree(&json_tree(&m)).unwrap()] {
        let (n, was) = (&back.nodes[id], &m.nodes[id]);
        assert_eq!((&n.icons, n.folded, n.tags(), n.attr(crate::model::TASK_PROGRESS)), (&was.icons, true, was.tags(), Some("50")));
    }
}
