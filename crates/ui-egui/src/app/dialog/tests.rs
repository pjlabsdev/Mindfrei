//! Tests des gemeinsamen Dialograhmens.

use super::*;
use crate::app::syslook;

/// Ein Fenster mit einer Auswahlliste, dahinter etwas, das ebenfalls auf Esc hört.
#[derive(Default)]
struct Bench {
    ctx: egui::Context,
    time: f64,
    passive: bool,
    /// Lage der Liste
    list: Option<Pos2>,
    closed: bool,
    /// Esc kam auch noch bei dem an, was hinter dem Fenster liegt
    leaked: bool,
}

impl Bench {
    fn frames(&mut self, events: Vec<egui::Event>) {
        for events in [events, vec![], vec![]] {
            self.time += 0.1;
            let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))), time: Some(self.time), events, ..Default::default() };
            let ctx = self.ctx.clone();
            let mut out = ctx.run_ui(raw, |ui| {
                let d = Dialog::new("Test").button("OK", Role::Default).button("Abbrechen", Role::Cancel).passive(self.passive);
                let r = d.show(ui.ctx(), |ui| {
                    let r = syslook::combo("liste").selected_text("eins").show_ui(ui, |ui| ui.label("zwei"));
                    self.list = Some(r.response.rect.center());
                });
                self.closed |= r.cancel;
                self.leaked |= ui.input(|i| i.key_pressed(Key::Escape));
            });
            out.textures_delta.clear();
        }
    }

    fn escape(&mut self) {
        self.frames(vec![egui::Event::Key { key: Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }]);
    }
}

/// Wie in Word: Esc schließt zuerst die offene Liste und erst beim zweiten Mal das Fenster. Auch
/// was dahinter liegt, bekommt die Taste dann nicht mehr.
#[test]
fn escape_closes_an_open_list_before_the_window() {
    for passive in [false, true] {
        let mut b = Bench { passive, ..Default::default() };
        b.frames(vec![]);
        let at = b.list.unwrap();
        let press = |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
        b.frames(vec![egui::Event::PointerMoved(at)]);
        b.frames(vec![press(true)]);
        b.frames(vec![press(false)]);
        assert!(egui::Popup::is_any_open(&b.ctx));
        b.escape();
        assert!(!egui::Popup::is_any_open(&b.ctx) && !b.closed && !b.leaked);
        b.escape();
        assert_eq!(b.closed, !passive);
    }
}

/// Wie in Word: Tab bleibt im Fenster, und was dahinter die Tastatur hatte, bekommt sie nicht mehr.
#[test]
fn tab_stays_inside_the_window() {
    let mut p = crate::app::surfaces::start(|p| {
        // das Suchfeld oben hat die Tastatur
        p.app.run("find");
        p.frames(vec![], 3);
        assert!(p.ctx.memory(|m| m.focused()).is_some());
        p.app.s.dirty = true;
        p.app.confirm = true;
        p.frames(vec![], 4);
    });
    assert!(p.ctx.memory(|m| m.focused()).is_none());
    let tab = || egui::Event::Key { key: Key::Tab, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE };
    let mut seen = std::collections::BTreeSet::new();
    for _ in 0..8 {
        p.frames(vec![tab()], 3);
        let id = p.ctx.memory(|m| m.focused()).expect("etwas im Fenster hat den Fokus");
        let layer = p.ctx.viewport(|v| v.prev_pass.widgets.get(id).map(|w| w.layer_id)).unwrap();
        assert_eq!(Some(layer), p.ctx.memory(|m| m.areas().top_layer_id(Order::Foreground)), "Fokus hinter dem Fenster");
        seen.insert(id.value());
    }
    assert!(seen.len() >= 3, "alle Schaltflächen sind erreichbar: {}", seen.len());
}

/// Registerkarten in einem Fenster wechseln mit einem Klick; Felder dort erkennen, dass sie in einem Dialog stehen.
#[test]
fn a_click_changes_the_tab() {
    let mut p = crate::app::surfaces::start(|p| {
        p.app.run("find.replace");
        p.frames(vec![], 3);
    });
    assert!(!p.app.replace_find_only);
    assert!(p.shows("Alle ersetzen"));
    // auch oben im Menüband steht „Suchen“: das Fenster kommt zuletzt
    let (_, texts) = p.frames(vec![], 2);
    let tab = texts.iter().rev().find(|t| t.1 == "Suchen").expect("Registerkarte Suchen").0.center();
    p.click(tab);
    assert!(p.app.replace_find_only && p.app.replace.is_some());
    assert!(!p.shows("Alle ersetzen"));
}

#[test]
fn inserting_replaces_the_selection_and_counts_letters() {
    use egui::text::{CCursor, CCursorRange};
    let ctx = egui::Context::default();
    let id = Id::unique("feld");
    let mut text = "Größe über".to_string();
    insert_at_cursor(&ctx, id, &mut text, "!");
    assert_eq!(text, "Größe über!", "ohne Schreibmarke ans Ende");
    let mut state = egui::text_edit::TextEditState::default();
    state.cursor.set_char_range(Some(CCursorRange::two(CCursor::new(5), CCursor::new(2))));
    state.store(&ctx, id);
    insert_at_cursor(&ctx, id, &mut text, "ün");
    assert_eq!(text, "Grün über!");
}

/// Ein Fenster mit einem Feld jeder Art; `kind` hat die Tastatur, dann kommt `key`. Ergebnis: Schaltfläche, Kasten, Auswahl, geklickt oder Liste offen.
fn enter_on(kind: &str, key: Key) -> (Option<&'static str>, bool, bool, bool) {
    use crate::app::syslook::SysUi as _;
    let ctx = egui::Context::default();
    let (mut on, mut pick, mut clicked, mut pressed) = (false, 0, false, None);
    let press = |key| egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE };
    let steps = match kind {
        "kasten" => 1,
        "auswahl" => 2,
        "knopf" => 3,
        "liste" => 4,
        _ => 5,
    };
    let mut events: Vec<Vec<egui::Event>> = vec![vec![], vec![]];
    for _ in 0..steps {
        events.extend([vec![press(Key::Tab)], vec![]]);
    }
    events.extend([vec![press(key)], vec![]]);
    for (n, events) in events.into_iter().enumerate() {
        let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))), time: Some(n as f64 * 0.1), events, ..Default::default() };
        let mut out = ctx.run_ui(raw, |ui| {
            let d = Dialog::new("Test").button("OK", Role::Default).button("Hilfe", Role::Aside);
            let r = d.show(ui.ctx(), |ui| {
                ui.sys_checkbox(&mut on, "Kasten");
                ui.sys_radio_value(&mut pick, 1, "Auswahl");
                clicked |= ui.button("Durchsuchen").clicked();
                syslook::combo("liste").selected_text("eins").show_ui(ui, |ui| ui.label("zwei"));
            });
            pressed = pressed.or(r.pressed);
        });
        out.textures_delta.clear();
    }
    (pressed, on, pick == 1, clicked || egui::Popup::is_any_open(&ctx))
}

/// Wie in Word: Die Eingabetaste schließt mit „OK“ ab, ohne umzuschalten, worauf man gerade steht;
/// steht man auf einer Schaltfläche, gilt sie dieser allein.
#[test]
fn enter_confirms_without_switching_the_field() {
    for kind in ["kasten", "auswahl", "liste"] {
        assert_eq!(enter_on(kind, Key::Enter), (Some("OK"), false, false, false), "{kind}");
    }
    assert_eq!(enter_on("knopf", Key::Enter), (None, false, false, true));
    assert_eq!(enter_on("fuss", Key::Enter), (Some("Hilfe"), false, false, false));
    // die Leertaste schaltet um und schließt nicht
    assert_eq!(enter_on("kasten", Key::Space), (None, true, false, false));
    assert_eq!(enter_on("auswahl", Key::Space), (None, false, true, false));
    assert_eq!(enter_on("liste", Key::Space), (None, false, false, true));
}

/// Wie in Word: Strg+Tab und Strg+Bild↓ wechseln die Registerkarte, auf einer Karte auch die Pfeile.
#[test]
fn keys_change_the_tab() {
    let mut p = crate::app::surfaces::start(|p| {
        p.app.run("find.replace");
        p.frames(vec![], 3);
    });
    let mut key = |key, modifiers| {
        p.frames(vec![egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers }], 3);
        p.app.replace_find_only
    };
    let ctrl = Modifiers { ctrl: true, command: !cfg!(target_os = "macos"), ..Modifiers::NONE };
    assert!(key(Key::Tab, ctrl), "Suchen");
    assert!(!key(Key::Tab, ctrl | Modifiers::SHIFT), "zurück zu Ersetzen");
    assert!(key(Key::PageUp, ctrl), "Suchen");
    assert!(!key(Key::PageDown, ctrl), "Ersetzen");
}

/// Auch im Fenster „Suchen und Ersetzen“, das die App nicht sperrt, schaltet nur die Leertaste um.
#[test]
fn enter_switches_nothing_in_a_free_window() {
    let press = |key| egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE };
    let boxes = |p: &crate::app::buttons::Probe| [p.app.replace_case, p.app.replace_word, p.app.replace_notes, p.app.replace_pattern];
    let mut switched = 0;
    for tabs in 1..9 {
        let mut p = crate::app::surfaces::start(|p| {
            p.app.run("find.replace");
            p.frames(vec![], 3);
        });
        for _ in 0..tabs {
            p.frames(vec![press(Key::Tab)], 2);
        }
        let before = boxes(&p);
        p.frames(vec![press(Key::Enter)], 2);
        assert_eq!(boxes(&p), before, "nach {tabs} Tabulatoren");
        p.frames(vec![press(Key::Space)], 2);
        switched += usize::from(boxes(&p) != before);
    }
    assert_eq!(switched, 4, "die Leertaste schaltet jedes Kästchen um");
}
