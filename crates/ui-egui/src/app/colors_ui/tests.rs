use super::picker::{free_name, hsv_to_rgb, rgb_to_hsv};
use super::*;

fn app() -> (egui::Context, Mindfrei) {
    let ctx = egui::Context::default();
    let mut app = Mindfrei::with_settings(&ctx, Settings { auto_update: false, ..Settings::default() });
    let mut m = Map::new("Plan");
    let a = m.add_child(m.root, "A");
    let b = m.add_child(m.root, "B");
    app.s = Session::new(m);
    app.s.sel = a;
    app.multi.insert(a);
    app.multi.insert(b);
    (ctx, app)
}

fn frame(ctx: &egui::Context, app: &mut Mindfrei, events: Vec<egui::Event>) -> Vec<(Rect, String)> {
    let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1300.0, 900.0))), events, ..Default::default() };
    let mut out = ctx.run_ui(raw, |ui| app.frame_ui(ui));
    out.textures_delta.clear();
    let mut texts = Vec::new();
    for s in &out.shapes {
        collect(&s.shape, &mut texts);
    }
    texts
}

fn collect(s: &egui::Shape, out: &mut Vec<(Rect, String)>) {
    match s {
        egui::Shape::Vec(v) => v.iter().for_each(|s| collect(s, out)),
        egui::Shape::Text(t) => out.push((Rect::from_min_size(t.pos, t.galley.size()), t.galley.text().to_string())),
        _ => {}
    }
}

fn click(ctx: &egui::Context, app: &mut Mindfrei, at: Pos2) {
    frame(ctx, app, vec![egui::Event::PointerMoved(at)]);
    for pressed in [true, false] {
        frame(ctx, app, vec![egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE }]);
    }
    frame(ctx, app, vec![]);
}

/// Klickt auf den Text; steht er mehrmals da, auf den von hinten `nth`-ten (Fenster liegen zuletzt).
fn click_text(ctx: &egui::Context, app: &mut Mindfrei, text: &str, nth: usize) {
    frame(ctx, app, vec![]);
    let texts = frame(ctx, app, vec![]);
    let at = texts.iter().rev().filter(|(_, t)| t == text).nth(nth).unwrap_or_else(|| panic!("„{text}“ nicht zu sehen")).0.center();
    click(ctx, app, at);
}

fn key(k: Key) -> Vec<egui::Event> {
    [true, false].map(|pressed| egui::Event::Key { key: k, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE }).to_vec()
}

#[test]
fn every_rgb_color_survives_the_field() {
    for r in (0..=255u8).step_by(5) {
        for g in (0..=255u8).step_by(5) {
            for b in (0..=255u8).step_by(5) {
                assert_eq!(hsv_to_rgb(rgb_to_hsv([r, g, b])), [r, g, b]);
            }
        }
    }
    assert_eq!(rgb_to_hsv([0, 255, 0]), [1.0 / 3.0, 1.0, 1.0]);
}

#[test]
fn hue_stays_at_gray_and_black() {
    let mut d = ColorDlg::new(ColorTarget::Accent, Some(Color32::from_rgb(0, 0, 200)));
    let hue = d.hsv[0];
    d.set_rgb([90, 90, 90]);
    assert_eq!((d.hsv[0], d.hsv[1], d.rgb), (hue, 0.0, [90, 90, 90]));
    d.set_rgb([0, 0, 0]);
    assert_eq!(d.hsv[0], hue);
}

/// OK färbt alle ausgewählten Punkte in einem Schritt, Esc ändert nichts.
#[test]
fn window_applies_to_the_selection() {
    let (ctx, mut app) = app();
    let ids = app.targets();
    app.open_colors(ColorTarget::Sel("node.font", "color"), Some("#123457"));
    for _ in 0..3 {
        frame(&ctx, &mut app, vec![]);
    }
    let undo = app.s.undo.len();
    frame(&ctx, &mut app, key(Key::Enter));
    assert!(app.color_dlg.is_none());
    assert!(ids.iter().all(|&i| app.s.map.nodes[i].text_color.as_deref() == Some("#123457")));
    assert_eq!(app.s.undo.len(), undo + 1);
    assert_eq!(app.recent_colors, ["#123457"]);
    app.open_colors(ColorTarget::Sel("node.font", "color"), Some("#ff0000"));
    frame(&ctx, &mut app, vec![]);
    frame(&ctx, &mut app, key(Key::Escape));
    assert!(app.color_dlg.is_none());
    assert_eq!(app.s.undo.len(), undo + 1);
}

/// Speichern, umbenennen und löschen mit der Maus (Namen ohne Wörter, weil die Prüfung der
/// Übersetzung gleichzeitig dieselbe Datei zeigen kann); die Farbe steht danach im Farbmenü.
#[test]
fn save_rename_delete_in_the_window() {
    let (ctx, mut app) = app();
    let _guard = crate::app::headless::COLOR_FILE.lock().unwrap_or_else(|e| e.into_inner());
    let file = colors::file().expect("Datei");
    let _ = std::fs::remove_file(&file);
    app.open_colors(ColorTarget::Sel("node.font", "color"), Some("#0a141e"));
    app.color_dlg.as_mut().expect("offen").name = "B 1".into();
    click_text(&ctx, &mut app, "Speichern", 0);
    let blue = |name: &str| SavedColor { name: name.into(), color: "#0a141e".into() };
    assert_eq!(colors::load(&file), Ok(vec![blue("B 1")]));
    assert_eq!(app.own_colors(&ctx), [blue("B 1")]);
    app.color_dlg.as_mut().expect("offen").name = "B 2".into();
    click_text(&ctx, &mut app, "Umbenennen", 0);
    assert_eq!(colors::load(&file), Ok(vec![blue("B 2")]));
    // andere Farbe einstellen, die eigene anklicken: sie gilt wieder
    app.color_dlg.as_mut().expect("offen").set_rgb([1, 2, 3]);
    click_text(&ctx, &mut app, "B 2", 1);
    assert_eq!(app.color_dlg.as_ref().expect("offen").rgb, [10, 20, 30]);
    click_text(&ctx, &mut app, "Löschen", 0);
    assert_eq!(colors::load(&file), Ok(vec![]));
    let _ = std::fs::remove_file(&file);
}

#[test]
fn free_name_skips_taken_ones() {
    let c = |n: &str| SavedColor { name: n.into(), color: "#000000".into() };
    assert_eq!(free_name(&[]), "Farbe 1");
    assert_eq!(free_name(&[c("farbe 1"), c("Farbe 3")]), "Farbe 2");
}

/// Tabelle: die Farbe aus dem Fenster kommt in die markierten Zellen, die Markierung bleibt.
#[test]
fn window_colors_table_cells() {
    let (ctx, mut app) = app();
    app.multi.clear();
    let id = app.s.sel;
    app.s.execute("node.table", json!({"id": id, "rows": 3, "cols": 3})).unwrap();
    app.select_cells(id, (0, 0), (1, 1));
    app.open_colors(ColorTarget::Cells, Some("#abcdef"));
    for _ in 0..3 {
        frame(&ctx, &mut app, vec![]);
    }
    frame(&ctx, &mut app, key(Key::Enter));
    let t = app.table_of(id).expect("Tabelle");
    assert_eq!((t.fmt.fill(0, 0), t.fmt.fill(1, 1), t.fmt.fill(2, 2)), (Some("#abcdef"), Some("#abcdef"), None));
    assert_eq!(app.cell_cursor().map(|c| c.head), Some((1, 1)));
}
