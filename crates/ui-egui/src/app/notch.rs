//! Strg (Mac: ⌘) und Mausrad: Jede Raste ändert den Zoom wie in Word um zehn Prozentpunkte. egui macht
//! daraus sonst weiche, viel größere Schritte. Zwei Finger auf dem Trackpad bleiben stufenlos.

use egui::{Context, Event, Id, MouseWheelUnit, RawInput};

pub(super) fn install(ctx: &Context) {
    ctx.add_plugin(Notch);
}

struct Notch;

fn id(viewport: egui::ViewportId) -> Id {
    Id::unique(("Rasten des Mausrads", viewport))
}

impl egui::Plugin for Notch {
    fn debug_name(&self) -> &'static str {
        "Zoom je Raste"
    }

    fn input_hook(&mut self, ctx: &Context, input: &mut RawInput) {
        let mut n = 0.0;
        for e in &mut input.events {
            if let Event::MouseWheel { unit: MouseWheelUnit::Line, delta, modifiers, .. } = e {
                if modifiers.command && !modifiers.alt && !modifiers.shift && delta.y != 0.0 {
                    n += delta.y;
                    // für alles, was nur einen Faktor kennt, etwa die Zeitskala
                    *e = Event::Zoom(1.1_f32.powf(delta.y));
                }
            }
        }
        ctx.data_mut(|d| d.insert_temp(id(input.viewport_id), n));
    }
}

/// Der Zoom nach den Rasten dieses Bilds, wenn das Rad mit Strg gedreht wurde.
pub(super) fn zoomed(ctx: &Context, zoom: f32) -> Option<f32> {
    let n: f32 = ctx.data(|d| d.get_temp(id(ctx.viewport_id()))).filter(|n| *n != 0.0)?;
    let new = zoom + n * 0.1;
    // ganze Rasten treffen glatte Stufen: von 87 % auf 90 %, dann 100 %
    let new = if n.fract() != 0.0 {
        new
    } else if n > 0.0 {
        ((zoom * 10.0 + 0.01).floor() + n) / 10.0
    } else {
        ((zoom * 10.0 - 0.01).ceil() + n) / 10.0
    };
    Some(new.max(0.01))
}

#[cfg(test)]
mod tests {
    use super::super::surfaces::start;
    use super::*;
    use egui::{pos2, vec2, Modifiers, MouseWheelSource, TouchPhase};

    #[test]
    fn a_notch_is_ten_percent() {
        let mut p = start(|_| {});
        let at = pos2(500.0, 600.0);
        p.frames(vec![Event::PointerMoved(at)], 4);
        let mut turn = |from: f32, y: f32| {
            p.app.zoom = from;
            let modifiers = Modifiers { ctrl: !cfg!(target_os = "macos"), mac_cmd: cfg!(target_os = "macos"), command: true, ..Modifiers::NONE };
            p.frames(vec![Event::MouseWheel { unit: MouseWheelUnit::Line, delta: vec2(0.0, y), phase: TouchPhase::Move, source: MouseWheelSource::Wheel, modifiers }], 12);
            (p.app.zoom * 100.0).round()
        };
        assert_eq!(turn(1.0, 1.0), 110.0);
        assert_eq!(turn(1.0, -1.0), 90.0);
        assert_eq!(turn(1.0, 3.0), 130.0);
        assert_eq!(turn(0.87, 1.0), 90.0);
        assert_eq!(turn(0.87, -1.0), 80.0);
        assert_eq!(turn(1.1, 1.0), 120.0);
    }
}
