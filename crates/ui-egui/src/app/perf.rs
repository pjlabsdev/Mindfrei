use super::headless::app;
use super::*;

fn frame(app: &mut Mindfrei) {
    let ctx = app.ctx.clone().expect("ctx");
    let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1200.0, 800.0))), ..Default::default() };
    let mut out = ctx.run_ui(raw, |ui| app.canvas(ui));
    out.textures_delta.clear();
}

/// Der Zwischenspeicher der Anordnung folgt jeder Änderung, auch direkten Änderungen
/// ohne Befehl (Eigenschaften-Feld), und dem gerade getippten Text.
#[test]
fn layout_cache_follows_changes() {
    let mut m = Map::new("Mitte");
    let a = m.add_child(m.root, "A");
    let a1 = m.add_child(a, "A1");
    let mut app = app(m);
    frame(&mut app);
    assert!(app.last_layout.as_ref().and_then(|l| l.get(a1)).is_some());
    // direkt einklappen: A1 verschwindet aus der Anordnung
    app.s.map.nodes[a].folded = true;
    frame(&mut app);
    assert!(app.last_layout.as_ref().and_then(|l| l.get(a1)).is_none());
    app.s.map.nodes[a].folded = false;
    frame(&mut app);
    let before = app.last_layout.as_ref().and_then(|l| l.get(a1)).map(|p| p.rect.w).expect("A1 sichtbar");
    // beim Tippen wächst der Punkt mit
    app.start_edit(a1, false, None);
    if let Some(e) = app.edit.as_mut() {
        e.text = "A1 mit deutlich längerem Text".into();
    }
    frame(&mut app);
    let during = app.last_layout.as_ref().and_then(|l| l.get(a1)).map(|p| p.rect.w).expect("A1 sichtbar");
    assert!(during > before + 40.0, "Punkt wächst beim Tippen: {before} → {during}");
    // Esc: wieder die alte Größe
    app.cancel_edit();
    frame(&mut app);
    let after = app.last_layout.as_ref().and_then(|l| l.get(a1)).map(|p| p.rect.w).expect("A1 sichtbar");
    assert_eq!(after, before);
}

fn click(app: &mut Mindfrei, pos: Pos2) {
    let ctx = app.ctx.clone().expect("ctx");
    let screen = Some(Rect::from_min_size(Pos2::ZERO, vec2(1200.0, 800.0)));
    let btn = |pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
    for events in [vec![egui::Event::PointerMoved(pos)], vec![btn(true)], vec![btn(false)], vec![]] {
        let raw = egui::RawInput { screen_rect: screen, events, ..Default::default() };
        let mut out = ctx.run_ui(raw, |ui| app.canvas(ui));
        out.textures_delta.clear();
    }
}

/// Klick ins Leere: nichts mehr ausgewählt, Tab legt keinen Punkt an; Klick auf einen Punkt wählt ihn wieder.
#[test]
fn click_into_empty_space_clears_selection() {
    let mut m = Map::new("Mitte");
    let a = m.add_child(m.root, "A");
    let mut app = app(m);
    app.s.sel = a;
    frame(&mut app);
    frame(&mut app);
    assert!(!app.nothing_selected());
    click(&mut app, pos2(1190.0, 790.0));
    assert!(app.nothing_selected(), "nach dem Klick ins Leere ist nichts ausgewählt");
    let n = app.s.map.nodes.len();
    let ctx = app.ctx.clone().expect("ctx");
    ctx.input_mut(|i| i.events.push(egui::Event::Key { key: Key::Tab, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }));
    app.shortcuts(&ctx);
    assert_eq!(app.s.map.nodes.len(), n, "Tab ohne Auswahl legt nichts an");
    // Klick auf A wählt A wieder
    let r = app.last_layout.as_ref().and_then(|l| l.get(a)).map(|p| p.rect.center()).expect("A sichtbar");
    let area = app.canvas_rect.expect("Fläche");
    let at = area.center() + app.pan + vec2(r.0, r.1) * app.zoom;
    click(&mut app, at);
    assert_eq!(app.s.sel, a);
    assert!(!app.nothing_selected());
}

/// Zeit pro Bild bei einer großen Map (5 520 Punkte). Messung, kein Prüfstein:
/// `cargo test --release -p mindfrei-ui-egui perf -- --ignored --nocapture`
#[test]
#[ignore]
fn large_map_frame_times() {
    let mut m = Map::new("Mitte");
    let r = m.root;
    for i in 0..20 {
        let a = m.add_child(r, &format!("Hauptast {i} mit etwas Text"));
        for j in 0..25 {
            let b = m.add_child(a, &format!("Unterpunkt {i}.{j} der Map"));
            for k in 0..10 {
                m.add_child(b, &format!("Blatt {i}.{j}.{k} mit längerem Text, der umbricht"));
            }
        }
    }
    // Beziehungen quer über die Map
    let firsts: Vec<NodeId> = m.nodes[r].children.iter().map(|&a| m.nodes[a].children[0]).collect();
    for w in firsts.windows(2) {
        m.arrows.push(crate::model::Arrow { from: w[0], to: w[1], label: String::new(), color: None, bend: None, look: None });
    }
    let mut app = app(m);
    let ctx = app.ctx.clone().expect("ctx");
    // Uhr der Oberfläche: 60 Bilder je Sekunde, `settle` lässt Ruhe eintreten
    let clock = std::cell::Cell::new(0.0f64);
    let raw = || {
        clock.set(clock.get() + 1.0 / 60.0);
        egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1600.0, 1000.0))), time: Some(clock.get()), ..Default::default() }
    };
    // eigene, nicht eingebettete Funktion je Schritt, damit callgrind sie trennen kann
    // (`PERF_PHASE=Tippen valgrind --tool=callgrind --collect-atstart=no --toggle-collect=*perf_phase* …`)
    #[inline(never)]
    fn perf_phase(ctx: &egui::Context, raw: egui::RawInput, app: &mut Mindfrei) -> egui::FullOutput {
        ctx.run_ui(raw, |ui| app.canvas(ui))
    }
    let only = std::env::var("PERF_PHASE").ok();
    let frame = |app: &mut Mindfrei, label: &str| {
        let t = std::time::Instant::now();
        let mut out = if only.as_deref().is_none_or(|p| label.starts_with(p)) {
            perf_phase(&ctx, raw(), app)
        } else {
            ctx.run_ui(raw(), |ui| app.canvas(ui))
        };
        out.textures_delta.clear();
        let t1 = t.elapsed();
        ctx.tessellate(out.shapes, 1.0);
        eprintln!("{label}: Aufbau {t1:?}, Zerlegen {:?}", t.elapsed() - t1);
    };
    // nach einer Folge von Änderungen: kurz Ruhe, dann führt ein Bild die Linien genau
    let settle = |app: &mut Mindfrei| {
        clock.set(clock.get() + 0.3);
        frame(app, "Ruhe: Linien genau führen");
    };
    for _ in 0..3 {
        frame(&mut app, "Einlaufen");
    }
    settle(&mut app);
    for _ in 0..4 {
        app.pan += vec2(7.0, 3.0);
        frame(&mut app, "Verschieben (100 %)");
    }
    app.zoom = 0.3;
    for _ in 0..4 {
        app.pan += vec2(7.0, 3.0);
        frame(&mut app, "Verschieben (30 %)");
    }
    app.zoom = 1.0;
    // Linie biegen wie beim Ziehen eines Ziehpunkts: jede Bewegung ändert nur die Biegung
    let leaf = app.s.map.nodes[app.s.map.nodes[app.s.map.nodes[app.s.map.root].children[2]].children[4]].children[3];
    for k in 0..6 {
        app.s.map.nodes[leaf].bend = Some([(20.0 + 4.0 * k as f32, -30.0), (-20.0, 10.0 + 3.0 * k as f32)]);
        frame(&mut app, "Ast biegen");
    }
    settle(&mut app);
    let n = app.s.map.arrows.len();
    for k in 0..6 {
        app.s.map.arrows[n / 2].bend = Some([(60.0 + 5.0 * k as f32, -80.0), (-40.0, 30.0 + 4.0 * k as f32)]);
        frame(&mut app, "Beziehung biegen");
    }
    settle(&mut app);
    let id = app.s.map.nodes[app.s.map.root].children[3];
    app.start_edit(id, false, None);
    for c in "abcd".chars() {
        if let Some(e) = app.edit.as_mut() {
            e.text.push(c);
        }
        frame(&mut app, "Tippen");
    }
    settle(&mut app);
}
