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
    app.run("dialog.paragraph");
    if let Some(Details::Topic(_, _, f)) = &mut app.details {
        f.size = 20.0;
        f.width = Some(200.0);
        f.align = Some("center".into());
    }
    enter(&mut app);
    assert!(app.details.is_none(), "Eingabetaste = OK");
    for id in [b, c] {
        let f = TopicFormat::of(&app.s.map, id);
        assert_eq!((f.size, f.width, f.align.as_deref()), (20.0, Some(200.0), Some("center")), "{}", app.status);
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
    let new = TopicFormat {
        font: s("Lato"),
        size: 18.0,
        bold: true,
        italic: true,
        underline: Some(mindfrei_core::look::Underline::Wavy),
        letters: -0.5,
        strike: Some(mindfrei_core::look::Strike::Double),
        caps: Some(mindfrei_core::look::Caps::Small),
        color: s("#c42b1c"),
        align: s("center"),
        spacing: 1.5,
        width: Some(180.0),
        height: Some(50.0),
        padding: Some(12.0),
        ..old.clone()
    };
    app.apply_steps("Test", &[b], &new.steps(&old));
    assert_eq!(TopicFormat::of(&app.s.map, b), new, "{}", app.status);
    app.apply_steps("Test", &[b], &old.steps(&new));
    assert_eq!(TopicFormat::of(&app.s.map, b), old, "{}", app.status);
    assert!(old.steps(&old).is_empty());
}

/// Wie in Word: höchstens eins von „Kapitälchen“ und „Großbuchstaben“, der Text bleibt.
#[test]
fn caps_are_chosen_in_the_window() {
    use mindfrei_core::look::{caps, strike, Caps, Strike};
    let mut p = crate::app::surfaces::start(|p| p.app.run("dialog.font"));
    let id = p.app.s.sel;
    let text = p.app.s.map.nodes[id].text.clone();
    for name in ["Kapitälchen", "Großbuchstaben", "Durchgestrichen", "Doppelt durchgestrichen", "OK"] {
        p.press(name);
    }
    let n = &p.app.s.map.nodes[id];
    assert_eq!((caps(n), strike(n), &n.text), (Some(Caps::All), Some(Strike::Double), &text), "{}", p.app.status);
    p.app.run("dialog.font");
    p.frames(vec![], 3);
    p.press("Großbuchstaben");
    p.press("OK");
    assert_eq!(caps(&p.app.s.map.nodes[id]), None);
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
    app.run("dialog.font");
    app.set_details_color(Some("#123456"));
    let Some(Details::Topic(_, old, new)) = &app.details else { panic!("Fenster zu") };
    assert_eq!(new.color.as_deref(), Some("#123456"));
    assert_eq!(new.steps(old), vec![("node.font", json!({"color": "#123456"}))]);
    assert_eq!(app.s.map.nodes[app.s.sel].prop(crate::model::P_BORDER), None);
}

/// Fülleffekte und Wasserzeichen: OK übernimmt den Entwurf in einem Schritt, ohne Änderung keinen.
#[test]
fn fill_effects_and_watermark() {
    use mindfrei_core::watermark::Lie;
    let (mut app, ..) = sample();
    app.run("dialog.fillEffects");
    enter(&mut app);
    assert!(app.details.is_none() && app.s.undo.is_empty(), "nichts geändert");
    app.run("dialog.fillEffects");
    if let Some(Details::Fill(tab, _, f)) = &mut app.details {
        assert_eq!(*tab, FillTab::Gradient);
        f.texture = Some("waves".into());
        f.image = Some(crate::app::headless::sample_picture());
    }
    app.set_details_color(Some("#dbe7f5"));
    enter(&mut app);
    let st = &app.s.map.style;
    assert_eq!((st.texture.as_deref(), st.gradient.as_deref(), st.hand_drawn), (Some("waves"), Some("#dbe7f5"), false), "{}", app.status);
    assert!(app.s.map.nodes[app.s.map.root].prop(crate::model::P_BG_IMAGE).is_some());
    assert_eq!(app.s.undo.len(), 1);

    app.run("dialog.watermark");
    if let Some(Details::Watermark(_, w)) = &mut app.details {
        (w.on, w.text) = (true, "Geheim".into());
        (w.look.lie, w.look.size) = (Lie::Horizontal, Some(60.0));
    }
    enter(&mut app);
    let st = &app.s.map.style;
    assert_eq!((st.watermark.as_deref(), st.watermark_look.lie, st.watermark_look.size), (Some("Geheim"), Lie::Horizontal, Some(60.0)));
    app.run("dialog.watermark");
    if let Some(Details::Watermark(_, w)) = &mut app.details {
        w.on = false;
    }
    enter(&mut app);
    assert_eq!(app.s.map.style.watermark, None);
    assert_eq!(app.s.undo.len(), 3);
}

/// Jeder kleine Pfeil im Register Gantt öffnet seine Registerkarte; Abbrechen stellt den Stand davor her.
#[test]
fn gantt_arrows_open_their_page() {
    for (cmd, page) in [("dialog.gantt", GanttTab::Axis), ("dialog.ganttBars", GanttTab::Bars)] {
        let (mut app, ..) = sample();
        let before = app.gantt.critical;
        app.run(cmd);
        assert!(matches!(&app.details, Some(Details::Gantt(p, _)) if *p == page), "{cmd}");
        app.gantt.critical = !before;
        let ctx = app.ctx.clone().unwrap();
        for ev in [vec![], vec![], vec![egui::Event::Key { key: Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }], vec![]] {
            let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1360.0, 850.0))), events: ev, ..Default::default() };
            ctx.run_ui(raw, |ui| app.frame_ui(ui)).textures_delta.clear();
        }
        assert!(app.details.is_none() && app.gantt.critical == before, "{cmd}");
    }
}

/// Die Pfeile bei Rechtschreibung, Beziehung und Bild führen auf die passende Seite.
#[test]
fn arrows_lead_to_the_right_place() {
    let (mut app, b, c) = sample();
    app.run("spell.options");
    assert!(app.backstage == Some(backstage::Page::Options) && app.opt_cat == backstage::OptCat::Spelling);
    app.backstage = None;
    app.show_panel = false;
    app.exec("arrow.add", json!({"from": b, "to": c}));
    app.sel_arrow = Some(0);
    app.run("arrow.format");
    assert!(app.show_panel && app.pane_page == inspector::Page::Content && app.focus_relation);
    app.sel_arrow = None;
    app.s.sel = b;
    app.show_panel = false;
    app.run("image.format");
    assert!(!app.show_panel, "ohne Bild geht es nicht");
    app.s.map.nodes[b].image = Some(crate::app::headless::sample_picture().into());
    app.run("image.format");
    assert!(app.show_panel && app.pane_page == inspector::Page::Picture);
}

/// Verschiedene Punkte ausgewählt: Was sie unterscheidet, bleibt offen. Wer den Wert des ersten
/// wählt, gibt ihn allen; bisher galt das als „nicht geändert“.
#[test]
fn different_topics_stay_open_until_chosen() {
    let (mut app, b, c) = sample();
    app.s.map.nodes[c].font_scale = Some(2.0);
    app.s.map.nodes[c].align = Some("right".into());
    app.multi.insert(c);
    app.run("dialog.font");
    let Some(Details::Topic(_, _, f)) = &app.details else { panic!("Fenster zu") };
    assert_eq!(f.mixed, ["align", "italic", "size"]);
    enter(&mut app);
    assert!(app.details.is_none() && app.s.undo.is_empty(), "nichts gewählt, nichts geändert");
    app.run("dialog.font");
    if let Some(Details::Topic(_, _, f)) = &mut app.details {
        assert_eq!((f.size, f.italic), (14.0, false));
        f.settle("size");
        f.settle("italic");
    }
    enter(&mut app);
    let f = |id| TopicFormat::of(&app.s.map, id);
    assert_eq!((f(b).size, f(c).size, f(c).italic, f(c).align.as_deref()), (14.0, 14.0, false, Some("right")));
    assert_eq!(app.s.undo.len(), 1);
}
