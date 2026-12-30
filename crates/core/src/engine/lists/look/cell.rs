//! Aussehen einer Tabellenzelle.

use super::*;
use crate::table::CellFmt;

impl Look {
    /// Als Format einer Zelle; `base`: Größe des Grundtexts, `bold`: ob die Zelle schon von sich aus fett ist
    /// (Kopfzeile).
    pub(crate) fn cell(&self, base: f32, bold: bool) -> CellFmt {
        CellFmt {
            bold: (self.bold != bold).then_some(self.bold),
            italic: self.italic.then_some(true),
            underline: self.underline.is_some().then_some(true),
            strike: self.strike.is_some().then_some(true),
            color: self.color.clone(),
            size: self.pt.filter(|p| (p - base).abs() > 0.01),
            ..Default::default()
        }
    }

    /// Farbe von Textmarker oder Schattierung
    pub(crate) fn ground(&self) -> Option<&str> {
        self.fill.as_deref()
    }

    /// Größe in Punkt
    pub(crate) fn points(&self) -> Option<f32> {
        self.pt
    }

    pub(crate) fn heavy(&self) -> bool {
        self.bold
    }
}
