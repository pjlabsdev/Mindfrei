use super::*;
use crate::export::{GanttScale, GanttSummary};
use serde_json::json;

/// Wurzel mit Ästen A (A1 → A1a, A2) und B (B1); A1 und B1 sind Aufgaben.
fn sample() -> Session {
    let mut m = Map::new("Plan");
    let r = m.root;
    let a = m.add_child(r, "A");
    let a1 = m.add_child(a, "A1");
    m.add_child(a1, "A1a");
    m.add_child(a, "A2");
    let b = m.add_child(r, "B");
    let b1 = m.add_child(b, "B1");
    for (id, from, to) in [(a1, "2026-01-05", "2026-01-09"), (b1, "2026-03-02", "2026-03-06")] {
        m.nodes[id].set_attr(TASK_START, Some(from));
        m.nodes[id].set_attr(TASK_END, Some(to));
    }
    m.nodes[a].note = "geheim".into();
    m.nodes[a].folded = true;
    Session::new(m)
}

fn sel(s: &Session, p: Json) -> Result<Selection> {
    Selection::from_params(s, &p, Scope::Current)
}

/// Texte der Punkte nach Anwendung der Auswahl `p`.
fn texts(s: &Session, p: Json) -> Vec<String> {
    let (m, _) = sel(s, p).unwrap().apply(&s.map, true).unwrap();
    m.preorder().into_iter().map(|i| m.nodes[i].text.clone()).collect()
}

fn id(s: &Session, t: &str) -> NodeId {
    s.map.preorder().into_iter().find(|&i| s.map.nodes[i].text == t).unwrap()
}

#[test]
fn default_keeps_everything() {
    let s = sample();
    let d = sel(&s, json!({})).unwrap();
    assert_eq!(d, Selection::default());
    assert!(d.keeps_map(&Map::new("")));
    assert_eq!(texts(&s, json!({})), ["Plan", "A", "A1", "A1a", "A2", "B", "B1"]);
}

#[test]
fn wrong_values_are_reported() {
    let s = sample();
    for p in [
        json!({"view": "kalender"}),
        json!({"view": 3}),
        json!({"pages": "some"}),
        json!({"pages": [2]}),
        json!({"pages": [0]}),
        json!({"pages": []}),
        json!({"branches": []}),
        json!({"branches": [999]}),
        json!({"branches": [1], "pages": "all"}),
        json!({"branches": [1], "pages": [1]}),
        json!({"levels": 0}),
        json!({"levels": "2"}),
        json!({"unfold": "ja"}),
        json!({"omit": ["farben"]}),
        json!({"omit": "notes"}),
        json!({"from": "irgendwann"}),
        json!({"from": "2026-02-01", "to": "2026-01-01"}),
        json!({"timeline": ["monat"]}),
        json!({"gantt": true}),
        json!({"gantt": {"critical": "ja"}}),
        json!({"gantt": {"scale": "jahre"}}),
        json!({"gantt": {"farbe": true}}),
    ] {
        assert!(sel(&s, p.clone()).is_err(), "{p}");
    }
    // Daten in jeder Schreibweise, null = nicht angegeben
    let v = sel(&s, json!({"from": "30.12.2026", "view": null, "timeline": ["weeks"]})).unwrap();
    assert_eq!(v.from.as_deref(), Some("2026-12-30"));
    assert_eq!(v.timeline, Timeline { today: false, year: false, weeks: true });
    let v = sel(&s, json!({"gantt": {"scale": "weeks", "critical": true, "summary": "bold", "overdue": null}})).unwrap();
    assert_eq!(v.gantt, GanttLook { scale: Some(GanttScale::Weeks), critical: Some(true), summary: Some(GanttSummary::Bold), ..Default::default() });
}

#[test]
fn branches_and_levels() {
    let s = sample();
    let (a, a1, b) = (id(&s, "A"), id(&s, "A1"), id(&s, "B"));
    // ein Ast wird zur eigenen Map und ist aufgeklappt
    assert_eq!(texts(&s, json!({"branches": [a]})), ["A", "A1", "A1a", "A2"]);
    let (m, _) = sel(&s, json!({"branches": [a]})).unwrap().apply(&s.map, true).unwrap();
    assert!(!m.nodes[m.root].folded);
    // mehrere bleiben unter ihren Oberpunkten
    assert_eq!(texts(&s, json!({"branches": [a1, b]})), ["Plan", "A", "A1", "A1a", "B", "B1"]);
    assert_eq!(texts(&s, json!({"branches": [s.map.root]})).len(), 7);
    assert_eq!(texts(&s, json!({"levels": 1})), ["Plan", "A", "B"]);
    assert_eq!(texts(&s, json!({"levels": 1, "branches": [a]})), ["A", "A1", "A2"]);
    // die Map selbst bleibt, wie sie ist
    assert_eq!(s.map.count(), 7);
}

#[test]
fn parts_can_be_left_out() {
    let mut s = sample();
    let (a, b) = (id(&s, "A"), id(&s, "B"));
    s.execute("arrow.add", json!({"from": a, "to": b})).unwrap();
    let all: Vec<&str> = Part::ALL.iter().map(|p| p.1).collect();
    let (m, _) = sel(&s, json!({"omit": all, "unfold": true})).unwrap().apply(&s.map, true).unwrap();
    assert!(m.arrows.is_empty());
    assert!(m.nodes.iter().all(|n| n.note.is_empty() && !n.folded && n.attr(TASK_START).is_none()));
    assert_eq!(s.map.arrows.len(), 1);
    let md = s.execute("file.export", json!({"format": "md"})).unwrap()["content"].to_string();
    let less = s.execute("file.export", json!({"format": "md", "omit": ["notes"]})).unwrap()["content"].to_string();
    assert!(md.contains("geheim") && !less.contains("geheim") && less.contains("A2"), "{less}");
}

#[test]
fn gantt_keeps_only_tasks_in_range() {
    let s = sample();
    assert_eq!(texts(&s, json!({"view": "gantt"})), ["Plan", "A", "A1", "B", "B1"]);
    assert_eq!(texts(&s, json!({"view": "gantt", "from": "2026-01-09", "to": "2026-02-01"})), ["Plan", "A", "A1"]);
    // Aufgaben auszulassen ergäbe ein leeres Diagramm
    let (m, _) = sel(&s, json!({"view": "gantt", "omit": ["tasks"]})).unwrap().apply(&s.map, true).unwrap();
    assert!(m.nodes.iter().any(|n| n.attr(TASK_START).is_some()));
}

#[test]
fn single_pages() {
    let mut s = sample();
    s.execute("page.add", json!({"title": "Zwei"})).unwrap();
    s.execute("page.add", json!({"title": "Drei"})).unwrap();
    let v = sel(&s, json!({"pages": [3, 1, 3]})).unwrap();
    assert_eq!(v.pages, Some(vec![0, 2]));
    let (m, scope) = v.apply(&s.map, true).unwrap();
    assert_eq!((m.page_count(), scope), (2, Scope::All));
    let titles = m.page_titles();
    assert_eq!(titles[1], "Drei");
    assert!(!titles.contains(&"Zwei".to_string()));
}

#[test]
fn commands_use_the_selection() {
    let mut s = sample();
    s.map.style.background = Some("#112233".into());
    let a = id(&s, "A");
    let mm = s.execute("file.exportBranch", json!({"id": a, "format": "mm", "levels": 1})).unwrap()["content"].as_str().unwrap().to_string();
    let m = crate::mm::parse(&mm).unwrap();
    assert_eq!((m.count(), m.nodes[m.root].text.as_str()), (3, "A"));
    assert_eq!(m.style.background.as_deref(), Some("#112233"), "der Ast behält das Aussehen der Map");
    let dir = std::env::temp_dir().join(format!("mindfrei-sel-{}", std::process::id()));
    assert!(s.execute("file.exportBatch", json!({"files": ["x.mm"], "format": "md", "dir": dir, "branches": [1]})).is_err());
}

#[test]
fn gantt_drops_pages_without_tasks() {
    let mut s = sample();
    s.execute("page.add", json!({"title": "Leer"})).unwrap();
    s.execute("page.add", json!({"title": "Kopie", "copy": true, "source": 0})).unwrap();
    let v = sel(&s, json!({"view": "gantt", "pages": "all"})).unwrap();
    let (m, _) = v.apply(&s.map, true).unwrap();
    assert_eq!(m.page_count(), 2);
    assert!(!m.page_titles().contains(&"Leer".to_string()));
    assert_eq!(v.apply(&s.map, false).unwrap().0.page_count(), 3);
}

/// Ein Punkt mit allem, was auf der Map nur als Symbol steht.
fn annotated() -> Map {
    let mut m = Map::new("Plan");
    m.nodes[0].note = "Notiz der Mitte".into();
    let a = m.add_child(m.root, "Ast");
    let png = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==";
    let n = &mut m.nodes[a];
    n.set_attr(TAGS, Some("wichtig"));
    n.attributes.push((COMMENT.into(), "Kim (2026-01-02): eins".into()));
    n.attributes.push((COMMENT.into(), "Alex (2026-01-03): zwei".into()));
    n.attributes.push(("Kosten".into(), "120".into()));
    n.set_prop(P_ATTACH, Some("angebot.pdf:QUJD"));
    n.image = Some(png.into());
    m
}

#[test]
fn documents_carry_comments_attachments_and_own_attributes() {
    let m = annotated();
    let unzip = |b: Vec<u8>, name: &str| {
        let mut z = zip::ZipArchive::new(std::io::Cursor::new(b)).unwrap();
        let mut s = Vec::new();
        std::io::Read::read_to_end(&mut z.by_name(name).unwrap(), &mut s).unwrap();
        s
    };
    let doc = |f: &str| crate::export::document(&m, f, Scope::Current, None).unwrap();
    let texts = [
        String::from_utf8(doc("md")).unwrap(),
        String::from_utf8(doc("html")).unwrap(),
        // Kommentare stehen in Word am Rand
        ["word/document.xml", "word/comments.xml"].map(|part| String::from_utf8(unzip(doc("docx"), part)).unwrap()).concat(),
        String::from_utf8(unzip(doc("xlsx"), "xl/worksheets/sheet1.xml")).unwrap(),
    ];
    for (i, t) in texts.iter().enumerate() {
        for want in ["Notiz der Mitte", "wichtig", "eins", "zwei", "angebot.pdf", "120"] {
            assert!(t.contains(want), "{i}: {want} fehlt");
        }
        assert!(!t.contains("QUJD"), "{i}: Inhalt des Anhangs steht im Text");
    }
    assert!(unzip(doc("docx"), "word/media/image1.png").starts_with(b"\x89PNG"));
    // weglassen geht weiterhin
    let s = Selection { omit: vec![Part::Comments, Part::Attachments, Part::Images], ..Default::default() };
    let t = crate::export::markdown(&s.apply(&m, true).unwrap().0);
    assert!(!t.contains("eins") && !t.contains("angebot") && t.contains("120"));
}

#[test]
fn json_keeps_every_comment() {
    let m = annotated();
    let back = crate::more::from_json_tree(&crate::more::json_tree(&m)).unwrap();
    let ast = back.nodes.iter().find(|n| n.text == "Ast").unwrap();
    assert_eq!(ast.comments().len(), 2);
    assert_eq!(ast.attr("Kosten"), Some("120"));
}

#[test]
fn view_all_and_lists_of_views() {
    let s = Session::new(annotated());
    let get = |p| Selection::from_params(&s, &p, Scope::Current);
    let all = get(json!({"view": "all"})).unwrap();
    assert!(all.unfold && all.scope == Scope::All && all.singles().len() == View::SINGLE.len());
    let two = get(json!({"view": ["details", "map"]})).unwrap();
    assert_eq!(two.singles().iter().map(|s| s.view).collect::<Vec<_>>(), [View::Map, View::Details]);
    assert!(!two.unfold && two.scope == Scope::Current);
    assert_eq!(get(json!({"view": "all", "pages": "current", "unfold": false})).unwrap().scope, Scope::Current);
    assert!(get(json!({"view": []})).is_err() && get(json!({"view": ["nix"]})).is_err());
}
