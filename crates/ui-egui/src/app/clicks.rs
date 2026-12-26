//! Wann etwas als Klick und als Doppelklick zählt: wie in den übrigen Programmen des Systems.

use egui::{Context, Event, PointerButton, RawInput};

/// Abstand zweier Klicks, wenn das System keinen nennt (Sekunden): Vorgabe von Windows und macOS
const DOUBLE: f64 = 0.5;
/// So lange liegt ein Finger auf dem Bildschirm, bis das Kontextmenü kommt (Sekunden)
const LONG_TOUCH: f64 = 0.8;

/// Beim Start: Doppelklicks so schnell oder langsam wie in den Einstellungen des Systems.
pub(super) fn install(ctx: &Context) {
    let delay = system_delay().filter(|s| (0.1..=5.0).contains(s)).unwrap_or(DOUBLE);
    set_delay(ctx, delay);
    ctx.add_plugin(CtrlClick::default());
}

/// Auf dem Mac ist ein Klick mit gedrückter Ctrl-Taste ein Rechtsklick; gemeldet wird er als linker.
#[derive(Default)]
struct CtrlClick {
    /// der Klick läuft noch: Auch sein Loslassen gehört zur rechten Taste
    held: bool,
}

impl CtrlClick {
    fn translate(&mut self, events: &mut [Event]) {
        for e in events {
            let Event::PointerButton { button: button @ PointerButton::Primary, pressed, modifiers, .. } = e else { continue };
            if *pressed {
                self.held = modifiers.ctrl && !modifiers.mac_cmd;
            }
            if self.held {
                *button = PointerButton::Secondary;
                self.held = *pressed;
            }
        }
    }
}

impl egui::Plugin for CtrlClick {
    fn debug_name(&self) -> &'static str {
        "Ctrl-Klick"
    }

    fn input_hook(&mut self, _: &Context, input: &mut RawInput) {
        if cfg!(target_os = "macos") {
            self.translate(&mut input.events);
        }
    }
}

pub(super) fn set_delay(ctx: &Context, seconds: f64) {
    ctx.options_mut(|o| o.input_options.max_double_click_delay = seconds);
}

/// Je Bild: Wer eine Maustaste lange hält und ohne Ziehen loslässt, hat trotzdem geklickt. Nur mit
/// dem Finger bedeutet langes Halten etwas anderes, nämlich das Kontextmenü.
pub(super) fn tick(ctx: &Context) {
    let longest = if ctx.input(|i| i.any_touches()) { LONG_TOUCH } else { f64::INFINITY };
    if ctx.options(|o| o.input_options.max_click_duration) != longest {
        ctx.options_mut(|o| o.input_options.max_click_duration = longest);
        ctx.request_repaint();
    }
}

#[cfg(target_os = "macos")]
fn system_delay() -> Option<f64> {
    Some(objc2_app_kit::NSEvent::doubleClickInterval())
}

#[cfg(windows)]
#[allow(unsafe_code)]
fn system_delay() -> Option<f64> {
    // SAFETY: liest nur eine Einstellung des Systems.
    let ms = unsafe { windows_sys::Win32::UI::Input::KeyboardAndMouse::GetDoubleClickTime() };
    Some(f64::from(ms) / 1000.0)
}

#[cfg(not(any(target_os = "macos", windows)))]
fn system_delay() -> Option<f64> {
    None
}

#[cfg(test)]
mod tests {
    use super::super::buttons::Probe;
    use super::*;
    use egui::{pos2, Modifiers, Pos2};

    fn button(pos: Pos2, pressed: bool) -> Event {
        Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE }
    }

    /// Mitte des Punkts „Ast A“ am Bildschirm
    fn branch(p: &Probe) -> (crate::model::NodeId, Pos2) {
        let m = &p.app.s.map;
        let id = m.preorder().into_iter().find(|&i| m.nodes[i].text == "Ast A").unwrap();
        let (x, y) = p.app.last_layout.as_ref().unwrap().get(id).unwrap().rect.center();
        (id, p.app.canvas_rect.unwrap().center() + p.app.pan + egui::vec2(x, y) * p.app.zoom)
    }

    fn probe() -> Probe {
        let mut p = Probe::new(0);
        p.frames(vec![], 8);
        p.step = 0.05;
        p
    }

    /// Klick, und bis zum Loslassen des zweiten vergehen 0,4 Sekunden
    fn slow_double_click(p: &mut Probe, at: Pos2) {
        p.frame(vec![Event::PointerMoved(at)]);
        p.frame(vec![button(at, true)]);
        p.frame(vec![button(at, false)]);
        p.frames(vec![], 6);
        p.frame(vec![button(at, true)]);
        p.frame(vec![button(at, false)]);
        p.frames(vec![], 10);
    }

    #[test]
    fn ctrl_makes_it_a_right_click_until_it_is_released() {
        let ctrl = Modifiers { ctrl: true, ..Modifiers::NONE };
        let click = |pressed, modifiers| Event::PointerButton { pos: pos2(1.0, 1.0), button: PointerButton::Primary, pressed, modifiers };
        let mut c = CtrlClick::default();
        // Ctrl wird vor der Maustaste losgelassen, danach folgt ein gewöhnlicher Klick
        let mut events = [click(true, ctrl), click(false, Modifiers::NONE), click(true, Modifiers::NONE), click(false, ctrl)];
        c.translate(&mut events);
        let buttons = events.map(|e| if let Event::PointerButton { button, .. } = e { button } else { unreachable!() });
        assert_eq!(buttons, [PointerButton::Secondary, PointerButton::Secondary, PointerButton::Primary, PointerButton::Primary]);
    }

    #[test]
    fn an_unhurried_double_click_edits_the_topic() {
        for pane in [true, false] {
            let mut p = probe();
            install(&p.ctx);
            // ohne Leiste fährt sie zwischen den beiden Klicks schon herein
            p.app.show_panel = pane;
            p.frames(vec![], 8);
            let (id, at) = branch(&p);
            slow_double_click(&mut p, at);
            assert_eq!(p.app.edit.as_ref().map(|e| e.id), Some(id), "Leiste offen: {pane}");
        }
    }

    #[test]
    fn the_delay_of_the_system_counts() {
        let mut p = probe();
        set_delay(&p.ctx, 0.2);
        let (_, at) = branch(&p);
        slow_double_click(&mut p, at);
        assert!(p.app.edit.is_none());
    }

    #[test]
    fn a_long_click_still_counts() {
        let mut p = probe();
        let (id, at) = branch(&p);
        assert_ne!(p.app.s.sel, id);
        p.frame(vec![Event::PointerMoved(at)]);
        p.frame(vec![button(at, true)]);
        p.frames(vec![], 40);
        p.frame(vec![button(at, false)]);
        p.frames(vec![], 3);
        assert_eq!(p.app.s.sel, id);
    }

    #[test]
    fn a_finger_opens_the_context_menu_by_holding() {
        let mut p = probe();
        let longest = |p: &Probe| p.ctx.options(|o| o.input_options.max_click_duration);
        assert_eq!(longest(&p), f64::INFINITY);
        let touch = |phase| Event::Touch { device_id: egui::TouchDeviceId(0), id: egui::TouchId(0), phase, pos: pos2(300.0, 300.0), force: None };
        p.frame(vec![touch(egui::TouchPhase::Start)]);
        assert_eq!(longest(&p), LONG_TOUCH);
        p.frame(vec![touch(egui::TouchPhase::End)]);
        p.frames(vec![], 2);
        assert_eq!(longest(&p), f64::INFINITY);
    }
}
