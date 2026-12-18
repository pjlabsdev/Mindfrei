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
    /// Breite des Kastens in mm (Norm: 180 mm)
    pub width_mm: f32,
}

/// Breite eines Felds in Zwölfteln des Kastens (1–12) und ob es groß gesetzt wird.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TbSpan {
    pub span: u8,
    pub big: bool,
}

impl TbSpan {
    pub const fn new(span: u8, big: bool) -> Self {
        TbSpan { span, big }
    }
    pub fn clamp(self) -> Self {
        TbSpan { span: self.span.clamp(1, TB_GRID), big: self.big }
    }
}

impl Default for TbSpan {
    fn default() -> Self {
        TbSpan { span: 4, big: false }
    }
}

/// Spalten des Rasters für [`TbSpan::span`]
pub const TB_GRID: u8 = 12;

/// Breite des Schriftkopfs nach ISO 7200 in mm
pub const TB_WIDTH_MM: f32 = 180.0;

impl Default for TitleBlock {
    fn default() -> Self {
        TitleBlock { on: false, corner: Corner::BottomRight, pages: TbPages::All, fields: Vec::new(), layout: Vec::new(), width_mm: TB_WIDTH_MM }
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

pub(super) const TB_ROW_MM: f32 = 9.0;

pub(super) const TB_TITLE_MM: f32 = 14.0;

pub(super) const TB_GAP_MM: f32 = 4.0;

/// Eine Zeile der Aufteilung: Felder mit Anfangsspalte und Breite (Zwölftel), groß ja/nein.
type Row = (Vec<(usize, u8, u8)>, bool);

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

    /// Hat der Schriftkopf eine eigene Aufteilung?
    pub fn custom_layout(&self) -> bool {
        !self.layout.is_empty() && self.layout.len() == self.fields.len()
    }

    /// Breite und Größe von Feld `i` (auch bei automatischer Aufteilung).
    pub fn span_of(&self, i: usize) -> TbSpan {
        if self.custom_layout() {
            return self.layout.get(i).copied().unwrap_or_default();
        }
        if i == 0 {
            TbSpan::new(TB_GRID, true)
        } else {
            TbSpan::new(4, false)
        }
    }

    /// Breiten aller Felder, wie sie bei der eingestellten Breite tatsächlich stehen
    /// (bei automatischer Aufteilung mit der passenden Spaltenzahl).
    pub fn spans(&self) -> Vec<TbSpan> {
        if self.custom_layout() {
            return (0..self.fields.len()).map(|i| self.span_of(i)).collect();
        }
        let mut t = self.clone();
        t.make_layout_explicit(self.width_mm * super::MM_TO_PT);
        t.layout
    }

    /// Schreibt die automatische Aufteilung als eigene aus, damit ein Feld eine Breite bekommt.
    pub fn make_layout_explicit(&mut self, width_pt: f32) {
        if self.custom_layout() {
            return;
        }
        let cols = Self::columns(width_pt) as u8;
        let rest = self.fields.len().saturating_sub(1);
        self.layout = (0..self.fields.len())
            .map(|i| {
                if i == 0 {
                    return TbSpan::new(TB_GRID, true);
                }
                let c = ((i - 1) % cols as usize) as u8;
                // letztes Feld füllt die Zeile
                let n = if i == rest { cols - c } else { 1 };
                TbSpan::new(TB_GRID / cols * n, false)
            })
            .collect();
    }

    pub(super) fn columns(width_pt: f32) -> usize {
        if width_pt >= 120.0 * MM_TO_PT {
            3
        } else {
            2
        }
    }

    /// Felder in Zeilen: bei eigener Aufteilung nach Breite gepackt, sonst Titel + Spalten.
    fn rows(&self, width_pt: f32) -> Vec<Row> {
        let n = self.fields.len();
        if n == 0 {
            return Vec::new();
        }
        if !self.custom_layout() {
            let cols = Self::columns(width_pt);
            let unit = TB_GRID / cols as u8;
            let mut rows = vec![(vec![(0, 0, TB_GRID)], true)];
            let rest: Vec<usize> = (1..n).collect();
            for chunk in rest.chunks(cols) {
                let mut r: Vec<(usize, u8, u8)> = chunk.iter().enumerate().map(|(c, &f)| (f, c as u8 * unit, unit)).collect();
                if let Some(last) = r.last_mut() {
                    last.2 = TB_GRID - last.1;
                }
                rows.push((r, false));
            }
            return rows;
        }
        let mut rows: Vec<Row> = Vec::new();
        let mut cur: Vec<(usize, u8, u8)> = Vec::new();
        let mut used = 0u8;
        let mut big = false;
        for (i, sp) in self.layout.iter().map(|s| s.clamp()).enumerate() {
            if used + sp.span > TB_GRID && !cur.is_empty() {
                rows.push((std::mem::take(&mut cur), big));
                used = 0;
                big = false;
            }
            cur.push((i, used, sp.span));
            used += sp.span;
            big |= sp.big;
        }
        if !cur.is_empty() {
            rows.push((cur, big));
        }
        // letztes Feld jeder Zeile füllt sie
        for (r, _) in rows.iter_mut() {
            if let Some(last) = r.last_mut() {
                last.2 = TB_GRID - last.1;
            }
        }
        rows
    }

    /// Breite des Kastens in pt auf einem Blatt mit `room` pt freier Breite.
    fn width(&self, room: f32) -> f32 {
        (self.width_mm.clamp(60.0, 400.0) * MM_TO_PT).min(room).max(40.0 * MM_TO_PT)
    }

    /// Breite und Höhe des Kastens in pt bei `room` pt freier Breite.
    pub fn size_in(&self, room: f32) -> (f32, f32) {
        if !self.visible() {
            return (0.0, 0.0);
        }
        let w = self.width(room);
        let h: f32 = self.rows(w).iter().map(|(_, big)| if *big { TB_TITLE_MM } else { TB_ROW_MM }).sum();
        (w, h * MM_TO_PT)
    }

    /// Breite und Höhe des Kastens in pt auf einem Blatt der Breite `page_w` (pt) mit Rand `margin` (pt).
    pub fn size(&self, page_w: f32, margin: f32) -> (f32, f32) {
        self.size_in(page_w - 2.0 * margin)
    }

    /// Platz in pt, den der Schriftkopf oben oder unten auf dem Blatt belegt (mit Abstand zur Map).
    pub fn reserve(&self, page_w: f32, margin: f32) -> f32 {
        self.reserve_in(page_w - 2.0 * margin)
    }

    pub fn reserve_in(&self, room: f32) -> f32 {
        let (_, h) = self.size_in(room);
        if h > 0.0 {
            h + TB_GAP_MM * MM_TO_PT
        } else {
            0.0
        }
    }

    /// Äußerer Kasten (x, y, w, h) und Felder, alles in pt relativ zum Blatt; der Kasten liegt
    /// in der gewählten Ecke von `area` (x, y, w, h).
    pub fn cells_in(&self, area: (f32, f32, f32, f32)) -> ((f32, f32, f32, f32), Vec<TbCell>) {
        let (w, h) = self.size_in(area.2);
        if w <= 0.0 {
            return ((0.0, 0.0, 0.0, 0.0), Vec::new());
        }
        let x = if self.corner.right() { area.0 + area.2 - w } else { area.0 };
        let y = if self.corner.bottom() { area.1 + area.3 - h } else { area.1 };
        let unit = w / TB_GRID as f32;
        let mut out = Vec::new();
        let mut ry = y;
        for (row, big) in self.rows(w) {
            let rh = if big { TB_TITLE_MM } else { TB_ROW_MM } * MM_TO_PT;
            for (f, c, span) in row {
                out.push(TbCell { x: x + c as f32 * unit, y: ry, w: span as f32 * unit, h: rh, field: f, big: self.span_of(f).big });
            }
            ry += rh;
        }
        ((x, y, w, h), out)
    }

    /// Wie [`Self::cells_in`] auf einem Blatt ohne Rahmen mit Rand `margin` (pt).
    pub fn cells(&self, page: (f32, f32), margin: f32) -> ((f32, f32, f32, f32), Vec<TbCell>) {
        let m = margin.max(4.0 * MM_TO_PT);
        self.cells_in((m, m, page.0 - 2.0 * m, page.1 - 2.0 * m))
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
        let w = if (self.width_mm - TB_WIDTH_MM).abs() > 0.05 { format!(":{}", self.width_mm) } else { String::new() };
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
        if let Some(w) = it.next().and_then(|w| w.parse::<f32>().ok()).filter(|w| w.is_finite()) {
            tb.width_mm = w.clamp(60.0, 400.0);
        }
        let mut layout = Vec::new();
        tb.fields = fields
            .split(',')
            .filter(|f| !f.is_empty())
            .take(TITLE_BLOCK_MAX)
            .map(|f| {
                let mut p = f.splitn(3, ':');
                let l = p.next().unwrap_or_default();
                let v = p.next().unwrap_or_default();
                if let Some(sp) = p.next() {
                    let big = sp.ends_with('b');
                    let n = sp.trim_end_matches('b').parse::<u8>().unwrap_or(4);
                    layout.push(TbSpan::new(n, big).clamp());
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
