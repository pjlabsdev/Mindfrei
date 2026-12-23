//! Schriftkopf: Aufteilung der Felder auf Zeilen und Spalten, Maße des Kastens.

use super::*;

/// Platz eines Felds: Zeile und Spalte (Zwölftel), Breite in Spalten und Höhe in Zeilen.
#[derive(Clone, Copy, Debug)]
struct Place {
    field: usize,
    row: usize,
    col: usize,
    span: usize,
    rows: usize,
}

impl TitleBlock {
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
        t.make_layout_explicit(self.box_mm() * super::MM_TO_PT);
        t.layout
    }

    /// Schreibt die automatische Aufteilung als eigene aus, damit ein Feld eine Breite bekommt.
    pub fn make_layout_explicit(&mut self, width_pt: f32) {
        if !self.custom_layout() {
            self.layout = self.auto_layout(width_pt);
        }
    }

    /// Automatische Aufteilung: erstes Feld groß über die ganze Breite, dann gleich breite Spalten.
    fn auto_layout(&self, width_pt: f32) -> Vec<TbSpan> {
        let cols = self.columns(width_pt) as u8;
        let rest = self.fields.len().saturating_sub(1);
        (0..self.fields.len())
            .map(|i| {
                if i == 0 {
                    return TbSpan::new(TB_GRID, true);
                }
                let c = ((i - 1) % cols as usize) as u8;
                // letztes Feld füllt die Zeile
                let n = if i == rest { cols - c } else { 1 };
                TbSpan::new(TB_GRID / cols * n, false)
            })
            .collect()
    }

    fn columns(&self, width_pt: f32) -> usize {
        if width_pt >= 120.0 * MM_TO_PT * self.factor() {
            3
        } else {
            2
        }
    }

    /// Felder auf das Raster gesetzt, dazu die Höhe jeder Zeile in pt. Die Felder folgen aufeinander,
    /// bis eine Zeile voll ist; ein Feld über mehrere Zeilen hält seinen Platz darunter frei.
    fn grid(&self, width_pt: f32) -> (Vec<Place>, Vec<f32>) {
        let auto;
        let layout = if self.custom_layout() {
            &self.layout
        } else {
            auto = self.auto_layout(width_pt);
            &auto
        };
        const COLS: usize = TB_GRID as usize;
        let mut used: Vec<[bool; COLS]> = Vec::new();
        let mut out: Vec<Place> = Vec::with_capacity(layout.len());
        let (mut row, mut col) = (0, 0);
        for (field, sp) in layout.iter().map(|s| s.clamp()).enumerate() {
            let (span, rows) = (sp.span as usize, sp.rows as usize);
            loop {
                while used.len() < row + rows {
                    used.push([false; COLS]);
                }
                if col + span <= COLS && used[row..row + rows].iter().all(|r| !r[col..col + span].contains(&true)) {
                    break;
                }
                col += 1;
                if col + span > COLS {
                    col = 0;
                    row += 1;
                }
            }
            for r in &mut used[row..row + rows] {
                r[col..col + span].fill(true);
            }
            out.push(Place { field, row, col, span, rows });
            col += span;
        }
        // Lücken schließen: Felder nach rechts verbreitern, sonst nach unten verlängern
        for p in &mut out {
            while p.col + p.span < COLS && used[p.row..p.row + p.rows].iter().all(|r| !r[p.col + p.span]) {
                for r in &mut used[p.row..p.row + p.rows] {
                    r[p.col + p.span] = true;
                }
                p.span += 1;
            }
        }
        for p in &mut out {
            while used.get(p.row + p.rows).is_some_and(|r| !r[p.col..p.col + p.span].contains(&true)) {
                used[p.row + p.rows][p.col..p.col + p.span].fill(true);
                p.rows += 1;
            }
        }
        // ein großes Feld in nur einer Zeile macht sie höher
        let heights = (0..used.len()).map(|r| self.row_pt(out.iter().any(|p| p.row == r && p.rows == 1 && layout[p.field].big))).collect();
        (out, heights)
    }

    /// Breite des Kastens in pt auf einem Blatt mit `room` pt freier Breite.
    fn width(&self, room: f32) -> f32 {
        (self.box_mm() * MM_TO_PT).min(room).max(40.0 * MM_TO_PT)
    }

    /// Breite und Höhe des Kastens in pt bei `room` pt freier Breite.
    pub fn size_in(&self, room: f32) -> (f32, f32) {
        if !self.visible() {
            return (0.0, 0.0);
        }
        let w = self.width(room);
        (w, self.grid(w).1.iter().sum())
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
        let (places, rows) = self.grid(w);
        let out = places
            .iter()
            .map(|p| TbCell {
                x: x + p.col as f32 * unit,
                y: y + rows[..p.row].iter().sum::<f32>(),
                w: p.span as f32 * unit,
                h: rows[p.row..p.row + p.rows].iter().sum(),
                field: p.field,
                big: self.span_of(p.field).big,
            })
            .collect();
        ((x, y, w, h), out)
    }

    /// Wie [`Self::cells_in`] auf einem Blatt ohne Rahmen mit Rand `margin` (pt).
    pub fn cells(&self, page: (f32, f32), margin: f32) -> ((f32, f32, f32, f32), Vec<TbCell>) {
        let m = margin.max(4.0 * MM_TO_PT);
        self.cells_in((m, m, page.0 - 2.0 * m, page.1 - 2.0 * m))
    }
}
