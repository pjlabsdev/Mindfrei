//! Einstellbares Verhalten: Einfügen von fremdem Text, Doppelklick ins Leere, zuletzt verwendet.

use super::behaviour::{EmptyDoubleClick, PasteCells, PasteText};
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

#[test]
fn cells_and_addresses_from_other_programs() {
    let mut a = app(Map::new("Mitte"));
    let root = a.s.map.root;
    let paste = |a: &mut Mindfrei, t: &str| {
        a.s.sel = root;
        a.paste_text(Some(t.into()));
        a.s.map.nodes[a.s.sel].clone()
    };
    let cells = "Name\tPreis\r\nApfel\t2\r\n";
    let n = paste(&mut a, cells);
    assert_eq!(n.table.map(|t| (t.len(), t[1][1].clone())), Some((2, "2".into())));
    a.beh.paste_cells = PasteCells::Outline;
    assert!(paste(&mut a, cells).table.is_none());
    a.beh.paste_cells = PasteCells::Ask;
    paste(&mut a, cells);
    assert_eq!(a.paste_ask.take().as_deref(), Some(cells));
    // mehr Zeilen, als eine Tabelle haben darf: als Gliederung statt gar nicht
    a.beh.paste_cells = PasteCells::Table;
    let kids = a.s.map.nodes[root].children.len();
    paste(&mut a, &"A\tB\n".repeat(mindfrei_core::table::MAX_ROWS + 1));
    assert_eq!(a.s.map.nodes[root].children.len(), kids + mindfrei_core::table::MAX_ROWS + 1);

    assert!(paste(&mut a, "https://example.com").link.is_some());
    a.beh.paste_links = false;
    assert!(paste(&mut a, "https://example.com").link.is_none());
}

#[test]
fn lists_from_other_programs_keep_their_levels() {
    let mut a = app(Map::new("Mitte"));
    let root = a.s.map.root;
    let html = "<ul><li>Eins<ul><li>Eins a</li></ul></li><li>Zwei</li></ul>";
    // jede Zeile hat einen Tabulator, wie zwei Spalten einer Tabelle
    let text = "•\tEins\no\tEins a\n•\tZwei";
    let kids = |a: &Mindfrei| a.s.map.nodes[root].children.iter().map(|&c| (a.s.map.nodes[c].text.clone(), a.s.map.nodes[c].children.len())).collect::<Vec<_>>();
    let want = [("Eins".to_string(), 1), ("Zwei".to_string(), 0)];
    for h in [Some(html), None] {
        clipboard_ui::set_html(h);
        a.s.sel = root;
        a.paste_text(Some(text.into()));
        assert_eq!(kids(&a), want, "{h:?}");
        assert!(a.clip.html.is_none());
        a.run("edit.undo");
        assert!(kids(&a).is_empty());
    }
    // nach der Rückfrage gelten die Ebenen auch
    clipboard_ui::set_html(Some(html));
    a.beh.paste_text = PasteText::Ask;
    a.paste_text(Some("Eins\nEins a\nZwei".into()));
    let t = a.paste_ask.take().unwrap();
    a.paste_foreign(t, "outline", true);
    assert_eq!(kids(&a), want);
    // Zellen aus Excel kommen mit einer Tabelle als HTML
    clipboard_ui::set_html(Some("<table><tr><td>1.</td><td>Eins</td></tr></table>"));
    a.s.sel = root;
    a.paste_text(Some("1.\tEins\n2.\tZwei\n".into()));
    assert!(a.s.map.nodes[a.s.sel].table.is_some());
    clipboard_ui::set_html(None);
}

/// Die Datei gilt für alle Tests des Programms: nur harmlos ändern und gleich zurücksetzen.
#[test]
fn own_design_and_format_for_new_maps() {
    let mut a = app(Map::new("Mitte"));
    a.run("node.child");
    a.commit_edit();
    let id = a.s.sel;
    assert!(!a.command_enabled("style.default") && !a.command_enabled("format.default") && !a.command_enabled("format.defaultReset"));
    a.exec("style.set", json!({"spacing": 1.03}));
    a.exec("node.font", json!({"id": id, "underline": true}));
    assert!(a.command_enabled("style.default") && a.command_enabled("format.default"));
    a.run("style.default");
    a.run("format.default");
    assert!(!a.command_enabled("style.default") && !a.command_enabled("format.default"));
    let saved = a.settings_json()["mapDefault"].clone();
    a.do_pending(Pending::Template(0));
    let (spacing, under) = (a.s.map.style.spacing, a.s.map.nodes.iter().skip(1).all(|n| n.underline));
    a.run("style.defaultReset");
    a.run("format.defaultReset");
    assert!((spacing - 1.03).abs() < 0.001 && under);
    assert!(saved["design"].is_string() && saved["topic"].is_object());
    assert!(!a.command_enabled("style.defaultReset") && !a.command_enabled("format.defaultReset"));
}
