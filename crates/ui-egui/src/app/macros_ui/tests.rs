use super::*;
use crate::app::headless::app;

fn setup() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let f = std::env::temp_dir().join(format!("mindfrei-makros-ui-{}", std::process::id())).join("Makros.json");
        let _ = std::fs::remove_file(&f);
        macros::set_file(f);
    });
}

/// Wie mit Tastatur und Maus: Unterpunkt anlegen, tippen, fett; dann auf zwei andere Themen.
#[test]
fn record_by_hand_and_play_on_a_selection() {
    setup();
    let mut m = Map::new("Mitte");
    let ids: Vec<_> = ["A", "B", "C"].iter().map(|t| m.add_child(m.root, t)).collect();
    let mut a = app(m);
    a.s.sel = ids[0];
    a.run("macro.record");
    a.run("node.child");
    a.edit.as_mut().unwrap().text = "Nächster Schritt".into();
    a.commit_edit();
    a.run("node.bold");
    // angelegt und mit Esc abgebrochen: gehört nicht ins Makro
    a.run("node.sibling");
    a.cancel_edit();
    let steps = a.s.recorder.as_ref().unwrap().steps();
    assert_eq!(steps.iter().map(|s| s.cmd.as_str()).collect::<Vec<_>>(), ["node.addChild", "node.edit", "node.font"], "{steps:?}");
    a.s.execute("macro.stop", json!({"name": "Von Hand (Test)"})).unwrap();

    a.s.sel = ids[1];
    a.multi.insert(ids[2]);
    a.run("macro.run:Von Hand (Test)");
    for &t in &ids[1..] {
        let kids = &a.s.map.nodes[t].children;
        assert_eq!(kids.len(), 1);
        assert_eq!(a.s.map.nodes[kids[0]].text, "Nächster Schritt");
        assert!(a.s.map.is_bold(kids[0], 2));
    }
    assert!(a.edit.is_none(), "ein Makro öffnet kein Eingabefeld");
    a.run("edit.undo");
    assert!(ids[1..].iter().all(|&t| a.s.map.nodes[t].children.is_empty()), "ein Schritt im Verlauf");
}

/// Eine andere Datei zu öffnen beendet die Aufnahme nicht.
#[test]
fn recording_survives_opening_a_file() {
    setup();
    let mut a = app(Map::new("Eins"));
    a.run("macro.record");
    a.exec("node.addMain", json!({"text": "x"}));
    let mut m = Map::new("Zwei");
    let b = m.add_child(m.root, "B");
    a.opened(Session::new(m), std::path::Path::new("zwei.mm"));
    a.exec("node.font", json!({"id": b, "bold": true}));
    assert_eq!(a.s.recorder.as_ref().map(|r| r.len()), Some(2));
}

/// Alle Fenster zeichnen und mit der Eingabetaste bestätigen, ohne Absturz.
#[test]
fn windows_open_and_close() {
    setup();
    for dlg in MacroUi::samples() {
        let mut a = app(Map::new("Mitte"));
        a.macros = dlg;
        a.s.recorder = Some(macros::Recorder::new(a.s.map.root));
        let ctx = egui::Context::default();
        for enter in [false, false, true, false] {
            let mut raw = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(1300.0, 900.0))), ..Default::default() };
            if enter {
                raw.events.push(egui::Event::Key { key: egui::Key::Enter, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() });
            }
            let mut out = ctx.run_ui(raw, |ui| a.frame_ui(ui));
            out.textures_delta.clear();
        }
    }
}

/// Seitenleiste und Ziehen ändern die Map ohne Umweg über das Menüband und kommen trotzdem ins Makro.
#[test]
fn record_the_side_panel_and_dragging() {
    setup();
    let mut m = Map::new("Mitte");
    let [a1, b1] = ["A", "B"].map(|t| {
        let branch = m.add_child(m.root, t);
        m.add_child(branch, "Punkt")
    });
    let mut a = app(m);
    a.s.sel = a1;
    a.mini_toolbar = false;
    let ctx = a.ctx.clone().unwrap();
    let mut time = 0.0;
    let mut frame = |a: &mut Mindfrei, modifiers: Modifiers, mut events: Vec<egui::Event>| {
        time += 0.1;
        events.insert(0, egui::Event::ModifiersChanged(modifiers));
        let screen_rect = Some(Rect::from_min_size(Pos2::ZERO, vec2(1600.0, 1000.0)));
        let mut out = ctx.run_ui(egui::RawInput { screen_rect, time: Some(time), events, ..Default::default() }, |ui| a.frame_ui(ui));
        out.textures_delta.clear();
        let texts = out.shapes.iter().filter_map(|s| match &s.shape {
            egui::Shape::Text(t) => Some((t.pos, t.galley.text().to_string())),
            _ => None,
        });
        texts.collect::<Vec<_>>()
    };
    let none = Modifiers::NONE;
    let button = |pos, pressed, modifiers| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers };
    a.run("macro.record");
    frame(&mut a, none, vec![]);
    let texts = frame(&mut a, none, vec![]);

    // drittes Farbfeld unter „Markierung“: gelb
    let label = texts.iter().find(|t| t.1 == "Markierung").map(|t| t.0).expect("Seitenleiste offen");
    let mut fields = ctx.viewport(|v| v.prev_pass.widgets.layers().flat_map(|(_, ws)| ws.iter().map(|w| w.rect)).collect::<Vec<_>>());
    fields.retain(|r| r.size() == vec2(20.0, 20.0) && r.left() >= label.x - 1.0 && r.top() > label.y);
    fields.sort_by_key(|r| (r.top() as i32, r.left() as i32));
    let at = fields[2].center();
    for e in [vec![egui::Event::PointerMoved(at)], vec![button(at, true, none)], vec![button(at, false, none)]] {
        frame(&mut a, none, e);
    }
    // Zeichen für Zeichen tippen
    a.focus_note = true;
    frame(&mut a, none, vec![]);
    for c in "Größe".chars() {
        frame(&mut a, none, vec![egui::Event::Text(c.into())]);
    }
    a.focus_tags = true;
    frame(&mut a, none, vec![]);
    for c in "eilig".chars() {
        frame(&mut a, none, vec![egui::Event::Text(c.into())]);
    }
    // mit Umschalt frei verschieben
    let (x, y) = a.last_layout.as_ref().unwrap().get(a1).unwrap().rect.center();
    let from = a.canvas_rect.unwrap().center() + a.pan + vec2(x, y) * a.zoom;
    let shift = Modifiers::SHIFT;
    for e in [vec![egui::Event::PointerMoved(from)], vec![button(from, true, shift)], vec![egui::Event::PointerMoved(from + vec2(20.0, 60.0))], vec![egui::Event::PointerMoved(from + vec2(30.0, 90.0))], vec![button(from + vec2(30.0, 90.0), false, shift)]] {
        frame(&mut a, shift, e);
    }

    let r = a.s.recorder.as_ref().unwrap();
    assert_eq!(r.steps().iter().map(|s| s.cmd.as_str()).collect::<Vec<_>>(), ["format.marker", "node.set", "node.tags", "node.move"], "{:?}", r.steps());
    assert_eq!(r.skipped(), 0);
    a.s.execute("macro.stop", json!({"name": "Seitenleiste (Test)"})).unwrap();
    a.s.execute("macro.run", json!({"name": "Seitenleiste (Test)", "id": b1})).unwrap();
    let (old, new) = (&a.s.map.nodes[a1], &a.s.map.nodes[b1]);
    assert_eq!((old.background.as_deref(), old.note.as_str(), old.tags()), (Some("#fbefb3"), "Größe", vec!["eilig".to_string()]));
    assert_eq!((&new.background, &new.note, new.tags()), (&old.background, &old.note, old.tags()));
    assert!(old.offset.is_some_and(|o| o.1 > 40.0), "{:?}", old.offset);
    assert_eq!(new.offset, old.offset);
}

/// Umkehren tauscht Anfang und Ende; eine gebogene Linie bleibt, wo sie war.
#[test]
fn reversing_a_relationship_keeps_its_shape() {
    let mut m = Map::new("Mitte");
    let (x, y) = (m.add_child(m.root, "X"), m.add_child(m.root, "Y"));
    m.arrows.push(crate::model::Arrow { from: x, to: y, label: String::new(), color: None, bend: Some([(10.0, 20.0), (-30.0, 40.0)]), look: None });
    let mut a = app(m);
    a.sel_arrow = Some(0);
    a.reverse_arrow(0);
    let now = &a.s.map.arrows[0];
    assert_eq!((now.from, now.to, now.bend), (y, x, Some([(-30.0, 40.0), (10.0, 20.0)])));
    assert_eq!(a.sel_arrow, Some(0), "bleibt ausgewählt");
    a.run("edit.undo");
    assert_eq!(a.s.map.arrows[0].from, x);
}
