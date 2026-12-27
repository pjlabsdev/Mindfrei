//! Zeiten der ganzen Oberfläche bei jeder alltäglichen Bedienung. Messung, kein Prüfstein:
//! `cargo test --release -p mindfrei-ui-egui everyday_times -- --ignored --nocapture`
//! `PERF_SCENE=Tippen` misst nur diese Bedienung, `PERF_MAP=groß|klein` nur eine Map, mit callgrind dazu
//! `--collect-atstart=no --toggle-collect=*scene_frame*`. `PERF_TRACK=1`: Änderungen nachverfolgen,
//! `PERF_LOG=Ordner`: mit Protokoll des Entwicklermodus.

use super::*;

/// 5 520 Punkte mit Symbolen, Aufgaben und einigen Beziehungen.
fn large() -> Map {
    let mut m = Map::new("Mitte");
    let r = m.root;
    for i in 0..20 {
        let a = m.add_child(r, &format!("Hauptast {i} mit etwas Text"));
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
    }
    let ids = m.preorder();
    for i in 0..20 {
        m.arrows.push(crate::model::Arrow { from: ids[i * 270 + 5], to: ids[i * 270 + 130], label: String::new(), color: None, bend: None, look: None });
    }
    m
}

#[inline(never)]
fn scene_frame(app: &mut Mindfrei, raw: egui::RawInput) -> egui::FullOutput {
    let ctx = app.ctx.clone().expect("ctx");
    ctx.run_ui(raw, |ui| app.watched_frame(ui))
}

struct Bench {
    app: Mindfrei,
    time: f64,
    size: &'static str,
}

impl Bench {
    fn frame(&mut self, step: f64, events: Vec<egui::Event>, count: bool) -> (f64, f64, std::time::Duration) {
        self.time += step;
        let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1600.0, 1000.0))), time: Some(self.time), events, ..Default::default() };
        let ctx = self.app.ctx.clone().expect("ctx");
        let t = std::time::Instant::now();
        let mut out = if count { scene_frame(&mut self.app, raw) } else { ctx.run_ui(raw, |ui| self.app.watched_frame(ui)) };
        let built = t.elapsed().as_secs_f64() * 1e3;
        out.textures_delta.clear();
        let wait = out.viewport_output.values().map(|v| v.repaint_delay).min().unwrap_or_default();
        std::hint::black_box(ctx.tessellate(out.shapes, 1.0));
        (built, t.elapsed().as_secs_f64() * 1e3 - built, wait)
    }

    /// Ruhe, bis nichts mehr nachgeführt wird.
    fn settle(&mut self) {
        for _ in 0..200 {
            self.frame(0.3, vec![], false);
            if self.app.routing.is_none() && self.app.layout_cache.as_ref().is_none_or(|c| !c.layout.provisional) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        for _ in 0..4 {
            self.frame(0.3, vec![], false);
        }
    }

    fn scene(&mut self, name: &str, n: usize, mut act: impl FnMut(&mut Mindfrei, usize) -> Vec<egui::Event>) {
        if std::env::var("PERF_SCENE").is_ok_and(|s| s != name) {
            return;
        }
        self.settle();
        let mut times: Vec<(f64, f64, f64)> = (0..n)
            .map(|i| {
                let t = std::time::Instant::now();
                let events = act(&mut self.app, i);
                let acted = t.elapsed().as_secs_f64() * 1e3;
                let (a, b, _) = self.frame(1.0 / 60.0, events, true);
                (acted, a, b)
            })
            .collect();
        times.sort_by(|a, b| (a.0 + a.1 + a.2).total_cmp(&(b.0 + b.1 + b.2)));
        let (c, a, b) = times[times.len() / 2];
        let worst = times.last().map_or(0.0, |t| t.0 + t.1 + t.2);
        println!("{:<6} {name:<22} Mitte {:7.2} ms (Befehl {c:6.2}, Aufbau {a:6.2}, Zerlegen {b:5.2}), schlechtestes {worst:7.2} ms", self.size, a + b + c);
    }
}

#[test]
#[ignore]
fn everyday_times() {
    for (size, map) in [("klein", welcome::welcome_map()), ("groß", large())] {
        if std::env::var("PERF_MAP").is_ok_and(|s| s != size) {
            continue;
        }
        let t = std::time::Instant::now();
        let mut app = super::app(map);
        let start = t.elapsed().as_secs_f64() * 1e3;
        app.routing_wait = std::time::Duration::from_millis(12);
        app.show_panel = true;
        app.stills.on = true;
        app.s.map.set_tracking(std::env::var_os("PERF_TRACK").is_some());
        if let Some(d) = std::env::var_os("PERF_LOG") {
            (app.beh.dev.on, app.beh.dev.dir) = (true, Some(d.into()));
            crate::devlog::timed(true);
        }
        let mut b = Bench { app, time: 0.0, size };
        let (f, g, _) = b.frame(0.02, vec![], false);
        println!("{size:<6} Aufbau der App {start:.1} ms, erstes Bild {:.1} ms", f + g);
        b.settle();
        let wait = b.frame(0.3, vec![], false).2;
        println!("{size:<6} in Ruhe nächstes Bild nach {:.1} s", wait.as_secs_f64().min(1e6));

        let at = |x: f32, y: f32| egui::Event::PointerMoved(pos2(x, y));
        b.scene("Ruhe", 20, |_, _| vec![]);
        b.scene("Zeigen", 40, |_, i| vec![at(300.0 + 13.0 * i as f32, 400.0 + 5.0 * i as f32)]);
        b.scene("Verschieben", 40, |a, i| { a.pan += vec2(9.0, 4.0) * if i < 20 { 1.0 } else { -1.0 }; vec![] });
        b.scene("Zoomen", 40, |a, i| { a.zoom *= if i < 20 { 0.95 } else { 1.0 / 0.95 }; vec![] });
        let root = b.app.s.map.root;
        let id = b.app.s.map.nodes[root].children[1];
        b.scene("Auswählen", 20, |a, i| { a.s.sel = a.s.map.nodes[root].children[i % 3]; vec![] });
        b.app.s.sel = id;
        b.app.start_edit(id, false, None);
        b.scene("Tippen", 24, |_, _| vec![egui::Event::Text("a".into())]);
        b.app.cancel_edit();
        b.scene("Befehl", 12, |a, i| { a.exec("node.edit", json!({"id": id, "newText": format!("neu {i}")})); vec![] });
        b.scene("Neuer Punkt", 12, |a, _| { a.exec("node.addChild", json!({"id": id, "text": "Neu"})); vec![] });
        b.scene("Rückgängig", 12, |a, _| { a.run("edit.undo"); vec![] });
        b.scene("Klappen", 12, |a, _| { a.toggle_fold(id); vec![] });
        // einen Punkt mit der Maus ziehen
        b.settle();
        let leaf = b.app.s.map.nodes[id].children.first().copied().unwrap_or(id);
        b.app.s.sel = leaf;
        b.app.center_on = Some(leaf);
        b.settle();
        if let (Some(area), Some(r)) = (b.app.canvas_rect, b.app.last_layout.as_ref().and_then(|l| l.get(leaf)).map(|p| p.rect.center())) {
            let from = area.center() + b.app.pan + vec2(r.0, r.1) * b.app.zoom;
            let button = |pressed| egui::Event::PointerButton { pos: from, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
            b.scene("Punkt ziehen", 40, |_, i| {
                let to = from + vec2(6.0, 4.0) * i as f32;
                if i == 0 { vec![egui::Event::PointerMoved(from), button(true)] } else { vec![egui::Event::PointerMoved(to)] }
            });
            b.app.abort_drag();
            b.frame(0.02, vec![button(false)], false);
        }
        for (view, name) in [("view.outline", "Gliederung"), ("view.gantt", "Gantt"), ("view.kanban", "Kanban"), ("view.brainstorm", "Brainstorming")] {
            b.app.run(view);
            b.scene(name, 12, |_, i| vec![at(500.0 + 9.0 * i as f32, 500.0)]);
            b.scene(&format!("{name} Befehl"), 8, |a, i| { a.exec("node.edit", json!({"id": id, "newText": format!("so {i}")})); vec![] });
        }

        let best = |f: &mut dyn FnMut()| (0..5).map(|_| { let t = std::time::Instant::now(); f(); t.elapsed().as_secs_f64() * 1e3 }).fold(f64::MAX, f64::min);
        let bytes = b.app.s.file_bytes().expect("schreiben");
        println!("{size:<6} Datei schreiben {:.2} ms, lesen {:.2} ms, {} KB", best(&mut || drop(b.app.s.file_bytes())), best(&mut || drop(Session::from_bytes(&bytes, None))), bytes.len() / 1024);
        if let Ok(s) = std::fs::read_to_string("/proc/self/status") {
            for l in s.lines().filter(|l| l.starts_with("VmHWM") || l.starts_with("VmRSS")) {
                println!("{size:<6} {l}");
            }
        }
    }
}
