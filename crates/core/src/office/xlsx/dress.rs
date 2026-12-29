//! Textformat der Punkte in den Zellen.

use super::*;
use crate::look::Underline;

impl Letters {
    /// Zelle in Excel: dort gibt es nur die einfache und die doppelte Linie, weder Großbuchstaben noch
    /// Zeichenabstand.
    pub(super) fn cell(&self, book: &mut Book, style: Style) -> Style {
        Style {
            bold: self.bold.unwrap_or(style.bold),
            italic: self.italic,
            underline: self.underline.is_some(),
            double: self.underline == Some(Underline::Double),
            strike: self.strike.is_some(),
            color: self.color.or(style.color),
            fill: self.fill.or(style.fill),
            font: self.font.as_ref().map_or(0, |f| book.font(f)),
            size: if self.scale == 1.0 { style.size } else { (11.0 * self.scale).round().clamp(6.0, 72.0) as u8 },
            ..style
        }
    }
}
