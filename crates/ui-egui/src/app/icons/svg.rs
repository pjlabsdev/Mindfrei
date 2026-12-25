use super::{svg_name, Icon};
use egui::{pos2, Color32, Painter, Rect, TextureHandle, TextureOptions};
use resvg::{tiny_skia, usvg};
use std::collections::HashMap;

include!("../ui_svgs.rs");

/// Name, Kantenlänge und Strichstärke in Bildpunkten, Farbe, einfarbig
type Key = (&'static str, u32, u32, [u8; 4], bool);

#[derive(Default, Clone)]
struct Cache(HashMap<Key, Option<TextureHandle>>);

fn hex(c: Color32) -> String {
    format!("#{:02x}{:02x}{:02x}", c.r(), c.g(), c.b())
}

/// Farben der Symboldateien und ihre Gegenstücke auf dunklem Grund: Linien heller, Flächen dunkler,
/// beides wie in Word.
const ON_DARK: [(&str, &str); 10] = [
    ("#1E6FD9", "#6FB3F2"),
    ("#8CBDF0", "#2B62A8"),
    ("#C77712", "#F2B765"),
    ("#F2BE6E", "#C98A2B"),
    ("#9A3FB0", "#D793E6"),
    ("#E0A6EC", "#8A3D9B"),
    ("#3A8F46", "#7FD08C"),
    ("#C8372D", "#E8645A"),
    ("#E9857C", "#A8322A"),
    // dunkles Papier: in beiden Fassungen dunkel
    ("#3B4656", "#14181E"),
];

/// Setzt die Textfarbe ein und wählt die Akzente für hellen oder dunklen Grund (an der Textfarbe zu
/// erkennen); `mono` färbt alles in der Textfarbe (deaktiviert, auf gefüllten Knöpfen).
fn colored(svg: &str, c: Color32, mono: bool) -> String {
    let mut s = svg.to_string();
    if mono {
        for (i, _) in svg.match_indices("fill=\"#") {
            if let Some(v) = svg.get(i + 6..i + 13) {
                // Flächen nur angedeutet, sonst verschwinden die Linien darin
                s = s.replace(&format!("fill=\"{v}\""), &format!("fill=\"{}\" fill-opacity=\"0.3\"", hex(c)));
            }
        }
        for (i, _) in svg.match_indices("stroke=\"#") {
            if let Some(v) = svg.get(i + 8..i + 15) {
                s = s.replace(&format!("stroke=\"{v}\""), "stroke=\"currentColor\"");
            }
        }
    } else if u32::from(c.r()) + u32::from(c.g()) + u32::from(c.b()) > 3 * 128 {
        for (light, dark) in ON_DARK {
            s = s.replace(light, dark);
        }
    }
    s.replace("currentColor", &hex(c))
}

/// Strichstärke in Bildpunkten: rund 1 Punkt breit, egal wie groß das Symbol ist, und immer ganze
/// Bildpunkte. `w` ist die Angabe in der Datei (1 = normal), `scale` Bildpunkte je Punkt.
fn stroke_px(w: f32, scale: f32) -> f32 {
    (w * scale).round().max(1.0)
}

/// Legt waagrechte und senkrechte Strecken auf ganze Bildpunkte (`half`: auf deren Mitte, für
/// Striche ungerader Stärke), damit sie scharf bleiben.
fn snapped(path: &tiny_skia::Path, half: bool) -> tiny_skia::Path {
    use tiny_skia::PathSegment as S;
    let off = if half { 0.5 } else { 0.0 };
    let snap = |v: f32| (v - off).round() + off;
    let (mut xs, mut ys) = (Vec::new(), Vec::new());
    let (mut at, mut start) = (tiny_skia::Point::zero(), tiny_skia::Point::zero());
    for s in path.segments() {
        let mut straight = |a: tiny_skia::Point, b: tiny_skia::Point| {
            if (a.x - b.x).abs() < 0.01 && (a.y - b.y).abs() > 0.01 {
                xs.push(a.x);
            } else if (a.y - b.y).abs() < 0.01 {
                ys.push(a.y);
            }
        };
        match s {
            S::MoveTo(p) => (at, start) = (p, p),
            S::LineTo(p) => {
                straight(at, p);
                at = p;
            }
            S::QuadTo(_, p) | S::CubicTo(_, _, p) => at = p,
            S::Close => straight(at, start),
        }
    }
    let on = |list: &[f32], v: f32| if list.iter().any(|x| (x - v).abs() < 0.01) { snap(v) } else { v };
    let mut b = tiny_skia::PathBuilder::new();
    for s in path.segments() {
        let f = |p: tiny_skia::Point| tiny_skia::Point::from_xy(on(&xs, p.x), on(&ys, p.y));
        match s {
            S::MoveTo(p) => b.move_to(f(p).x, f(p).y),
            S::LineTo(p) => b.line_to(f(p).x, f(p).y),
            S::QuadTo(q, p) => b.quad_to(f(q).x, f(q).y, f(p).x, f(p).y),
            S::CubicTo(q, r, p) => b.cubic_to(f(q).x, f(q).y, f(r).x, f(r).y, f(p).x, f(p).y),
            S::Close => b.close(),
        }
    }
    b.finish().unwrap_or_else(|| path.clone())
}

fn paint_of(p: &usvg::Paint, opacity: f32) -> tiny_skia::Paint<'static> {
    let mut out = tiny_skia::Paint { anti_alias: true, ..Default::default() };
    if let usvg::Paint::Color(c) = p {
        out.set_color_rgba8(c.red, c.green, c.blue, (opacity * 255.0).round() as u8);
    }
    out
}

fn draw(g: &usvg::Group, to: tiny_skia::Transform, scale: f32, pm: &mut tiny_skia::Pixmap) {
    for node in g.children() {
        match node {
            usvg::Node::Group(g) => draw(g, to, scale, pm),
            usvg::Node::Path(p) => {
                let Some(path) = p.data().clone().transform(to.pre_concat(p.abs_transform())) else { continue };
                let w = p.stroke().map(|s| stroke_px(s.width().get(), scale));
                let path = snapped(&path, w.is_some_and(|w| w as u32 % 2 == 1));
                if let Some(f) = p.fill() {
                    pm.fill_path(&path, &paint_of(f.paint(), f.opacity().get()), tiny_skia::FillRule::Winding, tiny_skia::Transform::identity(), None);
                }
                if let (Some(s), Some(w)) = (p.stroke(), w) {
                    // Strichmuster auf ganze Bildpunkte: Strich so lang wie breit
                    let dash = s.dasharray().and_then(|d| tiny_skia::StrokeDash::new(d.iter().map(|v| (v * to.sx).round().max(1.0)).collect(), 0.0));
                    let st = tiny_skia::Stroke { width: w, dash, ..Default::default() };
                    pm.stroke_path(&path, &paint_of(s.paint(), s.opacity().get()), &st, tiny_skia::Transform::identity(), None);
                }
            }
            _ => {}
        }
    }
}

/// Rastert ein Symbol mit `px` Bildpunkten Kantenlänge; `scale` = Bildpunkte je Punkt am Bildschirm.
fn raster(svg: &str, px: u32, scale: f32, alpha: u8) -> Option<egui::ColorImage> {
    let tree = usvg::Tree::from_str(svg, &usvg::Options::default()).ok()?;
    let mut pm = tiny_skia::Pixmap::new(px, px)?;
    let k = px as f32 / tree.size().width();
    draw(tree.root(), tiny_skia::Transform::from_scale(k, k), scale, &mut pm);
    if alpha < 255 {
        for v in pm.data_mut() {
            *v = (u32::from(*v) * u32::from(alpha) / 255) as u8;
        }
    }
    Some(egui::ColorImage::from_rgba_premultiplied([px as usize, px as usize], pm.data()))
}

fn texture(p: &Painter, key: Key, c: Color32) -> Option<TextureHandle> {
    let ctx = p.ctx();
    let id = egui::Id::unique("ui-svg-icons");
    // am Platz nachsehen: `get_temp` gäbe je Symbol eine Kopie der ganzen Tabelle
    if let Some(t) = ctx.data_mut(|d| d.get_temp_mut_or_default::<Cache>(id).0.get(&key).cloned()) {
        return t;
    }
    let (name, px, scale, _, mono) = key;
    let svg = SVGS.iter().find(|(n, _)| *n == name).map(|(_, d)| *d);
    let tex = svg.and_then(|d| raster(&colored(d, c, mono), px, scale as f32 / 100.0, c.a())).map(|img| ctx.load_texture(format!("ui-{name}-{px}"), img, TextureOptions::LINEAR));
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
    let Some(t) = texture(p, (name, px, (ppp * 100.0).round() as u32, c.to_array(), mono), c) else { return false };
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
                assert!(raster(&colored(svg, Color32::from_rgb(40, 40, 40), mono), 20, 1.0, 255).is_some(), "{name} lässt sich nicht rastern");
            }
        }
    }

    /// Ein Strich ohne Länge ist nicht zu sehen und meldet bei jedem Start einen Fehler ins Protokoll.
    #[test]
    fn every_line_has_a_length() {
        fn lines(g: &usvg::Group, k: f32, w: f32, name: &str) {
            for node in g.children() {
                match node {
                    usvg::Node::Group(g) => lines(g, k, w, name),
                    usvg::Node::Path(p) if p.stroke().is_some() => {
                        let path = p.data().clone().transform(tiny_skia::Transform::from_scale(k, k)).unwrap();
                        let b = snapped(&path, w as u32 % 2 == 1).bounds();
                        assert!(b.width() > 0.0 || b.height() > 0.0, "{name}: Strich ohne Länge");
                    }
                    _ => {}
                }
            }
        }
        for &(name, svg) in SVGS {
            let tree = usvg::Tree::from_str(&colored(svg, Color32::BLACK, false), &usvg::Options::default()).unwrap();
            for scale in [1.0f32, 1.25, 1.5, 2.0] {
                for pt in [16.0f32, 20.0, 30.0] {
                    lines(tree.root(), (pt * scale).round() / tree.size().width(), stroke_px(1.0, scale), name);
                }
            }
        }
    }

    /// Bogen zum Ansehen: `MINDFREI_ICON_SHEET=<Ordner>` schreibt alle Symbole hell und dunkel.
    #[test]
    fn sheet() {
        let Ok(dir) = std::env::var("MINDFREI_ICON_SHEET") else { return };
        for (name, bg, fg) in [("dark", Color32::from_gray(0x33), Color32::from_gray(0xEE)), ("light", Color32::WHITE, Color32::from_gray(0x24))] {
            for (px, scale) in [(20u32, 1.0f32), (40, 2.0), (60, 2.0)] {
                let (cols, cell) = (16u32, px + px / 2);
                let rows = (SVGS.len() as u32).div_ceil(cols);
                let mut pm = tiny_skia::Pixmap::new(cols * cell, rows * cell).unwrap();
                pm.fill(tiny_skia::Color::from_rgba8(bg.r(), bg.g(), bg.b(), 255));
                for (i, (_, svg)) in SVGS.iter().enumerate() {
                    let img = raster(&colored(svg, fg, false), px, scale, 255).unwrap();
                    let data: Vec<u8> = img.pixels().iter().flat_map(|p| p.to_array()).collect();
                    let one = tiny_skia::PixmapRef::from_bytes(&data, px, px).unwrap();
                    let (x, y) = (i as u32 % cols * cell + px / 4, i as u32 / cols * cell + px / 4);
                    pm.draw_pixmap(x as i32, y as i32, one, &tiny_skia::PixmapPaint::default(), tiny_skia::Transform::identity(), None);
                }
                pm.save_png(format!("{dir}/{name}-{px}.png")).unwrap();
            }
        }
    }
}
