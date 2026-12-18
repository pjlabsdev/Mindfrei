use super::{svg_name, Icon};
use egui::{pos2, Color32, Painter, Rect, TextureHandle, TextureOptions};
use std::collections::HashMap;

include!("../ui_svgs.rs");

type Key = (&'static str, u32, [u8; 4], bool);

#[derive(Default, Clone)]
struct Cache(HashMap<Key, Option<TextureHandle>>);

fn hex(c: Color32) -> String {
    format!("#{:02x}{:02x}{:02x}", c.r(), c.g(), c.b())
}

/// Setzt die Textfarbe ein; `mono` färbt auch alle Akzente in der Textfarbe (deaktiviert).
fn colored(svg: &str, c: Color32, mono: bool) -> String {
    let mut s = svg.replace("currentColor", &hex(c));
    if mono {
        for (i, _) in svg.match_indices("=\"#") {
            if let Some(v) = svg.get(i + 2..i + 9) {
                s = s.replace(v, &hex(c));
            }
        }
    }
    if c.a() < 255 && !s.contains("opacity=\"0.") {
        s = s.replacen("<svg ", &format!("<svg opacity=\"{:.3}\" ", c.a() as f32 / 255.0), 1);
    }
    s
}

fn raster(svg: &str, px: u32) -> Option<egui::ColorImage> {
    let tree = resvg::usvg::Tree::from_str(svg, &resvg::usvg::Options::default()).ok()?;
    let mut pm = resvg::tiny_skia::Pixmap::new(px, px)?;
    let sz = tree.size();
    let t = resvg::tiny_skia::Transform::from_scale(px as f32 / sz.width(), px as f32 / sz.height());
    resvg::render(&tree, t, &mut pm.as_mut());
    Some(egui::ColorImage::from_rgba_premultiplied([px as usize, px as usize], pm.data()))
}

fn texture(p: &Painter, key: Key, c: Color32) -> Option<TextureHandle> {
    let ctx = p.ctx();
    let id = egui::Id::unique("ui-svg-icons");
    if let Some(t) = ctx.data(|d| d.get_temp::<Cache>(id).and_then(|m| m.0.get(&key).cloned())) {
        return t;
    }
    let (name, px, _, mono) = key;
    let svg = SVGS.iter().find(|(n, _)| *n == name).map(|(_, d)| *d);
    let tex = svg.and_then(|d| raster(&colored(d, c, mono), px)).map(|img| ctx.load_texture(format!("ui-{name}-{px}"), img, TextureOptions::LINEAR));
    ctx.data_mut(|d| {
        d.get_temp_mut_or_default::<Cache>(id).0.insert(key, tex.clone());
    });
    tex
}

/// Zeichnet das Symbol; `false`, wenn es keins gibt.
pub(super) fn paint(p: &Painter, r: Rect, icon: Icon, c: Color32, accent: Color32) -> bool {
    let Some(name) = svg_name(icon) else { return false };
    let ppp = p.ctx().pixels_per_point();
    let px = (r.width() * ppp).round().max(1.0) as u32;
    // auf ganze Bildpunkte legen, damit die Linien scharf bleiben
    let min = pos2((r.min.x * ppp).round() / ppp, (r.min.y * ppp).round() / ppp);
    let rr = Rect::from_min_size(min, egui::vec2(px as f32 / ppp, px as f32 / ppp));
    // deaktiviert: Aufrufer gibt Text- und Akzentfarbe gleich, dann ganz in dieser Farbe
    let mono = c == accent;
    let Some(t) = texture(p, (name, px, c.to_array(), mono), c) else { return false };
    p.image(t.id(), rr, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_icon_renders() {
        for &(name, svg) in SVGS {
            for mono in [false, true] {
                assert!(raster(&colored(svg, Color32::from_rgb(40, 40, 40), mono), 20).is_some(), "{name} lässt sich nicht rastern");
            }
        }
    }
}
