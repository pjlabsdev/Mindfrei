//! Tabellen bearbeiten: Zeilen, Spalten, Verbinden, Rechnen.

use super::*;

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

    pub(super) fn check_cell(&self, r: usize, c: usize) -> Result<()> {
        if r >= self.rows() || c >= self.cols() {
            return Err(format!("Zelle {r}/{c} liegt außerhalb der Tabelle ({} Zeilen, {} Spalten)", self.rows(), self.cols()));
        }
        Ok(())
    }

    /// Bereich verbinden; die Texte kommen (durch Leerzeichen getrennt) in die linke obere Zelle.
    /// Verbindungen ganz im Bereich gehen in der neuen auf; ragt eine hinaus, ist das ein Fehler.
    pub fn merge(&mut self, row: usize, col: usize, rows: usize, cols: usize) -> Result<()> {
        self.check_cell(row, col)?;
        // eins mehr als die Tabelle hat, reicht für die Meldung und läuft nicht über
        let m = Merge { row, col, rows: rows.clamp(1, self.rows() + 1), cols: cols.clamp(1, self.cols() + 1) };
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
        if texts.len() > 1 {
            // das nächste Rechnen würde die dazugekommenen Texte überschreiben
            if let Some(f) = self.fmt.cells.get_mut(&(m.row, m.col)) {
                *f = f.without_formula();
            }
        }
        // eine Farbe für den ganzen Bereich: die der linken oberen Zelle
        self.fmt.fills.retain(|(r, c, _)| !(m.contains(*r, *c) && (*r, *c) != (m.row, m.col)));
        self.fmt.cells.retain(|(r, c), _| !(m.contains(*r, *c) && (*r, *c) != (m.row, m.col)));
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
            if !is_hex(c) && c != crate::theme::NO_COLOR {
                return Err(format!("Farbe als #rrggbb oder none, nicht „{c}“"));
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
            self.fmt.widths.push((col, px.clamp(WIDTH_RANGE.0, WIDTH_RANGE.1)));
        }
        Ok(())
    }

    /// Mindesthöhe einer Zeile (12–600 px) oder (None) automatisch.
    pub fn set_height(&mut self, row: usize, px: Option<f32>) -> Result<()> {
        self.check_cell(row, 0)?;
        self.fmt.heights.retain(|h| h.0 != row);
        if let Some(px) = px.filter(|x| x.is_finite()) {
            self.fmt.heights.push((row, px.clamp(HEIGHT_RANGE.0, HEIGHT_RANGE.1)));
        }
        Ok(())
    }
}
