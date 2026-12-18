//! Schriftkopf: Felder, Vorlagen und Aufteilung.

use super::*;

/// Schriftkopf wie in technischen Zeichnungen: Kasten mit Feldern (Bezeichnung und Inhalt),
/// das erste Feld groß über die ganze Breite.
#[derive(Clone, Debug, PartialEq)]
pub struct TitleBlock {
    pub on: bool,
    pub corner: Corner,
    pub pages: TbPages,
    /// Bezeichnung und Inhalt; der Inhalt darf Platzhalter enthalten (siehe [`PageVars::fill`])
    pub fields: Vec<(String, String)>,
}

impl Default for TitleBlock {
    fn default() -> Self {
        TitleBlock { on: false, corner: Corner::BottomRight, pages: TbPages::All, fields: Vec::new() }
    }
}

/// Felder eines neuen Schriftkopfs. Die Bezeichnungen sind deutsche Texte der Oberfläche und
/// werden beim Zeichnen übersetzt.
pub const TITLE_BLOCK_DEFAULT: &[(&str, &str)] = &[
    ("Titel", "{titel}"),
    ("Projekt", ""),
    ("Organisation", ""),
    ("Erstellt von", ""),
    ("Geprüft von", ""),
    ("Datum", "{datum}"),
    ("Version", "1.0"),
    ("Maßstab", "{maßstab}"),
    ("Format", "{format}"),
    ("Blatt", "{seite} / {seiten}"),
];

/// Vorlage für einen Schriftkopf: Kennung, Name in der Oberfläche, Felder.
pub struct TbPreset {
    pub id: &'static str,
    pub name: &'static str,
    pub tip: &'static str,
    pub fields: &'static [(&'static str, &'static str)],
}

/// Vorlagen der Galerie im Menüband (erste = Standard).
pub const TITLE_BLOCK_PRESETS: &[TbPreset] = &[
    TbPreset { id: "standard", name: "Standard", tip: "Titel, Projekt, Organisation, Ersteller, Prüfer, Datum, Version, Maßstab, Format, Blatt", fields: TITLE_BLOCK_DEFAULT },
    TbPreset {
        id: "compact",
        name: "Kompakt",
        tip: "Titel, Ersteller, Datum und Blatt in einer Zeile",
        fields: &[("Titel", "{titel}"), ("Erstellt von", ""), ("Datum", "{datum}"), ("Blatt", "{seite} / {seiten}")],
    },
    TbPreset {
        id: "technical",
        name: "Technisch",
        tip: "Wie bei technischen Zeichnungen: Zeichnungsnummer, Gezeichnet, Geprüft, Freigegeben, Revision",
        fields: &[
            ("Titel", "{titel}"),
            ("Zeichnungsnummer", ""),
            ("Projekt", ""),
            ("Organisation", ""),
            ("Gezeichnet", ""),
            ("Geprüft", ""),
            ("Freigegeben", ""),
            ("Datum", "{datum}"),
            ("Revision", "A"),
            ("Maßstab", "{maßstab}"),
            ("Format", "{format}"),
            ("Blatt", "{seite} / {seiten}"),
        ],
    },
    TbPreset {
        id: "project",
        name: "Projekt",
        tip: "Für Projektpläne: Kunde, Projektleitung, Status, Version",
        fields: &[("Titel", "{titel}"), ("Projekt", ""), ("Kunde", ""), ("Projektleitung", ""), ("Status", ""), ("Version", "1.0"), ("Datum", "{datum}"), ("Blatt", "{seite} / {seiten}")],
    },
    TbPreset { id: "minimal", name: "Nur Titel", tip: "Nur Titel und Datum", fields: &[("Titel", "{titel}"), ("Datum", "{datum}")] },
];

impl TbPreset {
    pub fn find(id: &str) -> Option<&'static TbPreset> {
        TITLE_BLOCK_PRESETS.iter().find(|p| p.id.eq_ignore_ascii_case(id))
    }
    pub fn fields_owned(&self) -> Vec<(String, String)> {
        self.fields.iter().map(|(l, v)| (l.to_string(), v.to_string())).collect()
    }
    /// Entsprechen die Bezeichnungen der Felder dieser Vorlage?
    pub fn matches(&self, fields: &[(String, String)]) -> bool {
        fields.len() == self.fields.len() && fields.iter().zip(self.fields).all(|(a, b)| a.0 == b.0)
    }
}

/// Höchstzahl der Felder eines Schriftkopfs
pub const TITLE_BLOCK_MAX: usize = 16;

/// Ein Feld des Schriftkopfs, Maße in pt relativ zur linken oberen Ecke des Blatts.
#[derive(Clone, Debug, PartialEq)]
pub struct TbCell {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    /// Index in [`TitleBlock::fields`]
    pub field: usize,
    /// Titelfeld: größere Schrift
    pub big: bool,
}

/// Schriftgrößen des Schriftkopfs in pt: Bezeichnung, Inhalt, Titel
pub const TB_LABEL_PT: f32 = 5.5;

pub const TB_VALUE_PT: f32 = 8.5;

pub const TB_TITLE_PT: f32 = 13.0;

pub(super) const TB_ROW_MM: f32 = 9.0;

pub(super) const TB_TITLE_MM: f32 = 14.0;

pub(super) const TB_GAP_MM: f32 = 4.0;

impl TitleBlock {
    pub fn visible(&self) -> bool {
        self.on && !self.fields.is_empty()
    }

    /// Steht der Schriftkopf auf Blatt `n` (1-basiert) von `pages`?
    pub fn on_page(&self, n: u32, pages: u32) -> bool {
        self.visible()
            && match self.pages {
                TbPages::All => true,
                TbPages::First => n == 1,
                TbPages::Last => n == pages,
            }
    }

    pub(super) fn columns(width_pt: f32) -> usize {
        if width_pt >= 120.0 * MM_TO_PT {
            3
        } else {
            2
        }
    }

    /// Breite und Höhe des Kastens in pt auf einem Blatt der Breite `page_w` (pt) mit Rand `margin` (pt).
    pub fn size(&self, page_w: f32, margin: f32) -> (f32, f32) {
        if !self.visible() {
            return (0.0, 0.0);
        }
        let w = (180.0 * MM_TO_PT).min(page_w - 2.0 * margin).max(40.0 * MM_TO_PT);
        let rest = self.fields.len().saturating_sub(1);
        let rows = rest.div_ceil(Self::columns(w));
        (w, (TB_TITLE_MM + rows as f32 * TB_ROW_MM) * MM_TO_PT)
    }

    /// Platz in pt, den der Schriftkopf oben oder unten auf dem Blatt belegt (mit Abstand zur Map).
    pub fn reserve(&self, page_w: f32, margin: f32) -> f32 {
        let (_, h) = self.size(page_w, margin);
        if h > 0.0 {
            h + TB_GAP_MM * MM_TO_PT
        } else {
            0.0
        }
    }

    /// Äußerer Kasten (x, y, w, h) und Felder, alles in pt relativ zum Blatt.
    pub fn cells(&self, page: (f32, f32), margin: f32) -> ((f32, f32, f32, f32), Vec<TbCell>) {
        let (w, h) = self.size(page.0, margin);
        if w <= 0.0 {
            return ((0.0, 0.0, 0.0, 0.0), Vec::new());
        }
        let m = margin.max(4.0 * MM_TO_PT);
        let x = if self.corner.right() { page.0 - m - w } else { m };
        let y = if self.corner.bottom() { page.1 - m - h } else { m };
        let title_h = TB_TITLE_MM * MM_TO_PT;
        let mut out = vec![TbCell { x, y, w, h: title_h, field: 0, big: true }];
        let cols = Self::columns(w);
        let rest = self.fields.len() - 1;
        let row_h = TB_ROW_MM * MM_TO_PT;
        let cw = w / cols as f32;
        for i in 0..rest {
            let (r, c) = (i / cols, i % cols);
            // letztes Feld füllt die Zeile
            let span = if i == rest - 1 { cols - c } else { 1 };
            out.push(TbCell { x: x + c as f32 * cw, y: y + title_h + r as f32 * row_h, w: cw * span as f32, h: row_h, field: i + 1, big: false });
        }
        ((x, y, w, h), out)
    }

    pub(super) fn encode(&self) -> (String, String) {
        let head = if self.on || !self.fields.is_empty() { format!("{}:{}:{}", if self.on { "on" } else { "off" }, self.corner.id(), self.pages.id()) } else { String::new() };
        // „;“ und „=“ trennen die Gestaltung der Map: Felder deshalb mit „,“ und „:“
        let fields = self.fields.iter().map(|(l, v)| format!("{}:{}", esc(l), esc(v))).collect::<Vec<_>>().join(",");
        (head, fields)
    }

    pub(super) fn decode(head: &str, fields: &str) -> Self {
        let mut tb = TitleBlock::default();
        let mut it = head.split(':');
        tb.on = it.next() == Some("on");
        if let Some(c) = it.next().and_then(Corner::parse) {
            tb.corner = c;
        }
        if let Some(p) = it.next().and_then(TbPages::parse) {
            tb.pages = p;
        }
        tb.fields = fields
            .split(',')
            .filter(|f| !f.is_empty())
            .take(TITLE_BLOCK_MAX)
            .map(|f| {
                let (l, v) = f.split_once(':').unwrap_or((f, ""));
                (unesc(l), unesc(v))
            })
            .collect();
        tb
    }
}
