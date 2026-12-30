//! Änderungen nachverfolgen: vom Einschalten bis zum Annehmen, wie ein Mensch es bedient.

use super::tests::{click, frame, sample};
use super::*;
use mindfrei_core::track::{Kind, Markup};

/// Mindmap „Projekt › Budget planen › Angebote zum Budget“, ab jetzt wird aufgezeichnet.
fn tracking() -> (Mindfrei, NodeId, NodeId) {
    let (mut a, x, y) = sample();
    a.author = "Kim Berger".into();
    a.run("track.set");
    frame(&mut a, vec![]);
    assert!(a.s.map.tracking());
    (a, x, y)
}

fn kinds(a: &Mindfrei) -> Vec<(NodeId, Kind)> {
    a.s.map.changes().iter().map(|e| (e.id, e.change.kind)).collect()
}

/// Alles, was im Fenster steht.
fn screen(a: &mut Mindfrei) -> Vec<(Rect, String)> {
    frame(a, vec![]);
    frame(a, vec![])
}

fn shows(a: &mut Mindfrei, text: &str) -> bool {
    screen(a).iter().any(|t| t.1.contains(text))
}

#[test]
fn edits_are_recorded_with_name_and_shown_in_the_pane() {
    let (mut a, x, y) = tracking();
    assert!(shows(&mut a, "Änderungen werden nachverfolgt"), "Hinweis in der Statusleiste");
    a.exec("node.edit", json!({"id": x, "newText": "Budget prüfen"}));
    a.s.sel = y;
    a.run("node.delete");
    // gelöscht ist nur markiert
    assert!(a.s.map.nodes[y].alive);
    assert_eq!(kinds(&a), [(x, Kind::Text), (y, Kind::Delete)]);
    assert!(a.s.map.changes().iter().all(|e| e.change.author == "Kim Berger" && e.change.date.len() > 10), "Name, Datum und Uhrzeit");
    a.run("view.changes");
    let all = screen(&mut a);
    for t in ["Überarbeitungen", "Kim Berger", "Gelöscht"] {
        assert!(all.iter().any(|s| s.1.contains(t)), "{t} fehlt im Bereich");
    }
    // alter und neuer Text stehen beide da
    assert!(all.iter().any(|s| s.1.contains("planen") && s.1.contains("prüfen")));
    // eine Eingabe ist ein Schritt, auch rückwärts
    a.run("edit.undo");
    assert_eq!(kinds(&a), [(x, Kind::Text)]);
    a.run("edit.undo");
    assert!(!a.s.map.has_changes() && a.s.map.nodes[x].text == "Budget planen");
}

#[test]
fn every_markup_shows_its_own_state() {
    let (mut a, x, y) = tracking();
    a.exec("node.edit", json!({"id": x, "newText": "Kosten"}));
    a.exec("node.delete", json!({"id": y}));
    a.s.sel = a.s.map.root;
    a.show_panel = false;
    let mut look = |m: &str| {
        a.run(&format!("track.markup.{m}"));
        let all = screen(&mut a);
        let has = |t: &str| all.iter().any(|s| s.1.contains(t));
        (has("Kosten"), has("Budget planen"), has("Angebote"))
    };
    assert_eq!(look("none"), (true, false, false));
    assert_eq!(look("simple"), (true, false, false));
    assert_eq!(look("original"), (false, true, true));
    let (new, _, gone) = look("all");
    assert!(new && gone);
    // die Ansicht ändert nichts an der Datei
    assert_eq!(kinds(&a), [(x, Kind::Text), (y, Kind::Delete)]);
}

/// Wer in „Original“ weiterschreibt, sähe sonst nicht, was er tut.
#[test]
fn writing_leaves_the_original_view() {
    let (mut a, x, _) = tracking();
    a.exec("node.edit", json!({"id": x, "newText": "Eins"}));
    a.run("track.markup.original");
    screen(&mut a);
    assert_eq!(a.review.markup, Markup::Original);
    a.exec("node.edit", json!({"id": x, "newText": "Zwei"}));
    screen(&mut a);
    assert_eq!(a.review.markup, Markup::All);
    a.run("track.markup.none");
    a.exec("node.edit", json!({"id": x, "newText": "Drei"}));
    screen(&mut a);
    assert_eq!(a.review.markup, Markup::None, "ohne Markup bleibt es dabei, das Neue ist zu sehen");
}

#[test]
fn accept_and_reject_go_on_to_the_next_change() {
    let (mut a, x, y) = tracking();
    let root = a.s.map.root;
    a.exec("node.edit", json!({"id": x, "newText": "Kosten"}));
    a.exec("node.edit", json!({"id": y, "newText": "Preise"}));
    a.exec("node.addChild", json!({"id": root, "text": "Neu"}));
    let new = a.s.map.nodes[root].children[1];
    a.s.sel = root;
    // ohne Änderung am Punkt: erst zur nächsten gehen
    a.run("track.accept");
    assert_eq!((a.s.sel, a.s.map.changes().len()), (x, 3));
    a.run("track.accept");
    assert_eq!((a.s.sel, a.s.map.changes().len()), (y, 2));
    a.run("track.reject");
    assert_eq!((a.s.sel, a.s.map.nodes[y].text.as_str()), (new, "Angebote zum Budget"));
    a.run("track.reject");
    assert!(!a.s.map.nodes[new].alive && !a.s.map.has_changes());
    assert_eq!(a.status, "Keine offenen Änderungen mehr");
    assert_eq!(a.s.map.nodes[x].text, "Kosten");
    // Entscheidungen lassen sich zurücknehmen
    a.run("edit.undo");
    assert_eq!(kinds(&a), [(new, Kind::Insert)]);
}

#[test]
fn next_and_previous_wrap_around() {
    let (mut a, x, y) = tracking();
    a.exec("node.edit", json!({"id": x, "newText": "Kosten"}));
    a.exec("node.edit", json!({"id": y, "newText": "Preise"}));
    a.s.sel = a.s.map.root;
    for (id, sel) in [("track.next", x), ("track.next", y), ("track.next", x), ("track.prev", y), ("track.prev", x)] {
        a.run(id);
        assert_eq!(a.s.sel, sel, "{id}");
    }
    // Ausgeblendetes wird zum Zeigen wieder eingeblendet
    a.exec("node.delete", json!({"id": y}));
    a.run("track.markup.none");
    a.run("track.next");
    assert_eq!((a.s.sel, a.review.markup), (y, Markup::All));
}

#[test]
fn the_pane_decides_the_clicked_card() {
    let (mut a, x, y) = tracking();
    a.exec("node.edit", json!({"id": x, "newText": "Kosten"}));
    a.exec("node.edit", json!({"id": y, "newText": "Preise"}));
    a.run("view.changes");
    let names: Vec<Rect> = screen(&mut a).into_iter().filter(|t| t.1 == "Kim Berger" && t.0.left() < 300.0).map(|t| t.0).collect();
    assert_eq!(names.len(), 2, "eine Karte je Änderung");
    click(&mut a, names[1].center());
    assert_eq!(a.s.sel, y);
    // rechts in der Zeile: annehmen, daneben ablehnen
    let row = screen(&mut a).into_iter().filter(|t| t.1 == "Kim Berger").map(|t| t.0.center().y).nth(1).unwrap();
    click(&mut a, pos2(238.0, row));
    assert_eq!(a.s.map.nodes[y].text, "Angebote zum Budget");
    assert_eq!(kinds(&a), [(x, Kind::Text)]);
}

#[test]
fn all_at_once_spares_locked_topics_and_can_stop_tracking() {
    let (mut a, x, y) = tracking();
    a.exec("node.edit", json!({"id": x, "newText": "Kosten"}));
    a.exec("node.edit", json!({"id": y, "newText": "Preise"}));
    a.exec("node.lock", json!({"id": y}));
    a.run("track.acceptAll");
    assert_eq!(kinds(&a), [(y, Kind::Text)], "gesperrte Punkte bleiben");
    assert!(a.s.map.tracking());
    a.exec("node.lock", json!({"id": y, "locked": false}));
    a.run("track.rejectAllStop");
    assert!(!a.s.map.has_changes() && !a.s.map.tracking());
    assert_eq!((a.s.map.nodes[x].text.as_str(), a.s.map.nodes[y].text.as_str()), ("Kosten", "Angebote zum Budget"));
}

/// Bereich, Ansicht und Auswahl bleiben gültig, wenn die Seite wechselt oder Punkte verschwinden.
#[test]
fn nothing_hidden_stays_selected() {
    let (mut a, _, y) = tracking();
    a.exec("node.delete", json!({"id": y}));
    a.s.sel = y;
    a.run("track.markup.none");
    assert_ne!(a.s.sel, y);
    a.run("view.changes");
    a.run("page.add");
    assert!(shows(&mut a, "Auf anderen Seiten"), "Änderungen anderer Seiten werden genannt");
    for v in ["view.outline", "view.gantt", "view.kanban", "view.brainstorm", "view.map"] {
        a.run(v);
        screen(&mut a);
    }
}

/// Fertige Dokumente enthalten das Ergebnis, die Mindmap-Datei alles, die Zeichnung das Gezeigte.
#[test]
fn export_follows_the_view() {
    let (mut a, x, y) = tracking();
    a.exec("node.edit", json!({"id": x, "newText": "Kosten"}));
    a.exec("node.delete", json!({"id": y}));
    let text = |a: &mut Mindfrei, kind: &str| {
        let sel = a.selection_for(kind).unwrap();
        String::from_utf8(a.export_pages(kind, &sel).unwrap().remove(0)).unwrap()
    };
    a.run("track.markup.original");
    let mm = crate::mm::parse(&text(&mut a, "mm")).unwrap();
    assert_eq!(mm.changes().len(), 2, "die Datei behält alles");
    let md = text(&mut a, "md");
    a.run("track.markup.all");
    assert!(md.contains("Kosten") && !md.contains("Angebote") && !md.contains("planen"), "{md}");
    let svg = |a: &mut Mindfrei| {
        let sel = a.selection_for("svg").unwrap();
        a.drawn(&sel, false).unwrap().into_iter().map(|d| d.0).collect::<String>()
    };
    assert!(svg(&mut a).contains("Angebote"));
    a.run("track.markup.original");
    let s = svg(&mut a);
    assert!(s.contains("Angebote") && !s.contains("Kosten"));
    a.run("track.markup.none");
    let s = svg(&mut a);
    assert!(!s.contains("Angebote") && s.contains("Kosten"));
    // Haken weg: Ergebnis, auch wenn alles zu sehen ist
    a.run("track.markup.all");
    a.backstage = Some(crate::app::backstage::Page::Export);
    a.export_choice.no_markup = true;
    assert!(!svg(&mut a).contains("Angebote"));
    assert_eq!(kinds(&a).len(), 2, "Exportieren entscheidet nichts");
}

#[test]
fn saved_and_opened_again_everything_is_still_there() {
    let (mut a, x, y) = tracking();
    a.exec("node.edit", json!({"id": x, "newText": "Kosten"}));
    a.exec("node.delete", json!({"id": y}));
    let m = crate::mm::parse(&crate::mm::write(&a.s.map)).unwrap();
    assert!(m.tracking());
    let (old, new) = (a.s.map.changes(), m.changes());
    assert_eq!(old.iter().map(|e| (&e.change, e.below)).collect::<Vec<_>>(), new.iter().map(|e| (&e.change, e.below)).collect::<Vec<_>>());
}

#[test]
fn changed_details_read_like_the_rest_of_the_window() {
    let (mut a, x, y) = tracking();
    a.s.map.nodes[y].uid = "ID_7".into();
    let read = |a: &Mindfrei, field: &str, v: &str| a.readable(field, &json!(v)).unwrap();
    assert_eq!(read(&a, "link", "#ID_7"), "Angebote zum Budget");
    assert_eq!(read(&a, "link", "#"), "(fehlt)");
    assert_eq!(read(&a, "link", "www.beispiel.de"), "www.beispiel.de");
    assert_eq!(read(&a, "prop:MINDFREI_AFTER", "ID_7@2 weg"), "Angebote zum Budget, (fehlt)");
    assert_eq!(read(&a, "prop:MINDFREI_REMIND", "2026-03-04 09:30"), "04.03.2026 09:30");
    assert_eq!(read(&a, "prop:MINDFREI_CITE", r#"[{"key":"mueller2020","at":"12"}]"#), "mueller2020");
    let file = format!("Plan.pdf:{}|Liste.csv:REVG", "QUJD".repeat(200));
    assert_eq!(read(&a, "prop:MINDFREI_ATTACH", &file), "Plan.pdf, Liste.csv");
    // in der Karte
    let n = &mut a.s.map.nodes[x];
    n.set_attr(crate::model::TASK_START, Some("2026-03-05"));
    n.set_prop(crate::model::P_MILESTONE, Some("true"));
    a.run("view.changes");
    for t in ["– → „05.03.2026“", "„Nein“ → „Ja“"] {
        assert!(shows(&mut a, t), "{t} fehlt");
    }
}

#[test]
fn large_counts_have_a_thousands_mark() {
    assert_eq!([0, 999, 1000, 1234567].map(crate::i18n::count), ["0", "999", "1.000", "1.234.567"]);
}
