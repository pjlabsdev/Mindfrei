//! Tabellen im Punkt bearbeiten: Zeilen und Spalten einfügen und löschen, Zellen verbinden und
//! teilen, Transponieren, Rechnen (Summe, Mittelwert, Anzahl, Größter, Kleinster), Zellfarbe und
//! Spaltenbreite.
//!
//! Der Text der Zellen steht in `Node::table`; verbundene Zellen, Farben und Breiten stehen als
//! eigene Eigenschaft [`P_TABLE_FMT`] am Punkt (in der Datei ein Attribut), damit ältere Dateien
//! und andere Programme die Tabelle unverändert lesen.

use crate::engine::{always, str_param, CommandSpec, Result, Session};
use crate::model::NodeId;
use serde_json::{json, Value as Json};

mod ops;
mod commands;
pub use commands::*;

/// Gestaltung der Tabelle (verbundene Zellen, Farben, Spaltenbreiten)
pub const P_TABLE_FMT: &str = "MINDFREI_TABLE_FMT";
pub const MAX_ROWS: usize = 50;
pub const MAX_COLS: usize = 20;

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
    fn intersects(&self, o: &Merge) -> bool {
        self.row < o.row + o.rows && o.row < self.row + self.rows && self.col < o.col + o.cols && o.col < self.col + self.cols
    }
    fn inside(&self, o: &Merge) -> bool {
        self.row >= o.row && self.col >= o.col && self.row + self.rows <= o.row + o.rows && self.col + self.cols <= o.col + o.cols
    }
}

/// Gestaltung einer Tabelle.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TableFmt {
    pub merges: Vec<Merge>,
    /// Zellfarben: (Zeile, Spalte, #rrggbb)
    pub fills: Vec<(usize, usize, String)>,
    /// feste Spaltenbreiten in Pixel
    pub widths: Vec<(usize, f32)>,
}

fn is_hex(c: &str) -> bool {
    c.len() == 7 && c.starts_with('#') && c[1..].chars().all(|x| x.is_ascii_hexdigit())
}

impl TableFmt {
    pub fn is_empty(&self) -> bool {
        self.merges.is_empty() && self.fills.is_empty() && self.widths.is_empty()
    }

    /// Lesbare Kurzform: `m 1 0 2 1;f 0 0 #ffeeaa;w 2 140`.
    pub fn encode(&self) -> String {
        let mut v: Vec<String> = Vec::new();
        v.extend(self.merges.iter().map(|m| format!("m {} {} {} {}", m.row, m.col, m.rows, m.cols)));
        v.extend(self.fills.iter().map(|(r, c, col)| format!("f {r} {c} {col}")));
        v.extend(self.widths.iter().map(|(c, w)| format!("w {c} {}", w.round())));
        v.join(";")
    }

    /// Gegenstück zu [`encode`](Self::encode); Unlesbares wird übergangen.
    pub fn decode(s: &str) -> TableFmt {
        let mut f = TableFmt::default();
        for part in s.split(';') {
            let w: Vec<&str> = part.split_whitespace().collect();
            let n = |i: usize| w.get(i).and_then(|x| x.parse::<usize>().ok());
            match w.first().copied() {
                Some("m") => {
                    if let (Some(row), Some(col), Some(rows), Some(cols)) = (n(1), n(2), n(3), n(4)) {
                        if rows >= 1 && cols >= 1 && rows * cols > 1 && row < MAX_ROWS && col < MAX_COLS {
                            f.merges.push(Merge { row, col, rows, cols });
                        }
                    }
                }
                Some("f") => {
                    if let (Some(r), Some(c), Some(col)) = (n(1), n(2), w.get(3)) {
                        if is_hex(col) {
                            f.fills.push((r, c, col.to_lowercase()));
                        }
                    }
                }
                Some("w") => {
                    if let (Some(c), Some(px)) = (n(1), w.get(2).and_then(|x| x.parse::<f32>().ok()).filter(|x| x.is_finite())) {
                        f.widths.push((c, px.clamp(20.0, 600.0)));
                    }
                }
                _ => {}
            }
        }
        f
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
        self.fills.retain(|(r, c, _)| *r < rows && *c < cols);
        let mut seen = Vec::new();
        self.fills.retain(|(r, c, _)| {
            let new = !seen.contains(&(*r, *c));
            seen.push((*r, *c));
            new
        });
        self.widths.retain(|(c, _)| *c < cols);
    }

    /// Verbindung, in der die Zelle liegt.
    pub fn merge_at(&self, r: usize, c: usize) -> Option<Merge> {
        self.merges.iter().copied().find(|m| m.contains(r, c))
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

    pub fn fill(&self, r: usize, c: usize) -> Option<&str> {
        self.fills.iter().find(|(fr, fc, _)| *fr == r && *fc == c).map(|(_, _, col)| col.as_str())
    }

    pub fn width(&self, c: usize) -> Option<f32> {
        self.widths.iter().find(|(wc, _)| *wc == c).map(|(_, w)| *w)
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

/// Tabelle mit Gestaltung, die die Bearbeitung gemeinsam ändert.
#[derive(Clone, Debug, PartialEq)]
pub struct Table {
    pub cells: Vec<Vec<String>>,
    pub fmt: TableFmt,
}

/// Rechenarten für [`Table::calc`].
pub const CALCS: [&str; 5] = ["sum", "avg", "count", "max", "min"];

/// Deutsche Bezeichnung einer Rechenart (für die Beschriftung der Ergebniszeile).
pub fn calc_label(f: &str) -> &'static str {
    match f {
        "sum" => "Summe",
        "avg" => "Mittelwert",
        "count" => "Anzahl",
        "max" => "Größter Wert",
        "min" => "Kleinster Wert",
        _ => "",
    }
}

/// Beschriftung einer Ergebniszeile oder -spalte.
fn is_result(s: &str) -> bool {
    CALCS.iter().any(|f| calc_label(f) == s.trim())
}

/// Zahl aus einer Zelle: erlaubt „12.400“, „1.234,5“, „1,5“, „3.25“, „-7“, „12 %“, „€ 30“.
/// Zweiter Wert: deutsche Schreibweise (Komma oder Tausenderpunkt) erkannt.
pub fn parse_number(s: &str) -> Option<(f64, bool)> {
    let t: String = s.trim().chars().filter(|c| !c.is_whitespace() && !matches!(c, '€' | '$' | '%' | '£' | '\u{a0}' | '\'')).collect();
    if t.is_empty() || !t.chars().any(|c| c.is_ascii_digit()) {
        return None;
    }
    let (comma, dot) = (t.contains(','), t.contains('.'));
    let thousands_dots = |x: &str| {
        let parts: Vec<&str> = x.trim_start_matches(['-', '+']).split('.').collect();
        parts.len() > 1 && !parts[0].is_empty() && parts[0].len() <= 3 && parts[1..].iter().all(|p| p.len() == 3)
    };
    let (norm, de) = match (comma, dot) {
        (true, true) => {
            if t.rfind(',') > t.rfind('.') {
                (t.replace('.', "").replace(',', "."), true)
            } else {
                (t.replace(',', ""), false)
            }
        }
        (true, false) => (t.replace(',', "."), true),
        (false, true) if thousands_dots(&t) => (t.replace('.', ""), true),
        _ => (t.clone(), false),
    };
    norm.parse::<f64>().ok().filter(|v| v.is_finite()).map(|v| (v, de))
}

/// Ergebnis lesbar: ganze Zahlen ohne Nachkommastellen, sonst höchstens zwei; deutsch mit
/// Komma und Tausenderpunkt, wenn die Zellen so geschrieben waren.
pub fn format_number(v: f64, de: bool) -> String {
    let neg = v < 0.0;
    let r = (v.abs() * 100.0).round() / 100.0;
    let int = r.trunc() as u64;
    let frac = ((r - r.trunc()) * 100.0).round() as u64;
    let digits = int.to_string();
    let mut grouped = String::new();
    for (i, ch) in digits.chars().enumerate() {
        if de && i > 0 && (digits.len() - i).is_multiple_of(3) {
            grouped.push('.');
        }
        grouped.push(ch);
    }
    let mut s = if neg && (int > 0 || frac > 0) { format!("-{grouped}") } else { grouped };
    if frac > 0 {
        let f = format!("{frac:02}");
        let f = f.trim_end_matches('0');
        s.push(if de { ',' } else { '.' });
        s.push_str(f);
    }
    s
}

#[cfg(test)]
mod tests;
