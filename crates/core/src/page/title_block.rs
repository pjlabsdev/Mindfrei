//! Schriftkopf: Felder und Aufteilung.

use super::*;

/// Schriftkopf wie in technischen Zeichnungen: Kasten mit Feldern (Bezeichnung und Inhalt).
/// Ohne eigene Aufteilung steht das erste Feld groß über die ganze Breite, die übrigen in
/// gleich breiten Spalten; mit Aufteilung ([`TitleBlock::layout`]) hat jedes Feld eine Breite
/// in Zwölfteln und kann groß gesetzt werden – so lassen sich Normschriftfelder nachbauen.
#[derive(Clone, Debug, PartialEq)]
pub struct TitleBlock {
    pub on: bool,
    pub corner: Corner,
    pub pages: TbPages,
    /// Bezeichnung und Inhalt; der Inhalt darf Platzhalter enthalten (siehe [`PageVars::fill`])
    pub fields: Vec<(String, String)>,
    /// Breite und Größe je Feld (gleich lang wie `fields`) oder leer = automatisch
    pub layout: Vec<TbSpan>,
    /// Breite des Kastens in mm bei Größe 100 % (Norm: 180 mm); auf dem Blatt siehe [`Self::box_mm`]
    pub width_mm: f32,
    /// Größe in Prozent für Breite, Zeilenhöhe und Schrift; 100 = Normgröße nach ISO 7200.
    /// Ohne Angabe gilt [`TB_SIZE_NEW`].
    pub size_pct: f32,
}

/// Breite eines Felds in Zwölfteln des Kastens (1–12), Höhe in Zeilen und ob es groß gesetzt wird.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TbSpan {
    pub span: u8,
    pub big: bool,
    /// Höhe in Zeilen (1–[`TB_ROWS_MAX`])
    pub rows: u8,
}

impl TbSpan {
    pub const fn new(span: u8, big: bool) -> Self {
        TbSpan { span, big, rows: 1 }
    }
    pub const fn tall(self, rows: u8) -> Self {
        TbSpan { rows, ..self }
    }
    pub fn clamp(self) -> Self {
        TbSpan { span: self.span.clamp(1, TB_GRID), big: self.big, rows: self.rows.clamp(1, TB_ROWS_MAX) }
    }
}

impl Default for TbSpan {
    fn default() -> Self {
        TbSpan::new(4, false)
    }
}

/// Spalten des Rasters für [`TbSpan::span`]
pub const TB_GRID: u8 = 12;

/// Höchstens so viele Zeilen kann ein Feld hoch sein.
pub const TB_ROWS_MAX: u8 = 4;

/// Breite des Schriftkopfs nach ISO 7200 in mm
pub const TB_WIDTH_MM: f32 = 180.0;

/// Kleinste und größte Breite des Kastens in mm (bei Größe 100 %)
pub const TB_WIDTH_MIN: f32 = 60.0;
pub const TB_WIDTH_MAX: f32 = 400.0;

/// Größe eines Schriftkopfs in Prozent, solange nichts anderes eingestellt ist
pub const TB_SIZE_NEW: f32 = 80.0;

/// Kleinste und größte Größe in Prozent; darunter wäre die Schrift nicht mehr lesbar.
pub const TB_SIZE_MIN: f32 = 60.0;
pub const TB_SIZE_MAX: f32 = 200.0;

/// Größen zur Auswahl: Prozent und Name.
pub const TB_SIZES: [(f32, &str); 5] = [(60.0, "Sehr klein"), (70.0, "Klein"), (TB_SIZE_NEW, "Standard"), (100.0, "Normgröße"), (125.0, "Sehr groß")];

impl Default for TitleBlock {
    fn default() -> Self {
        TitleBlock { on: false, corner: Corner::BottomRight, pages: TbPages::All, fields: Vec::new(), layout: Vec::new(), width_mm: TB_WIDTH_MM, size_pct: TB_SIZE_NEW }
    }
}

/// Höchstzahl der Felder eines Schriftkopfs
pub const TITLE_BLOCK_MAX: usize = 24;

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

pub(super) const TB_ROW_MM: f32 = 8.5;

pub(super) const TB_TITLE_MM: f32 = 12.0;

pub(super) const TB_GAP_MM: f32 = 4.0;

impl TitleBlock {
    pub fn visible(&self) -> bool {
        self.on && !self.fields.is_empty()
    }

    /// Schriftkopf als JSON mit den Namen von `style.paper titleBlock`. Mit eigener Aufteilung hat
    /// jedes Feld auch Breite, groß und Zeilen; so lässt es sich unverändert wieder setzen.
    pub fn describe(&self) -> serde_json::Value {
        use serde_json::json;
        let fields: Vec<_> = self
            .fields
            .iter()
            .enumerate()
            .map(|(i, (label, value))| match self.layout.get(i) {
                Some(l) => json!([label, value, l.span, l.big, l.rows]),
                None => json!([label, value]),
            })
            .collect();
        json!({"on": self.visible(), "corner": self.corner.id(), "pages": self.pages.id(), "size": self.size_pct, "width": self.box_mm(), "autoLayout": self.layout.is_empty(), "fields": fields})
    }

    /// Größe in Prozent setzen (Breite, Zeilenhöhe und Schrift).
    pub fn resize(&mut self, pct: f32) {
        if pct.is_finite() {
            self.size_pct = pct.clamp(TB_SIZE_MIN, TB_SIZE_MAX);
        }
    }

    /// Gespeicherte Breite und Größe übernehmen. Ältere Dateien kennen nur die Breite des Kastens:
    /// Sie bleibt, Zeilen und Schrift bekommen die übliche Größe.
    pub fn set_measures(&mut self, width_mm: Option<f32>, size_pct: Option<f32>) {
        match (width_mm, size_pct) {
            (w, Some(z)) => {
                self.resize(z);
                if let Some(w) = w.filter(|w| w.is_finite()) {
                    self.width_mm = w.clamp(TB_WIDTH_MIN, TB_WIDTH_MAX);
                }
            }
            (Some(w), None) if (w - TB_WIDTH_MM).abs() > 0.05 => self.set_box_mm(w),
            _ => {}
        }
    }

    /// Breite des Kastens auf dem Blatt in mm.
    pub fn box_mm(&self) -> f32 {
        self.width_mm.clamp(TB_WIDTH_MIN, TB_WIDTH_MAX) * self.factor()
    }

    /// Nur die Breite auf dem Blatt setzen (mm); Zeilenhöhe und Schrift bleiben.
    pub fn set_box_mm(&mut self, mm: f32) {
        if mm.is_finite() {
            self.width_mm = (mm / self.factor()).clamp(TB_WIDTH_MIN, TB_WIDTH_MAX);
        }
    }

    /// Felder und Aufteilung der Vorlage „Standard“ einsetzen.
    pub fn default_fields(&mut self) {
        let p = &TITLE_BLOCK_PRESETS[0];
        self.fields = p.fields_owned();
        self.layout = p.layout_owned();
    }

    pub(super) fn factor(&self) -> f32 {
        self.size_pct / 100.0
    }

    /// Schriftgrößen in pt: Bezeichnung, Inhalt, Titel. Beim Verkleinern schrumpft die Schrift
    /// nur halb so stark wie der Kasten, damit sie auf Papier lesbar bleibt.
    pub fn fonts(&self) -> (f32, f32, f32) {
        let f = self.factor();
        let f = if f < 1.0 { (1.0 + f) / 2.0 } else { f };
        (TB_LABEL_PT * f, TB_VALUE_PT * f, TB_TITLE_PT * f)
    }

    /// Höhe einer Zeile in pt.
    pub fn row_pt(&self, big: bool) -> f32 {
        let mm = if big { TB_TITLE_MM } else { TB_ROW_MM };
        mm * self.factor() * MM_TO_PT
    }

    /// Innenabstand der Texte in pt: links, über der Bezeichnung, unter dem Inhalt.
    pub fn padding(&self) -> (f32, f32, f32) {
        let k = self.factor() * MM_TO_PT;
        (1.8 * k, 0.8 * k, 1.75 * k)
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

    /// Feld einfügen, löschen, verschieben: die Aufteilung zieht mit.
    pub fn insert_field(&mut self, at: usize, field: (String, String), span: TbSpan) {
        let at = at.min(self.fields.len());
        if self.custom_layout() {
            self.layout.insert(at, span);
        }
        self.fields.insert(at, field);
    }

    pub fn remove_field(&mut self, i: usize) {
        if i >= self.fields.len() {
            return;
        }
        if self.custom_layout() {
            self.layout.remove(i);
        }
        self.fields.remove(i);
    }

    pub fn move_field(&mut self, from: usize, to: usize) {
        let n = self.fields.len();
        if from >= n || to >= n {
            return;
        }
        if self.custom_layout() {
            let s = self.layout.remove(from);
            self.layout.insert(to, s);
        }
        let f = self.fields.remove(from);
        self.fields.insert(to, f);
    }

    pub(super) fn encode(&self) -> (String, String) {
        // eine Breite steht nie ohne Größe: daran sind ältere Dateien zu erkennen
        let own = (self.size_pct - TB_SIZE_NEW).abs() > 0.05 || (self.width_mm - TB_WIDTH_MM).abs() > 0.05;
        let w = if own { format!(":{}:{}", self.width_mm, self.size_pct) } else { String::new() };
        let head = if self.on || !self.fields.is_empty() { format!("{}:{}:{}{w}", if self.on { "on" } else { "off" }, self.corner.id(), self.pages.id()) } else { String::new() };
        let custom = self.custom_layout();
        // „;“ und „=“ trennen die Gestaltung der Map: Felder deshalb mit „,“ und „:“
        let fields = self
            .fields
            .iter()
            .enumerate()
            .map(|(i, (l, v))| {
                let mut s = format!("{}:{}", esc(l), esc(v));
                if custom {
                    let sp = self.layout[i];
                    s.push_str(&format!(":{}{}", sp.span, if sp.big { "b" } else { "" }));
                    if sp.rows > 1 {
                        s.push_str(&format!(":{}", sp.rows));
                    }
                }
                s
            })
            .collect::<Vec<_>>()
            .join(",");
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
        let mut num = || it.next().and_then(|v| v.parse::<f32>().ok()).filter(|v| v.is_finite());
        let (w, size) = (num(), num());
        tb.set_measures(w, size);
        let mut layout = Vec::new();
        tb.fields = fields
            .split(',')
            .filter(|f| !f.is_empty())
            .take(TITLE_BLOCK_MAX)
            .map(|f| {
                let mut p = f.splitn(4, ':');
                let l = p.next().unwrap_or_default();
                let v = p.next().unwrap_or_default();
                if let Some(sp) = p.next() {
                    let big = sp.ends_with('b');
                    let n = sp.trim_end_matches('b').parse::<u8>().unwrap_or(4);
                    let rows = p.next().and_then(|r| r.parse().ok()).unwrap_or(1);
                    layout.push(TbSpan::new(n, big).tall(rows).clamp());
                }
                (unesc(l), unesc(v))
            })
            .collect();
        if layout.len() == tb.fields.len() {
            tb.layout = layout;
        }
        tb
    }
}
