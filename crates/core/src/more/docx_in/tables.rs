//! Tabellen aus einem Word-Dokument.

use super::*;
use crate::engine::Look;
use crate::table::{CellFmt, HAlign, Options, VAlign, MAX_COLS, MAX_ROWS};

/// Eine Zelle, wie sie in der Datei steht.
struct Cell<'a> {
    row: usize,
    col: usize,
    cols: usize,
    /// setzt die Zelle darüber fort
    down: bool,
    /// `w:tcPr`
    pr: Option<&'a El>,
    look: Look,
    /// Vorlagen des ersten Absatzes ohne „Standard“, die unterste zuerst
    styles: Vec<&'a Style>,
    align: Option<HAlign>,
}

/// Teile der Tabellenvorlage, die hervorgehoben sind: Name in der Datei und Bit in `w:tblLook`.
const PARTS: [(&str, &str, u32); 4] = [("firstRow", "firstRow", 0x20), ("lastRow", "lastRow", 0x40), ("firstCol", "firstColumn", 0x80), ("lastCol", "lastColumn", 0x100)];

/// Füllfarbe einer Zelle; anders als bei Themen zählt auch Grau, denn darauf steht immer lesbare Schrift.
fn fill(pr: Option<&El>) -> Option<String> {
    let v = pr?.child("shd")?.attr("fill")?;
    (v.len() == 6 && v.bytes().all(|b| b.is_ascii_hexdigit())).then(|| format!("#{}", v.to_ascii_lowercase()))
}

/// Vorlage der Tabelle und welche ihrer Teile gelten.
struct Dress<'a> {
    /// die Vorlage und die, auf denen sie aufbaut, die unterste zuerst
    styles: Vec<&'a El>,
    on: [bool; 4],
    bands: bool,
}

impl<'a> Dress<'a> {
    fn new(doc: &'a Doc, t: &El) -> Dress<'a> {
        let pr = t.child("tblPr");
        let id = pr.and_then(|p| p.child("tblStyle")).and_then(|s| s.attr("val")).unwrap_or("");
        let styles = doc.chain(id).into_iter().rev().filter_map(|s| s.table.as_ref()).collect();
        let look = pr.and_then(|p| p.child("tblLook"));
        let bits = look.and_then(|l| l.attr("val")).and_then(|v| u32::from_str_radix(v, 16).ok()).unwrap_or(0);
        let flag = |name: &str, bit: u32| look.and_then(|l| l.attr(name)).map_or(bits & bit != 0, |v| matches!(v, "1" | "true" | "on"));
        Dress { styles, on: PARTS.map(|p| flag(p.1, p.2)), bands: !flag("noHBand", 0x200) }
    }

    fn part(&self, name: &'a str) -> impl Iterator<Item = &'a El> + '_ {
        self.styles.iter().flat_map(|s| &s.children).filter(move |c| c.local() == "tblStylePr" && c.attr("type") == Some(name))
    }

    /// Ob die Vorlage diesen Teil fett zeigt.
    fn bold(&self, k: usize) -> bool {
        let mut look = Look::default();
        self.part(PARTS[k].0).filter_map(|p| p.child("rPr")).for_each(|r| look.word(r));
        self.on[k] && look.heavy()
    }

    /// Schrift und Füllung, die die Vorlage einer Zelle gibt.
    fn cell(&self, r: usize, c: usize, rows: usize, cols: usize) -> (Look, Option<String>) {
        let at = [r == 0, r + 1 == rows, c == 0, c + 1 == cols];
        let mut look = Look::default();
        let mut ground = None;
        let mut put = |e: &El| {
            if let Some(r) = e.child("rPr") {
                look.word(r);
            }
            ground = fill(e.child("tcPr")).or(ground.take());
        };
        self.styles.iter().for_each(|s| put(s));
        // die Zeilen liegen über den Spalten
        let line = at[0] && self.on[0] || at[1] && self.on[1];
        if self.bands && !line {
            let second = (r + usize::from(!self.on[0])).is_multiple_of(2);
            self.part(if second { "band2Horz" } else { "band1Horz" }).for_each(&mut put);
        }
        for k in [3, 2, 1, 0] {
            if at[k] && self.on[k] {
                self.part(PARTS[k].0).for_each(&mut put);
            }
        }
        (look, ground)
    }
}

impl Doc {
    /// Ausrichtung, die für alle Absätze der Zelle gilt.
    fn align(&self, tc: &El) -> Option<HAlign> {
        let of = |p: &El| {
            let val = |e: &str| p.child("pPr").and_then(|p| p.child(e)).and_then(|j| j.attr("val"));
            let style = || self.chain(val("pStyle").unwrap_or(&self.normal)).iter().find_map(|s| s.align.as_deref());
            match val("jc").or_else(style) {
                Some("center") => HAlign::Center,
                Some("right" | "end") => HAlign::Right,
                _ => HAlign::Left,
            }
        };
        let mut all = tc.children.iter().filter(|c| c.local() == "p").map(of);
        let first = all.next()?;
        all.all(|a| a == first).then_some(first)
    }

    /// Word-Tabelle mit verbundenen Zellen und ihrem Format; sehr lange werden auf mehrere verteilt.
    pub(super) fn table(&self, t: &El) -> Vec<Table> {
        let mut rows: Vec<Vec<String>> = Vec::new();
        let mut found_cells: Vec<Cell> = Vec::new();
        let mut repeats = false;
        let nothing = El::default();
        let normal = self.styles.get(&self.normal);
        for (r, tr) in t.children.iter().filter(|c| c.local() == "tr").enumerate() {
            let mut row = Vec::new();
            repeats |= r == 0 && tr.child("trPr").is_some_and(|p| p.child("tblHeader").is_some_and(|h| !matches!(h.attr("val"), Some("0" | "false"))));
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
                let p = tc.child("p").unwrap_or(&nothing);
                let style = p.child("pPr").and_then(|p| p.child("pStyle")).and_then(|s| s.attr("val")).unwrap_or("");
                let styles = self.chain(style).into_iter().rev().filter(|s| !normal.is_some_and(|n| std::ptr::eq(*s, n))).collect();
                let look = self.shared(p, found.runs, 0).0;
                found_cells.push(Cell { row: r, col: row.len(), cols, down, pr, look, styles, align: self.align(tc) });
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
        let height = |r: usize, c: usize| 1 + (r + 1..).take_while(|&k| found_cells.iter().any(|s| s.row == k && s.col == c && s.down)).count();
        let merges: Vec<(usize, usize, usize, usize)> = found_cells.iter().filter(|s| !s.down).map(|s| (s.row, s.col, height(s.row, s.col), s.cols)).filter(|m| m.2 * m.3 > 1).collect();

        let dress = Dress::new(self, t);
        let mut top = found_cells.iter().filter(|c| c.row == 0 && !rows[0][c.col].is_empty()).peekable();
        let header = repeats || dress.bold(0) || (top.peek().is_some() && top.all(|c| c.over(Look::default()).heavy() || c.look.heavy()));
        let options = Options { header, total: dress.bold(1), first_col: dress.bold(2), last_col: dress.bold(3), ..Default::default() };
        let (all, base) = (rows.len(), self.base(&self.normal));
        rows.chunks(MAX_ROWS)
            .enumerate()
            .map(|(k, cells)| {
                let mut t = Table { cells: cells.to_vec(), fmt: Default::default() };
                let from = k * MAX_ROWS;
                let here = from..from + cells.len();
                // Kopf und Ergebnis stehen nur im ersten und im letzten Stück
                t.fmt.options = Options { header: header && k == 0, total: options.total && here.end == all, ..options };
                for &(r, c, h, w) in merges.iter().filter(|m| m.0 >= from && m.0 + m.2 <= here.end) {
                    // eine unmögliche Verbindung in der Datei bleibt einfach geteilt
                    t.merge(r - from, c, h, w).ok();
                }
                for c in found_cells.iter().filter(|c| !c.down && here.contains(&c.row)) {
                    let (under, ground) = dress.cell(c.row, c.col, all, cols);
                    c.put(&mut t, c.row - from, (&c.over(under), ground), base);
                }
                t
            })
            .collect()
    }
}

impl Cell<'_> {
    /// Aussehen der Tabellenvorlage und darüber das der Absatzvorlage. In der Zelle zählt sie mit, denn dort
    /// zeigt sie keine Ebene der Map.
    fn over(&self, mut look: Look) -> Look {
        self.styles.iter().filter_map(|s| s.look.as_ref()).for_each(|r| look.word(r));
        look
    }

    /// Format in die Tabelle schreiben, soweit es vom Üblichen abweicht.
    fn put(&self, t: &mut Table, r: usize, (under, ground): (&Look, Option<String>), base: f32) {
        let usual = t.fmt.look(r, self.col, t.rows(), t.cols());
        let mut f: CellFmt = self.look.cell(under, base, usual.bold);
        if t.cells[r][self.col].is_empty() {
            // was man später hineinschreibt, sieht aus wie der Rest der Zeile
            f.bold = None;
        }
        f.h = self.align.filter(|a| *a != usual.h);
        let of = |name: &str| self.pr.and_then(|p| p.child(name)).and_then(|v| v.attr("val"));
        f.v = match of("vAlign") {
            Some("top") => Some(VAlign::Top),
            Some("bottom") => Some(VAlign::Bottom),
            _ => None,
        };
        f.turn = match of("textDirection") {
            Some("tbRl" | "tbRlV" | "rl") => Some(90),
            Some("btLr" | "lr") => Some(270),
            _ => None,
        };
        if !f.is_empty() {
            t.fmt.cells.insert((r, self.col), f);
        }
        if let Some(c) = fill(self.pr).or_else(|| self.look.ground().map(String::from)).or(ground) {
            t.fmt.fills.push((r, self.col, c));
        }
    }
}

#[cfg(test)]
#[path = "tables_tests.rs"]
mod tests;
