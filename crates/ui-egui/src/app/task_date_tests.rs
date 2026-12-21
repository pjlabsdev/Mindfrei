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
