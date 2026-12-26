//! Zeilen, Spalten und Zellen einfügen, löschen, verschieben und teilen. Alle Teile der
//! Gestaltung (Farben, Schrift, Linien, Größen, Verbindungen) wandern dabei mit.

use super::*;

/// Wohin Zellen beim Einfügen oder Löschen rücken.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shift {
    Right,
    Down,
    Left,
    Up,
}

impl TableFmt {
    /// Zellgebundene Gestaltung umnummerieren; `None` = Zelle fällt weg.
    fn remap(&mut self, f: impl Fn(usize, usize) -> Option<(usize, usize)>) {
        self.fills = std::mem::take(&mut self.fills).into_iter().filter_map(|(r, c, x)| f(r, c).map(|(r, c)| (r, c, x))).collect();
        self.cells = std::mem::take(&mut self.cells).into_iter().filter_map(|((r, c), x)| f(r, c).map(|k| (k, x))).collect();
    }

    /// Schrift, Ausrichtung und Farbe einer Zelle auf eine andere übertragen (ohne Formel).
    fn copy_cell(&mut self, from: (usize, usize), to: (usize, usize)) {
        if let Some(x) = self.fill(from.0, from.1).map(String::from) {
            self.fills.retain(|f| (f.0, f.1) != to);
            self.fills.push((to.0, to.1, x));
        }
        if let Some(x) = self.cells.get(&from).map(CellFmt::without_formula).filter(|x| !x.is_empty()) {
            self.cells.insert(to, x);
        }
    }

    fn insert_row_lines(&mut self, at: usize, rows: usize, cols: usize) {
        // Rand bleibt Rand; die neue innere Linie sieht aus wie ihre innere Nachbarin
        let inner = if at == 0 { 1 } else { at.min(rows.saturating_sub(1)) };
        let like: Vec<_> = (0..cols).filter_map(|c| self.lines_h.get(&(inner, c)).filter(|_| inner > 0 && inner < rows).map(|l| (c, l.clone()))).collect();
        self.lines_h = std::mem::take(&mut self.lines_h).into_iter().map(|((r, c), l)| ((if r > at || (r == at && at > 0) { r + 1 } else { r }, c), l)).collect();
        let new = if at == 0 { 1 } else { at };
        self.lines_h.extend(like.into_iter().map(|(c, l)| ((new, c), l)));
        self.lines_v = std::mem::take(&mut self.lines_v).into_iter().map(|((r, c), l)| ((if r >= at { r + 1 } else { r }, c), l)).collect();
    }

    fn delete_row_lines(&mut self, r: usize, rows: usize) {
        // letzte Zeile: der untere Rand bleibt, die Linie darüber fällt weg
        let gone = if r + 1 == rows { r } else { r + 1 };
        self.lines_h = std::mem::take(&mut self.lines_h).into_iter().filter(|((l, _), _)| *l != gone).map(|((l, c), x)| ((if l > gone { l - 1 } else { l }, c), x)).collect();
        self.lines_v = std::mem::take(&mut self.lines_v).into_iter().filter(|((x, _), _)| *x != r).map(|((x, c), l)| ((if x > r { x - 1 } else { x }, c), l)).collect();
    }

    /// Alles spiegeln: Zeilen werden Spalten. Größen gehören zu Zeilen und Spalten, die es so
    /// nicht mehr gibt, und fallen weg.
    fn transpose(&mut self) {
        self.flip();
        self.widths.clear();
        self.heights.clear();
    }

    /// Zeilen und Spalten vertauschen, Größen mitnehmen (Breiten werden Höhen und umgekehrt).
    fn flip(&mut self) {
        for m in &mut self.merges {
            *m = Merge { row: m.col, col: m.row, rows: m.cols, cols: m.rows };
        }
        self.remap(|r, c| Some((c, r)));
        let turn = |m: std::collections::BTreeMap<(usize, usize), Line>| m.into_iter().map(|((a, b), l)| ((b, a), l)).collect();
        let (h, v) = (std::mem::take(&mut self.lines_h), std::mem::take(&mut self.lines_v));
        self.lines_h = turn(v);
        self.lines_v = turn(h);
        std::mem::swap(&mut self.widths, &mut self.heights);
        self.flip_refs();
    }
}

impl Table {
    /// Neue leere Zeile an der Stelle `at` (0 = ganz oben, `rows()` = unten).
    pub fn insert_row(&mut self, at: usize) -> Result<()> {
        self.insert_row_like(at, None)
    }

    /// Neue Zeile mit dem Zellformat der Zeile `like` (Nummer vor dem Einfügen).
    pub fn insert_row_like(&mut self, at: usize, like: Option<usize>) -> Result<()> {
        if self.rows() >= MAX_ROWS {
            return Err(format!("höchstens {MAX_ROWS} Zeilen"));
        }
        let (rows, at) = (self.rows(), at.min(self.rows()));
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
        let down = |(r, c): (usize, usize)| (if r >= at { r + 1 } else { r }, c);
        self.fmt.remap(|r, c| Some(down((r, c))));
        self.fmt.move_refs(|a| Some(down(a)), |a, b| Some((down(a), down(b))));
        self.fmt.insert_row_lines(at, rows, cols);
        for h in &mut self.fmt.heights {
            if h.0 >= at {
                h.0 += 1;
            }
        }
        if let Some(src) = like.filter(|l| *l < rows).map(|l| if l >= at { l + 1 } else { l }) {
            for c in 0..cols {
                let from = self.fmt.anchor(src, c);
                if self.fmt.span(at, c).is_some() {
                    self.fmt.copy_cell(from, (at, c));
                }
            }
            for l in 0..=cols {
                if let Some(x) = self.fmt.lines_v.get(&(src, l)).cloned() {
                    self.fmt.lines_v.insert((at, l), x);
                }
            }
            if let Some(h) = self.fmt.height(src) {
                self.fmt.heights.push((at, h));
            }
            // waagrecht verbundene Zellen der Vorlagezeile auch in der neuen Zeile verbinden
            let wide: Vec<Merge> = self.fmt.merges.iter().filter(|m| m.row == src && m.rows == 1).map(|m| Merge { row: at, ..*m }).collect();
            for m in wide {
                if !self.fmt.merges.iter().any(|o| o.intersects(&m)) {
                    self.fmt.merges.push(m);
                }
            }
        }
        Ok(())
    }

    /// Neue leere Spalte an der Stelle `at`.
    pub fn insert_col(&mut self, at: usize) -> Result<()> {
        self.insert_col_like(at, None)
    }

    /// Neue Spalte mit dem Zellformat der Spalte `like` (Nummer vor dem Einfügen).
    pub fn insert_col_like(&mut self, at: usize, like: Option<usize>) -> Result<()> {
        if self.cols() >= MAX_COLS {
            return Err(format!("höchstens {MAX_COLS} Spalten"));
        }
        // dieselben Regeln wie für Zeilen, auf der gespiegelten Tabelle
        self.turned(|t| t.insert_row_like(at, like))
    }

    pub fn delete_row(&mut self, r: usize) -> Result<()> {
        if r >= self.rows() || self.rows() == 1 {
            return Err("diese Zeile gibt es nicht (oder es ist die letzte)".into());
        }
        let rows = self.rows();
        // Text und Format einer nach unten verbundenen Zelle rücken in die nächste Zeile
        let tall: Vec<Merge> = self.fmt.merges.iter().filter(|m| m.row == r && m.rows > 1).copied().collect();
        for m in tall {
            let text = std::mem::take(&mut self.cells[r][m.col]);
            self.cells[r + 1][m.col] = text;
            if let Some(f) = self.fmt.cells.remove(&(r, m.col)) {
                self.fmt.cells.insert((r + 1, m.col), f);
            }
            for f in &mut self.fmt.fills {
                if (f.0, f.1) == (r, m.col) {
                    f.0 = r + 1;
                }
            }
        }
        self.cells.remove(r);
        for m in &mut self.fmt.merges {
            if m.row > r {
                m.row -= 1;
            } else if r < m.row + m.rows {
                m.rows -= 1;
            }
        }
        self.fmt.remap(|x, c| (x != r).then_some((if x > r { x - 1 } else { x }, c)));
        let up = |(x, c): (usize, usize)| (if x > r { x - 1 } else { x }, c);
        // ein Bereich schrumpft um die Zeile, einer nur aus ihr fällt weg
        self.fmt.move_refs(|a| (a.0 != r).then(|| up(a)), |a, b| (a.0 != r || b.0 != r).then(|| (up(a), if b.0 >= r { (b.0 - 1, b.1) } else { b })));
        self.fmt.delete_row_lines(r, rows);
        self.fmt.heights.retain(|h| h.0 != r);
        for h in &mut self.fmt.heights {
            if h.0 > r {
                h.0 -= 1;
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
        self.turned(|t| t.delete_row(c))
    }

    /// `f` auf der gespiegelten Tabelle ausführen (Spalten sind dann Zeilen).
    fn turned(&mut self, f: impl FnOnce(&mut Table) -> Result<()>) -> Result<()> {
        self.flip_cells();
        self.fmt.flip();
        // Grenzen für Zeilen gelten hier für Spalten; die Aufrufer prüfen sie vorher
        let r = f(self);
        self.flip_cells();
        self.fmt.flip();
        r
    }

    fn flip_cells(&mut self) {
        let (rows, cols) = (self.rows(), self.cols());
        let mut old = std::mem::take(&mut self.cells);
        self.cells = (0..cols).map(|c| (0..rows).map(|r| old[r].get_mut(c).map(std::mem::take).unwrap_or_default()).collect()).collect();
    }

    /// Zeilen und Spalten tauschen.
    pub fn transpose(&mut self) -> Result<()> {
        if self.cols() > MAX_ROWS || self.rows() > MAX_COLS {
            return Err(format!("nach dem Tauschen wären es mehr als {MAX_ROWS} Zeilen oder {MAX_COLS} Spalten"));
        }
        self.flip_cells();
        self.fmt.transpose();
        Ok(())
    }

    /// Zellen einfügen (Rechts/Unten) oder löschen (Links/Oben); die Nachbarn rücken nach.
    pub fn shift_cells(&mut self, a: Merge, to: Shift) -> Result<()> {
        if matches!(to, Shift::Down | Shift::Up) {
            if to == Shift::Down && self.rows() + a.rows > MAX_ROWS {
                return Err(format!("höchstens {MAX_ROWS} Zeilen"));
            }
            self.check_cell(a.row + a.rows - 1, a.col + a.cols - 1)?;
            let b = Merge { row: a.col, col: a.row, rows: a.cols, cols: a.rows };
            return self.turned(|t| t.shift_cells_across(b, to == Shift::Down, MAX_ROWS));
        }
        self.check_cell(a.row + a.rows - 1, a.col + a.cols - 1)?;
        self.shift_cells_across(a, to == Shift::Right, MAX_COLS)
    }

    fn shift_cells_across(&mut self, a: Merge, insert: bool, max: usize) -> Result<()> {
        let band = Merge { row: a.row, col: a.col, rows: a.rows, cols: self.cols() - a.col };
        if self.fmt.merges.iter().any(|m| m.intersects(&band)) {
            return Err("in diesen Zeilen oder Spalten sind Zellen verbunden – zuerst teilen".into());
        }
        if insert {
            // nur so viele Spalten anhängen, wie der verschobene Inhalt braucht
            let used = self.cells[a.row..a.row + a.rows].iter().filter_map(|r| r.iter().rposition(|c| !c.is_empty())).max().filter(|u| *u >= a.col).map_or(0, |u| u + 1 + a.cols);
            if used > max {
                return Err(format!("höchstens {max}"));
            }
            while self.cols() < used {
                let at = self.cols();
                self.cells.iter_mut().for_each(|r| r.push(String::new()));
                // Rand rechts wandert mit
                for r in 0..self.rows() {
                    if let Some(l) = self.fmt.lines_v.remove(&(r, at)) {
                        self.fmt.lines_v.insert((r, at + 1), l);
                    }
                }
            }
        }
        let cols = self.cols();
        for row in self.cells.iter_mut().skip(a.row).take(a.rows) {
            if insert {
                row.splice(a.col..a.col, (0..a.cols).map(|_| String::new()));
                row.truncate(cols);
            } else {
                row.drain(a.col..a.col + a.cols);
                row.resize(cols, String::new());
            }
        }
        let place = |(r, c): (usize, usize)| {
            if r < a.row || r >= a.row + a.rows || c < a.col {
                Some((r, c))
            } else if insert {
                (c + a.cols < cols).then_some((r, c + a.cols))
            } else {
                (c >= a.col + a.cols).then(|| (r, c - a.cols))
            }
        };
        self.fmt.remap(|r, c| place((r, c)));
        // ein Bereich wandert nur mit, wenn er als Ganzes rückt
        self.fmt.move_refs(place, |x, y| match (place(x), place(y)) {
            (Some(p), Some(q)) if q.0 - p.0 == y.0 - x.0 && q.1.checked_sub(p.1) == Some(y.1 - x.1) => Some((p, q)),
            _ => Some((x, y)),
        });
        Ok(())
    }

    /// Eine Zelle in `rows` × `cols` Zellen teilen wie „Zellen teilen“ in Word. Reicht eine
    /// verbundene Zelle nicht, kommen Spalten bzw. Zeilen dazu, über die sich die Nachbarn erstrecken.
    pub fn split_into(&mut self, r: usize, c: usize, rows: usize, cols: usize) -> Result<()> {
        self.check_cell(r, c)?;
        // eine übergroße Zahl von außen soll nur abgelehnt werden, nicht überlaufen
        let (rows, cols) = (rows.clamp(1, MAX_ROWS + 1), cols.clamp(1, MAX_COLS + 1));
        if rows * cols < 2 {
            return self.split(r, c);
        }
        let (r, c) = self.fmt.anchor(r, c);
        let (have_r, have_c) = self.fmt.span(r, c).unwrap_or((1, 1));
        if self.rows() + rows.saturating_sub(have_r) > MAX_ROWS || self.cols() + cols.saturating_sub(have_c) > MAX_COLS {
            return Err(format!("höchstens {MAX_ROWS} Zeilen und {MAX_COLS} Spalten"));
        }
        for _ in have_r..rows {
            self.stretch_row(r, c)?;
        }
        if cols > have_c {
            self.turned(|t| (have_c..cols).try_for_each(|_| t.stretch_row(c, r)))?;
        }
        let whole = self.fmt.merge_at(r, c).unwrap_or(Merge { row: r, col: c, rows: 1, cols: 1 });
        self.fmt.merges.retain(|m| *m != whole);
        // vorhandene Zeilen/Spalten möglichst gleich auf die Teile verteilen
        let cut = |n: usize, parts: usize| -> Vec<(usize, usize)> { (0..parts).map(|i| (i * n / parts, (i + 1) * n / parts)).collect() };
        for (r0, r1) in cut(whole.rows, rows) {
            for (c0, c1) in cut(whole.cols, cols) {
                let m = Merge { row: r + r0, col: c + c0, rows: r1 - r0, cols: c1 - c0 };
                if m.rows * m.cols > 1 {
                    self.fmt.merges.push(m);
                }
                if (m.row, m.col) != (r, c) {
                    self.fmt.copy_cell((r, c), (m.row, m.col));
                }
            }
        }
        Ok(())
    }

    /// Jede Zelle eines Bereichs für sich in `rows` × `cols` Zellen teilen.
    pub fn split_each(&mut self, a: Merge, rows: usize, cols: usize) -> Result<()> {
        let before = self.rows();
        // von unten nach oben und von rechts nach links: so bleiben die Nummern der übrigen gültig
        for r in (a.row..a.row + a.rows).rev() {
            for c in (a.col..a.col + a.cols).rev() {
                if rows > 1 && self.fmt.span(r, c).is_some() {
                    self.split_into(r, c, rows, 1)?;
                }
            }
        }
        for c in (a.col..a.col + a.cols).rev() {
            for r in a.row..a.row + a.rows + self.rows() - before {
                if cols > 1 && self.fmt.span(r, c).is_some() {
                    self.split_into(r, c, 1, cols)?;
                }
            }
        }
        Ok(())
    }

    /// Unter der Zelle eine Zeile einfügen, über die sich alle anderen Zellen der Zeile erstrecken;
    /// die Zelle selbst wächst ebenfalls (und wird danach aufgeteilt).
    fn stretch_row(&mut self, r: usize, c: usize) -> Result<()> {
        let bottom = r + self.fmt.span(r, c).map_or(1, |s| s.0) - 1;
        let half = self.fmt.height(bottom).map(|h| (h / 2.0).max(HEIGHT_RANGE.0));
        let ends: Vec<Merge> = (0..self.cols())
            .filter_map(|x| {
                let (ar, ac) = self.fmt.anchor(bottom, x);
                let (rs, cs) = self.fmt.span(ar, ac)?;
                (ac == x && ar + rs - 1 == bottom).then_some(Merge { row: ar, col: ac, rows: rs, cols: cs })
            })
            .collect();
        // Linien unter der Zeile gehören danach unter die neue
        let below: Vec<_> = (0..self.cols()).filter_map(|x| self.fmt.lines_h.get(&(bottom + 1, x)).cloned().map(|l| (x, l))).collect();
        self.insert_row(bottom + 1)?;
        for x in 0..self.cols() {
            self.fmt.lines_h.remove(&(bottom + 1, x));
        }
        self.fmt.lines_h.extend(below.into_iter().map(|(x, l)| ((bottom + 2, x), l)));
        for l in 0..=self.cols() {
            if let Some(x) = self.fmt.lines_v.get(&(bottom, l)).cloned() {
                self.fmt.lines_v.insert((bottom + 1, l), x);
            }
        }
        for m in ends {
            self.fmt.merges.retain(|o| (o.row, o.col) != (m.row, m.col));
            self.fmt.merges.push(Merge { rows: m.rows + 1, ..m });
        }
        if let Some(h) = half {
            self.fmt.heights.retain(|x| x.0 != bottom);
            self.fmt.heights.extend([(bottom, h), (bottom + 1, h)]);
        }
        Ok(())
    }
}
