//! Bild eines Punkts mit Schatten, Form und Rahmen.

use super::*;
use mindfrei_core::imaging::{self, Frame, Fx};

/// Umriss einer Bildform (geschlossen, erster Punkt am Ende wiederholt).
pub fn image_outline(r: Rect, shape: &str) -> Vec<Pos2> {
    let corner = |c: Pos2, rx: f32, ry: f32, from: f32, n: usize| (0..=n).map(move |i| {
        let a = (from + 90.0 * i as f32 / n as f32).to_radians();
        c + vec2(rx * a.cos(), ry * a.sin())
    });
    let mut pts: Vec<Pos2> = match shape {
        "ellipse" => (0..4).flat_map(|q| corner(r.center(), r.width() / 2.0, r.height() / 2.0, q as f32 * 90.0, 16)).collect(),
        "rounded" => {
            let c = imaging::CORNER * r.width().min(r.height());
            let i = r.shrink(c);
            [i.right_bottom(), i.left_bottom(), i.left_top(), i.right_top()].into_iter().enumerate().flat_map(|(q, at)| corner(at, c, c, q as f32 * 90.0, 8)).collect()
        }
        _ => vec![r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()],
    };
    pts.dedup_by(|a, b| a.distance(*b) < 0.01);
    if let Some(p) = pts.first().copied() {
        pts.push(p);
    }
    pts
}

/// Zeichnet das Bild `key` des Punkts `n` in `r`: Schatten, Bild mit Korrekturen, Rahmen.
pub fn node_image(pen: &mut dyn Pen, r: Rect, key: &str, n: &crate::model::Node, z: f32) {
    // im Browser fehlt die Bildberechnung: dort steht das Bild unverändert, statt zu verschwinden
    let web = cfg!(target_arch = "wasm32");
    let fx = if web { Fx::default() } else { Fx::of(n) };
    let frame = Frame::of(n);
    if frame.shadow && !web {
        let long = r.width().max(r.height());
        let shadow = Fx { shape: fx.shape, soft: fx.soft, transparency: fx.transparency, shadow: true, ..Fx::default() };
        pen.image(r.expand(imaging::SHADOW_PAD * long).translate(vec2(0.018, 0.03) * long), &shadow.key(key));
    }
    pen.image(r, &fx.key(key));
    if frame.width > 0.0 {
        let c = parse_hex(&frame.color).unwrap_or(Color32::DARK_GRAY);
        let w = (frame.width * z).min(r.width().min(r.height()) / 2.0);
        // Linie ganz innerhalb des Bilds, damit sie den Text daneben nicht berührt
        let inner = r.shrink(w / 2.0);
        if fx.shape == "rect" && frame.dash == "solid" {
            // vier Balken statt einer Linie: im Export genauso scharf und innen wie am Bildschirm
            for (a, b) in [(r.left_top(), pos2(r.right(), r.top() + w)), (pos2(r.left(), r.bottom() - w), r.right_bottom()), (pos2(r.left(), r.top() + w), pos2(r.left() + w, r.bottom() - w)), (pos2(r.right() - w, r.top() + w), pos2(r.right(), r.bottom() - w))] {
                pen.rect(Rect::from_min_max(a, b), 0.0, c, None);
            }
        } else {
            pen.polyline(&image_outline(inner, fx.shape), w, c, frame.dash == "dashed");
        }
    }
}
