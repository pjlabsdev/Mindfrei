//! Suchen, Ersetzen und Wörter zählen über alle Seiten der Datei.

use super::*;
use crate::app::buttons::Probe;

/// Drei Seiten mit „Rohr“; offen ist die zweite.
fn probe() -> Probe {
    let mut p = Probe::new(0);
    let mut m = Map::new("Mitte");
    m.add_child(m.root, "Rohr eins");
    p.app.s = Session::new(m);
    for title in ["Keller", "Dach"] {
        p.app.exec("page.add", json!({"title": title}));
        p.app.exec("node.addChild", json!({"id": 0, "text": format!("Rohr {title}")}));
        p.app.exec("node.addChild", json!({"id": 0, "text": format!("Rohr am {title}")}));
    }
    p.app.exec("page.switch", json!({"index": 1}));
    p.app.s.undo.clear();
    p.frames(vec![], 6);
    p
}

fn at(p: &Probe) -> (usize, String) {
    (p.app.s.map.page_index, p.app.s.map.nodes[p.app.s.sel].text.clone())
}

fn texts(p: &mut Probe) -> Vec<String> {
    p.frames(vec![], 3).1.into_iter().map(|t| t.1).collect()
}

#[test]
fn the_search_walks_through_all_pages() {
    let mut p = probe();
    p.app.search = "rohr".into();
    p.app.run_search();
    assert_eq!((p.app.review.found.len(), p.app.hits.len()), (5, 2), "markiert werden nur die der offenen Seite");
    // beginnt auf der offenen Seite, geht über das Ende wieder nach vorn
    let mut way = Vec::new();
    for _ in 0..5 {
        p.app.next_hit();
        way.push(at(&p));
    }
    assert_eq!(way, [(1, "Rohr Keller"), (1, "Rohr am Keller"), (2, "Rohr Dach"), (2, "Rohr am Dach"), (0, "Rohr eins")].map(|(j, t)| (j, t.to_string())));
    p.app.prev_hit();
    assert_eq!(at(&p).1, "Rohr am Dach");
    // eine neue Suche rückwärts beginnt vor der offenen Seite
    p.app.exec("page.switch", json!({"index": 1}));
    p.app.search = "roh".into();
    p.app.run_search();
    p.app.prev_hit();
    assert_eq!(at(&p), (0, "Rohr eins".into()));
}

#[test]
fn the_list_names_the_pages_and_switches_to_them() {
    let mut p = probe();
    p.app.search = "rohr".into();
    p.app.run_search();
    let all = texts(&mut p);
    let place = |t: &str| all.iter().position(|x| x == t).unwrap_or_else(|| panic!("{t}: {all:?}"));
    assert!(place("Alle Seiten") > place("Ergebnisse"));
    let row = p.frames(vec![], 1).1.into_iter().find(|t| t.1.contains("Rohr Dach\nDach")).expect("Zeile der dritten Seite").0;
    p.click(row.center());
    assert_eq!(at(&p), (2, "Rohr Dach".into()));
    assert_eq!(p.app.search, "rohr");
    p.app.next_hit();
    assert_eq!(at(&p).1, "Rohr am Dach");
    // ohne Kästchen nur die offene Seite
    let tick = p.frames(vec![], 2).1.into_iter().find(|t| t.1 == "Alle Seiten").expect("Kästchen").0;
    p.click(tick.center());
    assert!(!p.app.every_page);
    assert_eq!((p.app.review.found.len(), p.app.hits.len()), (2, 2));
    p.app.next_hit();
    p.app.next_hit();
    assert_eq!(p.app.s.map.page_index, 2);
}

#[test]
fn replacing_goes_through_all_pages_and_back_in_one_step() {
    let mut p = probe();
    p.app.replace = Some(("Rohr".into(), "Kabel".into()));
    p.app.replace_find_only = false;
    p.frames(vec![], 3);
    p.app.go_to_text("Rohr am");
    assert_eq!(at(&p).1, "Rohr am Keller");
    p.press("Weitersuchen");
    assert_eq!(at(&p), (2, "Rohr Dach".into()));
    assert!(p.app.replace.is_some(), "das Fenster bleibt beim Wechsel offen");
    p.press("Ersetzen");
    assert_eq!(at(&p), (2, "Rohr am Dach".into()));
    let steps = p.app.s.undo.len();
    p.press("Alle ersetzen");
    assert_eq!(p.app.status, "4 ersetzt, davon 3 auf anderen Seiten");
    assert!(p.app.s.map.search_pages("Rohr", Default::default(), true).is_empty());
    assert_eq!(p.app.s.undo.len(), steps + 1);
    p.app.exec("edit.undo", json!({}));
    assert_eq!(p.app.s.map.search_pages("Rohr", Default::default(), true).len(), 4);
    // nur die offene Seite
    p.app.every_page = false;
    p.frames(vec![], 2);
    p.press("Alle ersetzen");
    assert_eq!(p.app.s.map.search_pages("Rohr", Default::default(), true).len(), 3);
    p.app.go_to_text("Rohr");
    assert_eq!(p.app.s.map.page_index, 2);
}

#[test]
fn words_are_counted_on_all_pages_or_on_this_one() {
    let mut p = probe();
    p.app.run("words.count");
    let number = |p: &mut Probe| {
        let all = texts(p);
        let i = all.iter().position(|t| t == "Wörter").expect("Zeile „Wörter“");
        (all.iter().find(|t| t.starts_with("Statistik")).cloned().unwrap(), all[i + 1].clone())
    };
    assert_eq!(number(&mut p), ("Statistik (Alle Seiten):".into(), "15".into()));
    p.app.every_page = false;
    assert_eq!(number(&mut p), ("Statistik (Diese Seite):".into(), "6".into()));
    // eine Datei mit nur einer Seite braucht das Kästchen nicht
    p.app.s = Session::new(Map::new("Mitte"));
    assert_eq!(number(&mut p).0, "Statistik (Ganze Map):");
    assert!(!texts(&mut p).iter().any(|t| t == "Alle Seiten"));
}

/// Kommentare auf der ersten und dritten Seite, offen ist die leere zweite.
#[test]
fn next_comment_continues_on_other_pages() {
    let mut p = probe();
    for (page, text) in [(0, "eins"), (2, "drei"), (2, "vier")] {
        p.app.exec("page.switch", json!({"index": page}));
        p.app.exec("node.comment", json!({"id": if text == "vier" { 2 } else { 1 }, "text": text}));
    }
    p.app.exec("page.switch", json!({"index": 1}));
    assert!(p.app.gate("comment.next").open());
    assert_eq!(p.app.gate("comment.deleteAll").reason(), Some("Auf dieser Seite gibt es keine Kommentare, nur auf anderen"));
    let mut way = Vec::new();
    for id in ["comment.next", "comment.next", "comment.next", "comment.next", "comment.prev", "comment.prev", "comment.prev"] {
        p.app.run(id);
        way.push((p.app.s.map.page_index, p.app.s.sel));
        assert_eq!(p.app.review.comment, Some((p.app.s.sel, 0)));
    }
    assert_eq!(way, [(2, 1), (2, 2), (0, 1), (2, 1), (0, 1), (2, 2), (2, 1)]);
}

/// Annehmen führt durch alle Seiten, bis keine Änderung mehr offen ist.
#[test]
fn accepting_changes_goes_through_all_pages() {
    let mut p = probe();
    p.app.exec("track.set", json!({"on": true}));
    for page in [0, 2] {
        p.app.exec("page.switch", json!({"index": page}));
        p.app.exec("node.addChild", json!({"id": 0, "text": "neu"}));
    }
    p.app.exec("page.switch", json!({"index": 1}));
    p.app.multi.clear();
    let here = |p: &Probe| (p.app.s.map.page_index, p.app.s.map.nodes[p.app.s.sel].text.clone());
    p.app.run("track.next");
    assert_eq!(here(&p), (2, "neu".into()));
    p.app.run("track.next");
    assert_eq!(here(&p), (0, "neu".into()));
    p.app.run("track.accept");
    assert_eq!(here(&p), (2, "neu".into()));
    p.app.run("track.accept");
    assert_eq!(p.app.status, "Keine offenen Änderungen mehr");
    assert!(!p.app.gate("track.next").open());
}

/// Blättern ändert den Stand nicht: Was für die vorige Seite galt, darf nicht stehen bleiben.
#[test]
fn turning_the_page_refreshes_what_was_counted() {
    let mut p = probe();
    p.app.every_page = false;
    p.app.exec("node.addChild", json!({"id": 0, "text": "vier Wörter stehen hier"}));
    p.app.note_paste(paste_button::What::Own, "own", 1);
    let words = |p: &mut Probe| p.app.word_total();
    let (one, paste) = (words(&mut p), p.app.can_change_paste());
    p.app.exec("page.switch", json!({"index": 0}));
    assert!(paste && !p.app.can_change_paste());
    assert_ne!(words(&mut p), one);
    // und die letzte Bearbeitung ist auch von hier zu finden
    p.app.run("view.lastEdit");
    assert_eq!(at(&p), (1, "vier Wörter stehen hier".to_string()));
}

/// Ein Sprung auf eine andere Seite lässt nichts Angefangenes und keine Auswahl der alten liegen.
#[test]
fn a_jump_leaves_nothing_behind() {
    let mut p = probe();
    p.app.exec("page.switch", json!({"index": 0}));
    let uid = p.app.s.map.ensure_uid(1);
    p.app.exec("page.switch", json!({"index": 1}));
    let write = |p: &mut Probe, id: usize| {
        p.app.s.sel = id;
        p.app.run("node.commentEdit");
        p.app.review.set_draft(&p.app.s.map, id, draft::Slot::New, "halb fertig".into());
        p.app.multi.insert(2);
    };
    let comments = |p: &Probe, page: usize| p.app.s.map.page(page).unwrap().all_threads().len();
    write(&mut p, 1);
    assert!(p.app.jump_to_uid(&uid) && p.app.multi.is_empty());
    assert_eq!((at(&p).0, comments(&p, 0), comments(&p, 1)), (0, 0, 1));
    write(&mut p, 1);
    p.app.go_back();
    assert!(p.app.multi.is_empty());
    assert_eq!((at(&p).0, comments(&p, 0), comments(&p, 1)), (1, 1, 1));
}

#[test]
fn the_lists_name_other_pages_and_lead_there() {
    let mut p = probe();
    p.app.exec("track.set", json!({"on": true}));
    p.app.exec("page.switch", json!({"index": 0}));
    p.app.exec("node.comment", json!({"id": 1, "text": "Prüfen", "author": "Anna"}));
    p.app.exec("node.edit", json!({"id": 1, "newText": "Rohr neu"}));
    p.app.exec("node.addChild", json!({"id": 0, "text": ""}));
    for (cmd, topic) in [("view.comments", "Rohr neu"), ("view.changes", "Rohr neu"), ("review.access", "")] {
        p.app.exec("page.switch", json!({"index": 2}));
        p.app.run(cmd);
        let all = texts(&mut p);
        let line = all.iter().find(|t| t.starts_with("Auf anderen Seiten")).unwrap_or_else(|| panic!("{cmd}: {all:?}")).clone();
        assert!(!all.iter().any(|t| t.starts_with("Keine Probleme")), "{all:?}");
        p.press(&line);
        assert_eq!(at(&p), (0, topic.to_string()), "{cmd}");
        let left: Vec<String> = texts(&mut p).into_iter().filter(|t| t.starts_with("Auf anderen Seiten")).collect();
        assert!(left.is_empty(), "{cmd}: {left:?}");
        p.app.run(cmd);
    }
}

#[test]
fn the_tag_window_covers_all_pages_or_this_one() {
    let mut p = probe();
    p.app.exec("page.switch", json!({"index": 0}));
    p.app.exec("node.tags", json!({"id": 1, "tags": ["rot"]}));
    p.app.exec("page.switch", json!({"index": 1}));
    p.app.run("tags.manage");
    assert!(texts(&mut p).contains(&"rot (1)".to_string()));
    p.press("Alle Seiten");
    assert!(!texts(&mut p).contains(&"rot (1)".to_string()));
    p.press("Alle Seiten");
    p.press("Entfernen");
    assert!(p.app.s.map.page(0).unwrap().nodes[1].tags().is_empty());
}
