//! Bewegungen der Oberfläche an einer Stelle: kurz, am Anfang schnell, am Ende sanft wie in Office.
//! Ohne die Einstellung „Animationen“ gilt überall sofort der Endstand; Tests laufen so.

use egui::emath::easing;
use egui::{Context, Id, Ui};
use std::cell::Cell;

pub mod flow;
pub mod glide;
pub mod slots;

/// Dauer in Sekunden: Farbe und Häkchen, kleine Wege, Punkte und Ansicht der Map
pub const QUICK: f32 = 0.09;
pub const SHORT: f32 = 0.16;
pub const LONG: f32 = 0.24;

thread_local! {
    static ON: Cell<bool> = const { Cell::new(false) };
}

pub fn set(on: bool) {
    ON.set(on);
}

pub fn on() -> bool {
    ON.get()
}

fn time(secs: f32) -> f32 {
    if on() { secs } else { 0.0 }
}

/// Verlauf einer Bewegung: schneller Beginn, sanftes Ende.
pub fn ease(t: f32) -> f32 {
    easing::cubic_out(t.clamp(0.0, 1.0))
}

/// Blendet zwischen aus (0) und an (1).
pub fn flag(ctx: &Context, id: Id, on: bool, secs: f32) -> f32 {
    ctx.animate_bool_with_time_and_easing(id, on, time(secs), easing::quadratic_out)
}

/// Zahl, die ihrem neuen Wert nachläuft.
pub fn value(ctx: &Context, id: Id, v: f32, secs: f32) -> f32 {
    ctx.animate_value_with_time(id, v, time(secs))
}

/// Fortschritt (0 bis 1), seit sich `key` zuletzt geändert hat; beim ersten Mal gleich fertig.
pub fn since<T: Clone + PartialEq + Send + Sync + 'static>(ctx: &Context, id: Id, key: &T, secs: f32) -> f32 {
    let now = ctx.input(|i| i.time);
    let last: Option<(T, f64)> = ctx.data(|d| d.get_temp(id));
    let start = match last {
        Some((k, t)) if k == *key => t,
        old => {
            let start = if old.is_some() && on() { now } else { f64::NEG_INFINITY };
            ctx.data_mut(|d| d.insert_temp(id, (key.clone(), start)));
            start
        }
    };
    progress(ctx, start, secs)
}

/// Fortschritt (0 bis 1) einer Bewegung, die bei `start` begann; hält die Bilder am Laufen.
pub fn progress(ctx: &Context, start: f64, secs: f32) -> f32 {
    if !on() || !start.is_finite() {
        return 1.0;
    }
    let (now, dt) = ctx.input(|i| (i.time, i.predicted_dt));
    let t = (((now - start) as f32 + dt * 0.5) / secs.max(0.001)).clamp(0.0, 1.0);
    if t < 1.0 {
        ctx.request_repaint();
    }
    ease(t)
}

/// Inhalt, der nach einem Wechsel von `key` weich erscheint (Register, Seiten, Ansichten).
pub fn appear<T: Clone + PartialEq + Send + Sync + 'static>(ui: &mut Ui, id: Id, key: &T, secs: f32) {
    let t = since(ui.ctx(), id, key, secs);
    if t < 1.0 {
        ui.multiply_opacity(t);
    }
}

#[cfg(test)]
mod tests;
