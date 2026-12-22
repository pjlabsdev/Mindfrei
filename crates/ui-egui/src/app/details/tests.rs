use super::*;
use crate::app::headless::app;

fn sample() -> (Mindfrei, NodeId, NodeId) {
    let mut m = Map::new("Mitte");
    let a = m.add_child(m.root, "A");
    let (b, c) = (m.add_child(a, "B"), m.add_child(a, "C"));
    m.nodes[c].italic = true;
    let mut app = app(m);
    app.s.sel = b;
    (app, b, c)
}

fn enter(app: &mut Mindfrei) {
    let ctx = app.ctx.clone().unwrap();
    for ev in [vec![], vec![], vec![egui::Event::Key { key: Key::Enter, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }], vec![]] {
        let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1360.0, 850.0))), events: ev, ..Default::default() };
        let mut out = ctx.run_ui(raw, |ui| app.frame_ui(ui));
        out.textures_delta.clear();
    }
}

#[test]
fn ok_changes_only_what_was_edited_in_one_step() {
    let (mut app, b, c) = sample();
    app.multi.insert(c);
    app.run("dialog.topic");
    if let Some(Details::Topic(_, _, f)) = &mut app.details {
        f.size = 20.0;
        f.width = Some(200.0);
        f.shape = Some("ellipse".into());
        f.border.width = Some(2.5);
        f.line.arrow = true;
    }
    enter(&mut app);
    assert!(app.details.is_none(), "Eingabetaste = OK");
    for id in [b, c] {
        let f = TopicFormat::of(&app.s.map, id);
        assert_eq!((f.size, f.width, f.shape.as_deref(), f.border.width, f.line.arrow), (20.0, Some(200.0), Some("ellipse"), Some(2.5), true), "{}", app.status);
    }
    assert!(app.s.map.nodes[c].italic && !app.s.map.nodes[b].italic, "Kursiv bleibt je Punkt");
    assert_eq!(app.s.undo.len(), 1);
    app.undo();
    assert_eq!(TopicFormat::of(&app.s.map, b).width, None);
}

/// Jede Eigenschaft lässt sich setzen und wieder auf den alten Stand bringen.
#[test]
fn every_property_round_trips() {
    let (mut app, b, _) = sample();
    let old = TopicFormat::of(&app.s.map, b);
    let s = |v: &str| Some(v.to_string());
    let line = |color| topic::Line { color, width: Some(3.0), dash: s("dashed"), arrow: false };
    let new = TopicFormat {
        font: s("Lato"),
        size: 18.0,
        bold: true,
        italic: true,
        underline: true,
        strike: true,
        color: s("#c42b1c"),
        align: s("center"),
        spacing: 1.5,
        width: Some(180.0),
        height: Some(50.0),
        padding: Some(12.0),
        shape: s("cloud"),
        fill: s("#d6f0dc"),
        gradient: s("radial"),
        gradient_to: s("#ffffff"),
        pattern: s("dots"),
        shadow: true,
        border: line(s("#2f6db5")),
        line: topic::Line { arrow: true, ..line(None) },
        ..old.clone()
    };
    app.apply_steps("Test", &[b], &new.steps(&old));
    assert_eq!(TopicFormat::of(&app.s.map, b), new, "{}", app.status);
    app.apply_steps("Test", &[b], &old.steps(&new));
    assert_eq!(TopicFormat::of(&app.s.map, b), old, "{}", app.status);
    assert!(old.steps(&old).is_empty());
}

#[test]
fn map_look_and_zoom() {
    let (mut app, ..) = sample();
    app.run("dialog.mapLook");
    if let Some(Details::Map(_, m)) = &mut app.details {
        m.spacing = 180.0;
        m.numbering = true;
    }
    enter(&mut app);
    assert!((app.s.map.style.spacing - 1.8).abs() < 0.001 && app.s.map.style.numbering);
    app.run("dialog.zoom");
    if let Some(Details::Zoom(_, p)) = &mut app.details {
        *p = 175.0;
    }
    enter(&mut app);
    assert!((app.zoom - 1.75).abs() < 0.001);
}

#[test]
fn a_failing_step_leaves_the_map_alone() {
    let (mut app, b, _) = sample();
    app.apply_steps("Test", &[b], &[("node.font", json!({"italic": true})), ("node.shape", json!({"shape": "gibtsnicht"}))]);
    assert!(!app.s.map.nodes[b].italic && app.s.undo.is_empty() && !app.s.dirty);
}

/// x² und x₂ schalten um, das Fenster „Schriftart“ zeigt und setzt denselben Zustand.
#[test]
fn script_toggles_like_in_word() {
    let (mut app, b, _) = sample();
    app.s.map.nodes[b].text = "m2".into();
    app.run("format.script.super");
    assert_eq!(app.s.map.nodes[b].text, "m²");
    app.run("format.script.sub");
    assert_eq!(app.s.map.nodes[b].text, "m₂");
    app.run("format.script.sub");
    assert_eq!(app.s.map.nodes[b].text, "m2");
    app.run("dialog.font");
    if let Some(Details::Topic(_, _, f)) = &mut app.details {
        assert_eq!(f.script, "normal");
        f.script = "super";
    }
    enter(&mut app);
    assert_eq!(app.s.map.nodes[b].text, "m²");
}

/// Eine Farbe aus dem Fenster „Farben“ landet im Entwurf, nicht gleich in der Map.
#[test]
fn picked_color_goes_into_the_draft() {
    let ctx = egui::Context::default();
    let mut app = Mindfrei::with_settings(&ctx, Settings::default());
    app.run("dialog.topic");
    app.set_details_color(Slot::Border, Some("#123456"));
    let Some(Details::Topic(_, old, new)) = &app.details else { panic!("Fenster zu") };
    assert_eq!(new.border.color.as_deref(), Some("#123456"));
    assert_eq!(new.steps(old), vec![("node.border", json!({"color": "#123456"}))]);
    assert_eq!(app.s.map.nodes[app.s.sel].prop(crate::model::P_BORDER), None);
}
