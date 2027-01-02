//! Wasserzeichen hinter der Map: einmal groß auf jedem Blatt (schräg oder waagrecht) oder klein über
//! die ganze Fläche wiederholt.

use super::*;
use egui::Vec2;
use mindfrei_core::watermark::{Lie, WatermarkLook};

/// Schriftgröße, mit der Breiten gemessen werden und die beim Wiederholen gilt
const UNIT: f32 = 40.0;
/// So breit gilt eine Folie für die Schriftgröße in pt: A4 quer
const SLIDE_PT: f32 = 842.0;
/// Mehr Blätter bekommen kein eigenes Wasserzeichen (sehr weit gezogene Maps)
const MAX_SHEETS: usize = 400;

/// Farbe samt Deckkraft: Grau aus der Textfarbe oder die gewählte Farbe.
fn ink(look: &WatermarkLook, theme: &Theme) -> Color32 {
    match look.color.as_deref().and_then(parse_hex) {
        Some(c) => c.gamma_multiply(if look.solid { 1.0 } else { 0.4 }),
        None => theme.text.gamma_multiply(if look.solid { 0.25 } else { 0.12 }),
    }
}

/// Schriftgröße, bei der ein Text der Breite `w` und Höhe `h` (bei Größe 1), um `a` gedreht, in
/// `area` passt.
fn fitting(area: Vec2, w: f32, h: f32, a: f32) -> f32 {
    let (s, c) = (a.abs().sin(), a.abs().cos());
    (area.x * 0.9 / (w * c + h * s)).min(area.y * 0.9 / (w * s + h * c))
}

/// Text klein und versetzt über die ganze Fläche.
fn tiled(pen: &mut dyn Pen, text_w: &dyn Fn(&str, f32, bool) -> f32, area: Rect, unit: f32, text: &str, look: &WatermarkLook, theme: &Theme) {
    let pt = look.size.unwrap_or(UNIT);
    let step = vec2((text_w(text, pt, true) + 3.0 * pt) * unit, 3.75 * pt * unit).max(vec2(40.0, 10.0));
    let col = ink(look, theme);
    let mut y = area.top() + step.y / 2.0;
    for row in 0..60 {
        if y >= area.bottom() {
            break;
        }
        let mut x = area.left() + if row % 2 == 0 { 0.0 } else { step.x / 2.0 };
        while x < area.right() {
            pen.text(pos2(x, y), Align2::LEFT_CENTER, text, pt * unit, true, col);
            x += step.x;
        }
        y += step.y;
    }
}

/// Wasserzeichen auf eine Fläche (Blatt oder ganze Map); `unit` = Bildpunkte je pt.
pub fn watermark_on(pen: &mut dyn Pen, text_w: &dyn Fn(&str, f32, bool) -> f32, sheet: Rect, unit: f32, text: &str, look: &WatermarkLook, theme: &Theme) {
    if look.lie == Lie::Tiled {
        return tiled(pen, text_w, sheet, unit, text, look, theme);
    }
    let a = if look.lie == Lie::Diagonal { -(sheet.height() / sheet.width().max(1.0)).atan().min(std::f32::consts::FRAC_PI_4) } else { 0.0 };
    let w = (text_w(text, UNIT, true) / UNIT).max(0.1);
    let size = look.size.map_or_else(|| fitting(sheet.size(), w, 1.2, a), |s| s * unit);
    pen.text_turned(sheet.center(), text, size, (true, false), ink(look, theme), a.to_degrees());
}

impl Scene<'_> {
    pub(super) fn watermark(&self, pen: &mut dyn Pen) {
        let st = &self.map.style;
        let Some(text) = st.watermark.as_deref() else { return };
        let look = &st.watermark_look;
        if let Some(slide) = self.show.slide {
            return watermark_on(pen, self.text_w, slide, slide.width() / SLIDE_PT, text, look, self.theme);
        }
        if look.lie == Lie::Tiled {
            // läuft über alle Blätter durch
            let area = self.r(&self.layout.bounds).expand(40.0 * self.z);
            return watermark_on(pen, self.text_w, area, self.z, text, look, self.theme);
        }
        for (sheet, unit) in self.watermark_sheets() {
            watermark_on(pen, self.text_w, sheet, unit, text, look, self.theme);
        }
    }

    /// Blätter der Arbeitsfläche, ohne Blatt die Map selbst; dazu Bildpunkte je pt.
    fn watermark_sheets(&self) -> Vec<(Rect, f32)> {
        let s = match self.show.paper {
            Some(s) => *s,
            None => {
                let page = self.map.style.page.as_deref().map(crate::page::PageSetup::decode).filter(|p| p.canvas);
                let Some(page) = page else { return vec![(self.r(&self.layout.bounds).expand(40.0 * self.z), self.z)] };
                // dieselbe Fläche wie beim Setzen der Blätter: auch Bögen und Sprechblasen zählen
                let e = self.extent();
                let e = if e.is_positive() { e } else { self.r(&self.layout.bounds) };
                let at = (e.min - self.origin) / self.z;
                page.sheets((at.x, at.y, e.width() / self.z, e.height() / self.z))
            }
        };
        let unit = self.z / s.scale;
        let size = vec2(s.page.0, s.page.1) * unit;
        let first = self.s(s.origin.0, s.origin.1);
        let seen = |r: &Rect| self.clip.is_none_or(|c| c.intersects(*r));
        let at = move |i: u32| Rect::from_min_size(first + vec2((i % s.cols) as f32 * size.x, (i / s.cols) as f32 * size.y), size);
        (0..s.count()).map(at).filter(seen).take(MAX_SHEETS).map(|r| (r, unit)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Der gedrehte Text passt ganz auf das Blatt, hochkant wie quer und bei jeder Länge.
    #[test]
    fn automatic_size_fits_the_sheet() {
        for sheet in [vec2(595.0, 842.0), vec2(842.0, 595.0), vec2(3000.0, 200.0)] {
            for w in [0.5, 3.0, 40.0] {
                for a in [0.0, (sheet.y / sheet.x).atan().min(std::f32::consts::FRAC_PI_4)] {
                    let size = fitting(sheet, w, 1.2, a);
                    let (x, y) = (w * size, 1.2 * size);
                    assert!(size > 0.0 && x * a.cos() + y * a.sin() <= sheet.x && x * a.sin() + y * a.cos() <= sheet.y);
                }
            }
        }
    }

    #[test]
    fn once_on_every_sheet() {
        let mut m = Map::new("M");
        for i in 0..40 {
            m.add_child(m.root, &format!("Thema {i} mit etwas Text"));
        }
        m.style.watermark = Some("Entwurf".into());
        let count = |m: &Map| standalone_svg(m, &crate::theme::themes()[0], &NoImages).matches("Entwurf").count();
        assert_eq!(count(&m), 1, "ohne Blatt einmal über die Map");
        m.style.page = Some(crate::page::PageSetup { canvas: true, ..Default::default() }.encode());
        assert!(count(&m) > 1);
        m.style.page = None;
        m.style.watermark_look.lie = Lie::Tiled;
        assert!(count(&m) > 1);
    }
}
