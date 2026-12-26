use super::super::buttons::Probe;
use super::*;
use egui::{Event, Key, Modifiers, PointerButton};

const LANG: &str = "xx";

/// Ein Punkt „Mein Hasu hier“ in Bearbeitung, dazu ein kleines Wörterbuch.
fn probe() -> (Probe, NodeId) {
    mindfrei_core::spell::preload(LANG, "SET UTF-8\nTRY aeiouHmnrstu\n", "4\nMein\nHaus\nhier\nHase\n");
    let mut p = Probe::new(0);
    p.app.spell_lang = Some(LANG.into());
    p.app.spell_check = true;
    let id = p.app.s.map.add_child(p.app.s.map.root, "Mein Hasu hier");
    p.frames(vec![], 6);
    p.app.start_edit(id, false, None);
    p.frames(vec![], 6);
    (p, id)
}

/// Rechtsklick `part` (0 bis 1) der Breite des Punkts von links.
fn right_click(p: &mut Probe, id: NodeId, part: f32) -> Vec<String> {
    let r = p.app.last_layout.as_ref().unwrap().get(id).unwrap().rect;
    let c = p.app.canvas_rect.unwrap().center() + p.app.pan;
    let pos = c + vec2(r.x + r.w * part, r.y + r.h / 2.0) * p.app.zoom;
    p.frames(vec![Event::PointerMoved(pos)], 2);
    for pressed in [true, false] {
        p.frame(vec![Event::PointerButton { pos, button: PointerButton::Secondary, pressed, modifiers: Modifiers::NONE }]);
    }
    p.frames(vec![], 4).1.into_iter().map(|t| t.1.trim().to_string()).collect()
}

fn text(p: &Probe) -> &str {
    p.app.edit.as_ref().map_or("(nicht in Bearbeitung)", |e| &e.text)
}

/// Klickt den Eintrag des Menüs, der zuoberst liegt.
fn choose(p: &mut Probe, label: &str) {
    let (_, t) = p.frames(vec![], 1);
    let at = t.iter().rev().find(|(_, s)| s.trim() == label).unwrap_or_else(|| panic!("„{label}“ fehlt")).0.center();
    p.click(at);
    p.frames(vec![], 3);
}

#[test]
fn a_suggestion_replaces_the_word_and_writing_goes_on() {
    let (mut p, id) = probe();
    let menu = right_click(&mut p, id, 0.5);
    assert!(menu.iter().any(|t| t == "Haus") && menu.iter().any(|t| t == "Zum Wörterbuch hinzufügen"), "{menu:?}");
    choose(&mut p, "Haus");
    assert_eq!(text(&p), "Mein Haus hier");
    p.frames(vec![Event::Text("!".into())], 3);
    assert_eq!(text(&p), "Mein Haus! hier", "die Schreibmarke steht hinter dem Wort");
    p.frames(vec![Event::Key { key: Key::Enter, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }], 3);
    assert!(p.app.edit.is_none());
    assert_eq!(p.app.s.map.nodes[id].text, "Mein Haus! hier");
}

#[test]
fn ignored_words_are_right_from_then_on() {
    let (mut p, id) = probe();
    right_click(&mut p, id, 0.5);
    choose(&mut p, "Ignorieren");
    assert_eq!(mindfrei_core::spell::ignored(&p.app.s.map), ["Hasu"]);
    assert_eq!(text(&p), "Mein Hasu hier");
    let menu = right_click(&mut p, id, 0.5);
    assert!(!menu.iter().any(|t| t == "Haus" || t == "Ignorieren"), "{menu:?}");
}

#[test]
fn the_selection_survives_the_right_click() {
    let (mut p, id) = probe();
    let field = p.ctx.memory(|m| m.focused()).unwrap();
    select(&p.ctx, field, CCursorRange::two(CCursor::new(0), CCursor::new(10)));
    p.frames(vec![], 2);
    right_click(&mut p, id, 0.15);
    choose(&mut p, "Ausschneiden");
    assert_eq!(text(&p), "hier");
}

#[test]
fn escape_closes_only_the_menu() {
    let (mut p, id) = probe();
    right_click(&mut p, id, 0.1);
    assert!(p.app.edit_menu.is_open());
    let esc = || Event::Key { key: Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE };
    p.frames(vec![esc()], 3);
    assert!(!p.app.edit_menu.is_open());
    assert_eq!(text(&p), "Mein Hasu hier");
    p.frames(vec![esc()], 3);
    assert!(p.app.edit.is_none());
}

#[test]
fn a_right_word_offers_its_synonyms() {
    let (mut p, id) = probe();
    let menu = right_click(&mut p, id, 0.1);
    assert!(menu.iter().any(|t| t == "Synonyme"), "{menu:?}");
    p.frames(vec![Event::Key { key: Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }], 3);
    if p.app.edit.is_none() {
        p.app.start_edit(id, false, None);
        p.frames(vec![], 6);
    }
    let menu = right_click(&mut p, id, 0.5);
    assert!(!menu.iter().any(|t| t == "Synonyme"), "bei einem falschen Wort stehen Vorschläge: {menu:?}");
}
