//! Menüs und Fenster im Register Einfügen: gleich lostippen, an der Schreibmarke einfügen.

use super::buttons::Probe;
use super::*;

const INSERT: usize = 1;

fn typed(p: &mut Probe, text: &str) {
    p.frames(vec![egui::Event::Text(text.into())], 2);
}

fn key(p: &mut Probe, key: Key) {
    p.frames(vec![egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }], 2);
}

#[test]
fn placeholders_go_where_the_header_was_typed() {
    let mut p = Probe::new(INSERT);
    p.press("Kopfzeile");
    p.frames(vec![], 3);
    typed(&mut p, "Stand ");
    for _ in 0..3 {
        key(&mut p, Key::ArrowLeft);
    }
    p.press("{datum}");
    // danach geht es gleich dahinter weiter
    typed(&mut p, "!");
    p.app.commit_band();
    assert_eq!(p.app.page_setup().header, ["Sta{datum}!nd ", "", ""].map(String::from));
}

#[test]
fn formula_samples_go_to_the_cursor() {
    let mut p = Probe::new(INSERT);
    p.app.run("node.formulaEdit");
    p.frames(vec![], 3);
    typed(&mut p, "\\pi+c");
    for _ in 0..2 {
        key(&mut p, Key::ArrowLeft);
    }
    p.press("Wurzel");
    typed(&mut p, "-");
    assert_eq!(p.app.formula_edit.as_ref().map(|e| e.1.as_str()), Some("\\pi \\sqrt{x}-+c"));
}

#[test]
fn the_symbol_library_is_ready_to_search() {
    let mut p = Probe::new(INSERT);
    p.press("Symbole");
    p.frames(vec![], 3);
    assert!(p.shows("Monat"));
    typed(&mut p, "ampel");
    assert!(p.shows("Ampel") && !p.shows("Monat"));
    // Pfeil nach unten verlässt das Suchfeld, Leertaste setzt das Symbol
    let before = p.app.s.map.nodes[p.app.s.sel].icons.clone();
    key(&mut p, Key::ArrowDown);
    key(&mut p, Key::Space);
    assert_ne!(p.app.s.map.nodes[p.app.s.sel].icons, before);
}

#[test]
fn tag_groups_have_room_for_their_names() {
    let mut p = Probe::new(INSERT);
    p.app.run("tags.groupsEdit");
    p.frames(vec![], 3);
    let field = p.ctx.memory(|m| m.focused()).and_then(|id| p.ctx.read_response(id)).expect("das erste Feld hat die Schreibmarke");
    assert!(field.rect.width() >= 100.0, "nur {} breit", field.rect.width());
}

#[test]
fn a_recovery_says_when_it_was_saved() {
    let mm = std::env::temp_dir().join(format!("mindfrei-gesichert-{}.mm", std::process::id()));
    std::fs::write(&mm, "x").unwrap();
    let mut p = Probe::new(INSERT);
    (p.app.recovery, p.app.recovery_file) = (Some(String::new()), Some(mm.clone()));
    let (_, texts) = p.frames(vec![], 3);
    let _ = std::fs::remove_file(&mm);
    assert!(texts.iter().any(|(_, t)| t.starts_with("Gesichert: Heute")), "{texts:?}");
}
