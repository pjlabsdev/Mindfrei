//! Tests der Einstellungsseiten.

use super::*;
use crate::app::buttons::Probe;

fn open(cat: OptCat) -> Probe {
    let mut p = Probe::new(0);
    p.size = vec2(1280.0, 900.0);
    p.app.opt_cat = cat;
    p.app.backstage = Some(Page::Options);
    p.frames(vec![], 4);
    p
}

fn key(p: &mut Probe, key: Key, modifiers: Modifiers) {
    p.frames(vec![egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers }], 2);
}

fn click(p: &mut Probe, text: &str) {
    let (_, texts) = p.frames(vec![], 2);
    let at = texts.iter().rev().find(|(_, t)| t == text).unwrap_or_else(|| panic!("kein Text {text}")).0.center();
    p.click(at);
    p.frames(vec![], 3);
}

#[test]
fn a_row_changes_its_setting_through_the_list() {
    let mut p = open(OptCat::Editing);
    assert!(p.app.marquee_select);
    click(&mut p, "Punkte mit Rahmen auswählen");
    click(&mut p, "Arbeitsfläche verschieben");
    assert!(!p.app.marquee_select);
}

/// Wie in Word: Esc schließt zuerst die offene Liste und erst beim zweiten Mal die Seite.
#[test]
fn escape_closes_an_open_list_before_the_page() {
    let mut p = open(OptCat::Editing);
    click(&mut p, "Punkte mit Rahmen auswählen");
    assert!(egui::Popup::is_any_open(&p.ctx));
    key(&mut p, Key::Escape, Modifiers::NONE);
    assert!(!egui::Popup::is_any_open(&p.ctx) && p.app.backstage.is_some());
    key(&mut p, Key::Escape, Modifiers::NONE);
    assert!(p.app.backstage.is_none());
}

#[test]
fn own_shortcuts_are_recorded_on_the_settings_page() {
    let mut p = open(OptCat::Shortcuts);
    click(&mut p, "Tasten aufnehmen");
    assert!(p.app.key_rec.recording);
    // Esc beendet nur die Aufnahme, die Seite bleibt offen
    key(&mut p, Key::Escape, Modifiers::NONE);
    assert!(!p.app.key_rec.recording && p.app.backstage.is_some());
    click(&mut p, "Tasten aufnehmen");
    // ein belegtes Kürzel wird aufgenommen, nicht ausgeführt
    let nodes = p.app.s.map.nodes.len();
    key(&mut p, Key::D, Modifiers::COMMAND | Modifiers::SHIFT);
    assert!(!p.app.key_rec.recording && p.app.key_rec.combo.ends_with("Shift+D"), "{}", p.app.key_rec.combo);
    assert_eq!(p.app.s.map.nodes.len(), nodes);
    // begonnene Aufnahme endet mit dem Verlassen des Datei-Bereichs
    p.app.key_rec.recording = true;
    p.app.backstage = None;
    p.frames(vec![], 2);
    assert!(!p.app.key_rec.recording);
}
