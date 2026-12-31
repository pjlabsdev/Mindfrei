use super::super::buttons::Probe;
use super::*;
use egui::{Event, PointerButton};

const LANG: &str = "xy";

/// Drei Punkte mit je einem Fehler; der mittlere ist ausgewählt.
fn probe() -> (Probe, [NodeId; 3]) {
    spell::preload(LANG, "SET UTF-8\nTRY aeiouHmnrstu\n", "8\nMitte\nAst\nHaus\nHase\nHaut\nhier\nhängt\nab\n");
    let mut p = Probe::new(0);
    p.app.spell_lang = Some(LANG.into());
    let mut m = Map::new("Mitte");
    let ids = ["Hauz", "Hasu", "Hazt"].map(|t| m.add_child(m.root, t));
    p.app.s = Session::new(m);
    p.app.s.sel = ids[1];
    p.frames(vec![], 6);
    (p, ids)
}

fn press(p: &mut Probe, key: Key) {
    p.frames(vec![Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }], 3);
}

fn word(p: &Probe) -> Option<&str> {
    p.app.spell.found.as_ref()?.first().map(|f| f.word.as_str())
}

/// Wie in Word: ab der Auswahl, am Ende von vorn, und zuletzt schließt die Eingabetaste das Fenster.
#[test]
fn checking_starts_at_the_selected_topic() {
    let (mut p, ids) = probe();
    press(&mut p, Key::F7);
    for w in ["Hasu", "Hazt", "Hauz"] {
        assert_eq!(word(&p), Some(w));
        press(&mut p, Key::Enter);
    }
    assert!(p.app.spell.dialog_open() && word(&p).is_none());
    for id in ids {
        assert!(["Haus", "Hase", "Haut"].contains(&p.app.s.map.nodes[id].text.as_str()));
    }
    press(&mut p, Key::Enter);
    assert!(!p.app.spell.dialog_open());
}

/// Was gerade geschrieben wird, prüft F7 mit.
#[test]
fn the_text_being_written_is_checked_too() {
    let (mut p, ids) = probe();
    p.app.start_edit(ids[2], false, Some("hier Hauu".into()));
    p.frames(vec![], 4);
    press(&mut p, Key::F7);
    assert!(p.app.edit.is_none());
    assert_eq!(word(&p), Some("Hauu"));
}

#[test]
fn suggestions_are_chosen_by_arrow_key_or_double_click() {
    let (mut p, ids) = probe();
    press(&mut p, Key::F7);
    let sugg = p.app.spell.found.as_ref().unwrap()[0].sugg.clone();
    assert!(sugg.len() > 1, "{sugg:?}");
    press(&mut p, Key::ArrowDown);
    press(&mut p, Key::Enter);
    assert_eq!(p.app.s.map.nodes[ids[1]].text, sugg[1]);

    let sugg = p.app.spell.found.as_ref().unwrap()[0].sugg.clone();
    let last = sugg.last().unwrap().clone();
    let at = p.frames(vec![], 1).1.iter().rev().find(|t| t.1 == last).unwrap().0.center();
    p.step = 0.05;
    p.frame(vec![Event::PointerMoved(at)]);
    for pressed in [true, false, true, false] {
        p.frame(vec![Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE }]);
    }
    p.frames(vec![], 3);
    assert_eq!(p.app.s.map.nodes[ids[2]].text, last);
}

/// Eine Schaltfläche des Fensters anklicken.
fn click(p: &mut Probe, label: &str) {
    let at = p.frames(vec![], 1).1.iter().rev().find(|t| t.1 == label).unwrap_or_else(|| panic!("„{label}“ fehlt")).0.center();
    p.frame(vec![Event::PointerMoved(at)]);
    for pressed in [true, false] {
        p.frame(vec![Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE }]);
    }
    p.frames(vec![], 3);
}

/// Das Feld ist gleich bereit; ein eigenes Wort wird danach nicht wieder beanstandet.
#[test]
fn the_right_word_can_be_typed() {
    let (mut p, ids) = probe();
    press(&mut p, Key::F7);
    p.frames(vec![Event::Text("Hesse".into())], 2);
    press(&mut p, Key::Enter);
    assert_eq!(p.app.s.map.nodes[ids[1]].text, "Hesse");
    assert_eq!(word(&p), Some("Hazt"));
    assert!(!p.app.spell.found.as_ref().unwrap().iter().any(|f| f.word == "Hesse"));
}

#[test]
fn once_and_all_differ() {
    let (mut p, ids) = probe();
    for (id, t) in ids.into_iter().zip(["Hauz Hauz", "Hauz", "hier Hauz"]) {
        p.app.s.map.nodes[id].text = t.into();
    }
    press(&mut p, Key::F7);
    let steps = p.app.s.undo.len();
    click(&mut p, "Einmal ignorieren");
    assert_eq!(p.app.spell.found.as_ref().unwrap().len(), 3);
    assert_eq!((p.app.s.sel, p.app.s.undo.len()), (ids[2], steps), "ändert die Datei nicht");
    p.frames(vec![Event::Text("Haus".into())], 2);
    click(&mut p, "Alle ändern");
    assert_eq!(ids.map(|id| p.app.s.map.nodes[id].text.clone()), ["Haus Haus", "Haus", "hier Haus"]);
    assert_eq!(p.app.s.undo.len(), steps + 1);
    assert!(word(&p).is_none());
}

/// Eine übergangene Stelle bleibt es auch, wenn davor dasselbe Wort verbessert wird.
#[test]
fn a_skipped_place_moves_up() {
    let (mut p, ids) = probe();
    for (id, t) in ids.into_iter().zip(["ab", "Hauz Hauz", "ab"]) {
        p.app.s.map.nodes[id].text = t.into();
    }
    press(&mut p, Key::F7);
    p.app.spell.skipped.push(((0, ids[1]), Place::Text, 1, "Hauz".into()));
    p.frames(vec![Event::Text("Haus".into())], 2);
    press(&mut p, Key::Enter);
    assert_eq!(p.app.s.map.nodes[ids[1]].text, "Haus Hauz");
    assert!(word(&p).is_none());
    press(&mut p, Key::Enter);
    press(&mut p, Key::F7);
    assert_eq!(word(&p), Some("Hauz"), "beim nächsten Mal wieder");
}

/// Die Prüfung geht über alle Seiten, ab der offenen, und wechselt mit.
#[test]
fn all_pages_are_checked() {
    let (mut p, ids) = probe();
    p.app.exec("page.add", json!({"title": "ab"}));
    p.app.exec("node.addChild", json!({"id": 0, "text": "Hauz"}));
    p.app.exec("node.addChild", json!({"id": 0, "text": "hier Hatu"}));
    p.app.s.undo.clear();
    p.frames(vec![], 3);
    press(&mut p, Key::F7);
    assert_eq!((word(&p), p.app.spell.found.as_ref().unwrap().len()), (Some("Hatu"), 5));
    click(&mut p, "Einmal ignorieren");
    assert_eq!((word(&p), p.app.s.map.page_index, p.app.s.sel), (Some("Hauz"), 0, ids[0]));
    p.frames(vec![Event::Text("Haus".into())], 2);
    click(&mut p, "Alle ändern");
    assert_eq!(p.app.s.map.page(1).unwrap().nodes[1].text, "Haus", "auch auf der anderen Seite");
    assert_eq!(p.app.s.undo.len(), 1);
    // ohne das Kästchen bleibt es bei der offenen Seite
    click(&mut p, "Alle Seiten");
    assert!(!p.app.every_page && p.app.spell.found.as_ref().unwrap().iter().all(|f| f.page == 0));
    assert_eq!(p.app.spell.found.as_ref().unwrap().len(), 2);
}
