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
