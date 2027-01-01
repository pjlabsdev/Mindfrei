//! Tests der Suche in den Einstellungen.

use super::*;
use crate::app::buttons::Probe;

fn open() -> Probe {
    let mut p = Probe::new(0);
    p.size = vec2(1280.0, 800.0);
    p.app.backstage = Some(Page::Options);
    p.frames(vec![], 4);
    p
}

fn look_for(p: &mut Probe, query: &str) -> Vec<String> {
    p.app.opt_find.query.clear();
    p.ctx.memory_mut(|m| m.request_focus(field()));
    p.frames(vec![], 2);
    p.frames(vec![egui::Event::Text(query.into())], 3);
    hits(&p.app.opt_find.list, query).iter().map(|e| if e.label.is_empty() { e.band.clone() } else { e.label.clone() }).collect()
}

fn press(p: &mut Probe, key: Key) {
    p.frames(vec![egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }], 2);
}

#[test]
fn every_page_is_in_the_list_and_nothing_changes() {
    let mut p = open();
    let before = p.app.settings_json();
    look_for(&mut p, "a");
    let list = p.app.opt_find.list.clone();
    for cat in OptCat::ALL {
        assert!(list.iter().any(|e| e.cat == cat), "{cat:?} fehlt");
    }
    assert!(list.len() > 90, "{}", list.len());
    assert_eq!(p.app.settings_json(), before);
    // verwandte Wörter zeigen auf Zeilen, die es gibt: 20 Zuordnungen
    assert_eq!(list.iter().filter(|e| !also(e).is_empty()).count(), 20);
}

#[test]
fn a_setting_is_found_by_label_and_by_related_words() {
    let mut p = open();
    assert_eq!(look_for(&mut p, "minimap"), ["Übersichtskarte unten rechts zeigen"]);
    assert_eq!(look_for(&mut p, "backup")[0], "Sicherung anlegen alle:");
    assert_eq!(look_for(&mut p, "dunkelmodus"), ["Darstellung:"]);
    // die Beschriftung geht vor der Erklärung
    assert_eq!(look_for(&mut p, "akzentfarbe")[0], "Akzentfarbe:");
    // mehrere Wörter aus Seite und Beschriftung
    assert_eq!(look_for(&mut p, "gantt kalenderwochen"), ["Kalenderwochen zeigen"]);
    assert!(look_for(&mut p, "xyzzy").is_empty());
    let (_, texts) = p.frames(vec![], 2);
    assert!(texts.iter().any(|(_, t)| t == "Keine Einstellung zu „xyzzy“ gefunden."));
}

#[test]
fn a_hit_opens_its_page_and_shows_the_row() {
    let mut p = open();
    look_for(&mut p, "Schritte für Rückgängig");
    press(&mut p, Key::Enter);
    p.frames(vec![], 30);
    assert!(p.app.opt_cat == OptCat::Editing && p.app.opt_find.query.is_empty());
    // die Zeile steht ganz unten auf der Seite: ohne Rollen wäre sie nicht zu sehen
    let (_, texts) = p.frames(vec![], 1);
    let row = texts.iter().find(|(_, t)| t == "Schritte für Rückgängig:").expect("Zeile fehlt").0;
    assert!(row.top() > 0.0 && row.bottom() < 800.0, "{row:?}");
}

#[test]
fn escape_clears_the_search_before_it_closes_the_page() {
    let mut p = open();
    look_for(&mut p, "zoom");
    press(&mut p, Key::Escape);
    assert!(p.app.opt_find.query.is_empty() && p.app.backstage.is_some());
    press(&mut p, Key::Escape);
    assert!(p.app.backstage.is_none());
}
