//! Seiteneinrichtung für PDF-Export und Drucken: DIN A0–A5, B0–B5, US-Formate und frei wählbar.

mod title_block;
mod title_grid;
mod setup;
mod frame;
mod presets;
mod pin;
mod scale;
mod margins;
pub use scale::*;
pub use frame::*;
pub use margins::*;
pub use pin::{OnChange, Overflow};
pub use presets::*;
pub use title_block::*;

/// Papierformat (Breite × Höhe in mm, hochkant).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Paper {
    pub id: &'static str,
    pub label: &'static str,
    pub w: f32,
    pub h: f32,
}

pub const PAPERS: &[Paper] = &[
    Paper { id: "A0", label: "DIN A0 (841 × 1189 mm)", w: 841.0, h: 1189.0 },
    Paper { id: "A1", label: "DIN A1 (594 × 841 mm)", w: 594.0, h: 841.0 },
    Paper { id: "A2", label: "DIN A2 (420 × 594 mm)", w: 420.0, h: 594.0 },
    Paper { id: "A3", label: "DIN A3 (297 × 420 mm)", w: 297.0, h: 420.0 },
    Paper { id: "A4", label: "DIN A4 (210 × 297 mm)", w: 210.0, h: 297.0 },
    Paper { id: "A5", label: "DIN A5 (148 × 210 mm)", w: 148.0, h: 210.0 },
    Paper { id: "B0", label: "DIN B0 (1000 × 1414 mm)", w: 1000.0, h: 1414.0 },
    Paper { id: "B1", label: "DIN B1 (707 × 1000 mm)", w: 707.0, h: 1000.0 },
    Paper { id: "B2", label: "DIN B2 (500 × 707 mm)", w: 500.0, h: 707.0 },
    Paper { id: "B3", label: "DIN B3 (353 × 500 mm)", w: 353.0, h: 500.0 },
    Paper { id: "B4", label: "DIN B4 (250 × 353 mm)", w: 250.0, h: 353.0 },
    Paper { id: "B5", label: "DIN B5 (176 × 250 mm)", w: 176.0, h: 250.0 },
    Paper { id: "Letter", label: "US Letter (8,5 × 11 in)", w: 215.9, h: 279.4 },
    Paper { id: "Legal", label: "US Legal (8,5 × 14 in)", w: 215.9, h: 355.6 },
    Paper { id: "Tabloid", label: "US Tabloid / Ledger (11 × 17 in)", w: 279.4, h: 431.8 },
    Paper { id: "Executive", label: "US Executive (7,25 × 10,5 in)", w: 184.2, h: 266.7 },
    Paper { id: "ANSI-C", label: "ANSI C (17 × 22 in)", w: 431.8, h: 558.8 },
    Paper { id: "ANSI-D", label: "ANSI D (22 × 34 in)", w: 558.8, h: 863.6 },
    Paper { id: "ANSI-E", label: "ANSI E (34 × 44 in)", w: 863.6, h: 1117.6 },
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Orientation {
    /// passend zur Form der Map
    Auto,
    Portrait,
    Landscape,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PageSetup {
    /// Papier-ID aus [`PAPERS`] oder "custom"
    pub paper: String,
    /// freie Größe in mm (nur bei "custom")
    pub custom: (f32, f32),
    pub orientation: Orientation,
    pub margin_mm: f32,
    /// eigene Ränder je Seite in mm (links, oben, rechts, unten); None = überall `margin_mm`
    pub sides: Option<[f32; 4]>,
    /// Hilfslinien des Blatts auf der Arbeitsfläche
    pub guides: Guides,
    /// Hintergrundfarbe des Themas mitdrucken (sonst weiß)
    pub background: bool,
    /// Arbeitsfläche zeigt das Blatt in diesem Format (sonst unbegrenzt)
    pub canvas: bool,
    /// Map auf ein Blatt verkleinern statt im Maßstab auf mehrere Seiten
    pub fit_one: bool,
    /// Map auf Seitenbreite bringen; in der Höhe so viele Seiten wie nötig
    pub fit_width: bool,
    /// Druckmaßstab in Prozent (100 = Schrift so groß wie eingestellt, in pt)
    pub scale_pct: f32,
    /// Kopfzeile links, Mitte, rechts; Platzhalter siehe [`PageVars::fill`]
    pub header: [String; 3],
    /// Fußzeile links, Mitte, rechts; Platzhalter wie in der Kopfzeile
    pub footer: [String; 3],
    /// Schriftkopf (Schriftfeld) in einer Ecke des Blatts
    pub title_block: TitleBlock,
    /// Zeichnungsrahmen
    pub frame: Frame,
    /// Blatt fixieren: Verschieben von Zweigen verschiebt das Blatt nicht (Standard)
    pub fixed: bool,
    /// Lage des fixierten Blatts (wird beim ersten Zeigen festgehalten)
    pub pin: Option<Sheets>,
    /// fixiertes Blatt, wenn die Map hinausragt
    pub overflow: Overflow,
    /// fixiertes Blatt bei anderem Papier, anderer Ausrichtung oder anderem Maßstab
    pub on_change: OnChange,
}

/// Ecke des Blatts, in der der Schriftkopf steht.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Corner {
    BottomRight,
    BottomLeft,
    TopRight,
    TopLeft,
}

impl Corner {
    pub const ALL: [(Corner, &'static str, &'static str); 4] =
        [(Corner::BottomRight, "br", "Unten rechts"), (Corner::BottomLeft, "bl", "Unten links"), (Corner::TopRight, "tr", "Oben rechts"), (Corner::TopLeft, "tl", "Oben links")];
    pub fn id(self) -> &'static str {
        Corner::ALL.iter().find(|c| c.0 == self).map_or("br", |c| c.1)
    }
    pub fn parse(s: &str) -> Option<Corner> {
        Corner::ALL.iter().find(|c| c.1 == s).map(|c| c.0)
    }
    pub fn bottom(self) -> bool {
        matches!(self, Corner::BottomRight | Corner::BottomLeft)
    }
    pub fn right(self) -> bool {
        matches!(self, Corner::BottomRight | Corner::TopRight)
    }
}

/// Auf welchen Blättern der Schriftkopf steht.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TbPages {
    All,
    First,
    Last,
}

impl TbPages {
    pub const ALL: [(TbPages, &'static str, &'static str); 3] = [(TbPages::All, "all", "Auf jedem Blatt"), (TbPages::First, "first", "Nur auf dem ersten Blatt"), (TbPages::Last, "last", "Nur auf dem letzten Blatt")];
    pub fn id(self) -> &'static str {
        TbPages::ALL.iter().find(|c| c.0 == self).map_or("all", |c| c.1)
    }
    pub fn parse(s: &str) -> Option<TbPages> {
        TbPages::ALL.iter().find(|c| c.1 == s).map(|c| c.0)
    }
}

/// Werte der Platzhalter für ein Blatt.
#[derive(Clone, Debug, Default)]
pub struct PageVars {
    pub title: String,
    pub file: String,
    pub date: String,
    pub page: u32,
    pub pages: u32,
    /// z. B. „100 %“
    pub scale: String,
    /// z. B. „A4 quer“
    pub format: String,
}

impl PageVars {
    /// Setzt die Platzhalter ein: {titel}, {datum}, {seite}, {seiten}, {datei}, {maßstab}, {format}.
    pub fn fill(&self, s: &str) -> String {
        s.replace("{titel}", &self.title)
            .replace("{datum}", &self.date)
            .replace("{seiten}", &self.pages.to_string())
            .replace("{seite}", &self.page.to_string())
            .replace("{datei}", &self.file)
            .replace("{maßstab}", &self.scale)
            .replace("{massstab}", &self.scale)
            .replace("{format}", &self.format)
    }
}

/// Platzhalter der Kopf- und Fußzeile, wie sie in der Oberfläche angeboten werden.
pub const HEADER_FIELDS: &[(&str, &str)] = &[
    ("{titel}", "Titel der Map"),
    ("{datum}", "heutiges Datum"),
    ("{seite}", "Seitenzahl"),
    ("{seiten}", "Anzahl Seiten"),
    ("{datei}", "Dateiname"),
    ("{maßstab}", "Druckmaßstab"),
    ("{format}", "Papierformat"),
];

/// Schreibt Trennzeichen der Seiteneinrichtung um (`|`, `;`, `=`, `%`).
fn esc(s: &str) -> String {
    s.replace('%', "%25").replace('|', "%7C").replace(';', "%3B").replace('=', "%3D").replace(',', "%2C").replace(':', "%3A").replace('\n', " ")
}

fn unesc(s: &str) -> String {
    s.replace("%7C", "|").replace("%3B", ";").replace("%3D", "=").replace("%2C", ",").replace("%3A", ":").replace("%25", "%")
}

/// Seitenaufteilung: Blätter in Originalgröße (1 Punkt der Arbeitsfläche = 1 pt auf Papier) oder
/// ein auf die Seite eingepasstes Blatt.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sheets {
    /// Größe eines Blatts in pt
    pub page: (f32, f32),
    pub cols: u32,
    pub rows: u32,
    /// Druckmaßstab: pt pro Punkt der Arbeitsfläche
    pub scale: f32,
    /// linke obere Ecke aller Blätter in Weltkoordinaten
    pub origin: (f32, f32),
}

impl Sheets {
    /// Größe aller Blätter zusammen in Weltkoordinaten
    pub fn world_size(&self) -> (f32, f32) {
        (self.cols as f32 * self.page.0 / self.scale, self.rows as f32 * self.page.1 / self.scale)
    }
    pub fn count(&self) -> u32 {
        self.cols * self.rows
    }
}

impl Default for PageSetup {
    fn default() -> Self {
        PageSetup { paper: "A4".into(), custom: (500.0, 300.0), orientation: Orientation::Auto, margin_mm: 10.0, sides: None, guides: Guides::default(), background: true, canvas: false, fit_one: false, fit_width: false, scale_pct: 100.0, header: Default::default(), footer: Default::default(), title_block: TitleBlock::default(), frame: Frame::default(), fixed: true, pin: None, overflow: Overflow::Add, on_change: OnChange::Center }
    }
}

/// Höhe der Zeile, die die Fußzeile über dem Schriftkopf braucht (pt)
pub const FOOTER_LINE_PT: f32 = 14.0;
pub const MM_TO_PT: f32 = 72.0 / 25.4;

#[cfg(test)]
mod tests;
