//! Raster und Kontext-Register „Papierformat“.

use super::headless::app;
use super::*;

fn frame(a: &mut Mindfrei, events: Vec<egui::Event>) {
    let ctx = a.ctx.clone().unwrap();
    let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1200.0, 800.0))), events, ..Default::default() };
    ctx.run_ui(input, |ui| a.canvas(ui)).textures_delta.clear();
}

/// Map mit einem freien Zweig, Zoom 100 %.
fn one_branch() -> (Mindfrei, NodeId) {
    let mut map = Map::new("Mitte");
    let id = map.add_child(map.root, "Zweig");
    map.nodes[id].free = Some((263.0, 7.0));
    let mut a = app(map);
    frame(&mut a, vec![]);
    a.fit_next = false;
    a.zoom = 1.0;
    a.pan = Vec2::ZERO;
    frame(&mut a, vec![]);
    (a, id)
}

fn drag(a: &mut Mindfrei, id: NodeId, by: Vec2, steps: usize) {
    let (x, y) = a.last_layout.as_ref().unwrap().get(id).unwrap().rect.center();
    let start = pos2(600.0, 400.0) + a.pan + vec2(x, y) * a.zoom;
    let button = |pos, pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
    frame(a, vec![egui::Event::PointerMoved(start), button(start, true)]);
    for i in 1..=steps {
        frame(a, vec![egui::Event::PointerMoved(start + by * (i as f32 / steps as f32))]);
    }
    frame(a, vec![button(start + by, false)]);
    frame(a, vec![]);
}

fn off_grid(a: &Mindfrei, id: NodeId) -> f32 {
    let r = a.last_layout.as_ref().unwrap().get(id).unwrap().rect;
    let step = a.s.map.style.grid_setup.step();
    let off = |v: f32| (v / step - (v / step).round()).abs() * step;
    off(r.x).max(off(r.y))
}

#[test]
fn dragging_snaps_to_the_grid_only_when_switched_on() {
    let (mut a, id) = one_branch();
    drag(&mut a, id, vec2(97.0, 61.0), 12);
    assert!(off_grid(&a, id) > 0.5, "ohne Einrasten frei verschoben");
    a.run("style.gridSnap");
    let before = a.last_layout.as_ref().unwrap().get(id).unwrap().rect;
    // viele kleine Schritte: jeder ist kürzer als ein Rasterschritt
    drag(&mut a, id, vec2(121.0, 58.0), 60);
    let after = a.last_layout.as_ref().unwrap().get(id).unwrap().rect;
    assert!(off_grid(&a, id) < 0.1, "liegt nicht am Raster: {}", off_grid(&a, id));
    let step = a.s.map.style.grid_setup.step();
    assert!((after.x - before.x - 121.0).abs() <= step && (after.y - before.y - 58.0).abs() <= step, "folgt der Maus: {before:?} → {after:?}");
}

#[test]
fn align_command_uses_the_real_layout() {
    let (mut a, id) = one_branch();
    assert!(off_grid(&a, id) > 0.5);
    a.s.sel = a.s.map.root;
    a.run("grid.alignAll");
    frame(&mut a, vec![]);
    assert!(off_grid(&a, id) < 0.1, "liegt nicht am Raster: {}", off_grid(&a, id));
    a.run("edit.undo");
    frame(&mut a, vec![]);
    assert!(off_grid(&a, id) > 0.5, "ein Schritt im Verlauf");
}

#[test]
fn folded_topics_move_with_their_visible_parent() {
    let (mut a, id) = one_branch();
    let child = a.s.map.add_child(id, "Unterpunkt");
    a.s.map.nodes[id].folded = true;
    assert!(a.s.execute("grid.align", json!({"id": child})).is_err(), "ohne Lage keine stille Erfolgsmeldung");
    let before = a.s.map.nodes[id].free;
    a.s.execute("grid.align", json!({"all": true})).unwrap();
    // ein freies Thema trägt seine Lage selbst
    assert!(a.s.map.nodes[child].offset.is_none() && a.s.map.nodes[id].free != before);
}

/// Ein Verlauf, ein Bild oder der Hintergrund eines Designs liegt unter Raster, Rahmen und Schriftkopf.
#[test]
fn backgrounds_stay_below_the_grid() {
    let (mut a, _) = one_branch();
    a.s.map.style.gradient = Some("#ffd0a0".into());
    a.exec("grid.set", json!({"show": true, "color": "#12ab34", "print": true}));
    let (ground, grid) = (Color32::from_rgb(0xff, 0xd0, 0xa0), Color32::from_rgb(0x12, 0xab, 0x34));
    for sheet in [false, true] {
        if sheet {
            a.run("paper.A4");
            a.exec("sheet.apply", json!({"id": "iso7200"}));
        }
        a.fit_next = true;
        frame(&mut a, vec![]);
        let ctx = a.ctx.clone().unwrap();
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1200.0, 800.0))), ..Default::default() };
        let mut out = ctx.run_ui(input, |ui| a.canvas(ui));
        out.textures_delta.clear();
        let band = out.shapes.iter().rposition(|s| matches!(&s.shape, egui::Shape::Rect(r) if r.fill == ground)).expect("Verlauf");
        let dots: Vec<usize> = out.shapes.iter().enumerate().filter(|(_, s)| matches!(&s.shape, egui::Shape::Circle(c) if c.fill == grid)).map(|(i, _)| i).collect();
        assert!(dots.len() > 50 && dots[0] > band, "Blatt {sheet}: {} Punkte ab {:?}, Verlauf bis {band}", dots.len(), dots.first());
        let svg = a.svg_string(sheet).unwrap();
        assert!(svg.find("#12ab34").unwrap() > svg.rfind("#ffd0a0").unwrap(), "Blatt {sheet}");
    }
}

#[test]
fn grid_is_exported_only_when_asked_for() {
    let (mut a, _) = one_branch();
    let plain = a.svg_string(false).unwrap();
    a.exec("grid.set", json!({"show": true, "preset": "millimeter", "color": "#12ab34"}));
    assert_eq!(a.svg_string(false).unwrap(), plain, "ohne „Drucken“ bleibt der Export gleich");
    a.exec("grid.set", json!({"print": true}));
    let svg = a.svg_string(false).unwrap();
    assert!(svg.contains("#12ab34"), "Hauptlinien in eigener Farbe");
    render_png(&svg).expect("PNG");
    a.run("paper.A4");
    let (pages, _) = a.svg_paged().unwrap();
    assert!(pages.contains("#12ab34"));
    // Raster ausgeblendet: auch im Druck weg
    a.exec("grid.set", json!({"show": false}));
    assert!(!a.svg_paged().unwrap().0.contains("#12ab34"));
}

#[test]
fn dense_grids_stay_affordable() {
    let (mut a, _) = one_branch();
    a.run("paper.A0");
    for kind in ["dots", "crosses", "lines"] {
        a.exec("grid.set", json!({"kind": kind, "step": 1, "major": 0, "print": true, "show": true}));
        a.zoom = 0.15;
        frame(&mut a, vec![]);
        let svg = a.svg_paged().unwrap().0;
        assert!(svg.len() < 6_000_000, "{kind}: {} Byte", svg.len());
    }
}

#[test]
fn paper_tab_opens_and_closes() {
    let (mut a, id) = one_branch();
    a.run("view.pageTools");
    assert!(a.page_tools && a.ribbon_tab == ribbon::PP_TAB);
    // Klick aufs leere Papier lässt es offen, Klick auf einen Punkt schließt es
    let click = |a: &mut Mindfrei, pos: Pos2| {
        let button = |pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
        frame(a, vec![egui::Event::PointerMoved(pos), button(true)]);
        frame(a, vec![button(false)]);
    };
    click(&mut a, pos2(150.0, 650.0));
    assert!(a.page_tools);
    let (x, y) = a.last_layout.as_ref().unwrap().get(id).unwrap().rect.center();
    click(&mut a, pos2(600.0, 400.0) + vec2(x, y));
    assert!(!a.page_tools && a.ribbon_tab != ribbon::PP_TAB);
    // nie zusammen mit dem Schriftkopf
    a.run("view.pageTools");
    a.open_title_block(None);
    assert!(!a.page_tools && a.tb_tools);
    a.run("view.pageTools");
    assert!(a.page_tools && !a.tb_tools);
}

#[test]
fn switching_the_grid_on_opens_its_tab() {
    let (mut a, id) = one_branch();
    a.run("style.grid");
    assert!(!a.s.map.style.grid && !a.grid_tools, "Ausschalten öffnet nichts");
    a.run("style.grid");
    assert!(a.s.map.style.grid && a.grid_tools && a.ribbon_tab == ribbon::GR_TAB);
    // Punkte auswählen und am Raster ausrichten, ohne dass das Register verschwindet
    let (x, y) = a.last_layout.as_ref().unwrap().get(id).unwrap().rect.center();
    let pos = pos2(600.0, 400.0) + a.pan + vec2(x, y) * a.zoom;
    let button = |pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
    frame(&mut a, vec![egui::Event::PointerMoved(pos), button(true)]);
    frame(&mut a, vec![button(false)]);
    assert!(a.s.sel == id && a.grid_tools && a.ribbon_tab == ribbon::GR_TAB);
    a.run("grid.align");
    frame(&mut a, vec![]);
    assert!(off_grid(&a, id) < 0.1);
    // im Register ausgeblendet: es bleibt offen; von woanders geht es mit
    a.run("style.grid");
    assert!(!a.s.map.style.grid && a.grid_tools);
    a.run("style.grid");
    a.ribbon_tab = ribbon::VIEW_TAB;
    a.run("style.grid");
    assert!(!a.grid_tools);
    // nie zusammen mit Papierformat und Schriftkopf
    a.run("view.gridSettings");
    a.run("view.pageTools");
    assert!(a.page_tools && !a.grid_tools);
    a.run("view.gridSettings");
    assert!(a.grid_tools && !a.page_tools);
    a.open_title_block(None);
    assert!(a.tb_tools && !a.grid_tools);
    a.run("view.gridSettings");
    a.run("grid.close");
    assert!(!a.tb_tools && !a.grid_tools && a.ribbon_tab == ribbon::VIEW_TAB);
}

#[test]
fn grid_commands_set_print_default_and_reset() {
    let (mut a, _) = one_branch();
    assert!(a.grid_is_default());
    a.run("grid.preset.millimeter");
    a.run("grid.print");
    a.run("grid.anchor.center");
    let g = a.s.map.style.grid_setup.clone();
    assert!(g.is_preset("millimeter") && g.print && g.anchor == mindfrei_core::grid::Anchor::Center);
    assert!(a.command_on("grid.preset.millimeter") && a.command_on("grid.major.10") && a.command_on("grid.kind.lines") && a.command_on("grid.print"));
    assert!(!a.command_on("grid.preset.dots") && !a.command_on("style.shape.rect"));
    assert!(!a.grid_is_default());
    a.run("grid.default");
    assert!(a.grid_is_default());
    a.run("grid.reset");
    assert_eq!(a.s.map.style.grid_setup, Default::default());
    // neue Maps bekommen es, egal ob über die Oberfläche, die Kommandozeile oder MCP
    a.do_pending(Pending::Template(0));
    assert_eq!(a.s.map.style.grid_setup, g);
    let mut other = mindfrei_core::engine::Session::new(mindfrei_core::model::Map::new("x"));
    other.execute("file.new", serde_json::json!({})).unwrap();
    assert_eq!(other.map.style.grid_setup, g);
    // per MCP geändert: das Register zeigt es beim nächsten Öffnen
    other.execute("grid.setDefault", serde_json::json!({"reset": true})).unwrap();
    a.run("view.gridSettings");
    assert!(!a.grid_is_default() && a.beh.grid.is_none());
    // zurück auf ab Werk: kein eigener Standard mehr
    a.run("grid.reset");
    a.run("grid.default");
    assert!(a.beh.grid.is_none());
}

/// Ein sehr weit weggezogenes Thema spannt das Papier über Tausende Blätter. Gezeichnet werden nur
/// die im Fenster, sonst steht die App still und der Speicher läuft voll.
#[test]
fn only_sheets_in_the_window_are_drawn() {
    let (mut a, id) = one_branch();
    a.s.map.nodes[id].free = Some((90_000.0, 90_000.0));
    a.apply_sheet("iso7200");
    a.exec("style.paper", json!({"paper": "A4", "scale": 100, "fitOne": false}));
    let sh = a.page_setup().sheets((0.0, 0.0, 90_000.0, 90_000.0));
    assert!(sh.count() > 10_000, "{sh:?}");
    let ctx = a.ctx.clone().unwrap();
    let shapes = |a: &mut Mindfrei| {
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1200.0, 800.0))), ..Default::default() };
        let mut out = ctx.run_ui(input, |ui| a.canvas(ui));
        out.textures_delta.clear();
        out.shapes.len()
    };
    for zoom in [0.01, 0.05, 0.3, 1.0, 4.0] {
        (a.zoom, a.pan, a.fit_next) = (zoom, Vec2::ZERO, false);
        let n = shapes(&mut a);
        assert!(n < 30_000, "Zoom {zoom}: {n} Formen");
    }
}

/// Ein Bild nur mit dem Menüband.
fn ribbon(a: &mut Mindfrei) {
    let ctx = a.ctx.clone().unwrap();
    super::headless::ribbon_at(a, &ctx, 1360.0);
}

/// Das Raster wirkt nur in der Mindmap: In den anderen Ansichten ruhen Register, Kästchen und Befehle.
#[test]
fn the_grid_rests_outside_the_mind_map() {
    let (mut a, _) = one_branch();
    a.run("view.gridSettings");
    ribbon(&mut a);
    let before = a.s.map.style.clone();
    assert!(a.grid_tab_shown() && a.ribbon_tab == ribbon::GR_TAB);
    for view in [View::Gantt, View::Outline, View::Kanban, View::Brainstorm] {
        a.view = view;
        ribbon(&mut a);
        assert!(!a.grid_tab_shown() && a.ribbon_tab != ribbon::GR_TAB);
        for id in ["style.grid", "view.gridSettings", "grid.alignAll", "grid.preset.dots", "view.minimap"] {
            assert_eq!(a.gate(id).reason(), Some(gates::MAP_ONLY), "{id}");
        }
        a.run("style.grid");
        a.run("view.gridSettings");
        assert!(a.s.map.style == before && a.ribbon_tab != ribbon::GR_TAB);
    }
    // zurück: Raster und Register wie zuvor
    a.view = View::Map;
    ribbon(&mut a);
    assert!(a.s.map.style == before && a.grid_tab_shown() && a.gate("style.grid").open());
}

/// Über Gantt und zurück liegt das Register „Raster“ wieder vorn; Papierformat und Schriftkopf
/// lassen sich überall öffnen, gehen beim Wechsel der Ansicht aber nicht mit.
#[test]
fn sheet_tabs_stay_in_their_view() {
    let (mut a, _) = one_branch();
    a.run("view.gridSettings");
    ribbon(&mut a);
    a.view = View::Gantt;
    ribbon(&mut a);
    assert_eq!(a.ribbon_tab, ribbon::GA_TAB);
    a.view = View::Map;
    ribbon(&mut a);
    assert_eq!(a.ribbon_tab, ribbon::GR_TAB);
    for (id, tab) in [("view.pageTools", ribbon::PP_TAB), ("view.titleBlock", ribbon::TB_TAB)] {
        a.view = View::Map;
        ribbon(&mut a);
        a.run(id);
        ribbon(&mut a);
        assert_eq!(a.ribbon_tab, tab);
        a.view = View::Gantt;
        ribbon(&mut a);
        assert!(!a.page_tools && !a.tb_tools && a.ribbon_tab == ribbon::GA_TAB);
        a.run(id);
        ribbon(&mut a);
        assert_eq!(a.ribbon_tab, tab, "auch in Gantt zu öffnen");
    }
}
