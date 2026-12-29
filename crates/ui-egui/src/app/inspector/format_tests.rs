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

/// Aufgabe und Tags bei mehreren Punkten: bisher bekam nur der erste, was hier eingegeben wurde.
#[test]
fn task_and_tags_go_to_all_selected_topics() {
    use crate::model::{TASK_END, TASK_OWNER, TASK_PROGRESS, TASK_START};
    let mut app = start();
    let ids = [app.s.sel, app.s.map.nodes[app.s.map.root].children[1]];
    app.s.execute("node.task", json!({"id": ids[0], "owner": "Max"})).unwrap();
    app.s.execute("node.tags", json!({"id": ids[0], "tags": "rot, blau"})).unwrap();
    app.s.execute("node.tags", json!({"id": ids[1], "tags": "blau, grün"})).unwrap();
    app.multi.insert(ids[1]);
    let both = |app: &Mindfrei, key: &str| ids.map(|i| app.s.map.nodes[i].attr(key).unwrap_or("").to_string());
    let tab = || vec![egui::Event::Key { key: egui::Key::Tab, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }];
    let all = || egui::Event::Key { key: egui::Key::A, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::COMMAND };
    assert!(at(&mut app, "Gilt nur für „A“").is_some(), "Text und Notiz bleiben beim ersten");

    let steps = app.s.undo.len();
    press(&mut app, "verschieden");
    frame(&mut app, vec![egui::Event::Text("Eva".into())]);
    assert_eq!(both(&app, TASK_OWNER), ["Max", ""], "erst beim Verlassen");
    frame(&mut app, tab());
    frame(&mut app, vec![]);
    assert_eq!((both(&app, TASK_OWNER), app.s.undo.len()), (["Eva", "Eva"].map(String::from), steps + 1));

    // das Datum gleich, wenn es vollständig ist
    app.focus_task = true;
    frame(&mut app, vec![]);
    frame(&mut app, vec![egui::Event::Text("30.12.2027".into())]);
    frame(&mut app, vec![]);
    assert_eq!((both(&app, TASK_START), app.s.undo.len()), (["2027-12-30", "2027-12-30"].map(String::from), steps + 2));
    assert_eq!(both(&app, TASK_END), ["", ""]);

    // nur das gemeinsame Tag steht da; die eigenen bleiben jedem Punkt
    app.focus_tags = true;
    for _ in 0..30 {
        frame(&mut app, vec![]);
    }
    assert!(at(&mut app, "blau").is_some());
    frame(&mut app, vec![all(), egui::Event::Text("neu".into())]);
    // andere Auswahl: das Getippte gilt trotzdem den beiden
    app.multi.clear();
    app.flush_date();
    let tags = |app: &Mindfrei| ids.map(|i| app.s.map.nodes[i].tags().join(","));
    assert_eq!((tags(&app), app.s.undo.len()), (["rot,neu", "grün,neu"].map(String::from), steps + 3));

    app.multi.insert(ids[1]);
    app.shared_draft = None;
    app.exec_sel("node.task", json!({"progress": 40}));
    assert_eq!(both(&app, TASK_PROGRESS), ["40", "40"]);
}

/// Verschiedene Formate: Nichts ist angekreuzt und kein Feld zeigt den Wert des ersten Themas, wie in Word.
#[test]
fn a_mixed_selection_shows_only_what_is_shared() {
    use crate::app::shared_look::MIXED;
    let mut app = start();
    let ids = [app.s.sel, app.s.map.nodes[app.s.map.root].children[1]];
    for (i, color, width) in [(ids[0], "#ff0000", 2), (ids[1], "#00ff00", 5)] {
        app.s.execute("node.fill", json!({"id": i, "color": color, "transparency": 30})).unwrap();
        app.s.execute("node.border", json!({"id": i, "color": "#000000", "width": width})).unwrap();
        app.s.execute("node.shadow", json!({"id": i, "shadow": true, "angle": 45, "distance": width, "blur": 8})).unwrap();
        app.s.execute("node.size", json!({"id": i, "width": 100 * width})).unwrap();
    }
    app.s.execute("node.size", json!({"id": ids[0], "height": 50})).unwrap();
    app.multi.insert(ids[1]);
    let n = app.shared_node();
    let look = |p: &str| crate::more::kv(n.prop(p));
    assert_eq!(n.background.as_deref(), Some(MIXED));
    assert_eq!(crate::more::kv_get(&look(P_FILL), "transparency"), Some("30"));
    assert_eq!((crate::more::kv_get(&look(P_BORDER), "color"), crate::more::kv_get(&look(P_BORDER), "width")), (Some("#000000"), Some(MIXED)));
    let s = app.shared_shadow().flatten().expect("beide haben Schatten");
    assert!(s.distance.is_nan() && s.blur == 8.0 && s.angle == 45.0);
    assert!(n.prop(crate::model::P_WIDTH) == Some(MIXED) && n.prop(crate::model::P_HEIGHT) == Some(MIXED));

    // die Breite des Rands: leeres Feld, der Pfeil beginnt beim kleinsten Wert, eine Eingabe gilt für alle
    let widths = |app: &Mindfrei| ids.map(|i| crate::more::kv_get(&crate::more::kv(app.s.map.nodes[i].prop(P_BORDER)), "width").map(String::from));
    app.pane_page = Page::Fill;
    let row = at(&mut app, "Stärke").expect("Stärke");
    for t in ["2 pt", "5 pt", "0 pt"] {
        assert!(at(&mut app, t).is_none(), "„{t}“ steht im Feld");
    }
    let right = app.ctx.as_ref().unwrap().content_rect().right() - 60.0;
    let steps = app.s.undo.len();
    click(&mut app, pos2(right, row.y));
    assert_eq!((widths(&app), app.s.undo.len()), ([Some("2".into()), Some("5".into())], steps), "ein Klick ändert nichts");
    frame(&mut app, vec![egui::Event::Text("3".into())]);
    frame(&mut app, vec![]);
    assert_eq!((widths(&app), app.s.undo.len()), ([Some("3".into()), Some("3".into())], steps + 1));

    // verschiedene Arten: keine angekreuzt, die Felder darunter fehlen; ein Klick setzt alle
    app.s.execute("node.fill", json!({"id": ids[1], "color": "none", "transparency": null})).unwrap();
    frame(&mut app, vec![]);
    press(&mut app, "Einfarbige Füllung");
    assert!(ids.iter().all(|&i| app.s.map.nodes[i].background.as_deref().is_some_and(|c| c.starts_with('#'))));
}
