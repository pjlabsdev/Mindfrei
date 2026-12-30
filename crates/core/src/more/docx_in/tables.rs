//! Tabellen aus einem Word-Dokument.

use super::*;
use crate::engine::Look;
use crate::table::{CellFmt, Edges, HAlign, Options, VAlign, MAX_COLS, MAX_ROWS};

/// Eine Zelle, wie sie in der Datei steht.
struct Cell<'a> {
    /// `w:tc`
    tc: &'a El,
    row: usize,
    col: usize,
    cols: usize,
    /// setzt die Zelle darüber fort
    down: bool,
}

/// Was die Vorlagen und die Angaben darin einer Zelle geben.
#[derive(Default)]
struct Dressed {
    look: Look,
    ground: Option<String>,
    align: Option<HAlign>,
}

/// Teile der Tabellenvorlage, die hervorgehoben sind: Name in der Datei und Bit in `w:tblLook`.
const PARTS: [(&str, &str, u32); 4] = [("firstRow", "firstRow", 0x20), ("lastRow", "lastRow", 0x40), ("firstCol", "firstColumn", 0x80), ("lastCol", "lastColumn", 0x100)];

/// Füllfarbe einer Zelle; anders als bei Themen zählt auch Grau, denn darauf steht immer lesbare Schrift.
fn fill(pr: Option<&El>) -> Option<String> {
    let v = pr?.child("shd")?.attr("fill")?;
    (v.len() == 6 && v.bytes().all(|b| b.is_ascii_hexdigit())).then(|| format!("#{}", v.to_ascii_lowercase()))
}

fn side(pr: Option<&El>) -> Option<HAlign> {
    halign(pr?.child("jc")?.attr("val")?)
}

fn halign(v: &str) -> Option<HAlign> {
    match v {
        "center" => Some(HAlign::Center),
        "right" | "end" => Some(HAlign::Right),
        _ => Some(HAlign::Left),
    }
}

/// Wofür ein Teil der Vorlage gilt: die Tabelle, eine Zeile (auch ein Band) oder eine Spalte.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Reach {
    All,
    Row,
    Col,
}

/// Vorlage der Tabelle und welche ihrer Teile gelten.
struct Dress<'a> {
    /// die Vorlage und die, auf denen sie aufbaut, die unterste zuerst
    styles: Vec<&'a El>,
    on: [bool; 4],
    /// gebänderte Zeilen und Spalten
    bands: (bool, bool),
}

impl<'a> Dress<'a> {
    fn new(doc: &'a Doc, t: &El) -> Dress<'a> {
        let pr = t.child("tblPr");
        let id = pr.and_then(|p| p.child("tblStyle")).and_then(|s| s.attr("val")).unwrap_or("");
        let styles = doc.chain(id).into_iter().rev().filter_map(|s| s.table.as_ref()).collect();
        let look = pr.and_then(|p| p.child("tblLook"));
        let bits = look.and_then(|l| l.attr("val")).and_then(|v| u32::from_str_radix(v, 16).ok()).unwrap_or(0);
        let flag = |name: &str, bit: u32| look.and_then(|l| l.attr(name)).map_or(bits & bit != 0, |v| matches!(v, "1" | "true" | "on"));
        Dress { styles, on: PARTS.map(|p| flag(p.1, p.2)), bands: (!flag("noHBand", 0x200), !flag("noVBand", 0x400)) }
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

    /// Was von der Vorlage für eine Zelle gilt, das Unterste zuerst; `end`: ihre letzte Spalte.
    fn layers(&self, (r, c): (usize, usize), end: usize, rows: usize, cols: usize) -> Vec<(&'a El, Reach)> {
        let at = [r == 0, r + 1 == rows, c == 0, end + 1 == cols].iter().zip(self.on).map(|(a, on)| *a && on).collect::<Vec<_>>();
        let mut out: Vec<(&El, Reach)> = self.styles.iter().map(|s| (*s, Reach::All)).collect();
        // ganz unten die Bänder der Spalten, ganz oben die erste und die letzte Zeile
        let second = |i: usize, head: bool| (i + usize::from(!head)).is_multiple_of(2);
        if self.bands.1 && !at.contains(&true) {
            out.extend(self.part(if second(c, self.on[2]) { "band2Vert" } else { "band1Vert" }).map(|e| (e, Reach::Col)));
        }
        if self.bands.0 && !at[0] && !at[1] {
            out.extend(self.part(if second(r, self.on[0]) { "band2Horz" } else { "band1Horz" }).map(|e| (e, Reach::Row)));
        }
        for k in [3, 2, 1, 0] {
            if at[k] {
                out.extend(self.part(PARTS[k].0).map(|e| (e, if k < 2 { Reach::Row } else { Reach::Col })));
            }
        }
        out
    }
}

fn dressed(layers: &[(&El, Reach)]) -> Dressed {
    let mut d = Dressed::default();
    for (e, _) in layers {
        if let Some(r) = e.child("rPr") {
            d.look.word(r);
        }
        d.ground = fill(e.child("tcPr")).or(d.ground.take());
        d.align = side(e.child("pPr")).or(d.align);
    }
    d
}

impl Doc {
    /// Text einer Zelle und das Format, das überall darin gilt. In der Zelle zählen auch die Vorlagen der
    /// Absätze, denn dort zeigt sie keine Ebene der Map.
    fn cell(&self, tc: &El, d: &mut Dressed) -> String {
        let (mut text, mut found) = (String::new(), Found::default());
        let mut aligns = Vec::new();
        for e in &tc.children {
            let mut look = d.look.clone();
            if e.local() == "p" {
                let ppr = e.child("pPr");
                let style = ppr.and_then(|p| p.child("pStyle")).and_then(|s| s.attr("val")).unwrap_or(&self.normal);
                let chain = self.chain(style);
                // „Standard“ liegt unter der Tabellenvorlage
                let normal = self.styles.get(&self.normal);
                for r in chain.iter().rev().filter(|s| !normal.is_some_and(|n| std::ptr::eq(**s, n))).filter_map(|s| s.look.as_ref()) {
                    look.word(r);
                }
                if let Some(p) = ppr {
                    look.shade(p);
                }
                aligns.push(side(ppr).or_else(|| halign(chain.iter().find_map(|s| s.align.as_deref())?)).or(d.align).unwrap_or_default());
            }
            found.under = Some(look);
            self.piece(e, &mut text, &mut found);
        }
        for t in found.feet {
            text.push_str(&format!(" ({t})"));
        }
        let mut all = None;
        for look in found.runs.into_iter().filter_map(|r| r.1) {
            crate::engine::add_look(&mut all, look);
        }
        d.look = all.unwrap_or_default();
        d.align = aligns.first().copied().filter(|a| aligns.iter().all(|b| a == b));
        text.trim().to_string()
    }

    /// Word-Tabelle mit verbundenen Zellen und ihrem Format; sehr lange werden auf mehrere verteilt.
    pub(super) fn table(&self, t: &El) -> Vec<Table> {
        let mut rows: Vec<Vec<String>> = Vec::new();
        let mut found_cells: Vec<Cell> = Vec::new();
        let mut repeats = false;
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
                found_cells.push(Cell { tc, row: r, col: row.len(), cols, down });
                row.push(String::new());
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
        let (all, base) = (rows.len(), self.base(&self.normal));
        let mut lines = Edges::default();
        let dressed: Vec<Dressed> = found_cells
            .iter()
            .map(|c| {
                let layers = dress.layers((c.row, c.col), c.col + c.cols - 1, all, cols);
                let ends = [c.row == 0, c.row + 1 == all, c.col == 0, c.col + c.cols == cols];
                lines.cell((c.row, c.col), (1, c.cols), false, &edges::given(&layers, t.child("tblPr"), ends));
                if let Some(own) = edges::own(c.tc.child("tcPr")) {
                    lines.cell((c.row, c.col), (1, c.cols), true, &own);
                }
                let mut d = dressed(&layers);
                rows[c.row][c.col] = self.cell(c.tc, &mut d);
                d
            })
            .collect();
        let mut top = found_cells.iter().zip(&dressed).filter(|(c, _)| c.row == 0 && !rows[0][c.col].is_empty()).peekable();
        let header = repeats || dress.bold(0) || (top.peek().is_some() && top.all(|(_, d)| d.look.heavy()));
        let options = Options { header, total: dress.bold(1), first_col: dress.bold(2), last_col: dress.bold(3), ..Default::default() };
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
                for (c, d) in found_cells.iter().zip(&dressed).filter(|(c, _)| !c.down && here.contains(&c.row)) {
                    c.put(&mut t, c.row - from, d, base);
                }
                lines.put(&mut t, from, 0.5, true);
                t
            })
            .collect()
    }
}

impl Cell<'_> {
    /// Format in die Tabelle schreiben, soweit es vom Üblichen abweicht.
    fn put(&self, t: &mut Table, r: usize, d: &Dressed, base: f32) {
        let usual = t.fmt.look(r, self.col, t.rows(), t.cols());
        let mut f: CellFmt = d.look.cell(base, usual.bold);
        if t.cells[r][self.col].is_empty() {
            // was man später hineinschreibt, sieht aus wie der Rest der Zeile
            f.bold = None;
        }
        f.h = d.align.filter(|a| *a != usual.h);
        let pr = self.tc.child("tcPr");
        let of = |name: &str| pr.and_then(|p| p.child(name)).and_then(|v| v.attr("val"));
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
        if let Some(c) = fill(pr).or_else(|| d.look.ground().map(String::from)).or_else(|| d.ground.clone()) {
            t.fmt.fills.push((r, self.col, c));
        }
    }
}

#[cfg(test)]
#[path = "tables_tests.rs"]
mod tests;
