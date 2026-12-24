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
