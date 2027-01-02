use super::*;
use crate::app::buttons::Probe;
use crate::app::ribbon::galleries::GALLERY_CARD;

fn open() -> Probe {
    let mut p = Probe::new(2);
    p.app.ribbon_tab = 2;
    p.press("Farben");
    assert!(p.shows("Design importieren …"));
    // zu: Andere Tests legen gerade eigene Designs an, die Karten darunter rückten sonst unter dem Klick weg
    p.app.exec("style.designGroups", json!({"name": groups_of::OWN, "open": false}));
    p.frames(vec![], 3);
    p
}

#[test]
fn groups_fold_and_a_click_changes_only_the_colors() {
    let mut p = open();
    assert!(p.shows("Gruppen wählen") && p.shows("Liniennetz"));
    p.press("Kreativ");
    assert!(p.shows("Essen") && !p.shows("Pinnwand"), "zugeklappt, das Fenster bleibt offen");
    p.press("Kreativ");
    let shape = p.app.s.map.style.shape;
    p.press("Pinnwand");
    let pal = edraw::palette_named("Pinnwand").unwrap().id;
    assert_eq!((p.app.s.map.style.palette, p.app.s.map.style.design, p.app.s.map.style.shape), (Some(pal), None, shape));
    assert!(!p.shows("Gruppen wählen"), "nach der Wahl zu");
}

#[test]
fn the_star_puts_a_scheme_on_top() {
    let mut p = open();
    let at = p.frames(vec![], 2).1.iter().rfind(|(_, t)| t == "Liniennetz").unwrap().0.center();
    p.click(egui::pos2(at.x + GALLERY_CARD.x / 2.0 - 17.0, at.y + 11.0 - GALLERY_CARD.y + 17.0));
    p.frames(vec![], 3);
    assert_eq!(groups_of::load().colors, ["Liniennetz"]);
    assert_eq!(p.app.s.map.style.palette, None, "der Stern wendet nichts an");
    let texts = p.frames(vec![], 2).1;
    let top = |name: &str| texts.iter().filter(|(r, t)| t == name && r.left() > 0.0).map(|(r, _)| r.top()).fold(f32::INFINITY, f32::min);
    assert!(top("Favoriten") < top("Kreativ"));
}

#[test]
fn own_designs_lend_only_their_colors() {
    let now = MapStyle::default();
    let own = |style: MapStyle| OwnDesign { name: "E".into(), style, image: None };
    let d = edraw::design_named("Buntglas").unwrap();
    let (cmd, arg, look) = colors_of(&now, &own(MapStyle { design: Some(d.id), ..Default::default() })).unwrap();
    assert_eq!((cmd, arg["name"].as_str()), ("style.palette", edraw::palette(d.palette).map(|p| p.name)));
    assert_eq!((look.design, look.palette), (None, Some(d.palette)));
    let themed = own(MapStyle { theme: Some("Nacht".into()), ..Default::default() });
    assert_eq!(colors_of(&now, &themed).unwrap().0, "style.set");
    assert!(colors_of(&MapStyle { design: Some(d.id), ..Default::default() }, &themed).is_none());
    assert!(colors_of(&now, &own(MapStyle::default())).is_none());
}
