//! Formatbereich mit echten Klicks: Reiter, Auswahl von Füllung und Linie, Farbmenü.

use super::tests::{at, click, frame, start};
use super::*;
use crate::model::{P_BORDER, P_FILL};
use mindfrei_core::effects::Shadow;

fn press(app: &mut Mindfrei, t: &str) {
    let p = at(app, t).unwrap_or_else(|| panic!("„{t}“ fehlt"));
    click(app, p);
}

#[test]
fn the_command_opens_the_pane_and_tabs_switch_pages() {
    let mut app = start();
    app.show_panel = false;
    app.run("dialog.topic");
    for _ in 0..30 {
        frame(&mut app, vec![]);
    }
    assert!(app.show_panel && app.pane_page == Page::Fill && app.details.is_none());
    assert!(at(&mut app, "Thema formatieren").is_some());
    press(&mut app, "Textoptionen");
    assert_eq!(app.pane_page, Page::Font);
    press(&mut app, "Inhalt");
    assert!(app.pane_page == Page::Content && at(&mut app, "Eigenschaften").is_some());
    press(&mut app, "Formoptionen");
    assert_eq!(app.pane_page, Page::Fill);
}

#[test]
fn content_is_the_first_tab_and_open_by_default() {
    assert_eq!(Page::default(), Page::Content);
    let mut app = start();
    let x = ["Inhalt", "Formoptionen", "Textoptionen"].map(|t| at(&mut app, t).unwrap_or_else(|| panic!("„{t}“ fehlt")).x);
    assert!(x[0] < x[1] && x[1] < x[2], "Reihenfolge der Reiter: {x:?}");
}

/// Die Mehrfachauswahl liegt ungeordnet vor; im Kopf des Reiters „Inhalt“ stehen ihre Namen trotzdem fest.
#[test]
fn selected_topics_are_always_listed_in_the_same_order() {
    let mut app = start();
    let root = app.s.map.root;
    let ids: Vec<_> = (0..12).map(|i| app.s.map.add_child(root, &format!("Punkt {i}"))).collect();
    for _ in 0..5 {
        app.multi = ids.iter().copied().collect();
        assert_eq!(app.targets(), [&[app.s.sel], &ids[..]].concat());
    }
}

#[test]
fn every_choice_is_one_step_for_all_selected_topics() {
    let mut app = start();
    app.pane_page = Page::Fill;
    let ids = [app.s.sel, app.s.map.nodes[app.s.map.root].children[1]];
    app.multi.insert(ids[1]);
    let all = |app: &Mindfrei, f: &dyn Fn(&crate::model::Node) -> bool| ids.iter().all(|&i| f(&app.s.map.nodes[i]));
    let steps = app.s.undo.len();
    press(&mut app, "Keine Füllung");
    assert!(all(&app, &|n| theme::is_no_color(n.background.as_deref())));
    press(&mut app, "Farbverlauf");
    assert!(all(&app, &|n| n.prop(P_FILL).is_some_and(|p| p.contains("gradient")) && n.background.as_deref().is_some_and(|c| c.starts_with('#'))));
    assert!(at(&mut app, "Zweite Farbe").is_some());
    press(&mut app, "Musterfüllung");
    assert!(at(&mut app, "Zweite Farbe").is_none() && at(&mut app, "Muster").is_some());
    press(&mut app, "Keine Linie");
    assert!(all(&app, &|n| n.prop(P_BORDER).is_some_and(|p| p.contains("none"))));
    press(&mut app, "Einfarbige Linie");
    assert!(all(&app, &|n| n.prop(P_BORDER).is_some_and(|p| p.contains("color") && !p.contains("none"))));
    assert_eq!(app.s.undo.len(), steps + 5);
    for _ in 0..5 {
        app.undo();
    }
    assert!(all(&app, &|n| n.background.is_none() && n.prop(P_FILL).is_none() && n.prop(P_BORDER).is_none()));
}

#[test]
fn shadow_is_picked_from_the_presets() {
    let mut app = start();
    app.pane_page = Page::Effects;
    let id = app.s.sel;
    press(&mut app, "Kein Schatten");
    press(&mut app, "Oben");
    assert_eq!(Shadow::of(&app.s.map.nodes[id]).map(|s| s.angle), Some(270.0));
    assert!(at(&mut app, "Weichzeichnen").is_some(), "Regler erscheinen");
}

#[test]
fn a_page_without_its_object_gives_way() {
    let mut app = start();
    app.pane_page = Page::Picture;
    frame(&mut app, vec![]);
    assert_eq!(app.pane_page, Page::Fill);
}
