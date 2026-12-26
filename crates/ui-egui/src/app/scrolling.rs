//! Scrollgeschwindigkeit: Mausrad und Trackpad laufen getrennt schneller oder langsamer, auf der
//! Arbeitsfläche und in allen Listen. Der Zoom mit Strg und Mausrad bleibt davon unberührt.

use egui::{Context, Event, Id, MouseWheelSource, MouseWheelUnit, RawInput};

/// Langsamste und schnellste Einstellung in Prozent
pub(super) const RANGE: std::ops::RangeInclusive<u16> = 25..=400;

pub(super) fn install(ctx: &Context) {
    ctx.add_plugin(Scrolling);
}

struct Scrolling;

fn id() -> Id {
    Id::unique("Scrollgeschwindigkeit")
}

/// Prozent für Mausrad und Trackpad; gilt für alle Fenster.
pub(super) fn set(ctx: &Context, wheel: u16, pad: u16) {
    ctx.data_mut(|d| d.insert_temp(id(), (wheel, pad)));
}

impl egui::Plugin for Scrolling {
    fn debug_name(&self) -> &'static str {
        "Scrollgeschwindigkeit"
    }

    fn input_hook(&mut self, ctx: &Context, input: &mut RawInput) {
        let Some((wheel, pad)) = ctx.data(|d| d.get_temp::<(u16, u16)>(id())).filter(|s| *s != (100, 100)) else { return };
        for e in &mut input.events {
            if let Event::MouseWheel { unit, delta, modifiers, source, .. } = e {
                if modifiers.command {
                    continue;
                }
                // sagt das System es nicht, verrät es die Einheit: Räder drehen sich in Zeilen
                let is_wheel = match source {
                    MouseWheelSource::Wheel => true,
                    MouseWheelSource::Unknown => *unit != MouseWheelUnit::Point,
                    _ => false,
                };
                *delta *= f32::from(if is_wheel { wheel } else { pad }) / 100.0;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::surfaces;
    use egui::{vec2, Modifiers, TouchPhase};

    fn scrolled(wheel: u16, pad: u16, unit: MouseWheelUnit, y: f32) -> f32 {
        let mut p = surfaces::start(|_| {});
        (p.app.beh.scroll_wheel, p.app.beh.scroll_pad) = (wheel, pad);
        let area = p.app.canvas_rect.unwrap_or(p.ctx.content_rect()).center();
        p.frames(vec![Event::PointerMoved(area)], 3);
        let before = p.app.pan.y;
        p.frames(vec![Event::MouseWheel { unit, delta: vec2(0.0, y), phase: TouchPhase::Move, source: MouseWheelSource::Unknown, modifiers: Modifiers::NONE }], 20);
        p.app.pan.y - before
    }

    #[test]
    fn wheel_and_trackpad_have_their_own_speed() {
        let line = scrolled(100, 100, MouseWheelUnit::Line, 1.0);
        assert!(line > 5.0, "{line}");
        assert!((scrolled(200, 100, MouseWheelUnit::Line, 1.0) - 2.0 * line).abs() < 0.5);
        assert!((scrolled(200, 50, MouseWheelUnit::Point, 30.0) - 15.0).abs() < 0.5);
    }
}
