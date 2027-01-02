use crate::app::{buttons::Probe, ribbon::galleries};
use mindfrei_core::design_groups;
use serde_json::json;

fn places() -> Vec<Option<String>> {
    let c = design_groups::load();
    (0..3).map(|i| c.favorite(i).map(|f| f.name)).collect()
}

/// Namen der Karten in der Gruppe „Design“, von links
fn ribbon(p: &mut Probe) -> Vec<String> {
    let mut texts = p.frames(vec![], 3).1;
    let column = texts.iter().find(|(_, t)| t == "Alle Designs").unwrap().0;
    texts.retain(|(r, t)| r.left() < column.left() - 20.0 && r.top() > column.top() && crate::theme::designs().iter().any(|d| d.name == t));
    texts.sort_by(|a, b| a.0.left().total_cmp(&b.0.left()));
    texts.into_iter().map(|(_, t)| t).collect()
}

#[test]
fn favorites_take_their_places_in_the_ribbon() {
    let mut p = Probe::new(2);
    p.app.ribbon_tab = 2;
    let usual = ribbon(&mut p);
    assert_eq!(usual.len(), 3, "{usual:?}");
    p.app.exec("style.designFavorite", json!({"name": "Buntglas", "position": 2}));
    let now = ribbon(&mut p);
    assert_eq!((now.len(), now[1].as_str()), (3, "Buntglas"), "{now:?}");
    p.app.exec("style.designFavorite", json!({"name": "Sternbild", "position": 1}));
    p.app.exec("style.designFavorite", json!({"name": "Platine", "position": 3}));
    // auch ein anderes geltendes Design verdrängt keinen Favoriten
    p.app.exec("style.design", json!({"name": "Pinnwand"}));
    assert_eq!(ribbon(&mut p), ["Sternbild", "Buntglas", "Platine"]);
    assert_eq!(p.app.settings_json()["designGroups"]["favorites"], json!(["Sternbild", "Buntglas", "Platine"]));
    p.app.reset_settings();
    assert_eq!(places(), [None, None, None]);
}

#[test]
fn star_and_right_click_choose_favorites_in_the_gallery() {
    let mut p = Probe::new(2);
    p.app.ribbon_tab = 2;
    p.press("Alle Designs");
    // Karte eines Designs in der offenen Galerie; der Name steht unter dem Bild
    let label = |p: &mut Probe, name: &str| p.frames(vec![], 2).1.iter().filter(|(_, t)| t == name).map(|(r, _)| *r).max_by(|a, b| a.top().total_cmp(&b.top())).unwrap();
    let design = p.app.current_design();
    let at = label(&mut p, "Pinnwand").center();
    let star = star_of(at);
    p.click(star);
    assert_eq!(places(), [Some("Pinnwand".into()), None, None], "Stern");
    assert_eq!(p.app.current_design(), design, "der Stern wendet nichts an");
    p.click(star);
    assert_eq!(places(), [None, None, None]);

    let at = label(&mut p, "Pinnwand").center();
    right_click(&mut p, at - egui::vec2(20.0, 40.0));
    p.press("3.");
    assert_eq!(places(), [None, None, Some("Pinnwand".into())], "Rechtsklick");
    assert!(p.shows("Designvorlagen"), "die Galerie bleibt offen");

    // alle Plätze belegt: Der Stern fragt, welche Stelle
    for name in ["Sternbild", "Buntglas"] {
        p.app.exec("style.designFavorite", json!({"name": name}));
    }
    let at = label(&mut p, "Herbarium").center();
    p.click(star_of(at));
    p.press("1.");
    assert_eq!(places(), [Some("Herbarium".into()), Some("Buntglas".into()), Some("Pinnwand".into())]);
}

#[test]
fn right_click_in_the_ribbon_moves_a_card() {
    let mut p = Probe::new(2);
    p.app.ribbon_tab = 2;
    p.app.exec("style.designFavorite", json!({"name": "Sternbild"}));
    let at = p.frames(vec![], 3).1.iter().find(|(_, t)| t == "Sternbild").unwrap().0.center();
    right_click(&mut p, at - egui::vec2(0.0, 30.0));
    p.press("Im Menüband an 2. Stelle zeigen");
    assert_eq!(places(), [None, Some("Sternbild".into()), None]);
}

/// Stern der Karte, unter deren Bild der Name bei `at` steht
fn star_of(at: egui::Pos2) -> egui::Pos2 {
    let card = galleries::GALLERY_CARD;
    egui::pos2(at.x + card.x / 2.0 - 17.0, at.y + 11.0 - card.y + 17.0)
}

fn right_click(p: &mut Probe, at: egui::Pos2) {
    p.frame(vec![egui::Event::PointerMoved(at)]);
    for pressed in [true, false] {
        p.frame(vec![egui::Event::PointerButton { pos: at, button: egui::PointerButton::Secondary, pressed, modifiers: Default::default() }]);
    }
    p.frames(vec![], 3);
}
