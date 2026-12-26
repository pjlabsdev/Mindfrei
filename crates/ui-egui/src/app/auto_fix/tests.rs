use super::super::buttons::Probe;
use super::*;
use egui::Event;

fn kind(p: &mut Probe, text: &str) {
    for c in text.chars() {
        p.frames(vec![Event::Text(c.into())], 2);
    }
}

fn press(p: &mut Probe, key: Key, modifiers: Modifiers) {
    p.frame(vec![Event::ModifiersChanged(modifiers), Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers }]);
    p.frames(vec![Event::ModifiersChanged(Modifiers::NONE)], 2);
}

fn ctrl() -> Modifiers {
    Modifiers::COMMAND | if cfg!(target_os = "macos") { Modifiers::MAC_CMD } else { Modifiers::CTRL }
}

fn start(view: View) -> (Probe, NodeId) {
    let mut p = Probe::new(0);
    p.app.view = view;
    let id = p.app.s.map.add_child(p.app.s.map.root, "Plan");
    p.frames(vec![], 6);
    p.app.pick_topic(id);
    p.app.start_edit(id, false, None);
    p.frames(vec![], 4);
    (p, id)
}

fn text(p: &Probe) -> &str {
    &p.app.edit.as_ref().unwrap().text
}

#[test]
fn typing_replaces_in_every_view_with_a_text_field() {
    for view in [View::Map, View::Outline] {
        let (mut p, id) = start(view);
        kind(&mut p, " --> ZWei (c)");
        assert_eq!(text(&p), "Plan → Zwei ©", "{}", view as u8);
        kind(&mut p, " DRei");
        press(&mut p, Key::Enter, Modifiers::NONE);
        assert_eq!(p.app.s.map.nodes[id].text, "Plan → Zwei © Drei", "{}", view as u8);
    }
}

#[test]
fn undo_brings_back_what_was_typed() {
    let (mut p, id) = start(View::Map);
    kind(&mut p, " (c)");
    assert_eq!(text(&p), "Plan ©");
    press(&mut p, Key::Z, ctrl());
    assert_eq!(text(&p), "Plan (c)");
    kind(&mut p, " und (c)");
    assert_eq!(text(&p), "Plan (c) und (c)", "einmal abgelehnt, bleibt es so");
    p.app.commit_edit();
    assert_eq!(p.app.s.map.nodes[id].text, "Plan (c) und (c)");
}

#[test]
fn pasted_text_and_switched_off_rules_stay() {
    let (mut p, id) = start(View::Map);
    p.frames(vec![Event::Paste(" ZWei --> (c)".into())], 3);
    p.app.commit_edit();
    assert_eq!(p.app.s.map.nodes[id].text, "Plan ZWei --> (c)");
    let (mut p, id) = start(View::Map);
    (p.app.beh.auto_symbols, p.app.beh.auto_capitals, p.app.beh.auto_quotes) = (false, false, false);
    kind(&mut p, " ZWei (c) \"x\"");
    p.app.commit_edit();
    assert_eq!(p.app.s.map.nodes[id].text, "Plan ZWei (c) \"x\"");
}

#[test]
fn quotes_follow_the_language_of_the_dictionary() {
    for (lang, want) in [("de_AT", "Plan „so“ geht’s"), ("en_GB", "Plan “so” geht’s"), ("fr_FR", "Plan «\u{a0}so\u{a0}» geht’s")] {
        let (mut p, _) = start(View::Map);
        p.app.spell_lang = Some(lang.into());
        kind(&mut p, " \"so\" geht's");
        assert_eq!(text(&p), want);
    }
    let (mut p, _) = start(View::Map);
    p.app.spell_lang = Some("de_DE".into());
    kind(&mut p, " \"");
    press(&mut p, Key::Z, ctrl());
    kind(&mut p, "x\"");
    assert_eq!(text(&p), "Plan \"x\"", "einmal abgelehnt, bleiben sie gerade");
}
