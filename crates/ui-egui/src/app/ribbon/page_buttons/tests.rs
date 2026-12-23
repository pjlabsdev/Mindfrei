use super::*;
use crate::app::headless::app;
use egui::{pos2, Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect};

const FAR: Pos2 = pos2(780.0, 580.0);

/// Ein Bild mit den Knöpfen für Kopf- und Fußzeile (Fußzeile, wenn `footer`).
fn frame(a: &mut Mindfrei, footer: bool, events: Vec<Event>) {
    let ctx = a.ctx.clone().unwrap();
    let input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))), events, ..Default::default() };
    let mut out = ctx.run_ui(input, |ui| {
        let (k, ps) = (Tok::of(a.theme()), a.page_setup());
        band_button(a, ui, &k, &ps, footer);
        a.flush_closed_band(ui.ctx());
    });
    out.textures_delta.clear();
}

fn click(a: &mut Mindfrei, footer: bool, pos: Pos2) {
    frame(a, footer, vec![Event::PointerMoved(pos)]);
    for pressed in [true, false] {
        frame(a, footer, vec![Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE }]);
    }
}

fn press(a: &mut Mindfrei, footer: bool, key: Key) {
    frame(a, footer, vec![Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }]);
}

/// Menü öffnen und in das erste Feld („Links“) tippen.
fn type_into(a: &mut Mindfrei, footer: bool) {
    frame(a, footer, vec![]);
    click(a, footer, pos2(30.0, 12.0));
    for _ in 0..8 {
        if a.ctx.as_ref().unwrap().text_edit_focused() {
            break;
        }
        press(a, footer, Key::Tab);
    }
    assert!(a.ctx.as_ref().unwrap().text_edit_focused(), "kein Eingabefeld erreicht");
    frame(a, footer, vec![Event::Text("Projekt".into())]);
    assert_eq!(bands(a), Default::default(), "noch nicht übernommen");
}

fn typing(footer: bool) -> Mindfrei {
    let mut a = app(Map::new("Plan"));
    type_into(&mut a, footer);
    a
}

fn bands(a: &Mindfrei) -> (String, String) {
    let ps = a.page_setup();
    (ps.header.concat(), ps.footer.concat())
}

#[test]
fn clicking_next_to_the_menu_keeps_the_typed_band() {
    for footer in [false, true] {
        let mut a = typing(footer);
        click(&mut a, footer, FAR);
        frame(&mut a, footer, vec![]);
        let want = if footer { ("", "Projekt") } else { ("Projekt", "") };
        assert_eq!(bands(&a), (want.0.to_string(), want.1.to_string()));
        assert_eq!(a.s.undo.len(), 1, "ein Schritt im Verlauf");
    }
}

#[test]
fn saving_while_typing_writes_the_band() {
    let path = std::env::temp_dir().join(format!("mindfrei-kopfzeile-{}.mm", std::process::id()));
    let mut a = typing(false);
    a.s.path = Some(path.clone());
    assert!(a.save(false));
    let saved = Session::open(&path).unwrap().map;
    let _ = std::fs::remove_file(&path);
    let ps = crate::page::PageSetup::decode(saved.style.page.as_deref().unwrap_or_default());
    assert_eq!(ps.header.concat(), "Projekt");
}

#[test]
fn closing_while_typing_asks_first() {
    let mut a = typing(false);
    a.request(Pending::Close);
    assert!(a.confirm && !a.allow_close);
}

#[test]
fn typed_band_stays_on_its_page() {
    let mut a = app(Map::new("Plan"));
    a.run("page.add");
    type_into(&mut a, false);
    a.run("page.prev");
    frame(&mut a, false, vec![]);
    assert_eq!(bands(&a).0, "");
    a.run("page.next");
    assert_eq!(bands(&a).0, "Projekt");
}

#[test]
fn escape_discards_the_typed_band() {
    let mut a = typing(false);
    press(&mut a, false, Key::Escape);
    frame(&mut a, false, vec![]);
    assert_eq!(bands(&a).0, "");
    assert!(a.s.undo.is_empty());
}
