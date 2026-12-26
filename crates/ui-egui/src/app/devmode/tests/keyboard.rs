//! Tasten im Protokoll: Kürzel einzeln, Tippen und gehaltene Tasten als je eine Handlung.

use super::super::keyboard::{read, Keys};
use super::super::*;
use super::{actions, has, first, problems, since, Bench};

impl Bench {
    /// Eine Taste drücken und loslassen; `text` ist, was sie schreibt.
    fn strike(&mut self, key: Key, text: &str) {
        let event = |pressed| egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE };
        let typed = (!text.is_empty()).then(|| egui::Event::Text(text.into()));
        self.frame([event(true)].into_iter().chain(typed).collect());
        self.frame(vec![event(false)]);
    }
}

/// Die Zeilen, mit denen eine Handlung an der Tastatur beginnt.
fn keys(l: &[(Kind, String)]) -> Vec<&str> {
    l.iter().filter(|e| e.0 == Kind::Key).map(|e| e.1.as_str()).collect()
}

#[test]
fn a_shortcut_is_logged_with_its_command() {
    let mut b = Bench::on();
    let from = devlog::last_seq();
    b.key(Key::B, Modifiers::COMMAND);
    let l = since(from);
    assert!(first(&l).0 == Kind::Key && first(&l).1.ends_with('B') && has(&l, Kind::Command, "node.font"), "{l:?}");
}

/// Tippen ist eine Handlung bis zur Pause und nennt, wohin geschrieben wurde, nie den Text.
#[test]
fn typing_says_where_but_never_what() {
    let mut b = Bench::on();
    let from = devlog::last_seq();
    for (k, t) in [(Key::Z, "Z"), (Key::A, "a"), (Key::H, "h"), (Key::N, "n")] {
        b.strike(k, t);
    }
    b.idle(16);
    let l = since(from);
    // auch der erste Buchstabe, der das Feld am Punkt erst öffnet, gehört dazu
    assert_eq!(keys(&l), ["Text eingegeben in Punkt 1 · Mindmap"]);
    assert!(has(&l, Kind::Effect, "Text wird bearbeitet: nein → ja") && !problems(from), "{l:?}");
    assert!(!l.iter().any(|e| e.1.contains("ahn") || e.1.contains("„Z“")), "{l:?}");
    // nach der Pause beginnt eine neue Handlung
    let from = devlog::last_seq();
    b.strike(Key::E, "e");
    b.key(Key::Enter, Modifiers::NONE);
    let l = since(from);
    assert_eq!(keys(&l), ["Text eingegeben in Punkt 1 · Mindmap", "Enter"]);
    assert!(has(&l, Kind::Effect, "Text wird bearbeitet: ja → nein") && b.app.s.map.nodes[1].text == "Zahne", "{l:?}");
}

#[test]
fn typing_into_a_field_names_the_field() {
    let mut b = Bench::on();
    // sonst steht dort, wer am Rechner angemeldet ist
    b.app.author.clear();
    b.app.backstage = Some(backstage::Page::Options);
    b.app.opt_cat = backstage::OptCat::General;
    b.idle(4);
    let label = b.texts.iter().find(|t| t.1 == "Name für Kommentare:").unwrap().0;
    b.click(pos2(label.left() + 330.0, label.center().y));
    let from = devlog::last_seq();
    for t in ["M", "i", "a"] {
        b.strike(Key::M, t);
    }
    b.idle(16);
    let l = since(from);
    assert_eq!(keys(&l), ["Text eingegeben in „Name für Kommentare“ · Datei › Einstellungen › Allgemein"]);
    assert!(has(&l, Kind::Effect, "Autor: – → ‹3 Zeichen›") && actions(from).len() == 1, "{l:?}");
    // ohne Beschriftung heißt ein Feld nach seinem Hinweis
    b.app.backstage = None;
    b.idle(4);
    let from = devlog::last_seq();
    b.key(Key::F, Modifiers::COMMAND);
    let l = since(from);
    assert!(has(&l, Kind::Effect, "Eingabefeld aktiv: nein → „Suchen“"), "{l:?}");
    let from = devlog::last_seq();
    b.strike(Key::M, "M");
    b.strike(Key::I, "i");
    b.idle(16);
    let l = since(from);
    assert_eq!(keys(&l), ["Text eingegeben in „Suchen“ · Register Start"]);
    assert!(has(&l, Kind::Effect, "Suche: – → ‹2 Zeichen›"), "{l:?}");
}

/// Pfeiltasten wählen Punkte aus; gehalten sind sie eine einzige Handlung.
#[test]
fn arrow_keys_and_held_keys_are_logged() {
    let mut b = Bench::on();
    let from = devlog::last_seq();
    b.strike(Key::ArrowLeft, "");
    b.idle(6);
    let l = since(from);
    assert!(keys(&l) == ["←"] && has(&l, Kind::Effect, "Auswahl: Punkt 1 → Punkt 0"), "{l:?}");
    let from = devlog::last_seq();
    for _ in 0..12 {
        b.frame(vec![egui::Event::Key { key: Key::ArrowRight, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }]);
    }
    b.idle(16);
    let l = since(from);
    assert!(keys(&l) == ["→", "→ gehalten"] && has(&l, Kind::Effect, "Auswahl: Punkt 0 → Punkt 1"), "{l:?}");
}

/// Tippen, gehaltene Tasten und Scrollen sind mit einer Pause zu Ende. Das Bild, das sie bemerkt, kommt
/// auch, wenn danach nichts mehr geschieht.
#[test]
fn the_pause_that_ends_an_action_is_noticed() {
    let mut b = Bench::on();
    b.idle(20);
    assert!(b.sleep > 5.0, "sonst sagt der Test nichts: {}", b.sleep);
    let down = egui::Event::Key { key: Key::ArrowRight, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE };
    let wheel = egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: vec2(0.0, 90.0), phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Wheel, modifiers: Modifiers::NONE };
    let at = b.app.dev.center.unwrap().center();
    for events in [vec![down], vec![egui::Event::PointerMoved(at), wheel]] {
        for _ in 0..3 {
            b.frame(events.clone());
        }
        // losgelassen: ein Bild ohne eigene Bitte
        b.idle(2);
        assert!(b.sleep < 1.0, "{}", b.sleep);
        b.idle(20);
        assert!(b.sleep > 5.0 && b.app.dev.act.is_none() && b.app.dev.wheel.is_none(), "{}", b.sleep);
    }
}

/// Eine Taste ohne Wirkung ist keine Auffälligkeit, steht aber da.
#[test]
fn a_key_without_effect_says_so() {
    let mut b = Bench::on();
    let from = devlog::last_seq();
    b.strike(Key::F8, "");
    b.idle(6);
    let l = since(from);
    assert!(first(&l).1 == "F8" && has(&l, Kind::Blocked, "Die Taste hat nichts Messbares ausgelöst") && !problems(from), "{l:?}");
    // dass das offene Protokoll neue Zeilen zeigt, ist keine Wirkung
    b.app.run("dev.log");
    b.idle(6);
    let from = devlog::last_seq();
    b.strike(Key::F8, "");
    b.idle(6);
    let l = since(from);
    assert!(b.app.dev.win.open && has(&l, Kind::Blocked, "Die Taste hat nichts Messbares ausgelöst"), "{l:?}");
}

/// Was jemand ins Suchfeld des Protokolls schreibt, steht nicht selbst darin.
#[test]
fn typing_in_the_log_window_stays_out() {
    let mut b = Bench::on();
    b.app.run("dev.log");
    b.idle(4);
    b.click_on("Im Protokoll suchen");
    let from = devlog::last_seq();
    b.strike(Key::K, "k");
    b.idle(16);
    assert!(b.app.dev.win.open && since(from).is_empty());
}

/// Was in einem Bild mit diesen Ereignissen auf der Tastatur geschah.
fn reads(events: Vec<egui::Event>, field: bool) -> Option<Keys> {
    let ctx = egui::Context::default();
    let mut out = None;
    let mut full = ctx.run_ui(egui::RawInput { events, ..Default::default() }, |ui| out = ui.input(|i| read(i, field)));
    full.textures_delta.clear();
    out
}

fn down(key: Key, modifiers: Modifiers) -> egui::Event {
    egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers }
}

#[test]
fn typed_text_is_never_a_key() {
    let typed = |k, t: &str| vec![down(k, Modifiers::NONE), egui::Event::Text(t.into())];
    let one = |s: &str| Some(Keys::Pressed(s.into()));
    for field in [true, false] {
        assert_eq!(reads(typed(Key::X, "x"), field), Some(Keys::Text));
    }
    // im Feld schreibt die Leertaste, auf der Mindmap klappt sie zu
    assert_eq!(reads(typed(Key::Space, " "), true), Some(Keys::Text));
    assert_eq!(reads(typed(Key::Space, " "), false), one("Leertaste"));
    assert_eq!(reads(vec![down(Key::Backspace, Modifiers::NONE)], true), Some(Keys::Text));
    assert_eq!(reads(vec![down(Key::Backspace, Modifiers::NONE)], false), one("Rücktaste"));
    assert_eq!(reads(vec![down(Key::ArrowLeft, Modifiers::NONE)], true), None);
    // zusammengesetzte Zeichen und Schriften wie Japanisch
    assert_eq!(reads(vec![egui::Event::Ime(egui::ImeEvent::Commit("é".into()))], true), Some(Keys::Text));
    assert_eq!(reads(vec![], true), None);
    // in einem langsamen Bild kommt eine Taste mehrmals an
    let twice = [true, false, true].map(|pressed| egui::Event::Key { key: Key::ArrowUp, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE });
    assert_eq!(reads(twice.to_vec(), false), one("↑ ×2"));
    let held = vec![down(Key::ArrowUp, Modifiers::NONE); 3];
    assert_eq!(reads(held, false), Some(Keys::Held("↑ gehalten".into())));
}

/// Alt Gr meldet sich unter Windows und Linux als Strg+Alt und ist trotzdem kein Kürzel.
#[test]
#[cfg(not(target_os = "macos"))]
fn alt_gr_writes() {
    let gr = Modifiers { ctrl: true, alt: true, command: true, ..Default::default() };
    assert_eq!(reads(vec![down(Key::Q, gr), egui::Event::Text("@".into())], true), Some(Keys::Text));
    assert_eq!(reads(vec![down(Key::Q, gr)], true), Some(Keys::Pressed("Strg+Alt+Q".into())));
    assert_eq!(reads(vec![down(Key::F, Modifiers { ctrl: true, command: true, ..Default::default() })], true), Some(Keys::Pressed("Strg+F".into())));
}
