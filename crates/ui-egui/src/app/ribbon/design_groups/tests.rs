use crate::app::backstage::{OptCat, Page};
use crate::app::buttons::Probe;
use mindfrei_core::design_groups::{self, Choice};

/// Name des ersten Designs einer Gruppe
fn first(group: &str) -> &'static str {
    crate::theme::designs().into_iter().find(|d| d.group == group).unwrap().name
}

/// Die Wahl gilt nur in diesem Test, siehe `keep_to_this_thread`.
#[test]
fn groups_fold_and_hide_in_the_gallery_and_in_the_settings() {
    let mut p = Probe::new(2);
    p.press("Alle Designs");
    let (head, second) = (first("Kreativ"), "Essen");
    assert!(p.shows(head) && p.shows("Kreativ"));

    // zuklappen: Die Karten sind weg, die Überschrift und das Menü bleiben
    p.press("Kreativ");
    assert!(p.shows("Kreativ") && !p.shows("Pinnwand") && p.shows(second), "zugeklappt");
    assert!(!design_groups::load().open("Kreativ"));
    p.press("Kreativ");
    assert!(p.shows("Pinnwand"), "wieder auf");

    p.press("Alle zuklappen");
    assert!(p.shows("Klassisch") && !p.shows(first(second)), "alle Überschriften passen auf eine Seite");
    // ein Design aus einer wieder geöffneten Gruppe: der Klick trifft die richtige Karte
    p.press("Tiere");
    p.press(first("Tiere"));
    assert_eq!(p.app.current_design().as_deref(), Some(first("Tiere")));

    p.press("Alle Designs");
    p.press("Gruppen wählen");
    // das Kästchen steht über der gleichnamigen Überschrift
    let box_at = p.frames(vec![], 2).1.iter().find(|(_, t)| t == "Essen").unwrap().0.center();
    p.click(box_at);
    assert!(!design_groups::load().shown("Essen"), "Kästchen über der Galerie");
    p.press("Alle anzeigen");
    assert!(design_groups::load().shown("Essen"));

    // dieselbe Wahl auf der Seite Einstellungen
    let mut p = Probe::new(2);
    p.app.backstage = Some(Page::Options);
    p.app.opt_cat = OptCat::Display;
    p.frames(vec![], 3);
    p.press("Feste");
    assert!(!design_groups::load().shown("Feste"));
    let saved = p.app.settings_json();
    assert_eq!(saved["designGroups"]["hidden"], serde_json::json!(["Feste"]), "steht in der Einstellungsdatei");
    p.app.reset_settings();
    assert_eq!(design_groups::load(), Choice::default());
}

/// Zwei Tests nebeneinander sehen nicht, was der andere zuklappt.
#[test]
fn a_test_keeps_its_choice_to_itself() {
    let _app = Probe::new(2);
    let mut c = design_groups::load();
    c.unfold("Kreativ", false);
    design_groups::store(&c).unwrap();
    let other = std::thread::spawn(|| {
        let _app = Probe::new(2);
        design_groups::load().open("Kreativ")
    });
    assert!(other.join().unwrap() && !design_groups::load().open("Kreativ"));
}
