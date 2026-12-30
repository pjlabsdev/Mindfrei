//! Zellen mit ihrem Format aus einer Tabelle nehmen und in eine andere einsetzen, wie beim Kopieren in Word.

use super::*;

impl Table {
    /// Die Zellen eines Bereichs mit allem, was ihnen selbst gegeben wurde. Was nur von der Formatvorlage kommt,
    /// bleibt zurück: Am Ziel gilt dessen Vorlage. Formeln werden zu ihrem Ergebnis, am neuen Ort rechneten sie
    /// mit anderen Zellen.
    pub fn part(&self, a: Merge) -> Table {
        let (rows, cols) = (a.rows.min(self.rows().saturating_sub(a.row)), a.cols.min(self.cols().saturating_sub(a.col)));
        let a = Merge { rows, cols, ..a };
        let cells = self.cells[a.row.min(self.rows())..].iter().take(rows).map(|r| r[a.col.min(r.len())..].iter().take(cols).cloned().collect()).collect();
        let mut fmt = TableFmt::default();
        fmt.merges.extend(self.fmt.merges.iter().filter(|m| m.inside(&a)).map(|m| Merge { row: m.row - a.row, col: m.col - a.col, ..*m }));
        fmt.fills.extend(self.fmt.fills.iter().filter(|f| a.contains(f.0, f.1)).map(|f| (f.0 - a.row, f.1 - a.col, f.2.clone())));
        fmt.cells.extend(self.fmt.cells.iter().filter(|(at, _)| a.contains(at.0, at.1)).map(|(at, f)| ((at.0 - a.row, at.1 - a.col), f.without_formula())).filter(|(_, f)| !f.is_empty()));
        // auch die Linien am Rand des Bereichs
        let near = |at: &(usize, usize), below: usize, right: usize| at.0 >= a.row && at.0 < a.row + rows + below && at.1 >= a.col && at.1 < a.col + cols + right;
        fmt.lines_h.extend(self.fmt.lines_h.iter().filter(|(at, _)| near(at, 1, 0)).map(|(at, l)| ((at.0 - a.row, at.1 - a.col), l.clone())));
        fmt.lines_v.extend(self.fmt.lines_v.iter().filter(|(at, _)| near(at, 0, 1)).map(|(at, l)| ((at.0 - a.row, at.1 - a.col), l.clone())));
        Table { cells, fmt }
    }

    /// Wie [`paste`](Self::paste), mit Schrift, Ausrichtung, Farben, Linien und Verbindungen aus `from`. Vorlage,
    /// Größen und Abstände bleiben die dieser Tabelle.
    pub fn paste_part(&mut self, r: usize, c: usize, from: &Table) -> Result<()> {
        self.paste(r, c, &from.cells)?;
        let mut look = from.fmt.clone();
        look.fit(from.rows(), from.cells.iter().map(Vec::len).max().unwrap_or(0));
        for (i, row) in from.cells.iter().enumerate() {
            for j in 0..row.len() {
                let at = (r + i, c + j);
                if self.fmt.span(at.0, at.1).is_none() {
                    continue;
                }
                self.fmt.cells.remove(&at);
                self.fmt.fills.retain(|f| (f.0, f.1) != at);
                if let Some(f) = look.cells.remove(&(i, j)) {
                    self.fmt.cells.insert(at, f);
                }
                if let Some(color) = look.fill(i, j) {
                    self.fmt.fills.push((at.0, at.1, color.into()));
                }
            }
        }
        self.fmt.lines_h.extend(look.lines_h.into_iter().map(|((i, j), l)| ((r + i, c + j), l)));
        self.fmt.lines_v.extend(look.lines_v.into_iter().map(|((i, j), l)| ((r + i, c + j), l)));
        for m in look.merges {
            let m = Merge { row: r + m.row, col: c + m.col, ..m };
            // was hier schon verbunden ist, bleibt es
            if !self.fmt.merges.iter().any(|o| o.intersects(&m)) {
                self.merge(m.row, m.col, m.rows, m.cols)?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn filled() -> Table {
        let mut t = Table::new(3, 3);
        for (r, c) in (0..3).flat_map(|r| (0..3).map(move |c| (r, c))) {
            t.set_text(r, c, &format!("{r}{c}")).unwrap();
        }
        t
    }

    #[test]
    fn cells_keep_their_look_in_another_table() {
        let mut from = filled();
        from.format(Merge { row: 1, col: 1, rows: 1, cols: 1 }, |f| (f.bold, f.color) = (Some(true), Some("#c00000".into())));
        from.set_fill(2, 1, 1, 1, Some("#ffff00")).unwrap();
        from.set_formula(2, 2, Some("=SUM(ABOVE)"), None).unwrap();
        from.fmt.lines_h.insert((3, 1), Line::new(LineKind::Solid, 2.0, "#000000"));
        let part = from.part(Merge { row: 1, col: 1, rows: 2, cols: 2 });
        assert_eq!(part.cells, [["11", "12"], ["21", from.cells[2][2].as_str()]]);
        assert!(part.fmt.cells.values().all(|f| f.formula.is_none()));

        let mut to = filled();
        to.format(Merge { row: 0, col: 0, rows: 3, cols: 3 }, |f| f.italic = Some(true));
        to.set_fill(1, 2, 1, 1, Some("#00ff00")).unwrap();
        to.paste_part(1, 1, &part).unwrap();
        let cell = &to.fmt.cells[&(1, 1)];
        assert_eq!((cell.bold, cell.italic, cell.color.as_deref()), (Some(true), None, Some("#c00000")));
        assert_eq!((to.fmt.fill(2, 1), to.fmt.fill(1, 2)), (Some("#ffff00"), None), "die Farbe am Ziel weicht");
        assert_eq!(to.fmt.cells[&(0, 0)].italic, Some(true), "daneben bleibt alles");
        assert!(to.fmt.lines_h.contains_key(&(3, 1)));
    }

    #[test]
    fn merged_cells_come_along_where_there_is_room() {
        let mut from = filled();
        from.merge(0, 0, 1, 2).unwrap();
        let part = from.part(Merge { row: 0, col: 0, rows: 1, cols: 2 });
        let mut to = filled();
        to.paste_part(2, 2, &part).unwrap();
        assert_eq!((to.cols(), to.fmt.span(2, 2)), (4, Some((1, 2))));
        assert_eq!(to.cells[2][2], "00 01");

        let mut to = filled();
        to.merge(0, 1, 2, 1).unwrap();
        to.paste_part(0, 0, &part).unwrap();
        assert_eq!((to.fmt.span(0, 0), to.fmt.span(0, 1)), (Some((1, 1)), Some((2, 1))));
    }

    #[test]
    fn the_command_takes_html_and_a_short_form() {
        let mut m = crate::model::Map::new("M");
        let id = m.add_child(m.root, "T");
        let mut s = Session::new(m);
        s.execute("node.table", json!({"id": id, "cells": [["a", "b"], ["c", "d"]]})).unwrap();
        let html = "<table><tr><td style='font-style:italic'>x</td><td>y</td></tr></table>";
        let italic = |s: &Session, r| Table::of(&s.map.nodes[id]).unwrap().fmt.look(r, 0, 2, 2).italic;
        s.execute("table.paste", json!({"id": id, "row": 1, "col": 0, "html": html, "format": false})).unwrap();
        assert!(!italic(&s, 1));
        s.execute("table.paste", json!({"id": id, "row": 1, "col": 0, "html": html})).unwrap();
        assert!(italic(&s, 1));
        s.execute("table.paste", json!({"id": id, "row": 0, "col": 0, "cells": [["z"]], "format": "c 0 0 i1"})).unwrap();
        assert!(italic(&s, 0));
    }

    #[test]
    fn a_range_outside_gives_nothing() {
        let part = filled().part(Merge { row: 5, col: 5, rows: 2, cols: 2 });
        assert!(part.cells.is_empty());
        assert!(filled().paste_part(0, 0, &part).is_ok());
    }
}
