//! Helligkeit und Lesbarkeit von Designvorlagen. Ein Design hat genau eine Fassung: Am Bildschirm,
//! in der Galerie, im Druck und im Export sieht es gleich aus, ob das Programm hell oder dunkel ist.

use super::{palette, D, Pal};
use ecolor::Color32;

/// Kontrast zweier Farben nach WCAG (1 bis 21).
pub fn contrast(a: Color32, b: Color32) -> f32 {
    let y = |c: Color32| 0.2126 * super::to_lin(c.r()) + 0.7152 * super::to_lin(c.g()) + 0.0722 * super::to_lin(c.b()) + 0.05;
    let (a, b) = (y(a), y(b));
    a.max(b) / a.min(b)
}

/// Ist das Design in diesem Farbschema dunkel?
pub fn native_dark(d: &D, pal: &Pal) -> bool {
    super::lum(d.bg_color(pal)) < 0.45
}

/// Design einer Gestaltung mit ihrem Farbschema.
pub fn of_style(st: &crate::model::MapStyle) -> Option<(&'static D, &'static Pal)> {
    let d = super::design(st.design?)?;
    let pal = st.palette.and_then(palette).or_else(|| palette(d.palette))?;
    Some((d, pal))
}
