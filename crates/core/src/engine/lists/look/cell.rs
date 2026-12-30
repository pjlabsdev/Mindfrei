//! Aussehen einer Tabellenzelle.

use super::*;
use crate::table::CellFmt;

impl Look {
    /// Als Format einer Zelle; `under`: was die Tabellenvorlage dort vorgibt, `base`: Größe des Grundtexts,
    /// `bold`: ob die Zelle schon von sich aus fett ist (Kopfzeile).
    pub(crate) fn cell(&self, under: &Look, base: f32, bold: bool) -> CellFmt {
        let heavy = self.bold || (under.bold && !self.light);
        CellFmt {
            bold: (heavy != bold).then_some(heavy),
            italic: (self.italic || under.italic).then_some(true),
            underline: self.underline.is_some().then_some(true),
            strike: self.strike.is_some().then_some(true),
            color: self.color.clone().or(under.color.clone()),
            size: self.pt.or(under.pt).filter(|p| (p - base).abs() > 0.01),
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
