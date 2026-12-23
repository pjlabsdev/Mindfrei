//! Aufgabe: Start- und Enddatum lassen sich im Eigenschaftenbereich eintippen.

use super::headless::app;
use super::*;

#[test]
fn typing_task_dates_in_the_panel() {
    let mut map = Map::new("Mitte");
    let id = map.add_child(map.root, "Aufgabe");
    let mut a = app(map);
    a.s.sel = id;
    a.mini_toolbar = false;
    let ctx = a.ctx.clone().unwrap();
    let mut t = 0.0;
    let mut frame = |a: &mut Mindfrei, events: Vec<egui::Event>| -> Vec<String> {
        t += 0.1;
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1600.0, 1000.0))), time: Some(t), events, ..Default::default() };
        let mut out = ctx.run_ui(input, |ui| a.frame_ui(ui));
        out.textures_delta.clear();
        let mut texts = Vec::new();
        for s in &out.shapes {
            if let egui::Shape::Text(ts) = &s.shape {
                texts.push(ts.galley.text().to_string());
            }
        }
        texts
    };
    let key = |key| egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE };
    a.run("node.taskEdit");
    for _ in 0..3 {
        frame(&mut a, vec![]);
    }
    // Start als reine Ziffern: wird übernommen, sobald es vollständig ist, ohne das Feld zu verlassen
    frame(&mut a, vec![egui::Event::Text("2026123".into())]);
    assert_eq!(a.s.map.nodes[id].attr(crate::model::TASK_START), None, "halbes Datum noch nicht speichern");
    let texts = frame(&mut a, vec![]);
    assert!(texts.iter().any(|s| s == "2026123"), "getippter Start fehlt im Feld");
    frame(&mut a, vec![egui::Event::Text("0".into())]);
    assert_eq!(a.s.map.nodes[id].attr(crate::model::TASK_START), Some("2026-12-30"));
    // Tab: weiter zum Enddatum; „2027-01-1“ ist erst auf dem Weg zu 2027-01-15
    frame(&mut a, vec![key(egui::Key::Tab)]);
    frame(&mut a, vec![]);
    frame(&mut a, vec![egui::Event::Text("2027-01-1".into())]);
    assert_eq!(a.s.map.nodes[id].attr(crate::model::TASK_END), None);
    frame(&mut a, vec![egui::Event::Text("5".into())]);
    assert_eq!(a.s.map.nodes[id].attr(crate::model::TASK_END), Some("2027-01-15"));
    // Ende vor dem Start: nicht übernommen, die Statuszeile sagt warum
    frame(&mut a, vec![key(egui::Key::Tab)]);
    frame(&mut a, vec![]);
    a.run("node.taskEdit");
    frame(&mut a, vec![]);
    frame(&mut a, vec![key(egui::Key::Tab)]);
    frame(&mut a, vec![]);
    let all = egui::Event::Key { key: egui::Key::A, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::COMMAND };
    frame(&mut a, vec![all, egui::Event::Text("1.1.2026".into())]);
    assert_eq!(a.s.map.nodes[id].attr(crate::model::TASK_END), Some("2027-01-15"));
    assert!(a.status.contains("Ende liegt vor dem Start"), "{}", a.status);
}

/// Ohne Jahr: erst beim Verlassen übernehmen, vorher blass zeigen, was ergänzt wird.
#[test]
fn typing_task_dates_without_year() {
    let mut map = Map::new("Mitte");
    let id = map.add_child(map.root, "Aufgabe");
    let other = map.add_child(map.root, "Andere");
    map.nodes[id].set_attr(crate::model::TASK_START, Some("2026-12-30"));
    let mut a = app(map);
    a.s.sel = id;
    a.mini_toolbar = false;
    let ctx = a.ctx.clone().unwrap();
    let mut t = 0.0;
    let mut frame = |a: &mut Mindfrei, events: Vec<egui::Event>| -> Vec<String> {
        t += 0.1;
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1600.0, 1000.0))), time: Some(t), events, ..Default::default() };
        let mut out = ctx.run_ui(input, |ui| a.frame_ui(ui));
        out.textures_delta.clear();
        out.shapes.iter().filter_map(|s| if let egui::Shape::Text(t) = &s.shape { Some(t.galley.text().to_string()) } else { None }).collect()
    };
    let key = |key, modifiers| egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers };
    let end = |a: &Mindfrei| a.s.map.nodes[id].attr(crate::model::TASK_END).map(String::from);
    // vom Start mit Tab ins Enddatum, den bisherigen Text ersetzen
    let mut into_end = |a: &mut Mindfrei, text: &str| {
        a.run("node.taskEdit");
        for _ in 0..3 {
            frame(a, vec![]);
        }
        frame(a, vec![key(egui::Key::Tab, Modifiers::NONE)]);
        frame(a, vec![]);
        frame(a, vec![key(egui::Key::A, Modifiers::COMMAND), egui::Event::Text(text.into())]);
        frame(a, vec![])
    };

    // „15.1“ ist noch nicht gespeichert, das Jahr nach dem Start steht dahinter
    let texts = into_end(&mut a, "15.1");
    assert_eq!(end(&a), None);
    assert!(texts.iter().any(|s| s == ".2027"), "ergänztes Jahr fehlt");
    into_end(&mut a, "15.1");
    a.flush_date();
    assert_eq!(end(&a).as_deref(), Some("2027-01-15"));

    // ein anderes Jahr lässt sich einfach weitertippen
    into_end(&mut a, "15.1");
    into_end(&mut a, "15.1.2029");
    assert_eq!(end(&a).as_deref(), Some("2029-01-15"));

    // anderer Punkt gewählt, während noch getippt wird: gilt für den ersten Punkt
    into_end(&mut a, "1602");
    a.s.sel = other;
    into_end(&mut a, "");
    assert_eq!(end(&a).as_deref(), Some("2027-02-16"));
    assert_eq!(a.s.map.nodes[other].attr(crate::model::TASK_END), None);

    // Speichern und Schließen übernehmen das Getippte
    a.s.sel = id;
    into_end(&mut a, "3.3.");
    assert!(a.commit_document_edits());
    assert_eq!(end(&a).as_deref(), Some("2027-03-03"));
}

/// Das Feld zeigt das Datum wie in der Sprache üblich. Beim Ändern des Tages gilt „2.01.2029“ noch
/// nicht, erst „20.01.2029“.
#[test]
fn changing_the_day_in_place() {
    let mut map = Map::new("Mitte");
    let id = map.add_child(map.root, "Aufgabe");
    map.nodes[id].set_attr(crate::model::TASK_START, Some("2029-01-15"));
    let mut a = app(map);
    a.s.sel = id;
    a.mini_toolbar = false;
    let ctx = a.ctx.clone().unwrap();
    let frame = |a: &mut Mindfrei, events: Vec<egui::Event>| -> Vec<String> {
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1600.0, 1000.0))), events, ..Default::default() };
        let mut out = ctx.run_ui(input, |ui| a.frame_ui(ui));
        out.textures_delta.clear();
        out.shapes.iter().filter_map(|s| if let egui::Shape::Text(t) = &s.shape { Some(t.galley.text().to_string()) } else { None }).collect()
    };
    let key = |key| egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE };
    let start = |a: &Mindfrei| a.s.map.nodes[id].attr(crate::model::TASK_START).map(String::from);
    a.run("node.taskEdit");
    for _ in 0..3 {
        frame(&mut a, vec![]);
    }
    assert!(frame(&mut a, vec![]).iter().any(|s| s == "15.01.2029"));
    frame(&mut a, vec![key(egui::Key::Home), key(egui::Key::Delete), key(egui::Key::Delete), egui::Event::Text("2".into())]);
    assert_eq!(start(&a).as_deref(), Some("2029-01-15"));
    frame(&mut a, vec![egui::Event::Text("0".into())]);
    assert_eq!(start(&a).as_deref(), Some("2029-01-20"));
    assert!(frame(&mut a, vec![]).iter().any(|s| s == "20.01.2029"));
}

/// Enter und Tab im Feld übernehmen das ergänzte Jahr.
#[test]
fn leaving_the_field_completes_the_year() {
    for leave in [egui::Key::Enter, egui::Key::Tab] {
        let mut map = Map::new("Mitte");
        let id = map.add_child(map.root, "Aufgabe");
        map.nodes[id].set_attr(crate::model::TASK_END, Some("2028-02-01"));
        let mut a = app(map);
        a.s.sel = id;
        a.mini_toolbar = false;
        let ctx = a.ctx.clone().unwrap();
        let frame = |a: &mut Mindfrei, events: Vec<egui::Event>| {
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1600.0, 1000.0))), events, ..Default::default() };
            ctx.run_ui(input, |ui| a.frame_ui(ui)).textures_delta.clear();
        };
        a.run("node.taskEdit");
        for _ in 0..3 {
            frame(&mut a, vec![]);
        }
        frame(&mut a, vec![egui::Event::Text("1512".into())]);
        assert_eq!(a.s.map.nodes[id].attr(crate::model::TASK_START), None);
        frame(&mut a, vec![egui::Event::Key { key: leave, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }]);
        frame(&mut a, vec![]);
        assert_eq!(a.s.map.nodes[id].attr(crate::model::TASK_START), Some("2027-12-15"), "{leave:?}");
    }
}
