//! Ladesymbol nach System: macOS zwölf Speichen, die nacheinander aufleuchten;
//! Windows 11 ein Ring in der Akzentfarbe, dessen Bogen wächst und schrumpft;
//! GNOME ein drehender Bogen in Textfarbe über einem blassen Ring; KDE ein drehender Bogen
//! in der Akzentfarbe.

use super::Look;
use crate::app::ribbon::Tok;
use egui::{pos2, vec2, Color32, Pos2, Response, Sense, Shape, Stroke, Ui};
use std::f32::consts::TAU;

fn arc(c: Pos2, r: f32, from: f32, len: f32) -> Vec<Pos2> {
    let n = ((len.abs() / TAU) * 48.0).ceil().max(2.0) as usize;
    (0..=n).map(|i| {
        let a = from + len * i as f32 / n as f32;
        pos2(c.x + r * a.cos(), c.y + r * a.sin())
    }).collect()
}

/// Zeichnet das Ladesymbol (Durchmesser `size`) und hält die Anzeige in Bewegung.
pub fn spinner(ui: &mut Ui, size: f32) -> Response {
    let look = Look::system();
    let k = Tok::palette(ui.visuals().dark_mode);
    let (rect, resp) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    if !ui.is_rect_visible(rect) {
        return resp;
    }
    ui.ctx().request_repaint();
    let t = ui.input(|i| i.time) as f32;
    let c = rect.center();
    let r = size / 2.0;
    let p = ui.painter();
    match look {
        Look::Mac => {
            // eine Umdrehung pro Sekunde in zwölf Schritten
            let step = (t * 12.0).floor() as i32;
            let base = if k.dark { Color32::WHITE } else { Color32::BLACK };
            for i in 0..12 {
                let a = i as f32 / 12.0 * TAU - TAU / 4.0;
                let age = (step - i).rem_euclid(12) as f32;
                let alpha = 1.0 - age / 12.0 * 0.8;
                let d = vec2(a.cos(), a.sin());
                p.line_segment([c + d * r * 0.45, c + d * r * 0.92], Stroke::new(size * 0.09, base.gamma_multiply(alpha * 0.75)));
            }
        }
        Look::Windows => {
            let w = (size * 0.11).max(2.0);
            let rr = r - w / 2.0;
            let phase = (t * 0.9).fract();
            let len = TAU * (0.08 + 0.62 * (phase * TAU).sin().abs());
            let from = t * 5.0;
            p.add(Shape::line(arc(c, rr, from, len), Stroke::new(w, k.accent)));
        }
        Look::Gnome => {
            let w = (size * 0.12).max(2.0);
            let rr = r - w / 2.0;
            let fg = ui.visuals().text_color();
            p.circle_stroke(c, rr, Stroke::new(w, fg.gamma_multiply(0.15)));
            p.add(Shape::line(arc(c, rr, t * 4.2, TAU * 0.3), Stroke::new(w, fg.gamma_multiply(0.85))));
        }
        Look::Kde => {
            let w = (size * 0.1).max(2.0);
            let rr = r - w / 2.0;
            p.add(Shape::line(arc(c, rr, t * 5.0, TAU * 0.6), Stroke::new(w, k.accent)));
        }
    }
    resp
}
