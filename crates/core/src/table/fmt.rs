//! Gestaltung einer Tabelle: Speicherform, verbundene Zellen, Größen.

use super::*;
use std::collections::BTreeMap;

/// Verbundener Bereich: linke obere Zelle und Ausdehnung.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Merge {
    pub row: usize,
    pub col: usize,
    pub rows: usize,
    pub cols: usize,
}

impl Merge {
    pub fn contains(&self, r: usize, c: usize) -> bool {
        r >= self.row && r < self.row + self.rows && c >= self.col && c < self.col + self.cols
    }
    pub fn intersects(&self, o: &Merge) -> bool {
        self.row < o.row + o.rows && o.row < self.row + self.rows && self.col < o.col + o.cols && o.col < self.col + self.cols
    }
    pub(super) fn inside(&self, o: &Merge) -> bool {
        self.row >= o.row && self.col >= o.col && self.row + self.rows <= o.row + o.rows && self.col + self.cols <= o.col + o.cols
    }
}

/// Tabellenformatoptionen: welche Teile die Formatvorlage hervorhebt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Options {
    pub header: bool,
    pub total: bool,
    pub band_rows: bool,
    pub first_col: bool,
    pub last_col: bool,
    pub band_cols: bool,
}

impl Default for Options {
    /// wie in Word: Überschrift, erste Spalte und verbundene Zeilen (gebändert)
    fn default() -> Self {
        Options { header: true, total: false, band_rows: true, first_col: false, last_col: false, band_cols: false }
    }
}

impl Options {
    fn encode(self) -> String {
        [(self.header, 'H'), (self.total, 'T'), (self.band_rows, 'R'), (self.first_col, 'F'), (self.last_col, 'L'), (self.band_cols, 'C')].into_iter().map(|(on, k)| if on { k } else { '-' }).collect()
    }
    fn decode(s: &str) -> Self {
        let on = |k: char| s.contains(k);
        Options { header: on('H'), total: on('T'), band_rows: on('R'), first_col: on('F'), last_col: on('L'), band_cols: on('C') }
    }
}

/// Gestaltung einer Tabelle.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TableFmt {
    pub merges: Vec<Merge>,
    /// Zellfarben: (Zeile, Spalte, #rrggbb oder „none“ = ausdrücklich keine)
    pub fills: Vec<(usize, usize, String)>,
    /// feste Spaltenbreiten in Pixel
    pub widths: Vec<(usize, f32)>,
    /// Mindesthöhen von Zeilen in Pixel
    pub heights: Vec<(usize, f32)>,
    /// Schrift, Ausrichtung und Formel je Zelle
    pub cells: BTreeMap<(usize, usize), CellFmt>,
    /// waagrechte Linien: (Linie 0..=Zeilen, Spalte)
    pub lines_h: BTreeMap<(usize, usize), Line>,
    /// senkrechte Linien: (Zeile, Linie 0..=Spalten)
    pub lines_v: BTreeMap<(usize, usize), Line>,
    /// Kennung der Formatvorlage; leer = wie das Thema des Punkts
    pub style: String,
    pub options: Options,
    /// Zellenbegrenzungen (Abstand links/rechts, oben/unten) in Pixel
    pub margins: Option<(f32, f32)>,
    /// Lage der Tabelle im Punkt
    pub align: Option<HAlign>,
}

pub(super) fn is_hex(c: &str) -> bool {
    c.len() == 7 && c.starts_with('#') && c[1..].chars().all(|x| x.is_ascii_hexdigit())
}

/// Grenzen für Spaltenbreiten und Zeilenhöhen in Pixel
pub const WIDTH_RANGE: (f32, f32) = (20.0, 600.0);
pub const HEIGHT_RANGE: (f32, f32) = (12.0, 600.0);

fn encode_lines(key: char, m: &BTreeMap<(usize, usize), Line>, v: &mut Vec<String>) {
    v.extend(m.iter().map(|((a, b), l)| format!("{key} {a} {b} {} {} {}", l.kind.id(), l.width, l.color)));
}

impl TableFmt {
    pub fn is_empty(&self) -> bool {
        *self == TableFmt::default()
    }

    /// Lesbare Kurzform: `m 1 0 2 1;f 0 0 #ffeeaa;w 2 140;c 0 1 b1,hcenter;H 0 0 solid 1 #000000`.
    pub fn encode(&self) -> String {
        let mut v: Vec<String> = Vec::new();
        v.extend(self.merges.iter().map(|m| format!("m {} {} {} {}", m.row, m.col, m.rows, m.cols)));
        v.extend(self.fills.iter().map(|(r, c, col)| format!("f {r} {c} {col}")));
        v.extend(self.widths.iter().map(|(c, w)| format!("w {c} {}", w.round())));
        v.extend(self.heights.iter().map(|(r, h)| format!("h {r} {}", h.round())));
        v.extend(self.cells.iter().filter(|(_, f)| !f.is_empty()).map(|((r, c), f)| format!("c {r} {c} {}", f.encode())));
        encode_lines('H', &self.lines_h, &mut v);
        encode_lines('V', &self.lines_v, &mut v);
        if !self.style.is_empty() || self.options != Options::default() {
            v.push(format!("y {} {}", if self.style.is_empty() { "-" } else { &self.style }, self.options.encode()));
        }
        if let Some((x, y)) = self.margins {
            v.push(format!("p {x} {y}"));
        }
        if let Some(a) = self.align {
            v.push(format!("a {}", a.id()));
        }
        v.join(";")
    }

    /// Gegenstück zu [`encode`](Self::encode); Unlesbares wird übergangen.
    pub fn decode(s: &str) -> TableFmt {
        let mut f = TableFmt::default();
        for part in s.split(';') {
            f.decode_part(part);
        }
        f
    }

    fn decode_part(&mut self, part: &str) -> Option<()> {
        let w: Vec<&str> = part.split_whitespace().collect();
        let n = |i: usize| w.get(i).and_then(|x| x.parse::<usize>().ok());
        let px = |i: usize| w.get(i).and_then(|x| x.parse::<f32>().ok()).filter(|x| x.is_finite());
        match *w.first()? {
            "m" => {
                let (row, col, rows, cols) = (n(1)?, n(2)?, n(3)?, n(4)?);
                if rows >= 1 && cols >= 1 && rows <= MAX_ROWS && cols <= MAX_COLS && rows * cols > 1 && row < MAX_ROWS && col < MAX_COLS {
                    self.merges.push(Merge { row, col, rows, cols });
                }
            }
            "f" => {
                let col = *w.get(3)?;
                if is_hex(col) || col == crate::theme::NO_COLOR {
                    self.fills.push((n(1)?, n(2)?, col.to_lowercase()));
                }
            }
            "w" => self.widths.push((n(1)?, px(2)?.clamp(WIDTH_RANGE.0, WIDTH_RANGE.1))),
            "h" => self.heights.push((n(1)?, px(2)?.clamp(HEIGHT_RANGE.0, HEIGHT_RANGE.1))),
            "c" => {
                let c = CellFmt::decode(w.get(3)?);
                if !c.is_empty() {
                    self.cells.insert((n(1)?, n(2)?), c);
                }
            }
            k @ ("H" | "V") => {
                let color = w.get(5).copied().filter(|c| is_hex(c))?;
                let line = Line::new(LineKind::from_id(w.get(3)?)?, px(4)?, color);
                let at = (n(1)?, n(2)?);
                if k == "H" { &mut self.lines_h } else { &mut self.lines_v }.insert(at, line);
            }
            "y" => {
                let id = *w.get(1)?;
                if id == "-" || style_exists(id) {
                    self.style = id.trim_matches('-').to_string();
                }
                self.options = Options::decode(w.get(2)?);
            }
            "p" => self.margins = Some((px(1)?.clamp(0.0, 60.0), px(2)?.clamp(0.0, 60.0))),
            "a" => self.align = HAlign::from_id(w.get(1)?),
            _ => {}
        }
        Some(())
    }

    /// Alles entfernen, was nicht mehr in eine Tabelle dieser Größe passt; überlappende
    /// Verbindungen fallen weg (die erste bleibt).
    pub fn fit(&mut self, rows: usize, cols: usize) {
        for m in &mut self.merges {
            m.rows = m.rows.min(rows.saturating_sub(m.row));
            m.cols = m.cols.min(cols.saturating_sub(m.col));
        }
        let mut kept: Vec<Merge> = Vec::new();
        for m in self.merges.drain(..) {
            if m.rows >= 1 && m.cols >= 1 && m.rows * m.cols > 1 && !kept.iter().any(|k| k.intersects(&m)) {
                kept.push(m);
            }
        }
        self.merges = kept;
        let mut seen = std::collections::HashSet::new();
        self.fills.retain(|(r, c, _)| *r < rows && *c < cols && seen.insert((*r, *c)));
        self.widths.retain(|(c, _)| *c < cols);
        self.heights.retain(|(r, _)| *r < rows);
        self.cells.retain(|(r, c), f| *r < rows && *c < cols && !f.is_empty());
        self.lines_h.retain(|(r, c), _| *r <= rows && *c < cols);
        self.lines_v.retain(|(r, c), _| *r < rows && *c <= cols);
    }

    /// Verbindung, in der die Zelle liegt.
    pub fn merge_at(&self, r: usize, c: usize) -> Option<Merge> {
        self.merges.iter().copied().find(|m| m.contains(r, c))
    }

    /// Linke obere Zelle der Verbindung, in der die Zelle liegt (sonst die Zelle selbst).
    pub fn anchor(&self, r: usize, c: usize) -> (usize, usize) {
        self.merge_at(r, c).map_or((r, c), |m| (m.row, m.col))
    }

    /// Bereich (oben, links, unten, rechts) so erweitern, dass er keine Verbindung durchschneidet.
    pub fn grow(&self, mut a: (usize, usize, usize, usize)) -> (usize, usize, usize, usize) {
        loop {
            let before = a;
            for m in &self.merges {
                if m.row <= a.2 && a.0 < m.row + m.rows && m.col <= a.3 && a.1 < m.col + m.cols {
                    a = (a.0.min(m.row), a.1.min(m.col), a.2.max(m.row + m.rows - 1), a.3.max(m.col + m.cols - 1));
                }
            }
            if a == before {
                return a;
            }
        }
    }

    /// Ausdehnung der Zelle, wenn sie sichtbar ist (linke obere Zelle einer Verbindung oder
    /// eine gewöhnliche Zelle); `None` für verdeckte Zellen.
    pub fn span(&self, r: usize, c: usize) -> Option<(usize, usize)> {
        match self.merge_at(r, c) {
            Some(m) if m.row == r && m.col == c => Some((m.rows, m.cols)),
            Some(_) => None,
            None => Some((1, 1)),
        }
    }

    /// Eigene Farbe der Zelle (`none` = ausdrücklich keine).
    pub fn fill(&self, r: usize, c: usize) -> Option<&str> {
        self.fills.iter().find(|(fr, fc, _)| *fr == r && *fc == c).map(|(_, _, col)| col.as_str())
    }

    pub fn width(&self, c: usize) -> Option<f32> {
        self.widths.iter().find(|(wc, _)| *wc == c).map(|(_, w)| *w)
    }

    pub fn height(&self, r: usize) -> Option<f32> {
        self.heights.iter().find(|(hr, _)| *hr == r).map(|(_, h)| *h)
    }

    /// Abstand des Texts zum Zellrand (links/rechts, oben/unten).
    pub fn padding(&self) -> (f32, f32) {
        self.margins.unwrap_or((7.0, 2.4))
    }
}

/// Gestaltung der Tabelle eines Punkts (leer, wenn keine gesetzt ist).
pub fn fmt_of(n: &crate::model::Node) -> TableFmt {
    n.prop(P_TABLE_FMT).map(TableFmt::decode).unwrap_or_default()
}

/// Gestaltung an den Punkt schreiben (passend zur Größe seiner Tabelle).
pub fn set_fmt(n: &mut crate::model::Node, mut f: TableFmt) {
    match &n.table {
        Some(t) => {
            f.fit(t.len(), t.first().map(Vec::len).unwrap_or(0));
            let enc = f.encode();
            n.set_prop(P_TABLE_FMT, Some(enc.as_str()).filter(|e| !e.is_empty()));
        }
        None => n.set_prop(P_TABLE_FMT, None),
    }
}
