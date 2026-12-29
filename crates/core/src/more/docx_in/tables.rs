//! Tabellen aus einem Word-Dokument.

use super::*;
use crate::table::{MAX_COLS, MAX_ROWS};

impl Doc {
    /// Word-Tabelle mit verbundenen Zellen; sehr lange werden auf mehrere verteilt.
    pub(super) fn table(&self, t: &El) -> Vec<Table> {
        let mut rows: Vec<Vec<String>> = Vec::new();
        // (Zeile, Spalte, Spalten, setzt die Zelle darüber fort)
        let mut spans: Vec<(usize, usize, usize, bool)> = Vec::new();
        for (r, tr) in t.children.iter().filter(|c| c.local() == "tr").enumerate() {
            let mut row = Vec::new();
            for tc in tr.children.iter().filter(|c| c.local() == "tc") {
                let pr = tc.child("tcPr");
                let cols = number(pr.and_then(|p| p.child("gridSpan"))).unwrap_or(1).clamp(1, MAX_COLS);
                let down = pr.and_then(|p| p.child("vMerge")).is_some_and(|v| v.attr("val") != Some("restart"));
                if row.len() + cols > MAX_COLS {
                    break;
                }
                let mut text = String::new();
                let mut found = Found::default();
                self.inline(tc, &mut text, &mut found);
                for t in found.feet {
                    text.push_str(&format!(" ({t})"));
                }
                spans.push((r, row.len(), cols, down));
                row.push(text.trim().to_string());
                row.resize(row.len() + cols - 1, String::new());
            }
            rows.push(row);
        }
        let cols = rows.iter().map(Vec::len).max().unwrap_or(0);
        if cols == 0 {
            return Vec::new();
        }
        for r in &mut rows {
            r.resize(cols, String::new());
        }
        let height = |r: usize, c: usize| 1 + (r + 1..).take_while(|&k| spans.iter().any(|s| s.0 == k && s.1 == c && s.3)).count();
        let merges: Vec<(usize, usize, usize, usize)> = spans.iter().filter(|s| !s.3).map(|&(r, c, n, _)| (r, c, height(r, c), n)).filter(|m| m.2 * m.3 > 1).collect();
        rows.chunks(MAX_ROWS)
            .enumerate()
            .map(|(k, cells)| {
                let mut t = Table { cells: cells.to_vec(), fmt: Default::default() };
                let from = k * MAX_ROWS;
                for &(r, c, h, w) in merges.iter().filter(|m| m.0 >= from && m.0 + m.2 <= from + cells.len()) {
                    // eine unmögliche Verbindung in der Datei bleibt einfach geteilt
                    t.merge(r - from, c, h, w).ok();
                }
                t
            })
            .collect()
    }
}
