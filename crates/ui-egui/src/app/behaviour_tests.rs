//! Einstellbares Verhalten: Einfügen von fremdem Text, Doppelklick ins Leere, zuletzt verwendet.

use super::behaviour::{EmptyDoubleClick, PasteText};
use super::headless::app;
use super::*;

#[test]
fn foreign_text_follows_the_paste_option() {
    let mut a = app(Map::new("Mitte"));
    let root = a.s.map.root;
    a.s.sel = root;
    a.paste_text(Some("A\nB".into()));
    assert_eq!(a.s.map.nodes[root].children.len(), 2, "Standard: als Gliederung");

    a.beh.paste_text = PasteText::One;
    a.s.sel = root;
    a.paste_text(Some("C\nD".into()));
    assert_eq!(a.s.map.nodes[root].children.len(), 3, "als ein Punkt");

    a.beh.paste_text = PasteText::Ask;
    a.s.sel = root;
    a.paste_text(Some("E\nF".into()));
    assert_eq!(a.s.map.nodes[root].children.len(), 3, "erst nach der Rückfrage");
    assert_eq!(a.paste_ask.as_deref(), Some("E\nF"));
    // eine Zeile: nichts zu fragen
    a.paste_ask = None;
    a.paste_text(Some("G".into()));
    assert!(a.paste_ask.is_none());
}

#[test]
fn empty_double_click_can_be_switched_off() {
    let mut a = app(Map::new("Mitte"));
    let before = a.s.map.count();
    a.beh.empty_dblclick = EmptyDoubleClick::Nothing;
    a.empty_double_click((300.0, 200.0));
    assert_eq!(a.s.map.count(), before);
    a.beh.empty_dblclick = EmptyDoubleClick::Fit;
    a.fit_next = false;
    a.empty_double_click((300.0, 200.0));
    assert!(a.fit_next);
    assert_eq!(a.s.map.count(), before);
    a.beh.empty_dblclick = EmptyDoubleClick::Topic;
    a.empty_double_click((300.0, 200.0));
    assert_eq!(a.s.map.count(), before + 1);
}

#[test]
fn recent_list_and_old_settings() {
    // alte Einstellungen ohne Verhalten: alles wie bisher
    let s: Settings = serde_json::from_str(r#"{"theme": 0}"#).unwrap();
    assert!(s.behaviour == behaviour::Behaviour::default());
    assert_eq!(s.behaviour.recent_max, 8);
    let mut a = app(Map::new("Mitte"));
    a.beh.recent_max = 3;
    for i in 0..6 {
        a.remember(std::path::Path::new(&format!("/tmp/karte-{i}.mm")));
    }
    assert_eq!(a.recent.len(), 3);
    assert!(a.recent[0].ends_with("karte-5.mm"));
}

/// Von selbst eingepasst wird höchstens auf 100 %, damit 22 pt so groß erscheinen wie in Word;
/// nur der Befehl „Einpassen“ vergrößert kleine Maps.
#[test]
fn automatic_fit_never_enlarges() {
    let mut a = app(Map::new("Mitte"));
    let ctx = a.ctx.clone().unwrap();
    let frame = |a: &mut Mindfrei, w: f32| {
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(w, 800.0))), ..Default::default() };
        ctx.run_ui(input, |ui| a.canvas(ui)).textures_delta.clear();
    };
    a.after_document_change();
    frame(&mut a, 1200.0);
    assert_eq!(a.zoom, 1.0, "kleine Map beim Öffnen: 100 %");
    let root = a.last_layout.as_ref().unwrap().get(a.s.map.root).unwrap().rect;
    a.run("view.fit");
    frame(&mut a, 1200.0);
    assert!(a.zoom > 1.0, "ausdrücklich eingepasst: größer");
    a.fit_next = true;
    frame(&mut a, 1200.0);
    assert_eq!(a.zoom, 1.0, "die Erlaubnis gilt nur einmal");
    // zu breit für das Fenster: weiter verkleinern
    a.fit_next = true;
    frame(&mut a, 80.0 + root.w * 0.6);
    assert!(a.zoom < 1.0);
}

/// „Einpassen“ zeigt auch sehr große Maps ganz, samt Beziehungsbögen und auf einem Blatt; danach
/// lässt sich stufenlos weiterzoomen. Beim Öffnen bleibt eine große Map lesbar.
#[test]
fn fit_shows_the_whole_map() {
    let mut map = Map::new("Mitte");
    for i in 0..12 {
        let a = map.add_child(map.root, &format!("Ast {i}"));
        for j in 0..60 {
            map.add_child(a, &format!("Punkt {i}.{j}"));
        }
    }
    let (first, last) = (1, map.nodes.len() - 1);
    let mut a = app(map);
    a.exec("arrow.add", json!({"from": first, "to": last, "label": "Beziehung"})).unwrap();
    let ctx = a.ctx.clone().unwrap();
    let frame = |a: &mut Mindfrei, w: f32, h: f32| {
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(w, h))), ..Default::default() };
        ctx.run_ui(input, |ui| a.canvas(ui)).textures_delta.clear();
    };
    a.after_document_change();
    frame(&mut a, 1200.0, 800.0);
    assert_eq!(a.zoom, 0.75, "beim Öffnen lesbar");
    for paper in [false, true] {
        if paper {
            a.exec("style.paper", json!({"size": "a4", "canvas": true})).unwrap();
        }
        for (w, h) in [(1200.0, 800.0), (500.0, 300.0)] {
            a.zoom = 1.0;
            a.run("view.fit");
            frame(&mut a, w, h);
            let area = a.canvas_rect.unwrap();
            let painter = egui::Painter::new(ctx.clone(), egui::LayerId::background(), Rect::EVERYTHING);
            let (lines, layout) = a.cached_layout(&painter, a.s.map.root);
            let e = a.drawn_extent(&painter, &lines, &layout);
            let at = |p: Pos2| area.center() + a.pan + p.to_vec2() * a.zoom;
            let shown = Rect::from_min_max(at(e.min), at(e.max));
            assert!(area.contains_rect(shown), "Blatt {paper}, Fenster {w}×{h}: {shown:?} ragt aus {area:?}");
            assert!(a.zoom < 0.35 && a.zoom_range().contains(&a.zoom), "{}", a.zoom);
        }
    }
    let far = a.zoom;
    assert!(far < 0.15, "{far}");
    a.run("view.zoomIn");
    assert!((a.zoom / far - 1.2).abs() < 0.001, "eine Stufe, kein Sprung: {}", a.zoom);
}
