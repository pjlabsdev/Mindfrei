use super::*;
use crate::app::{buttons::Probe, surfaces::start};

fn chars(t: &str) -> Vec<char> {
    t.chars().collect()
}

#[test]
fn words_and_paragraphs_end_where_word_ends_them() {
    let t = chars("Ein  Haus, groß\nzwei Zeilen");
    let mut at = 0;
    let mut stops = vec![];
    while at < t.len() {
        at = next_word(&t, at);
        stops.push(at);
    }
    // Ein__|Haus|,_|groß|Umbruch|zwei_|Zeilen
    assert_eq!(stops, [5, 9, 11, 15, 16, 21, 27]);
    assert_eq!((paragraph_up(&t, 20), paragraph_up(&t, 16), paragraph_up(&t, 3), paragraph_up(&t, 0)), (16, 0, 0, 0));
    assert_eq!((paragraph_down(&t, 3), paragraph_down(&t, 16), paragraph_down(&t, 27)), (16, 27, 27));
}

fn press(p: &mut Probe, extra: Modifiers, key: Key) {
    let m = Modifiers { ctrl: !MAC, mac_cmd: MAC, command: true, ..extra };
    p.frames(vec![egui::Event::ModifiersChanged(m), egui::Event::Key { key, physical_key: Some(key), pressed: true, repeat: false, modifiers: m }], 1);
    p.frames(vec![egui::Event::ModifiersChanged(Modifiers::NONE)], 2);
}

fn writing(text: &str) -> Probe {
    let mut p = start(|_| {});
    let mut m = Map::new("Mitte");
    m.add_child(m.root, text);
    p.app.s = Session::new(m);
    p.frames(vec![], 4);
    let id = p.app.s.map.nodes[p.app.s.map.root].children[0];
    p.app.start_edit(id, false, None);
    p.frames(vec![], 4);
    p
}

fn text(p: &Probe) -> String {
    p.app.edit.as_ref().unwrap().text.clone()
}

#[test]
fn keys_jump_and_delete_like_word() {
    let mut p = writing("eins zwei drei");
    press(&mut p, Modifiers::NONE, Key::ArrowUp);
    p.frames(vec![egui::Event::Text("X".into())], 2);
    assert_eq!(text(&p), "Xeins zwei drei");
    if MAC {
        return;
    }
    press(&mut p, Modifiers::NONE, Key::ArrowRight);
    p.frames(vec![egui::Event::Text("Y".into())], 2);
    assert_eq!(text(&p), "Xeins Yzwei drei");
    press(&mut p, Modifiers::NONE, Key::Delete);
    assert_eq!(text(&p), "Xeins Ydrei");
    press(&mut p, Modifiers::SHIFT, Key::ArrowRight);
    p.frames(vec![egui::Event::Text("Z".into())], 2);
    assert_eq!(text(&p), "Xeins YZ");
}

#[test]
fn signs_come_from_the_keys_of_word() {
    if MAC {
        return;
    }
    let mut p = writing("Mind");
    press(&mut p, Modifiers::ALT, Key::R);
    press(&mut p, Modifiers::ALT, Key::Period);
    press(&mut p, Modifiers::SHIFT, Key::Space);
    assert_eq!(text(&p), "Mind®…\u{a0}");
}

/// Strg+Umschalt+Bindestrich schreibt den geschützten Bindestrich und verkleinert nicht die Ansicht.
#[test]
fn the_hyphen_that_never_breaks() {
    let mut p = writing("E");
    let zoom = p.app.zoom;
    press(&mut p, Modifiers::SHIFT, Key::Minus);
    p.frames(vec![egui::Event::Text("Mail".into())], 2);
    assert_eq!(text(&p), "E\u{2011}Mail");
    assert_eq!(p.app.zoom, zoom);
    // jede Schrift zeigt ihn, notfalls aus einer anderen
    for bold in [false, true] {
        let font = FontId::new(14.0, family(bold));
        assert!(p.ctx.fonts_mut(|f| f.has_glyph(&font, '\u{2011}')));
    }
}

#[test]
fn one_point_more_or_less_while_writing() {
    let mut p = writing("Text");
    let id = p.app.edit.as_ref().unwrap().id;
    let size = |p: &Probe| p.app.s.map.nodes[id].font_scale.unwrap_or(1.0);
    let was = size(&p);
    press(&mut p, Modifiers::NONE, Key::Num9);
    let bigger = size(&p);
    press(&mut p, Modifiers::NONE, Key::Num8);
    press(&mut p, Modifiers::NONE, Key::Num8);
    assert!(bigger > was && size(&p) < was, "{was} {bigger} {}", size(&p));
    assert_eq!(text(&p), "Text");
}

#[test]
fn a_click_with_ctrl_picks_the_sentence() {
    let t = "Eins zwei. Drei vier! Fünf";
    assert_eq!([0, 5, 11, 15, 22, 26].map(|at| sentence_at(t, at)), [0..11, 0..11, 11..22, 11..22, 22..26, 22..26]);
    assert_eq!(sentence_at("", 0), 0..0);
    // gleiche Sätze hintereinander
    assert_eq!(sentence_at("Ja. Ja. Ja.", 5), 4..8);

    let mut p = writing("Eins zwei. Drei vier");
    let field = crate::app::writing::topic_field();
    let r = p.ctx.read_response(field).unwrap().rect;
    let at = pos2(r.left() + 30.0, r.center().y);
    let m = Modifiers { ctrl: !MAC, mac_cmd: MAC, ..Modifiers::COMMAND };
    p.frames(vec![egui::Event::ModifiersChanged(m), egui::Event::PointerMoved(at)], 1);
    for pressed in [true, false] {
        p.frames(vec![egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: m }], 1);
    }
    p.frames(vec![egui::Event::ModifiersChanged(Modifiers::NONE)], 2);
    p.frames(vec![egui::Event::Text("X".into())], 2);
    assert_eq!(text(&p), "XDrei vier");
}

/// Strg+Umschalt+Plus stellt hoch und vergrößert nicht die Ansicht.
#[test]
fn raised_digits_while_writing() {
    let mut p = writing("a2 b2");
    let zoom = p.app.zoom;
    press(&mut p, Modifiers::SHIFT, Key::Plus);
    assert_eq!(text(&p), "a² b²");
    press(&mut p, Modifiers::SHIFT, Key::Plus);
    assert_eq!(text(&p), "a2 b2");
    // nur die Auswahl
    p.frames(vec![egui::Event::Key { key: Key::ArrowLeft, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::SHIFT }], 2);
    press(&mut p, Modifiers::SHIFT, Key::Plus);
    assert_eq!(text(&p), "a2 b²");
    assert_eq!(p.app.zoom, zoom);
}

/// Umschalt+F3 ändert beim Schreiben das Wort an der Schreibmarke oder die Auswahl.
#[test]
fn case_changes_while_writing() {
    let mut p = writing("die straße");
    let key = |p: &mut _, key, modifiers| Probe::frames(p, vec![egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers }], 2);
    for want in ["die Straße", "die STRAßE", "die straße"] {
        key(&mut p, Key::F3, Modifiers::SHIFT);
        assert_eq!(text(&p), want);
    }
    // die Auswahl bleibt für den nächsten Druck
    key(&mut p, Key::Home, Modifiers::SHIFT);
    for want in ["Die Straße", "DIE STRAßE"] {
        key(&mut p, Key::F3, Modifiers::SHIFT);
        assert_eq!(text(&p), want);
    }
    p.frames(vec![egui::Event::Text("x".into())], 2);
    assert_eq!(text(&p), "x");
}

#[test]
fn other_fields_know_their_text_too() {
    let mut p = start(|_| {});
    p.app.run("find");
    p.frames(vec![], 4);
    p.frames(vec![egui::Event::Text("alpha beta".into())], 2);
    assert!(p.app.edit.is_none());
    assert_eq!(p.app.field_text.as_ref().map(|f| f.1.as_str()), Some("alpha beta"));
    press(&mut p, Modifiers::NONE, Key::ArrowUp);
    p.frames(vec![egui::Event::Text("X".into())], 2);
    assert_eq!(p.app.field_text.as_ref().map(|f| f.1.as_str()), Some("Xalpha beta"));
}

#[test]
fn the_question_about_saving_takes_letters() {
    let mut p = start(|p| {
        p.app.s.dirty = true;
        p.app.confirm = true;
        p.frames(vec![], 4);
    });
    p.app.s.dirty = true;
    if MAC {
        press(&mut p, Modifiers::NONE, Key::D);
    } else {
        p.frames(vec![egui::Event::Key { key: Key::N, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }], 2);
    }
    assert!(!p.app.confirm);
}

#[test]
fn a_double_click_selects_the_word_under_the_pointer() {
    let t = chars("Ein Haus, groß");
    assert_eq!([word_at(&t, 5), word_at(&t, 8), word_at(&t, 3), word_at(&t, 12), word_at(&t, 14)], [4..8, 8..9, 3..3, 10..14, 14..14]);
    for numbered in [false, true] {
        let mut p = start(|_| {});
        let mut m = Map::new("Mitte");
        let long = "eins zwei drei vier fünf sechs sieben acht neun zehn elf zwölf dreizehn vierzehn fünfzehn sechzehn siebzehn achtzehn";
        let id = m.add_child(m.root, long);
        m.style.numbering = numbered;
        p.app.s = Session::new(m);
        p.frames(vec![], 4);
        let r = p.app.last_layout.as_ref().unwrap().get(id).unwrap().rect;
        let on_screen = |p: &Probe, x: f32, y: f32| p.app.canvas_rect.unwrap().center() + p.app.pan + vec2(x, y) * p.app.zoom;
        let mut words = std::collections::BTreeSet::new();
        // Zeile für Zeile über den Punkt fahren: Jeder Treffer ist genau ein Wort
        for iy in 0..12 {
            for ix in 0..40 {
                let at = on_screen(&p, r.x + r.w * ix as f32 / 40.0, r.y + r.h * iy as f32 / 12.0);
                let layout = p.app.last_layout.clone().unwrap();
                let ctx = p.ctx.clone();
                let mut hit = None;
                let _ = ctx.run_ui(Default::default(), |ui| hit = p.app.word_under(ui, &layout, id, at));
                if let Some(w) = hit.filter(|w| !w.is_empty()) {
                    words.insert(long.chars().skip(w.start).take(w.len()).collect::<String>());
                }
            }
        }
        assert_eq!(words.len(), 18, "{words:?}");
        assert!(words.iter().all(|w| long.split(' ').any(|l| l == w)), "{words:?}");
    }
}

#[test]
fn typing_after_a_double_click_replaces_the_word() {
    let mut p = start(|_| {});
    let mut m = Map::new("Mitte");
    let id = m.add_child(m.root, "Haus");
    p.app.s = Session::new(m);
    p.frames(vec![], 4);
    let r = p.app.last_layout.as_ref().unwrap().get(id).unwrap().rect;
    let at = p.app.canvas_rect.unwrap().center() + p.app.pan + vec2(r.x + r.w / 2.0, r.y + r.h / 2.0) * p.app.zoom;
    p.step = 0.05;
    p.click(at);
    p.click(at);
    p.frames(vec![], 3);
    assert!(p.app.edit.is_some());
    p.frames(vec![egui::Event::Text("Hof".into())], 2);
    assert_eq!(text(&p), "Hof");
}

#[test]
fn a_number_becomes_its_character_and_back() {
    let mut p = writing("Preis 20AC");
    // die Tastenfolge selbst, am Mac ⌃X statt Alt+X
    let code = |p: &mut Probe| {
        p.frames(vec![egui::Event::ModifiersChanged(CODE), egui::Event::Key { key: Key::X, physical_key: Some(Key::X), pressed: true, repeat: false, modifiers: CODE }], 1);
        p.frames(vec![egui::Event::ModifiersChanged(Modifiers::NONE)], 2);
        p.app.edit.as_ref().unwrap().text.clone()
    };
    assert_eq!(code(&mut p), "Preis €");
    assert_eq!(code(&mut p), "Preis 20AC");
}
