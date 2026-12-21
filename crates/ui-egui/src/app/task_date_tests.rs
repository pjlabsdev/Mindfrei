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
    // Start tippen: das Feld zeigt den Text schon vor dem Übernehmen
    let texts = frame(&mut a, vec![egui::Event::Text("1.3.2026".into())]);
    let texts = if texts.iter().any(|s| s == "1.3.2026") { texts } else { frame(&mut a, vec![]) };
    assert!(texts.iter().any(|s| s == "1.3.2026"), "getippter Start fehlt im Feld");
    // Tab: weiter zum Enddatum, Start wird übernommen
    frame(&mut a, vec![key(egui::Key::Tab)]);
    frame(&mut a, vec![]);
    assert_eq!(a.s.map.nodes[id].attr(crate::model::TASK_START), Some("2026-03-01"));
    frame(&mut a, vec![egui::Event::Text("2026-03-20".into())]);
    frame(&mut a, vec![key(egui::Key::Enter)]);
    frame(&mut a, vec![]);
    assert_eq!(a.s.map.nodes[id].attr(crate::model::TASK_END), Some("2026-03-20"));
}
