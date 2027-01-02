use super::*;
use crate::engine::Session;
use serde_json::json;

fn run(s: &mut Session, cmd: &str, p: Json) -> Json {
    s.execute(cmd, p).unwrap_or_else(|e| panic!("{cmd}: {e}"))
}

/// Mitte mit A (A1, A2), B und C; ab hier zeichnet Anna auf.
fn session() -> (Session, [NodeId; 6]) {
    let mut s = Session::default();
    let r = s.map.root;
    let a = s.map.add_child(r, "A");
    let a1 = s.map.add_child(a, "A1");
    let a2 = s.map.add_child(a, "A2");
    let b = s.map.add_child(r, "B");
    let c = s.map.add_child(r, "C");
    run(&mut s, "track.set", json!({"on": true, "author": "Anna"}));
    (s, [r, a, a1, a2, b, c])
}

fn kinds(s: &Session) -> Vec<(String, Kind)> {
    s.map.changes().iter().map(|e| (s.map.nodes[e.id].text.clone(), e.change.kind)).collect()
}

fn outline(m: &Map) -> String {
    crate::engine::outline_text(m, m.root)
}

/// Text, Notiz, Hintergrund, fett und Elternthema
type Plain = (String, String, Option<String>, bool, Option<NodeId>);

/// Inhalt ohne Kennungen, die beim Aufzeichnen vergeben werden
fn plain(m: &Map) -> Vec<Plain> {
    m.preorder().into_iter().map(|i| &m.nodes[i]).map(|n| (n.text.clone(), n.note.clone(), n.background.clone(), n.bold, n.parent)).collect()
}

#[test]
fn off_by_default_and_nothing_is_marked() {
    let mut s = Session::default();
    run(&mut s, "node.addChild", json!({"text": "x"}));
    assert!(!s.map.tracking() && !s.map.has_changes());
}

#[test]
fn every_kind_is_recorded_with_name_and_date() {
    let (mut s, [r, a, a1, a2, b, c]) = session();
    let new = run(&mut s, "node.addChild", json!({"id": b, "text": "neu"}))["id"].as_u64().unwrap() as usize;
    run(&mut s, "node.edit", json!({"id": a, "newText": "A anders"}));
    run(&mut s, "node.set", json!({"id": a, "note": "Notiz"}));
    run(&mut s, "format.bold", json!({"id": a2}));
    run(&mut s, "node.reparent", json!({"id": a1, "parent": c}));
    run(&mut s, "node.delete", json!({"id": b}));
    assert_eq!(
        kinds(&s),
        [("A anders", Kind::Text), ("A anders", Kind::Content), ("A2", Kind::Format), ("B", Kind::Delete), ("C", Kind::Move)].map(|(t, k)| (if k == Kind::Move { "A1" } else { t }.to_string(), k))
    );
    // selbst Eingefügtes ist beim Löschen wirklich weg, Fremdes bleibt markiert stehen
    assert!(!s.map.nodes[new].alive && s.map.nodes[b].alive && s.map.marked_deleted(b));
    let c = &s.map.changes()[0].change;
    assert_eq!((c.author.as_str(), c.old_text()), ("Anna", Some("A")));
    assert_eq!(c.date.len(), "2026-12-26 07:08".len());
    assert!(s.map.nodes[r].changes.is_empty());
}

#[test]
fn accepting_keeps_and_rejecting_restores() {
    for accept in [true, false] {
        let (mut s, [_, a, a1, a2, b, c]) = session();
        let before = plain(&s.map);
        run(&mut s, "node.edit", json!({"id": a, "newText": "Z"}));
        run(&mut s, "format.marker", json!({"id": a, "color": "#ff0000"}));
        run(&mut s, "node.reparent", json!({"id": a2, "parent": c}));
        run(&mut s, "node.reparent", json!({"id": c, "parent": a1}));
        run(&mut s, "node.addChild", json!({"id": c, "text": "neu"}));
        run(&mut s, "node.addParent", json!({"id": a1, "text": "dazwischen"}));
        run(&mut s, "node.delete", json!({"id": b}));
        let after = plain(&s.map.settled(Verdict::Accept));
        assert!(s.map.changes().len() >= 6, "{:?}", kinds(&s));
        run(&mut s, if accept { "track.acceptAll" } else { "track.rejectAll" }, json!({}));
        assert!(!s.map.has_changes());
        assert_eq!(plain(&s.map), if accept { after } else { before }, "angenommen={accept}");
        assert_eq!(s.map.nodes[b].alive, !accept);
        // ein Schritt im Verlauf
        run(&mut s, "edit.undo", json!({}));
        assert!(s.map.has_changes() && s.map.tracking());
    }
}

#[test]
fn going_back_to_the_start_is_no_change() {
    let (mut s, [r, a, a1, _, b, _]) = session();
    run(&mut s, "node.edit", json!({"id": a, "newText": "Z"}));
    run(&mut s, "node.edit", json!({"id": a, "newText": "A"}));
    run(&mut s, "format.bold", json!({"id": a1}));
    run(&mut s, "format.bold", json!({"id": a1}));
    run(&mut s, "node.moveBottom", json!({"id": a}));
    run(&mut s, "node.moveTop", json!({"id": a}));
    run(&mut s, "node.reparent", json!({"id": a1, "parent": b}));
    run(&mut s, "node.reparent", json!({"id": a1, "parent": a}));
    // hinter A2 statt davor: verschoben bleibt verschoben, bis der Platz stimmt
    assert_eq!(kinds(&s), [("A1".to_string(), Kind::Move)]);
    run(&mut s, "node.moveTop", json!({"id": a1}));
    assert_eq!(kinds(&s), []);
    assert!(s.map.nodes[r].children[0] == a);
}

#[test]
fn moving_one_topic_marks_only_that_one() {
    let (mut s, [_, a, ..]) = session();
    for t in ["D", "E", "F"] {
        let r = s.map.root;
        s.map.add_child(r, t);
    }
    s.track_from_here();
    let row = s.map.nodes[s.map.root].children.clone();
    for (id, cmd) in [(row[4], "node.moveTop"), (a, "node.moveBottom"), (row[2], "node.moveUp")] {
        let mut t = s.map.clone();
        std::mem::swap(&mut t, &mut s.map);
        s.track_from_here();
        run(&mut s, cmd, json!({"id": id, "list": true}));
        let list = s.map.changes();
        assert_eq!(list.iter().map(|e| e.id).collect::<Vec<_>>(), [id], "{cmd}");
        run(&mut s, "track.reject", json!({"id": id}));
        assert_eq!(s.map.nodes[s.map.root].children, row);
    }
}

#[test]
fn several_people_are_kept_apart() {
    let (mut s, [_, a, _, _, b, _]) = session();
    run(&mut s, "node.edit", json!({"id": a, "newText": "Anna"}));
    let neu = run(&mut s, "node.addChild", json!({"id": b, "text": "von Anna"}))["id"].as_u64().unwrap() as usize;
    s.author = "Ben".into();
    run(&mut s, "node.edit", json!({"id": a, "newText": "Ben"}));
    run(&mut s, "node.edit", json!({"id": neu, "newText": "von Anna und Ben"}));
    // Annas neuen Punkt kann Ben nur zum Löschen vorschlagen
    run(&mut s, "node.delete", json!({"id": neu}));
    assert!(s.map.nodes[neu].alive);
    let list = s.map.changes();
    let who: Vec<_> = list.iter().map(|e| (e.id, e.change.kind, e.change.author.as_str())).collect();
    assert_eq!(who, [(a, Kind::Text, "Anna"), (a, Kind::Text, "Ben"), (neu, Kind::Insert, "Anna"), (neu, Kind::Text, "Ben"), (neu, Kind::Delete, "Ben")]);
    // Annas Änderung ablehnen lässt Bens Text stehen, der ersetzt danach den ersten
    run(&mut s, "track.reject", json!({"id": a, "index": 0}));
    assert_eq!(s.map.nodes[a].text, "Ben");
    assert_eq!(s.map.changes()[0].change.old_text(), Some("A"));
    let v = run(&mut s, "track.rejectAll", json!({"author": "Ben"}));
    assert_eq!(v["decided"], 3);
    assert_eq!((s.map.nodes[a].text.as_str(), s.map.nodes[neu].text.as_str()), ("A", "von Anna"));
    assert_eq!(kinds(&s), [("von Anna".to_string(), Kind::Insert)]);
}

#[test]
fn a_deleted_branch_keeps_its_place_relations_and_content() {
    let (mut s, [r, a, a1, _, b, c]) = session();
    run(&mut s, "arrow.add", json!({"from": a1, "to": c}));
    let row = s.map.nodes[r].children.clone();
    let before = outline(&s.map);
    run(&mut s, "node.delete", json!({"id": a}));
    assert_eq!((outline(&s.map), &s.map.nodes[r].children), (before, &row));
    assert_eq!(s.map.arrows.len(), 1);
    assert!(s.map.marked_deleted(a1) && !s.map.nodes[a1].has_change(Kind::Delete));
    assert_eq!(s.map.changes()[0].below, 2);
    assert!(s.execute("node.delete", json!({"id": a1})).unwrap_err().contains("schon als gelöscht"));
    // über einen Unterpunkt entschieden gilt es dem ganzen Ast
    run(&mut s, "track.accept", json!({"id": a1}));
    assert!(!s.map.nodes[a].alive && !s.map.nodes[a1].alive && s.map.arrows.is_empty());
    assert_eq!(s.map.nodes[r].children, [b, c]);
}

#[test]
fn many_topics_and_macros_count_like_single_steps() {
    let (mut s, [_, a, a1, a2, b, c]) = session();
    s.execute_many(&[a, a1, b], "node.delete", json!({})).unwrap();
    assert_eq!(kinds(&s), [("A".to_string(), Kind::Delete), ("B".to_string(), Kind::Delete)]);
    s.execute_steps("zwei", vec![("node.edit", json!({"id": c, "newText": "C2"})), ("node.addChild", json!({"id": c, "text": "neu"}))]).unwrap();
    assert_eq!(kinds(&s).len(), 4);
    assert_eq!(s.undo.len(), 2);
    run(&mut s, "edit.undo", json!({"steps": 2}));
    assert!(!s.map.has_changes() && s.map.nodes[a2].alive);
    run(&mut s, "edit.redo", json!({"steps": 2}));
    assert_eq!(kinds(&s).len(), 4);
}

#[test]
fn direct_edits_are_recorded_too() {
    let (mut s, [_, a, ..]) = session();
    s.checkpoint("Notiz");
    for t in ["H", "Ha", "Hallo"] {
        s.map.nodes[a].note = t.into();
        s.track();
    }
    let list = s.map.changes();
    assert_eq!((list.len(), &list[0].change.old["note"]), (1, &json!("")));
    // ohne eigenen Aufruf spätestens beim nächsten Befehl
    s.map.nodes[a].text = "direkt".into();
    run(&mut s, "node.toggleFold", json!({"id": a}));
    assert_eq!(s.map.changes().len(), 2);
}

#[test]
fn cut_and_paste_moves_links_along() {
    let (mut s, [_, a, a1, _, b, c]) = session();
    s.map.nodes[a1].uid = "ID_5".into();
    s.map.nodes[b].link = Some("#ID_5".into());
    s.track_from_here();
    run(&mut s, "edit.cut", json!({"id": a1}));
    let id = run(&mut s, "edit.paste", json!({"id": c}))["id"].as_u64().unwrap() as usize;
    assert_eq!(kinds(&s), [("A1".to_string(), Kind::Delete), ("A1".to_string(), Kind::Insert)]);
    assert_eq!((s.map.nodes[id].uid.as_str(), s.map.nodes[a1].uid.as_str()), ("ID_5", ""));
    // eine Kopie des Asts nimmt weder Markierungen noch Gelöschtes mit
    run(&mut s, "edit.copy", json!({"id": a}));
    run(&mut s, "track.set", json!({"on": false}));
    let id = run(&mut s, "edit.paste", json!({"id": c}))["id"].as_u64().unwrap() as usize;
    assert_eq!(s.map.nodes[id].children.len(), 1);
    assert!(s.map.nodes[id].changes.is_empty());
}

#[test]
fn the_file_keeps_everything_and_survives_damage() {
    let (mut s, [_, a, a1, a2, b, _]) = session();
    run(&mut s, "node.edit", json!({"id": a, "newText": "Zeile \"1\"\nzwei <&>"}));
    run(&mut s, "node.task", json!({"id": a, "start": "2026-01-05"}));
    run(&mut s, "table.create", json!({"id": a2, "rows": 2, "cols": 2}));
    run(&mut s, "node.reparent", json!({"id": a1, "parent": b}));
    run(&mut s, "node.delete", json!({"id": b}));
    let xml = crate::mm::write(&s.map);
    let mut back = Session::from_bytes(xml.as_bytes(), None).unwrap();
    assert!(back.map.tracking());
    let list = |m: &Map| m.changes().into_iter().map(|e| (m.nodes[e.id].text.clone(), e.change)).collect::<Vec<_>>();
    assert_eq!(list(&back.map), list(&s.map));
    run(&mut back, "track.rejectAll", json!({}));
    assert_eq!(outline(&back.map), outline(&s.map.settled(Verdict::Reject)));
    // Unsinn im Attribut fällt weg, statt die Datei unlesbar zu machen
    for bad in ["[{&quot;kind&quot;:&quot;text&quot;,&quot;old&quot;:{&quot;font_scale&quot;:1e40,&quot;text&quot;:7}}]", "[1,{&quot;kind&quot;:&quot;x&quot;}]", "{", ""] {
        let xml = format!("<map version=\"1\"><node TEXT=\"r\"><node TEXT=\"k\" MINDFREI_CHANGES=\"{bad}\"/></node></map>");
        let mut s = Session::from_bytes(xml.as_bytes(), None).unwrap();
        let _ = s.execute("track.rejectAll", json!({}));
        assert_eq!(s.map.nodes[1].text, "k");
        assert!(s.map.nodes[1].font_scale.is_none_or(|f| f < 100.0));
    }
}

#[test]
fn the_four_views_keep_the_numbers() {
    let (mut s, [r, a, a1, _, b, c]) = session();
    run(&mut s, "arrow.add", json!({"from": a1, "to": b}));
    run(&mut s, "arrow.add", json!({"from": c, "to": a}));
    run(&mut s, "node.edit", json!({"id": a, "newText": "Z"}));
    run(&mut s, "node.delete", json!({"id": b}));
    let new = run(&mut s, "node.addChild", json!({"id": c, "text": "neu"}))["id"].as_u64().unwrap() as usize;
    assert!(s.map.in_markup(Markup::All).is_none());
    let done = s.map.in_markup(Markup::None).unwrap();
    assert_eq!(done.nodes[r].children, [a, c]);
    assert_eq!((done.nodes[a].text.as_str(), done.arrows.len(), done.nodes.len()), ("Z", 2, s.map.nodes.len()));
    let was = s.map.in_markup(Markup::Original).unwrap();
    assert_eq!(was.nodes[r].children, [a, b, c]);
    assert!(was.nodes[a].text == "A" && !was.preorder().contains(&new) && was.nodes[new].alive);
    assert_eq!(was.arrows, s.map.arrows);
}

#[test]
fn exports_show_the_result_and_the_file_keeps_the_marks() {
    let (mut s, [_, a, _, _, b, _]) = session();
    run(&mut s, "node.edit", json!({"id": a, "newText": "Z"}));
    run(&mut s, "node.delete", json!({"id": b}));
    let md = |s: &mut Session, p: Json| run(s, "file.export", p)["content"].as_str().unwrap().to_string();
    let out = md(&mut s, json!({"format": "md"}));
    assert!(out.contains("## Z") && !out.contains("## B"), "{out}");
    let out = md(&mut s, json!({"format": "md", "markup": "original"}));
    assert!(out.contains("## A") && out.contains("## B"));
    assert!(md(&mut s, json!({"format": "md", "markup": "all"})).contains("## C"));
    assert!(md(&mut s, json!({"format": "mm"})).contains(FILE_KEY));
    assert!(s.execute("file.export", json!({"format": "md", "markup": "x"})).is_err());
}

/// Bei ausgeschalteter Aufzeichnung bleiben offene Änderungen stehen, auch nach Blättern und Seite löschen.
#[test]
fn turning_pages_keeps_open_changes() {
    let (mut s, n) = session();
    run(&mut s, "track.set", json!({"on": true}));
    run(&mut s, "node.edit", json!({"id": n[5], "newText": "neu"}));
    run(&mut s, "node.delete", json!({"id": n[4]}));
    run(&mut s, "track.set", json!({"on": false}));
    let open = kinds(&s);
    assert!(!open.is_empty());
    run(&mut s, "page.add", json!({}));
    run(&mut s, "page.switch", json!({"index": 0}));
    assert_eq!(kinds(&s), open, "nach dem Blättern");
    run(&mut s, "page.switch", json!({"index": 1}));
    run(&mut s, "page.delete", json!({}));
    assert_eq!(kinds(&s), open, "nach Seite löschen");
}

#[test]
fn all_pages_are_one_document() {
    let (mut s, [_, a, ..]) = session();
    run(&mut s, "node.edit", json!({"id": a, "newText": "Z"}));
    run(&mut s, "page.add", json!({"title": "Zwei"}));
    assert!(s.map.tracking(), "neue Seiten zeichnen mit auf");
    let r = s.map.root;
    run(&mut s, "node.addChild", json!({"id": r, "text": "neu"}));
    let v = run(&mut s, "inspect.changes", json!({}));
    assert_eq!((v["changes"].as_array().unwrap().len(), v["elsewhere"].as_u64()), (1, Some(1)), "{v}");
    assert_eq!(run(&mut s, "track.rejectAll", json!({"pages": "current"}))["decided"], 1);
    assert_eq!(run(&mut s, "track.acceptAll", json!({}))["decided"], 1);
    assert!(s.execute("track.acceptAll", json!({})).unwrap_err().contains("keine offenen"));
    run(&mut s, "track.set", json!({"on": false}));
    assert!(s.map.pages.iter().all(|p| !p.map.tracking()));
}

#[test]
fn locked_topics_are_left_alone() {
    let (mut s, [_, a, _, _, b, _]) = session();
    run(&mut s, "node.edit", json!({"id": a, "newText": "Z"}));
    run(&mut s, "node.edit", json!({"id": b, "newText": "Y"}));
    run(&mut s, "node.lock", json!({"id": a, "locked": true}));
    assert!(s.execute("track.reject", json!({"id": a})).unwrap_err().contains("gesperrt"));
    let v = run(&mut s, "track.rejectAll", json!({}));
    assert_eq!((v["decided"].as_u64(), v["locked"].as_u64()), (Some(1), Some(1)));
    assert_eq!((s.map.nodes[a].text.as_str(), s.map.nodes[b].text.as_str()), ("Z", "B"));
}

#[test]
fn comments_position_and_folding_are_no_changes() {
    let (mut s, [_, a, ..]) = session();
    run(&mut s, "node.comment", json!({"id": a, "text": "Hallo"}));
    run(&mut s, "node.move", json!({"id": a, "dx": 40, "dy": 10}));
    run(&mut s, "node.toggleFold", json!({"id": a}));
    run(&mut s, "style.set", json!({"layout": "tree"}));
    assert_eq!(kinds(&s), []);
}

/// Viele zufällige Schritte: Ablehnen führt immer zum Anfang, Annehmen zum Ergebnis ohne Markierung.
#[test]
fn random_edits_can_always_be_undone_by_rejecting() {
    let mut seed = 7u64;
    let mut next = |n: usize| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (seed >> 33) as usize % n.max(1)
    };
    for round in 0..1500 {
        let (mut s, _) = session();
        for _ in 0..next(20) {
            let r = s.map.root;
            let all = s.map.preorder();
            let p = all[next(all.len())];
            let t = format!("T{}", s.map.nodes.len());
            s.map.add_child(if p == r { r } else { p }, &t);
        }
        s.track_from_here();
        let before = plain(&s.map);
        let mut log = Vec::new();
        for step in 0..1 + next(14) {
            let all = s.map.preorder();
            let (id, other) = (all[next(all.len())], all[next(all.len())]);
            let (cmd, p) = match next(9) {
                0 => ("node.addChild", json!({"id": id, "text": format!("n{step}")})),
                1 | 2 => ("node.delete", json!({"id": id})),
                3 | 4 => ("node.reparent", json!({"id": id, "parent": other})),
                5 => ("node.edit", json!({"id": id, "newText": format!("e{step}")})),
                6 => ("node.moveTop", json!({"id": id, "list": true})),
                7 => ("node.addParent", json!({"id": id, "text": format!("p{step}")})),
                _ => ("node.sortChildren", json!({"id": id})),
            };
            if s.execute(cmd, p.clone()).is_ok() {
                log.push((cmd, p));
            }
        }
        assert!(crate::mm::parse(&crate::mm::write(&s.map)).is_ok());
        let rejected = s.map.settled(Verdict::Reject);
        assert!(!rejected.has_changes());
        assert_eq!(plain(&rejected), before, "Runde {round}: {log:?}");
        let accepted = s.map.settled(Verdict::Accept);
        assert!(!accepted.has_changes() && accepted.preorder().iter().all(|&i| accepted.nodes[i].alive));
    }
}

/// Schon Gelöschtes zusammenzuführen ist kein Schritt: Der Stand gilt weiter als derselbe.
#[test]
fn what_changes_nothing_counts_as_no_step() {
    let mut m = Map::new("Mitte");
    let (a, b) = (m.add_child(0, "A"), m.add_child(0, "B"));
    let mut s = Session::new(m);
    s.execute("track.set", json!({"on": true})).unwrap();
    s.execute("node.delete", json!({"id": b})).unwrap();
    s.execute("node.delete", json!({"id": a})).unwrap();
    let (before, map) = (s.revision(), s.map.clone());
    s.execute("node.mergeDuplicates", json!({"ids": [a, b]})).unwrap();
    assert!(s.revision() == before && s.map == map);
    s.execute("edit.undo", json!({})).unwrap();
    assert!(!s.map.marked_deleted(a));
}

#[test]
fn moves_go_home_in_any_order() {
    let mut s = Session::new(Map::new("Plan"));
    for t in ["A", "B", "C", "D"] {
        s.execute("node.addChild", json!({"path": "", "text": t})).unwrap();
    }
    let kids = s.map.nodes[s.map.root].children.clone();
    let row = |s: &Session| s.map.nodes[s.map.root].children.iter().map(|&c| s.map.nodes[c].text.clone()).collect::<String>();
    s.execute("track.set", json!({"on": true})).unwrap();
    // B, C und D ziehen unter A, in einem Zug und nacheinander
    for together in [true, false] {
        let mut t = s.clone();
        if together {
            t.execute("node.reparent", json!({"ids": [kids[1], kids[2], kids[3]], "parent": kids[0]})).ok();
        }
        for &k in &kids[1..] {
            if t.map.nodes[k].parent != Some(kids[0]) {
                t.execute("node.reparent", json!({"id": k, "parent": kids[0]})).unwrap();
            }
        }
        assert_eq!(row(&t), "A");
        for order in [[1, 2, 3], [1, 3, 2], [2, 1, 3], [2, 3, 1], [3, 1, 2], [3, 2, 1]] {
            let mut t = t.clone();
            for i in order {
                t.execute("track.reject", json!({"id": kids[i]})).unwrap();
            }
            assert_eq!(row(&t), "ABCD", "{order:?}");
        }
        // C darf bleiben, wo es jetzt ist
        for order in [[1, 2, 3], [1, 3, 2], [2, 1, 3], [2, 3, 1], [3, 1, 2], [3, 2, 1]] {
            let mut t = t.clone();
            for i in order {
                t.execute(if i == 2 { "track.accept" } else { "track.reject" }, json!({"id": kids[i]})).unwrap();
            }
            assert_eq!(row(&t), "ABD", "{order:?}");
        }
    }
}
