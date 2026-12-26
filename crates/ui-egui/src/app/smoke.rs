use super::headless::app;
use super::*;

fn full(app: &mut Mindfrei, w: f32) {
    let ctx = app.ctx.clone().expect("ctx");
    let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(w, 800.0))), ..Default::default() };
    let mut out = ctx.run_ui(raw, |ui| app.frame_ui(ui));
    out.textures_delta.clear();
}

fn sample() -> Map {
    let mut m = Map::new("Mitte");
    let a = m.add_child(m.root, "Ast A mit etwas längerem Text");
    let b = m.add_child(m.root, "Ast B");
    let a1 = m.add_child(a, "A1");
    let a2 = m.add_child(a, "A2");
    let b1 = m.add_child(b, "B1");
    m.add_child(b1, "B1a");
    m.nodes[a1].callout = Some("Sprechblase".into());
    m.nodes[a].summary = Some("Zusammenfassung".into());
    m.nodes[b].boundary = Some("#d8e7f8".into());
    m.nodes[a2].bend = Some([(30.0, -40.0), (-20.0, 10.0)]);
    m.nodes[b1].set_attr("Start", Some("2026-01-05"));
    m.nodes[b1].set_attr("Ende", Some("2026-02-05"));
    m.nodes[a2].icons.push("full-1".into());
    m.arrows.push(crate::model::Arrow { from: a1, to: b1, label: "hängt ab".into(), color: None, bend: None, look: None });
    m.arrows.push(crate::model::Arrow { from: b1, to: a1, label: String::new(), color: None, bend: Some([(10.0, 80.0), (-60.0, 5.0)]), look: None });
    m
}

/// Word-Befehle: Format kopieren/einfügen, Ausrichtung umschalten, Schrift um 1 pt.
#[test]
fn word_style_commands() {
    let mut app = app(sample());
    full(&mut app, 1360.0);
    let (a1, b1) = (3, 5);
    app.s.sel = a1;
    app.exec_sel("node.font", json!({"bold": true, "color": "#112233"}));
    app.run("format.copy");
    app.s.sel = b1;
    app.run("format.paste");
    assert!(app.s.map.nodes[b1].bold);
    assert_eq!(app.s.map.nodes[b1].text_color.as_deref(), Some("#112233"));
    app.run("align.center");
    assert_eq!(app.s.map.nodes[b1].align.as_deref(), Some("center"));
    app.run("align.center");
    assert_eq!(app.s.map.nodes[b1].align, None, "zweimal: wieder automatisch");
    let pt = |app: &Mindfrei| crate::model::base_font_size(app.s.map.depth(b1)) * app.s.map.nodes[b1].font_scale.unwrap_or(1.0);
    let before = pt(&app);
    app.run("font.biggerPt");
    assert!((pt(&app) - before - 1.0).abs() < 0.01);
    app.run("format.clearChar");
    assert!(!app.s.map.nodes[b1].bold);
    full(&mut app, 1360.0);
}

#[test]
fn every_command_every_view() {
    let skip = ["file.open", "file.save", "file.saveAs", "file.import", "file.print", "help.update", "node.imagePick", "image.saveAs", "node.attach", "file.embedImages", "file.merge", "file.mergePages", "file.mergeVersions", "file.importFolder", "style.bgImage", "review.compare"];
    let ids: Vec<&str> = chrome::COMMANDS.iter().map(|(_, id)| *id).filter(|id| !skip.contains(id) && !id.starts_with("file.export")).collect();
    // Symbole, Cliparts, Farbschemata und Designs laufen alle über denselben Weg: davon reicht eine Auswahl
    let alike = |id: &str| ["node.icon.", "node.clipart.", "palette.", "design."].iter().any(|p| id.starts_with(p));
    let ids: Vec<&str> = ids.into_iter().enumerate().filter(|(i, id)| !alike(id) || i.is_multiple_of(12)).map(|x| x.1).collect();
    let check = |k: usize, id: &str| {
        let mut app = app(sample());
        full(&mut app, 1360.0);
        // Auswahl wechselt: mal zentrales Thema, mal tiefer Punkt
        app.s.sel = [app.s.map.root, 1, 3, 5][k % 4];
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            app.run(id);
            for _ in 0..3 { full(&mut app, 1360.0); }
            full(&mut app, 760.0);
            app.run(id);
            full(&mut app, 1360.0);
            app.run("edit.undo");
            full(&mut app, 1360.0);
            let views: &[&str] = if k.is_multiple_of(5) { &["view.outline", "view.gantt", "view.brainstorm", "view.kanban", "view.map"] } else { &[] };
            for v in views {
                app.run(v);
                full(&mut app, 1360.0);
            }
        }));
        r.is_err()
    };
    let workers = std::thread::available_parallelism().map_or(2, |n| n.get());
    let failed: Vec<&str> = std::thread::scope(|s| {
        let parts: Vec<_> = (0..workers).map(|w| s.spawn({
            let (ids, check) = (&ids, &check);
            move || ids.iter().enumerate().skip(w).step_by(workers).filter(|(k, id)| check(*k, id)).map(|x| *x.1).collect::<Vec<_>>()
        })).collect();
        parts.into_iter().flat_map(|p| p.join().unwrap()).collect()
    });
    assert!(failed.is_empty(), "Absturz bei: {failed:?}");
}
