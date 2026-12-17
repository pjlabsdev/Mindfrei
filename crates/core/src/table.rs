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

impl Table {
    pub fn of(n: &crate::model::Node) -> Option<Table> {
        Some(Table { cells: n.table.clone()?, fmt: fmt_of(n) })
    }

    pub fn rows(&self) -> usize {
        self.cells.len()
    }

    pub fn cols(&self) -> usize {
        self.cells.first().map(Vec::len).unwrap_or(0)
    }

    pub fn store(self, n: &mut crate::model::Node) {
        n.table = Some(self.cells);
        set_fmt(n, self.fmt);
    }

    fn check_cell(&self, r: usize, c: usize) -> Result<()> {
        if r >= self.rows() || c >= self.cols() {
            return Err(format!("Zelle {r}/{c} liegt außerhalb der Tabelle ({} Zeilen, {} Spalten)", self.rows(), self.cols()));
        }
        Ok(())
    }

    /// Neue leere Zeile an der Stelle `at` (0 = ganz oben, `rows()` = unten).
    pub fn insert_row(&mut self, at: usize) -> Result<()> {
        if self.rows() >= MAX_ROWS {
            return Err(format!("höchstens {MAX_ROWS} Zeilen"));
        }
        let at = at.min(self.rows());
        let cols = self.cols().max(1);
        self.cells.insert(at, vec![String::new(); cols]);
        for m in &mut self.fmt.merges {
            if m.row >= at {
                m.row += 1;
            } else if at < m.row + m.rows {
                // mitten in einer Verbindung: sie wächst mit
                m.rows += 1;
            }
        }
        for f in &mut self.fmt.fills {
            if f.0 >= at {
                f.0 += 1;
            }
        }
        Ok(())
    }

    /// Neue leere Spalte an der Stelle `at`.
    pub fn insert_col(&mut self, at: usize) -> Result<()> {
        if self.cols() >= MAX_COLS {
            return Err(format!("höchstens {MAX_COLS} Spalten"));
        }
        let at = at.min(self.cols());
        for r in &mut self.cells {
            r.insert(at, String::new());
        }
        for m in &mut self.fmt.merges {
            if m.col >= at {
                m.col += 1;
            } else if at < m.col + m.cols {
                m.cols += 1;
            }
        }
        for f in &mut self.fmt.fills {
            if f.1 >= at {
                f.1 += 1;
            }
        }
        for w in &mut self.fmt.widths {
            if w.0 >= at {
                w.0 += 1;
            }
        }
        Ok(())
    }

    pub fn delete_row(&mut self, r: usize) -> Result<()> {
        if r >= self.rows() || self.rows() == 1 {
            return Err("diese Zeile gibt es nicht (oder es ist die letzte)".into());
        }
        self.cells.remove(r);
        for m in &mut self.fmt.merges {
            if m.row > r {
                m.row -= 1;
            } else if r < m.row + m.rows {
                m.rows -= 1;
            }
        }
        self.fmt.fills.retain(|f| f.0 != r);
        for f in &mut self.fmt.fills {
            if f.0 > r {
                f.0 -= 1;
            }
        }
        let (rows, cols) = (self.rows(), self.cols());
        self.fmt.fit(rows, cols);
        Ok(())
    }

    pub fn delete_col(&mut self, c: usize) -> Result<()> {
        if c >= self.cols() || self.cols() == 1 {
            return Err("diese Spalte gibt es nicht (oder es ist die letzte)".into());
        }
        for r in &mut self.cells {
            r.remove(c);
        }
        for m in &mut self.fmt.merges {
            if m.col > c {
                m.col -= 1;
            } else if c < m.col + m.cols {
                m.cols -= 1;
            }
        }
        self.fmt.fills.retain(|f| f.1 != c);
        for f in &mut self.fmt.fills {
            if f.1 > c {
                f.1 -= 1;
            }
        }
        self.fmt.widths.retain(|w| w.0 != c);
        for w in &mut self.fmt.widths {
            if w.0 > c {
                w.0 -= 1;
            }
        }
        let (rows, cols) = (self.rows(), self.cols());
        self.fmt.fit(rows, cols);
        Ok(())
    }

    /// Bereich verbinden; die Texte kommen (durch Leerzeichen getrennt) in die linke obere Zelle.
    /// Verbindungen ganz im Bereich gehen in der neuen auf; ragt eine hinaus, ist das ein Fehler.
    pub fn merge(&mut self, row: usize, col: usize, rows: usize, cols: usize) -> Result<()> {
        let m = Merge { row, col, rows: rows.max(1), cols: cols.max(1) };
        if m.rows * m.cols < 2 {
            return Err("zum Verbinden mindestens zwei Zellen wählen".into());
        }
        self.check_cell(m.row + m.rows - 1, m.col + m.cols - 1)?;
        if self.fmt.merges.iter().any(|o| o.intersects(&m) && !o.inside(&m)) {
            return Err("der Bereich schneidet eine verbundene Zelle – zuerst teilen oder größer wählen".into());
        }
        self.fmt.merges.retain(|o| !o.inside(&m));
        let mut texts = Vec::new();
        for row in &mut self.cells[m.row..m.row + m.rows] {
            for cell in &mut row[m.col..m.col + m.cols] {
                let t = std::mem::take(cell);
                if !t.trim().is_empty() {
                    texts.push(t.trim().to_string());
                }
            }
        }
        self.cells[m.row][m.col] = texts.join(" ");
        // eine Farbe für den ganzen Bereich: die der linken oberen Zelle
        self.fmt.fills.retain(|(r, c, _)| !(m.contains(*r, *c) && (*r, *c) != (m.row, m.col)));
        self.fmt.merges.push(m);
        Ok(())
    }

    /// Verbindung der Zelle aufheben (der Text bleibt in der linken oberen Zelle).
    pub fn split(&mut self, r: usize, c: usize) -> Result<()> {
        self.check_cell(r, c)?;
        let before = self.fmt.merges.len();
        self.fmt.merges.retain(|m| !m.contains(r, c));
        if before == self.fmt.merges.len() {
            return Err("die Zelle ist nicht verbunden".into());
        }
        Ok(())
    }

    /// Zeilen und Spalten tauschen.
    pub fn transpose(&mut self) -> Result<()> {
        let (rows, cols) = (self.rows(), self.cols());
        if cols > MAX_ROWS || rows > MAX_COLS {
            return Err(format!("nach dem Tauschen wären es mehr als {MAX_ROWS} Zeilen oder {MAX_COLS} Spalten"));
        }
        self.cells = (0..cols).map(|c| (0..rows).map(|r| self.cells[r].get(c).cloned().unwrap_or_default()).collect()).collect();
        for m in &mut self.fmt.merges {
            *m = Merge { row: m.col, col: m.row, rows: m.cols, cols: m.rows };
        }
        for f in &mut self.fmt.fills {
            *f = (f.1, f.0, std::mem::take(&mut f.2));
        }
        // Breiten gehören zu Spalten, die es so nicht mehr gibt
        self.fmt.widths.clear();
        Ok(())
    }

    /// Ergebnis einer Rechenart über die Zahlen einer Spalte (ohne Kopfzeile) oder einer Zeile.
    /// Zellen ohne Zahl zählen nicht mit. Gibt Wert und Schreibweise (deutsch?) zurück.
    /// `label`: weitere Beschriftung von Ergebniszeilen (z. B. übersetzt), die nicht mitrechnen.
    pub fn calc(&self, f: &str, col: Option<usize>, row: Option<usize>, skip: Option<(usize, usize)>, label: &str) -> Result<(f64, bool)> {
        let is_result = |s: &str| is_result(s) || (!label.is_empty() && s.trim() == label);
        let cells: Vec<&String> = match (col, row) {
            (Some(c), None) => {
                self.check_cell(0, c)?;
                // frühere Ergebniszeilen („Summe“ …) rechnen nicht mit
                (1..self.rows()).filter(|&r| Some((r, c)) != skip && (c == 0 || !is_result(self.cells[r][0].as_str()))).map(|r| &self.cells[r][c]).collect()
            }
            (None, Some(r)) => {
                self.check_cell(r, 0)?;
                (0..self.cols()).filter(|&c| Some((r, c)) != skip && (r == 0 || !is_result(self.cells[0][c].as_str()))).map(|c| &self.cells[r][c]).collect()
            }
            _ => return Err("genau eines von `col` oder `row` angeben".into()),
        };
        let nums: Vec<(f64, bool)> = cells.iter().filter_map(|c| parse_number(c)).collect();
        let de = nums.iter().any(|n| n.1);
        let vals = nums.iter().map(|n| n.0);
        let v = match f {
            "count" => nums.len() as f64,
            _ if nums.is_empty() => return Err("in diesem Bereich steht keine Zahl".into()),
            "sum" => vals.sum(),
            "avg" => vals.sum::<f64>() / nums.len() as f64,
            "max" => vals.fold(f64::MIN, f64::max),
            "min" => vals.fold(f64::MAX, f64::min),
            x => return Err(format!("fn: sum, avg, count, max oder min, nicht „{x}“")),
        };
        Ok((v, de))
    }

    /// Rechnen und eintragen: in `at` oder in eine neue Zeile unten (für eine Spalte) bzw. neue
    /// Spalte rechts (für eine Zeile), beschriftet mit `label`. Gibt die Zelle des Ergebnisses zurück.
    pub fn calc_into(&mut self, f: &str, col: Option<usize>, row: Option<usize>, at: Option<(usize, usize)>, label: &str) -> Result<(usize, usize, String)> {
        if let Some((r, c)) = at {
            self.check_cell(r, c)?;
        }
        let (v, de) = self.calc(f, col, row, at, label)?;
        let text = format_number(v, de);
        let (r, c) = match (at, col, row) {
            (Some(a), _, _) => a,
            (None, Some(c), _) => {
                // vorhandene Ergebniszeile mit derselben Beschriftung weiterverwenden
                let last = self.rows() - 1;
                let reuse = c != 0 && !label.is_empty() && self.cells[last][0] == label && self.cells[last][c].trim().is_empty();
                if !reuse {
                    self.insert_row(self.rows())?;
                    let last = self.rows() - 1;
                    if c != 0 {
                        self.cells[last][0] = label.to_string();
                    }
                }
                (self.rows() - 1, c)
            }
            (None, None, Some(r)) => {
                self.insert_col(self.cols())?;
                let c = self.cols() - 1;
                if r != 0 {
                    self.cells[0][c] = label.to_string();
                }
                (r, c)
            }
            _ => return Err("genau eines von `col` oder `row` angeben".into()),
        };
        self.cells[r][c] = text.clone();
        Ok((r, c, text))
    }

    /// Farbe eines Bereichs setzen oder (None) entfernen.
    pub fn set_fill(&mut self, row: usize, col: usize, rows: usize, cols: usize, color: Option<&str>) -> Result<()> {
        self.check_cell(row + rows.max(1) - 1, col + cols.max(1) - 1)?;
        if let Some(c) = color {
            if !is_hex(c) {
                return Err(format!("Farbe als #rrggbb, nicht „{c}“"));
            }
        }
        for r in row..row + rows.max(1) {
            for c in col..col + cols.max(1) {
                self.fmt.fills.retain(|f| (f.0, f.1) != (r, c));
                if let Some(x) = color {
                    self.fmt.fills.push((r, c, x.to_lowercase()));
                }
            }
        }
        Ok(())
    }

    /// Feste Breite einer Spalte (20–600 px) oder (None) automatisch.
    pub fn set_width(&mut self, col: usize, px: Option<f32>) -> Result<()> {
        self.check_cell(0, col)?;
        self.fmt.widths.retain(|w| w.0 != col);
        if let Some(px) = px.filter(|x| x.is_finite()) {
            self.fmt.widths.push((col, px.clamp(20.0, 600.0)));
        }
        Ok(())
    }
}

fn usize_param(p: &Json, k: &str) -> Result<Option<usize>> {
    match p.get(k) {
        None | Some(Json::Null) => Ok(None),
        Some(v) => v.as_u64().map(|x| Some(x as usize)).ok_or_else(|| format!("`{k}` muss eine Zahl ab 0 sein")),
    }
}

fn need(p: &Json, k: &str) -> Result<usize> {
    usize_param(p, k)?.ok_or_else(|| format!("`{k}` fehlt"))
}

/// Tabelle des Punkts aus den Parametern holen, ändern und zurückschreiben.
fn with_table(s: &mut Session, p: &Json, f: impl FnOnce(&mut Table) -> Result<Json>) -> Result<Json> {
    let id: NodeId = s.target(p)?;
    if s.map.nodes[id].locked() {
        return Err("der Punkt ist gesperrt".into());
    }
    let mut t = Table::of(&s.map.nodes[id]).ok_or("der Punkt hat keine Tabelle")?;
    let out = f(&mut t)?;
    t.store(&mut s.map.nodes[id]);
    Ok(out)
}

pub fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec {
            id: "table.insert",
            label: "Zeile oder Spalte einfügen",
            menu: &["Tabelle"],
            shortcut: None,
            params: "{id|path|find?, row?: n (neue Zeile an dieser Stelle) | col?: n (neue Spalte), after?: bool (dahinter statt davor)}",
            enabled: always,
            undoable: true,
            run: |s, p| {
                let after = usize::from(p.get("after").and_then(Json::as_bool) == Some(true));
                let (row, col) = (usize_param(p, "row")?, usize_param(p, "col")?);
                with_table(s, p, |t| {
                    match (row, col) {
                        (Some(r), None) => t.insert_row(r + after)?,
                        (None, Some(c)) => t.insert_col(c + after)?,
                        _ => return Err("genau eines von `row` oder `col` angeben".into()),
                    }
                    Ok(json!({"rows": t.rows(), "cols": t.cols()}))
                })
            },
        },
        CommandSpec {
            id: "table.delete",
            label: "Zeile oder Spalte löschen",
            menu: &["Tabelle"],
            shortcut: None,
            params: "{id|path|find?, row?: n | col?: n}",
            enabled: always,
            undoable: true,
            run: |s, p| {
                let (row, col) = (usize_param(p, "row")?, usize_param(p, "col")?);
                with_table(s, p, |t| {
                    match (row, col) {
                        (Some(r), None) => t.delete_row(r)?,
                        (None, Some(c)) => t.delete_col(c)?,
                        _ => return Err("genau eines von `row` oder `col` angeben".into()),
                    }
                    Ok(json!({"rows": t.rows(), "cols": t.cols()}))
                })
            },
        },
        CommandSpec {
            id: "table.merge",
            label: "Zellen verbinden",
            menu: &["Tabelle"],
            shortcut: None,
            params: "{id|path|find?, row, col (linke obere Zelle), rows?: n, cols?: n (Ausdehnung, Standard 1)} – Texte kommen in die erste Zelle",
            enabled: always,
            undoable: true,
            run: |s, p| {
                let (row, col) = (need(p, "row")?, need(p, "col")?);
                let (rows, cols) = (usize_param(p, "rows")?.unwrap_or(1), usize_param(p, "cols")?.unwrap_or(1));
                with_table(s, p, |t| {
                    t.merge(row, col, rows, cols)?;
                    Ok(json!({}))
                })
            },
        },
        CommandSpec {
            id: "table.split",
            label: "Zellen teilen",
            menu: &["Tabelle"],
            shortcut: None,
            params: "{id|path|find?, row, col} – hebt die Verbindung auf, in der die Zelle liegt",
            enabled: always,
            undoable: true,
            run: |s, p| {
                let (row, col) = (need(p, "row")?, need(p, "col")?);
                with_table(s, p, |t| {
                    t.split(row, col)?;
                    Ok(json!({}))
                })
            },
        },
        CommandSpec {
            id: "table.transpose",
            label: "Zeilen und Spalten tauschen",
            menu: &["Tabelle"],
            shortcut: None,
            params: "{id|path|find?}",
            enabled: always,
            undoable: true,
            run: |s, p| {
                with_table(s, p, |t| {
                    t.transpose()?;
                    Ok(json!({"rows": t.rows(), "cols": t.cols()}))
                })
            },
        },
        CommandSpec {
            id: "table.calc",
            label: "Rechnen",
            menu: &["Tabelle"],
            shortcut: None,
            params: "{id|path|find?, fn: sum|avg|count|max|min, col?: n (Spalte ohne Kopfzeile) | row?: n, at?: {row, col} (Ergebniszelle; sonst neue Zeile unten bzw. Spalte rechts), label?: Text der neuen Zeile/Spalte, write?: bool (false: nur rechnen)}",
            enabled: always,
            undoable: true,
            run: |s, p| {
                let f = str_param(p, "fn").ok_or("`fn` fehlt (sum, avg, count, max, min)")?.to_string();
                if !CALCS.contains(&f.as_str()) {
                    return Err(format!("fn: sum, avg, count, max oder min, nicht „{f}“"));
                }
                let (col, row) = (usize_param(p, "col")?, usize_param(p, "row")?);
                let at = match p.get("at") {
                    Some(a) if !a.is_null() => Some((need(a, "row")?, need(a, "col")?)),
                    _ => None,
                };
                let label = str_param(p, "label").map(String::from).unwrap_or_else(|| calc_label(&f).to_string());
                if p.get("write").and_then(Json::as_bool) == Some(false) {
                    let id = s.target(p)?;
                    let t = Table::of(&s.map.nodes[id]).ok_or("der Punkt hat keine Tabelle")?;
                    let (v, de) = t.calc(&f, col, row, None, &label)?;
                    return Ok(json!({"value": v, "text": format_number(v, de)}));
                }
                with_table(s, p, |t| {
                    let (r, c, text) = t.calc_into(&f, col, row, at, &label)?;
                    Ok(json!({"row": r, "col": c, "text": text}))
                })
            },
        },
        CommandSpec {
            id: "table.fill",
            label: "Zellfarbe",
            menu: &["Tabelle"],
            shortcut: None,
            params: "{id|path|find?, row, col, rows?: n, cols?: n, color: #rrggbb|null}",
            enabled: always,
            undoable: true,
            run: |s, p| {
                let (row, col) = (need(p, "row")?, need(p, "col")?);
                let (rows, cols) = (usize_param(p, "rows")?.unwrap_or(1), usize_param(p, "cols")?.unwrap_or(1));
                let color = str_param(p, "color").map(String::from);
                with_table(s, p, |t| {
                    t.set_fill(row, col, rows, cols, color.as_deref())?;
                    Ok(json!({}))
                })
            },
        },
        CommandSpec {
            id: "table.width",
            label: "Spaltenbreite",
            menu: &["Tabelle"],
            shortcut: None,
            params: "{id|path|find?, col, width: 20–600 px|null (automatisch)}",
            enabled: always,
            undoable: true,
            run: |s, p| {
                let col = need(p, "col")?;
                let w = p.get("width").and_then(Json::as_f64).map(|x| x as f32);
                with_table(s, p, |t| {
                    t.set_width(col, w)?;
                    Ok(json!({}))
                })
            },
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::Session;
    use crate::model::Map;

    fn sample() -> (Session, NodeId) {
        let mut s = Session::new(Map::new("Mitte"));
        s.execute("node.addChild", json!({"text": "Zahlen"})).unwrap();
        let id = s.sel;
        s.execute("node.table", json!({"id": id, "csv": "Monat;Umsatz;Ziel\nJänner;12.400;12.000\nFebruar;9.800;12.000\nMärz;1,5;3"})).unwrap();
        (s, id)
    }

    fn cells(s: &Session, id: NodeId) -> Vec<Vec<String>> {
        s.map.nodes[id].table.clone().unwrap()
    }

    #[test]
    fn numbers() {
        assert_eq!(parse_number("12.400"), Some((12400.0, true)));
        assert_eq!(parse_number("1.234,5"), Some((1234.5, true)));
        assert_eq!(parse_number("1,5"), Some((1.5, true)));
        assert_eq!(parse_number("3.25"), Some((3.25, false)));
        assert_eq!(parse_number("1,234.5"), Some((1234.5, false)));
        assert_eq!(parse_number("-7 €"), Some((-7.0, false)));
        assert_eq!(parse_number("12 %"), Some((12.0, false)));
        assert_eq!(parse_number("Jänner"), None);
        assert_eq!(format_number(23701.5, true), "23.701,5");
        assert_eq!(format_number(1234.0, false), "1234");
        assert_eq!(format_number(-0.333, false), "-0.33");
    }

    #[test]
    fn calc_column_appends_labelled_row_and_reuses_it() {
        let (mut s, id) = sample();
        let r = s.execute("table.calc", json!({"id": id, "fn": "sum", "col": 1})).unwrap();
        assert_eq!(r["text"], "22.201,5");
        let t = cells(&s, id);
        assert_eq!(t.len(), 5);
        assert_eq!(t[4][0], "Summe");
        // zweite Spalte in dieselbe Ergebniszeile
        s.execute("table.calc", json!({"id": id, "fn": "sum", "col": 2})).unwrap();
        let t = cells(&s, id);
        assert_eq!(t.len(), 5);
        assert_eq!(t[4][2], "24.003");
        let r = s.execute("table.calc", json!({"id": id, "fn": "avg", "row": 1, "write": false})).unwrap();
        assert_eq!(r["text"], "12.200");
        let r = s.execute("table.calc", json!({"id": id, "fn": "max", "col": 1, "at": {"row": 0, "col": 0}})).unwrap();
        assert_eq!(r["text"], "12.400");
        assert!(s.execute("table.calc", json!({"id": id, "fn": "sum", "col": 0, "write": false})).is_err());
        assert_eq!(s.execute("table.calc", json!({"id": id, "fn": "count", "col": 0, "write": false})).unwrap()["value"], 0.0);
    }

    #[test]
    fn merge_split_and_structure_changes() {
        let (mut s, id) = sample();
        s.execute("table.merge", json!({"id": id, "row": 1, "col": 1, "cols": 2})).unwrap();
        let t = cells(&s, id);
        assert_eq!(t[1][1], "12.400 12.000");
        assert_eq!(t[1][2], "");
        let f = fmt_of(&s.map.nodes[id]);
        assert_eq!(f.span(1, 1), Some((1, 2)));
        assert_eq!(f.span(1, 2), None);
        // Bereich, der die Verbindung schneidet
        assert!(s.execute("table.merge", json!({"id": id, "row": 0, "col": 2, "rows": 2})).is_err());
        // Spalte davor einfügen verschiebt, mitten hinein vergrößert
        s.execute("table.insert", json!({"id": id, "col": 0})).unwrap();
        assert_eq!(fmt_of(&s.map.nodes[id]).merges, vec![Merge { row: 1, col: 2, rows: 1, cols: 2 }]);
        s.execute("table.insert", json!({"id": id, "col": 2, "after": true})).unwrap();
        assert_eq!(fmt_of(&s.map.nodes[id]).merges, vec![Merge { row: 1, col: 2, rows: 1, cols: 3 }]);
        s.execute("table.delete", json!({"id": id, "col": 3})).unwrap();
        s.execute("table.delete", json!({"id": id, "col": 3})).unwrap();
        // auf eine Zelle geschrumpft: Verbindung fällt weg
        assert!(fmt_of(&s.map.nodes[id]).merges.is_empty());
        s.execute("table.merge", json!({"id": id, "row": 2, "col": 0, "rows": 2})).unwrap();
        s.execute("table.split", json!({"id": id, "row": 3, "col": 0})).unwrap();
        assert!(fmt_of(&s.map.nodes[id]).merges.is_empty());
        assert!(s.execute("table.split", json!({"id": id, "row": 3, "col": 0})).is_err());
        // rückgängig stellt die Verbindung wieder her
        s.execute("edit.undo", json!({})).unwrap();
        assert_eq!(fmt_of(&s.map.nodes[id]).merges.len(), 1);
    }

    #[test]
    fn transpose_fill_width_and_file_roundtrip() {
        let (mut s, id) = sample();
        s.execute("table.merge", json!({"id": id, "row": 0, "col": 1, "cols": 2})).unwrap();
        s.execute("table.fill", json!({"id": id, "row": 1, "col": 0, "cols": 2, "color": "#FFEE00"})).unwrap();
        s.execute("table.width", json!({"id": id, "col": 0, "width": 150})).unwrap();
        s.execute("table.transpose", json!({"id": id})).unwrap();
        let t = cells(&s, id);
        assert_eq!((t.len(), t[0].len()), (3, 4));
        assert_eq!(t[1][0], "Umsatz Ziel");
        let f = fmt_of(&s.map.nodes[id]);
        assert_eq!(f.merges, vec![Merge { row: 1, col: 0, rows: 2, cols: 1 }]);
        assert_eq!(f.fill(0, 1), Some("#ffee00"));
        assert_eq!(f.fill(1, 1), Some("#ffee00"));
        s.execute("table.width", json!({"id": id, "col": 1, "width": 9999})).unwrap();
        assert_eq!(fmt_of(&s.map.nodes[id]).width(1), Some(600.0));
        assert!(s.execute("table.fill", json!({"id": id, "row": 0, "col": 0, "color": "rot"})).is_err());
        // in der Datei bleibt alles erhalten
        let xml = crate::mm::write(&s.map);
        let m = crate::mm::parse(&xml).unwrap();
        let n = m.preorder().into_iter().find(|&i| m.nodes[i].text == "Zahlen").unwrap();
        assert_eq!(fmt_of(&m.nodes[n]), fmt_of(&s.map.nodes[id]));
        // Tabelle entfernen nimmt die Gestaltung mit
        s.execute("node.table", json!({"id": id, "remove": true})).unwrap();
        assert!(s.map.nodes[id].prop(P_TABLE_FMT).is_none());
    }

    #[test]
    fn format_survives_garbage() {
        let f = TableFmt::decode("m 0 0 2 2;m 1 1 2 2;f 9 9 #zzzzzz;w 1 abc;x;m 0 0 1 1");
        assert_eq!(f.merges.len(), 2);
        let mut g = f.clone();
        g.fit(3, 3);
        assert_eq!(g.merges.len(), 1);
        assert!(g.fills.is_empty() && g.widths.is_empty());
    }
}
