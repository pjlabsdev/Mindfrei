mod scenes;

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
    // verworfen: wieder die alte Größe
    app.edit = None;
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

/// Zeit pro Bild der ganzen Oberfläche in jeder Ansicht, bei vielen Aufgaben, Bildern und
/// Beziehungen. Messung, kein Prüfstein:
/// `cargo test --release -p mindfrei-ui-egui view_frame_times -- --ignored --nocapture`
/// Mit callgrind: `PERF_VIEW=view.map valgrind --tool=callgrind --collect-atstart=no --toggle-collect=*quiet_phase* …`
#[test]
#[ignore]
fn view_frame_times() {
    // eigene Funktion für ruhige Bilder, damit callgrind sie trennen kann
    #[inline(never)]
    fn quiet_phase(ctx: &egui::Context, raw: egui::RawInput, app: &mut Mindfrei) -> egui::FullOutput {
        ctx.run_ui(raw, |ui| app.frame_ui(ui))
    }
    let mut m = Map::new("Mitte");
    let r = m.root;
    let picture = format!("data:image/png;base64,{}", "A".repeat(1_000_000));
    for i in 0..20 {
        let a = m.add_child(r, &format!("Hauptast {i}"));
        for j in 0..25 {
            let b = m.add_child(a, &format!("Unterpunkt {i}.{j} der Map"));
            for k in 0..10 {
                let c = m.add_child(b, &format!("Blatt {i}.{j}.{k} mit längerem Text, der umbricht"));
                if k < 4 {
                    m.nodes[c].set_attr("Start", Some(&format!("2026-{:02}-{:02}", 1 + j % 12, 1 + k)));
                    m.nodes[c].set_attr("Ende", Some(&format!("2026-{:02}-{:02}", 1 + j % 12, 10 + k)));
                }
            }
        }
        m.nodes[a].image = Some(picture.as_str().into());
    }
    m.style.numbering = true;
    let ids = m.preorder();
    // `PERF_ARROWS=300`: noch mehr weit gespannte Beziehungen
    let arrows = std::env::var("PERF_ARROWS").ok().and_then(|v| v.parse().ok()).unwrap_or(100);
    for i in 0..arrows {
        m.arrows.push(crate::model::Arrow { from: ids[(i * 7919 + 1) % ids.len()], to: ids[(i * 104729 + 3) % ids.len()], label: String::new(), color: None, bend: None, look: None });
    }
    let mut app = app(m);
    // wie in der App: Bilder warten nur kurz auf die genaue Linienführung
    app.routing_wait = std::time::Duration::from_millis(12);
    let ctx = app.ctx.clone().expect("ctx");
    let mut time = 0.0;
    let mut frame = |app: &mut Mindfrei, step: f64| {
        time += step;
        let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1600.0, 1000.0))), time: Some(time), ..Default::default() };
        let t = std::time::Instant::now();
        let mut out = if step < 0.02 { quiet_phase(&ctx, raw, app) } else { ctx.run_ui(raw, |ui| app.frame_ui(ui)) };
        out.textures_delta.clear();
        t.elapsed().as_secs_f64() * 1e3
    };
    let only = std::env::var("PERF_VIEW").ok();
    app.show_panel = true;
    for view in ["view.map", "view.outline", "view.gantt", "view.kanban", "view.brainstorm"] {
        if only.as_deref().is_some_and(|o| o != view) {
            continue;
        }
        app.run(view);
        let first = frame(&mut app, 0.03);
        let settle = (0..4).map(|_| frame(&mut app, 0.3)).fold(0.0, f64::max);
        let idle = (0..8).map(|_| frame(&mut app, 0.016)).fold(f64::MAX, f64::min);
        let id = app.s.map.nodes[r].children[3];
        // `PERF_EDITS=2000`: lange genug, um dem Lauf mit einem Debugger zuzusehen
        let edit = (0..std::env::var("PERF_EDITS").ok().and_then(|v| v.parse().ok()).unwrap_or(4)).map(|i| { app.exec("node.edit", json!({"id": id, "newText": format!("neu {i}")})); frame(&mut app, 0.02) }).fold(f64::MAX, f64::min);
        let after = (0..4).map(|_| frame(&mut app, 0.3)).fold(0.0, f64::max);
        println!("{view:<16} erstes Bild {first:8.1} ms, Nachführen {settle:8.1} ms, Ruhe {idle:7.1} ms, nach Änderung {edit:7.1} ms, danach {after:8.1} ms");
    }
}

/// Genaue Linien rechnen im Hintergrund: ändert sich die Map unterdessen, gilt am Ende trotzdem
/// die Führung der neuen Lage, genau wie ohne Hintergrund.
#[test]
fn background_routing_ends_with_the_current_map() {
    let mut m = Map::new("Mitte");
    let mut ids = Vec::new();
    for i in 0..8 {
        let a = m.add_child(m.root, &format!("Ast {i}"));
        ids.extend((0..8).map(|j| m.add_child(a, &format!("Punkt {i}.{j}"))));
    }
    for i in 0..20 {
        m.arrows.push(crate::model::Arrow { from: ids[i * 3], to: ids[63 - i * 2], label: String::new(), color: None, bend: None, look: None });
    }
    let mut a = app(m);
    let ctx = a.ctx.clone().unwrap_or_default();
    let mut time = 0.0;
    let mut frame = |a: &mut Mindfrei, step: f64| {
        time += step;
        let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1400.0, 900.0))), time: Some(time), ..Default::default() };
        let mut out = ctx.run_ui(raw, |ui| a.canvas(ui));
        out.textures_delta.clear();
        a.layout_cache.as_ref().unwrap().layout.clone()
    };
    let quick = frame(&mut a, 0.02);
    assert!(quick.provisional, "das erste Bild wartet nicht auf Umwege");
    // Auftrag läuft für den alten Stand, dann ändert sich der Text
    a.routing = Some(measure::start_routing(&ctx, route::Job::new(&quick, &a.s.map)));
    a.s.map.nodes[ids[10]].text = "ein deutlich längerer Text als vorher".into();
    frame(&mut a, 0.02);
    let mut last = frame(&mut a, 0.3);
    // auf das Ergebnis warten, nicht auf eine feste Zahl von Bildern: ohne Optimierung und auf
    // ausgelasteten Rechnern dauert die Führung viele Sekunden
    let patience = std::time::Instant::now();
    while last.provisional && patience.elapsed().as_secs() < 180 {
        std::thread::sleep(std::time::Duration::from_millis(20));
        last = frame(&mut a, 0.3);
    }
    assert!(!last.provisional && a.routing.is_none());
    let mut want = (*last).clone();
    route::forget();
    crate::layout::reroute(&mut want, &a.s.map);
    assert!(want.arrow_paths == last.arrow_paths && want.curves == last.curves, "gleiche Linien wie ohne Hintergrund");
}

/// Jeder Befehl an einer großen Map (5 520 Punkte): Dauer samt dem Bild danach, die langsamsten zuerst.
/// Messung, kein Prüfstein.
#[test]
#[ignore]
fn slowest_commands() {
    let mut m = Map::new("Große Map");
    for i in 0..20 {
        let a = m.add_child(m.root, &format!("Bereich {i}"));
        for j in 0..25 {
            let b = m.add_child(a, &format!("Thema {i}.{j}"));
            for k in 0..10 {
                m.add_child(b, &format!("Punkt {i}.{j}.{k} mit etwas Text"));
            }
        }
    }
    let one = m.nodes[m.nodes[m.root].children[3]].children[4];
    let skip = |id: &str| super::smoke::SKIP.contains(&id) || ["file.", "window.", "node.icon.", "node.clipart.", "shape."].iter().any(|p| id.starts_with(p));
    let mut all = Vec::new();
    for (_, id) in chrome::COMMANDS.iter().filter(|(_, id)| !skip(id)) {
        let mut app = super::headless::app(m.clone());
        app.s.sel = one;
        frame(&mut app);
        frame(&mut app);
        let t = std::time::Instant::now();
        app.run(id);
        let run = t.elapsed().as_secs_f32() * 1000.0;
        frame(&mut app);
        let first = t.elapsed().as_secs_f32() * 1000.0 - run;
        frame(&mut app);
        all.push((run, first, *id));
    }
    all.sort_by(|a, b| (b.0 + b.1).total_cmp(&(a.0 + a.1)));
    println!("Mitte: {:.0} ms", all[all.len() / 2].0 + all[all.len() / 2].1);
    for (run, first, id) in all.iter().take(60) {
        println!("{id:<34} Befehl {run:7.1} ms, Bild danach {first:7.1} ms");
    }
}

/// Vorschau beim Drucken und Exportieren einer großen Map: So lange steht die Oberfläche, bis das
/// Blatt an den Hintergrund geht. Messung, kein Prüfstein.
#[test]
#[ignore]
fn preview_times() {
    let mut m = Map::new("Große Map");
    for i in 0..20 {
        let a = m.add_child(m.root, &format!("Bereich {i}"));
        for j in 0..25 {
            let b = m.add_child(a, &format!("Thema {i}.{j}"));
            for k in 0..10 {
                let c = m.add_child(b, &format!("Punkt {i}.{j}.{k} mit etwas Text"));
                m.nodes[c].set_attr("Start", Some(&format!("2026-{:02}-{:02}", 1 + j % 12, 1 + k)));
                m.nodes[c].set_attr("Ende", Some(&format!("2026-{:02}-{:02}", 1 + j % 12, 10 + k)));
            }
        }
    }
    for view in ["view.map", "view.outline", "view.gantt", "view.kanban", "view.brainstorm"] {
        for page in ["file.printPage", "file.exportPage"] {
            let mut app = super::headless::app(m.clone());
            app.run(view);
            frame(&mut app);
            app.run(page);
            for paged in [true, false] {
                let t = std::time::Instant::now();
                let n = app.export_selection().and_then(|s| app.drawn(&s, paged)).map(|v| v.len());
                println!("{view:<16} {page:<16} {} {:7.1} ms, {n:?}", if paged { "Blätter" } else { "Bild   " }, t.elapsed().as_secs_f32() * 1000.0);
            }
        }
    }
}
