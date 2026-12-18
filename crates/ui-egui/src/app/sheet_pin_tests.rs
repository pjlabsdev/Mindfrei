//! Blatt fixieren: Einen Zweig ziehen verschiebt das Normblatt nicht.

use super::headless::app;
use super::*;

#[test]
fn dragging_a_branch_keeps_the_sheet() {
    let mut map = Map::new("Mitte");
    let id = map.add_child(map.root, "Zweig");
    map.nodes[id].free = Some((260.0, 0.0));
    let mut a = app(map);
    a.run("paper.A4");
    a.s.undo.clear();
    let ctx = a.ctx.clone().unwrap();
    let frame = |a: &mut Mindfrei, events| {
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1200.0, 800.0))), events, ..Default::default() };
        ctx.run_ui(input, |ui| a.canvas(ui)).textures_delta.clear();
    };
    frame(&mut a, vec![]);
    a.fit_next = false;
    a.zoom = 1.0;
    a.pan = Vec2::ZERO;
    frame(&mut a, vec![]);
    let ps = |a: &Mindfrei| crate::page::PageSetup::decode(a.s.map.style.page.as_deref().unwrap());
    let pin = ps(&a).pin.expect("Lage beim ersten Zeigen festgehalten");
    assert!(a.s.undo.is_empty(), "Festhalten ist kein Rückgängig-Schritt");
    let (x, y) = a.last_layout.as_ref().unwrap().get(id).unwrap().rect.center();
    let start = pos2(600.0, 400.0) + a.pan + vec2(x, y) * a.zoom;
    let end = start + vec2(120.0, 60.0);
    let button = |pos, pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
    frame(&mut a, vec![egui::Event::PointerMoved(start), button(start, true)]);
    frame(&mut a, vec![egui::Event::PointerMoved(end)]);
    frame(&mut a, vec![button(end, false)]);
    frame(&mut a, vec![]);
    assert_ne!(a.s.map.nodes[id].free, Some((260.0, 0.0)), "Zweig wurde verschoben");
    assert_eq!(a.s.undo.len(), 1);
    // Blatt liegt noch an derselben Stelle, Druck und PDF nutzen dieselbe Lage
    assert_eq!(ps(&a).pin, Some(pin));
    let (_, sheets) = a.svg_paged().unwrap();
    assert_eq!(sheets.origin, pin.origin);
    // Ausschalten: Blatt folgt wieder der Map
    a.run("paper.fix");
    assert!(!ps(&a).fixed && ps(&a).pin.is_none());
    frame(&mut a, vec![]);
    let (_, free) = a.svg_paged().unwrap();
    assert_ne!(free.origin, pin.origin);
    // Wieder ein und neu ausrichten: neue Lage mittig um die Map
    a.run("paper.fix");
    frame(&mut a, vec![]);
    let again = ps(&a).pin.unwrap();
    assert_eq!(again.origin, free.origin);
}
