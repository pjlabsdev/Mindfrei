//! Zufällige Bedienung mit Maus und Tastatur: kein Absturz, und Rückgängig führt zum Anfang zurück.
//! `MONKEY_SEED=1 MONKEY_STEPS=2000 cargo test --release -p mindfrei-ui-egui monkey -- --ignored --nocapture`
//! Bleibt ein Lauf hängen oder läuft der Speicher voll: mit `MONKEY_TRACE=1` steht jeder Schritt vor
//! dem Ausführen da, samt belegtem Speicher (Linux).

use super::*;
use egui::{Event, Key, Modifiers, PointerButton};

struct Rng(u64);

impl Rng {
    fn next(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as usize % n.max(1)
    }

    fn of<T: Copy>(&mut self, v: &[T]) -> T {
        v[self.next(v.len())]
    }
}

const KEYS: &[Key] = &[
    Key::Enter, Key::Tab, Key::Escape, Key::Delete, Key::Backspace, Key::ArrowLeft, Key::ArrowRight, Key::ArrowUp, Key::ArrowDown, Key::Space, Key::Home, Key::End, Key::PageUp, Key::PageDown,
    Key::F1, Key::F2, Key::F3, Key::F4, Key::F5, Key::F7, Key::F9, Key::F10, Key::F11, Key::F12, Key::Plus, Key::Minus, Key::Num0, Key::Num1, Key::Num2, Key::Num5, Key::A, Key::B, Key::C, Key::D, Key::E, Key::F, Key::G, Key::H, Key::I, Key::K, Key::L, Key::M, Key::N,
    Key::P, Key::R, Key::T, Key::U, Key::V, Key::X, Key::Y, Key::Z,
];
const TEXTS: &[&str] = &["a", "Größe", "1", "-5", "99999999999", "😀", "x\ny", "=SUM(ABOVE)", "\\frac{a}{b}", "2026-02-31", "", "http://x.y"];
const PANES: &[&str] = &["view.comments", "view.changes", "view.filter", "view.rules", "view.sources", "view.slides", "view.selection", "view.panel", "review.duplicates", "review.backlinks", "review.others", "view.focus", "view.minimap"];
const VIEWS: &[&str] = &["view.map", "view.outline", "view.gantt", "view.kanban", "view.brainstorm"];

fn sample() -> Map {
    let mut m = Map::new("Mitte");
    for i in 0..6 {
        let a = m.add_child(m.root, &format!("Ast {i}"));
        for j in 0..3 {
            let b = m.add_child(a, &format!("Punkt {i}.{j}"));
            m.nodes[b].set_attr("Start", Some(&format!("2026-0{}-1{j}", i + 1)));
            m.nodes[b].set_attr("Ende", Some(&format!("2026-0{}-2{j}", i + 1)));
            m.add_child(b, "Blatt");
        }
    }
    let (a, b) = (m.nodes[m.root].children[0], m.nodes[m.root].children[3]);
    m.nodes[a].image = Some(headless::sample_picture().into());
    m.nodes[b].note = "Notiz\nzweite Zeile".into();
    m.arrows.push(crate::model::Arrow { from: a, to: b, label: "hängt ab".into(), color: None, bend: None, look: None });
    m
}

/// Drei Seiten, offen ist die erste: Dieselben Nummern meinen auf jeder andere Punkte.
fn paged() -> Session {
    let mut s = Session::new(sample());
    s.execute("page.add", json!({"title": "Kopie"})).unwrap();
    let mut second = sample();
    std::mem::swap(&mut second.pages, &mut s.map.pages);
    second.page_index = s.map.page_index;
    second.nodes[1].text = "Nur hier".into();
    s.map = second;
    s.execute("page.add", json!({"title": "Klein"})).unwrap();
    for t in ["eins", "zwei"] {
        s.execute("node.addChild", json!({"id": 0, "text": t})).unwrap();
    }
    s.execute("page.switch", json!({"index": 0})).unwrap();
    let to = s.map.page_mut(1).unwrap().ensure_uid(1);
    s.map.nodes[2].link = Some(format!("#{to}"));
    Session::new(s.map)
}

/// Der Inhalt, wie er gespeichert würde. Ohne eigenen Schritt gehen Aufklappen (auch durch die Suche) und
/// das Einschalten der Nachverfolgung. Speichern gibt jedem Punkt eine Kennung, die danach bleibt.
fn plain(m: &Map) -> String {
    let mut m = m.clone();
    if !m.pages.is_empty() {
        // welche Seite offen ist, gehört zu keinem Schritt
        let mut s = Session::new(m);
        s.execute("page.switch", json!({"index": 0})).unwrap();
        m = s.map;
        for p in &mut m.pages {
            for (i, n) in p.map.nodes.iter_mut().enumerate() {
                n.uid = format!("ID_{i}");
            }
        }
    }
    for (i, n) in m.nodes.iter_mut().enumerate() {
        // Beziehungen nennen ihr Ziel mit der Kennung
        n.uid = format!("ID_{i}");
    }
    let text = crate::mm::write(&m).replace(" FOLDED=\"true\"", "").replace(" MINDFREI_TRACK=\"true\"", "");
    let mut parts = text.split(" ID=\"ID_");
    let first = parts.next().unwrap_or_default().to_string();
    parts.fold(first, |all, p| all + p.split_once('"').map_or(p, |(_, rest)| rest))
}

/// Alles rückgängig ergibt den Anfang, alles wiederholt den jetzigen Stand.
fn back_and_forth(s: &Session, start: &str) -> Result<(), String> {
    let same = |m: &Map, want: &str, what: &str| {
        let is = plain(m);
        let (a, b) = is.lines().zip(want.lines()).find(|(a, b)| a != b).unwrap_or(("", ""));
        if is == want { Ok(()) } else { Err(format!("{what}:\n  ist  {a:.600}\n  soll {b:.600}")) }
    };
    let mut t = s.clone();
    t.recorder = None;
    t.track();
    let steps: Vec<String> = t.undo.labels().map(String::from).collect();
    let now = plain(&t.map);
    for l in &steps {
        t.execute("edit.undo", json!({})).map_err(|e| format!("Rückgängig „{l}“: {e}"))?;
    }
    same(&t.map, start, "Rückgängig")?;
    for l in &steps {
        t.execute("edit.redo", json!({})).map_err(|e| format!("Wiederholen „{l}“: {e}"))?;
    }
    same(&t.map, &now, "Wiederholen")
}

/// Eine Handlung: die Ereignisse der aufeinanderfolgenden Bilder.
fn action(r: &mut Rng, at: &mut Pos2, size: Vec2) -> Vec<Vec<Event>> {
    let mods = r.of(&[Modifiers::NONE, Modifiers::NONE, Modifiers::NONE, Modifiers::COMMAND, Modifiers::SHIFT, Modifiers::ALT, Modifiers { shift: true, ..Modifiers::COMMAND }, Modifiers { shift: true, ..Modifiers::ALT }, Modifiers { alt: true, ..Modifiers::COMMAND }]);
    // meist auf der Arbeitsfläche, sonst irgendwo (Menüband, Leisten, Fenster)
    let spot = |r: &mut Rng| if r.next(3) == 0 { pos2(r.next(size.x as usize) as f32, r.next(size.y as usize) as f32) } else { pos2(size.x * 0.2 + r.next((size.x * 0.6) as usize) as f32, 180.0 + r.next((size.y - 220.0) as usize) as f32) };
    let button = |pos: Pos2, button: PointerButton, pressed: bool| Event::PointerButton { pos, button, pressed, modifiers: mods };
    match r.next(12) {
        0..=4 => {
            *at = spot(r);
            let b = if r.next(6) == 0 { PointerButton::Secondary } else { PointerButton::Primary };
            let mut v = vec![vec![Event::PointerMoved(*at)], vec![button(*at, b, true)], vec![button(*at, b, false)]];
            if r.next(4) == 0 {
                v.extend([vec![button(*at, b, true)], vec![button(*at, b, false)]]);
            }
            v
        }
        5 | 6 => {
            let from = spot(r);
            *at = spot(r);
            let mut v = vec![vec![Event::PointerMoved(from)], vec![button(from, PointerButton::Primary, true)]];
            v.extend((1..=4).map(|i| vec![Event::PointerMoved(from + (*at - from) * (i as f32 / 4.0))]));
            // manchmal endet das Ziehen mit Esc statt mit Loslassen
            if r.next(6) == 0 {
                v.push(vec![Event::Key { key: Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }]);
            }
            v.push(vec![button(*at, PointerButton::Primary, false)]);
            v
        }
        7..=9 => {
            let key = r.of(KEYS);
            let k = |pressed| Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: mods };
            let mut first = vec![k(true)];
            if mods == Modifiers::COMMAND {
                match key {
                    Key::C => first.push(Event::Copy),
                    Key::X => first.push(Event::Cut),
                    Key::V => first.push(Event::Paste("A\n\tB\n\tC".into())),
                    _ => {}
                }
            }
            vec![first, vec![k(false)]]
        }
        // schnell getippt: mehrere Tasten in einem Bild
        10 if r.next(3) == 0 => {
            let k = |key| Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE };
            vec![vec![Event::Text(r.of(TEXTS).into()), k(r.of(KEYS)), Event::Text(r.of(TEXTS).into()), k(r.of(KEYS)), k(r.of(KEYS))], vec![], vec![], vec![]]
        }
        10 => vec![vec![Event::Text(r.of(TEXTS).into())]],
        11 if r.next(2) == 0 => vec![vec![Event::MouseWheel { unit: egui::MouseWheelUnit::Line, delta: vec2(0.0, r.next(7) as f32 - 3.0), modifiers: mods, phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Wheel }]],
        _ => vec![vec![Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: vec2(r.next(200) as f32 - 100.0, r.next(400) as f32 - 200.0), modifiers: mods, phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Wheel }]],
    }
}

fn run(seed: u64, steps: usize) {
    let ctx = egui::Context::default();
    in_turn::install(&ctx);
    notch::install(&ctx);
    scrolling::install(&ctx);
    // jeder Lauf mit anderen Einstellungen: Sprache, hell oder dunkel, Schriftart und Vergrößerung der Oberfläche
    let ui_language = Some(["de", "en", "fr", "es", "pt"][seed as usize % 5].to_string());
    let ui_mode = [UiMode::Light, UiMode::Dark][(seed / 2) as usize % 2];
    let mut app = Mindfrei::with_settings(&ctx, Settings { auto_update: false, ui_language, ui_mode, animations: !seed.is_multiple_of(3), minimap: seed.is_multiple_of(4), ..Settings::default() });
    // wie im Betrieb: fertige Zeichnungen der Arbeitsfläche weiter benutzen
    app.stills.on = true;
    ctx.set_zoom_factor([1.0, 1.5, 1.0, 0.8, 2.0, 1.0][(seed / 3) as usize % 6]);
    // jeder zweite Lauf mit eingeschaltetem Entwicklermodus
    app.beh.dev.on = seed.is_multiple_of(2);
    // in zwei von drei Läufen werden Änderungen nachverfolgt, wechselnd angezeigt
    let start = || {
        // jeder zweite Lauf mit mehreren Seiten
        let mut s = if seed % 4 < 2 { paged() } else { Session::new(sample()) };
        s.map.set_tracking(!seed.is_multiple_of(3));
        s
    };
    app.s = start();
    let (mut first, mut pushed) = (plain(&app.s.map), 0);
    // mit MONKEY_UNDO=1 nach jedem Schritt bis zum Anfang zurück: zeigt, welcher Schritt nicht aufgeht
    let every = if std::env::var_os("MONKEY_UNDO").is_some() { 1 } else { 40 };
    let mut r = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let (mut time, mut at) = (0.0, pos2(700.0, 500.0));
    let mut slowest = (0.0f64, 0);
    // mit MONKEY_SLOW=60 jedes Bild melden, das länger als 60 ms braucht
    let slow: f64 = std::env::var("MONKEY_SLOW").ok().and_then(|v| v.parse().ok()).unwrap_or(f64::INFINITY);
    let trace = std::env::var_os("MONKEY_TRACE").is_some();
    for step in 0..steps {
        // Fenstergröße wechselt, bis hinunter zu sehr klein
        let size = [vec2(1500.0, 950.0), vec2(1500.0, 950.0), vec2(1000.0, 700.0), vec2(520.0, 400.0)][(step / 100 + seed as usize) % 4];
        if step % 40 == 0 {
            // fast alles gelöscht: mit frischem Inhalt weiter, sonst gibt es nichts mehr zu treffen
            if app.s.map.preorder().len() < 6 {
                app.edit = None;
                app.s = start();
                (first, pushed) = (plain(&app.s.map), 0);
            }
            app.run(r.of(VIEWS));
            if r.next(2) == 0 && app.s.map.page_count() > 1 {
                app.run(r.of(&["page.next", "page.prev"]));
            }
            // die Bereiche daneben zeigen auf Punkte, die der nächste Schritt vielleicht wegnimmt
            for _ in 0..r.next(3) {
                app.run(r.of(PANES));
            }
            app.ribbon_tab = r.next(9);
            app.run(r.of(&["track.markup.all", "track.markup.all", "track.markup.simple", "track.markup.none", "track.markup.original"]));
        }
        if r.next(15) == 0 {
            let (_, id) = r.of(&chrome::COMMANDS);
            app.run(id);
        }
        for events in action(&mut r, &mut at, size) {
            time += 0.05;
            if trace {
                // Speicherseiten zu 4 KB
                let pages = std::fs::read_to_string("/proc/self/statm").ok().and_then(|t| t.split(' ').nth(1)?.parse::<u64>().ok()).unwrap_or(0);
                // Höchststand bisher: zeigt auch, was innerhalb eines Bilds kommt und geht
                let peak = std::fs::read_to_string("/proc/self/status").ok().and_then(|t| t.lines().find(|l| l.starts_with("VmHWM"))?.split_whitespace().nth(1)?.parse::<u64>().ok()).unwrap_or(0) / 1024;
                eprintln!("{seed}: Schritt {step}, {} MB (höchstens {peak}), Ansicht {}, Datei-Seite {}, Register {}, „{}“ {events:?}", pages / 256, app.view as u8, app.backstage.is_some(), app.ribbon_tab, app.status);
            }
            let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)), time: Some(time), events, ..Default::default() };
            let t = std::time::Instant::now();
            let mut out = ctx.run_ui(raw, |ui| app.watched_frame(ui));
            out.textures_delta.clear();
            let ms = t.elapsed().as_secs_f64() * 1e3;
            // eine andere Mindmap wurde geöffnet oder begonnen: Jetzt zählt deren Anfang
            let n = app.s.revision().0;
            if n < pushed || n == 0 && !ctx.input(|i| i.pointer.any_down()) {
                first = plain(&app.s.map);
            }
            pushed = n;
            if ms > slow {
                println!("{seed}: Schritt {step} {ms:.0} ms, Ansicht {}, Datei-Seite {}, Register {}, „{}“", app.view as u8, app.backstage.is_some(), app.ribbon_tab, app.status);
            }
            if ms > slowest.0 {
                slowest = (ms, step);
            }
        }
        if app.s.undo.len() >= mindfrei_core::engine::undo_limit() {
            app.s.reset_history();
            first = plain(&app.s.map);
        }
        if step % every == every - 1 {
            if let Err(e) = back_and_forth(&app.s, &first) {
                panic!("Schritt {step}: {e}\nSchritte: {:?}", app.s.undo.labels().take(8).collect::<Vec<_>>());
            }
        }
        let m = &app.s.map;
        let order = m.preorder();
        assert!(m.nodes.get(app.s.sel).is_some() && order.contains(&app.s.sel), "Schritt {step}: Auswahl zeigt ins Leere");
        assert!(m.arrows.iter().all(|a| order.contains(&a.from) && order.contains(&a.to)), "Schritt {step}: Beziehung ins Leere");
        if step % 40 == 39 && m.has_changes() {
            // offene Änderungen überstehen Speichern und Öffnen, und beide Entscheidungen gehen auf
            let marks = |m: &Map| m.changes().into_iter().map(|e| (e.change, e.below)).collect::<Vec<_>>();
            assert_eq!(marks(m), marks(&crate::mm::parse(&crate::mm::write(m)).unwrap()), "Schritt {step}: gespeicherte Änderungen");
            for v in [mindfrei_core::track::Verdict::Accept, mindfrei_core::track::Verdict::Reject] {
                assert!(!m.settled(v).any_changes(), "Schritt {step}: bleibt offen nach {v:?}");
            }
        }
    }
    println!("{seed}: {} Punkte, längstes Bild {:.0} ms in Schritt {}", app.s.map.preorder().len(), slowest.0, slowest.1);
}

#[test]
#[ignore]
fn monkey() {
    let n = |k: &str, d: u64| std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(d);
    let (first, count, steps) = (n("MONKEY_SEED", 1), n("MONKEY_COUNT", 1), n("MONKEY_STEPS", 1000) as usize);
    let mut bad = Vec::new();
    for seed in first..first + count {
        if std::panic::catch_unwind(|| run(seed, steps)).is_err() {
            bad.push(seed);
        }
    }
    assert!(bad.is_empty(), "Startwerte mit Fehler: {bad:?}");
}
