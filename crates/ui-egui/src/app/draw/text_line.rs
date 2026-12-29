//! Zeichenabstand und Großbuchstaben beim Messen und Zeichnen, Linien unter dem Text.

use super::*;
use mindfrei_core::look::{letter_spacing, Caps, Underline};

thread_local! {
    static CURRENT: std::cell::Cell<Lettering> = const { std::cell::Cell::new(Lettering { spacing: 0.0, caps: None }) };
}

/// Wie die Zeichen eines Punkts gesetzt werden
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Lettering {
    /// Zusätzlicher Abstand zwischen den Zeichen als Anteil der Schriftgröße, gilt so in jedem Zoom
    pub spacing: f32,
    pub caps: Option<Caps>,
}

/// Solange der Wert lebt, wird Text so gemessen und gezeichnet.
pub struct Spaced(Lettering);

impl Spaced {
    pub fn new(l: Lettering) -> Spaced {
        Spaced(CURRENT.with(|c| c.replace(l)))
    }
}

impl Drop for Spaced {
    fn drop(&mut self) {
        CURRENT.with(|c| c.set(self.0));
    }
}

pub fn current_lettering() -> Lettering {
    CURRENT.with(|c| c.get())
}

pub fn current_spacing() -> f32 {
    current_lettering().spacing
}

/// Zeichenabstand und Großbuchstaben eines Punkts; so eng, dass sich Zeichen ganz überdecken, wird
/// es nie.
pub fn node_lettering(map: &Map, id: NodeId, depth: usize) -> Lettering {
    let n = &map.nodes[id];
    let pt = letter_spacing(n);
    Lettering { spacing: if pt == 0.0 { 0.0 } else { (pt / node_font(map, id, depth).max(1.0)).max(-0.25) }, caps: mindfrei_core::look::caps(n) }
}

/// Derselbe Text in Kapitälchen oder Großbuchstaben, auf derselben Grundlinie. Die Zahl der Zeichen
/// bleibt, Schreibmarke und Auswahl passen also weiter.
pub fn with_caps(ctx: &egui::Context, job: egui::text::LayoutJob, caps: Option<Caps>) -> egui::text::LayoutJob {
    let Some(caps) = caps else { return job };
    let mut out = egui::text::LayoutJob { text: String::new(), sections: Vec::new(), ..job.clone() };
    for s in &job.sections {
        let text = &job.text[s.byte_range.start.0..s.byte_range.end.0];
        if text.is_empty() {
            out.append("", s.leading_space, s.format.clone());
        }
        for (i, (piece, small)) in caps.pieces(text).into_iter().enumerate() {
            let mut format = s.format.clone();
            if small {
                format.font_id.size *= Caps::SMALL;
                format.line_height = Some(small_line(ctx, &s.format.font_id));
            }
            out.append(&piece, if i == 0 { s.leading_space } else { 0.0 }, format);
        }
    }
    out
}

/// Zeilenhöhe, mit der egui die kleineren Buchstaben neben großen auf deren Grundlinie stellt.
fn small_line(ctx: &egui::Context, font: &egui::FontId) -> f32 {
    let g = ctx.fonts_mut(|f| f.layout_no_wrap("x".into(), font.clone(), Color32::WHITE));
    let Some(x) = g.rows.first().and_then(|r| r.glyphs.first()) else { return font.size };
    (2.0 - Caps::SMALL) * x.font_height - 2.0 * (1.0 - Caps::SMALL) * x.font_ascent
}

/// Linie durch den Text von `x.0` bis `x.1`; `y`: Oberkante der Zeile.
pub fn paint_strike(pen: &mut dyn Pen, s: mindfrei_core::look::Strike, x: (f32, f32), y: f32, size: f32, col: Color32) {
    let th = (size / 14.0).max(0.8);
    let y = y + size * 0.62;
    let mut line = |y: f32, w: f32| pen.polyline(&[pos2(x.0, y), pos2(x.1, y)], w, col, false);
    if s == mindfrei_core::look::Strike::Single || size < TEXT_BAR_BELOW {
        return line(y, th);
    }
    line(y - th * 1.1, th * 0.8);
    line(y + th * 1.1, th * 0.8);
}

/// Linie unter Text der Größe `size` (am Bildschirm) von `x.0` bis `x.1` auf der Höhe `y`.
pub fn paint_underline(pen: &mut dyn Pen, u: Underline, x: (f32, f32), y: f32, size: f32, col: Color32) {
    let th = (size / 14.0).max(0.8);
    let mut line = |a: f32, b: f32, y: f32, w: f32| pen.polyline(&[pos2(a, y), pos2(b, y)], w, col, false);
    // unlesbar klein: Muster wären nur noch grau
    if size < TEXT_BAR_BELOW {
        return line(x.0, x.1, y, th);
    }
    // Längen der Striche und Lücken in Strichstärken; runde Enden ragen im Export etwas hinaus
    let pattern: &[(f32, f32)] = match u {
        Underline::Single | Underline::Words => return line(x.0, x.1, y, th),
        Underline::Thick => return line(x.0, x.1, y + th * 0.5, th * 2.0),
        Underline::Double => {
            line(x.0, x.1, y - th * 0.3, th * 0.8);
            return line(x.0, x.1, y + th * 1.7, th * 0.8);
        }
        Underline::Wavy => {
            let (step, high) = (th * 1.1, th * 1.3);
            let n = ((x.1 - x.0) / step).ceil().max(1.0) as usize;
            let pts: Vec<Pos2> = (0..=n)
                .map(|i| {
                    let at = (i as f32 * step).min(x.1 - x.0);
                    pos2(x.0 + at, y + th * 0.6 + (at / step * std::f32::consts::FRAC_PI_3).sin() * high)
                })
                .collect();
            return pen.polyline(&pts, th * 0.8, col, false);
        }
        Underline::Dotted => &[(0.0, 2.6)],
        Underline::Dashed => &[(4.0, 3.0)],
        Underline::LongDash => &[(9.0, 4.0)],
        Underline::DotDash => &[(6.0, 3.0), (0.0, 3.0)],
        Underline::DotDotDash => &[(6.0, 3.0), (0.0, 3.0), (0.0, 3.0)],
    };
    let (mut at, end) = (x.0, x.1);
    for (dash, gap) in pattern.iter().cycle() {
        if at >= end {
            break;
        }
        if *dash == 0.0 {
            pen.circle(pos2(at + th * 0.7, y), th * 0.7, col, None);
            at += th * (0.4 + gap);
        } else {
            pen.polyline(&[pos2(at, y), pos2((at + th * dash).min(end), y)], th, col, false);
            at += th * (dash + gap);
        }
    }
}

/// Wo die Wörter einer Zeile stehen; `width` misst einen Zeilenanfang.
pub fn word_spans(line: &str, width: &dyn Fn(&str) -> f32) -> Vec<(f32, f32)> {
    let mut out = Vec::new();
    let mut at = 0;
    for w in line.split_inclusive(' ') {
        let word = w.trim_end();
        if !word.is_empty() {
            out.push((if at == 0 { 0.0 } else { width(&line[..at]) }, width(&line[..at + word.len()])));
        }
        at += w.len();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_stays_under_its_text() {
        struct None_;
        impl Images for None_ {
            fn size(&self, _: &str) -> Option<(f32, f32)> {
                None
            }
        }
        let mut seen = std::collections::HashSet::new();
        for u in Underline::ALL {
            let mut pen = SvgPen { out: String::new(), images: &None_, size: None };
            paint_underline(&mut pen, u, (10.0, 90.0), 50.0, 14.0, Color32::BLACK);
            let xs: Vec<f32> = pen.out.split("points=\"").skip(1).flat_map(|p| p.split('"').next().unwrap_or("").split(' ')).filter_map(|p| p.split(',').next()?.parse().ok()).collect();
            assert!(xs.iter().all(|x| (9.9..=90.1).contains(x)), "{u:?}: {xs:?}");
            seen.insert(pen.out);
        }
        // „Nur Wörter“ zeichnet dieselbe Linie, nur je Wort
        assert_eq!(seen.len(), Underline::ALL.len() - 1);
        // der Abstand steht im Export und gilt nur, solange er gesetzt ist
        let mut pen = SvgPen { out: String::new(), images: &None_, size: None };
        {
            let _spaced = Spaced::new(Lettering { spacing: 0.1, caps: None });
            pen.text(Pos2::ZERO, Align2::LEFT_TOP, "ab", 20.0, false, Color32::BLACK);
        }
        assert!(pen.out.contains("letter-spacing=\"2.00\"") && current_spacing() == 0.0, "{}", pen.out);
        let w = |s: &str| s.chars().count() as f32;
        assert_eq!(word_spans("ab  c d", &w), [(0.0, 2.0), (4.0, 5.0), (6.0, 7.0)]);
    }

    #[test]
    fn caps_share_one_baseline_and_keep_every_letter() {
        let ctx = egui::Context::default();
        crate::app::install_fonts(&ctx, None);
        ctx.run_ui(egui::RawInput::default(), |_| {}).textures_delta.clear();
        let font = egui::FontId::new(40.0, family(false));
        let set = |text: &str, caps| {
            let format = egui::TextFormat { font_id: font.clone(), ..Default::default() };
            let job = with_caps(&ctx, egui::text::LayoutJob::single_section(text.into(), format), caps);
            ctx.fonts_mut(|f| f.layout_job(job))
        };
        let (plain, small, all) = (set("Straße ıx", None), set("Straße ıx", Some(Caps::Small)), set("Straße ıx", Some(Caps::All)));
        assert!(small.size().x < all.size().x && plain.size().x < all.size().x);
        assert!((small.size().y - plain.size().y).abs() < 1.0, "{} {}", small.size().y, plain.size().y);
        assert_eq!((small.text(), all.text()), ("STRAßE IX", "STRAßE IX"));
        let line = small.rows[0].glyphs[0].pos.y;
        assert!(small.rows[0].glyphs.len() == 9 && small.rows[0].glyphs.iter().all(|g| (g.pos.y - line).abs() < 0.6), "{line} {:?}", small.rows[0].glyphs.iter().map(|g| g.pos.y).collect::<Vec<_>>());
        // nur kleine Buchstaben: `paint_text` rückt sie um die fehlende Höhe nach unten
        let low = set("abc", Some(Caps::Small));
        assert!((low.rows[0].glyphs[0].pos.y + plain.size().y - low.size().y - plain.rows[0].glyphs[0].pos.y).abs() < 0.8);
        let mut pen = SvgPen { out: String::new(), images: &NoImages, size: None };
        let _caps = Spaced::new(Lettering { spacing: 0.0, caps: Some(Caps::Small) });
        pen.text(Pos2::ZERO, Align2::LEFT_TOP, "A & b", 20.0, false, Color32::BLACK);
        assert!(pen.out.contains(">A &amp; <tspan font-size=\"16.00\">B</tspan></text>"), "{}", pen.out);
    }

    /// Gemessen wird so breit, wie gezeichnet wird: Abstand zwischen den Zeichen, nicht dahinter.
    #[test]
    fn spacing_widens_topic_and_lines() {
        let mut m = Map::new("Mitte");
        let a = m.add_child(m.root, "abcdefghij klmnop");
        let mut app = crate::app::headless::app(m);
        let ctx = app.ctx.clone().unwrap();
        let look = |app: &mut crate::app::Mindfrei| {
            let mut got = (0.0, 0);
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1500.0, 900.0))), ..Default::default() };
            ctx.run_ui(input, |ui| {
                let (lines, layout) = app.cached_layout(ui.painter(), 0);
                got = (layout.get(a).unwrap().rect.w, lines.get(&a).unwrap().len());
            })
            .textures_delta
            .clear();
            got
        };
        let (w, n) = look(&mut app);
        app.s.execute("node.font", serde_json::json!({"id": a, "letterSpacing": 1})).unwrap();
        let wide = look(&mut app);
        assert!(n == 1 && wide.1 == 1 && (wide.0 - w - 16.0).abs() < 1.5, "{w} {wide:?}");
        app.s.execute("node.font", serde_json::json!({"id": a, "letterSpacing": 20})).unwrap();
        assert!(look(&mut app).1 > 1, "weiter gesetzter Text bricht um");
    }
}
