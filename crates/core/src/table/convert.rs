//! Inhalte: mehrere Zellen füllen, leeren, sortieren, in Text umwandeln und zurück, Schnelltabellen.

use super::*;

/// Zellen aus einer Tabellenkalkulation: Jede Zeile hat gleich viele Tabulatoren, mindestens einen.
/// Eingerückte Gliederungen haben das nie, ihre Zeilen beginnen verschieden weit rechts.
pub fn is_cells(text: &str) -> bool {
    let text = text.trim_end_matches(['\r', '\n']);
    // Tabulatoren je Zeile, ob die erste Spalte und ob eine andere etwas enthält
    let (mut tabs, mut want) = (0usize, None);
    let (mut first, mut other) = (false, false);
    let (mut quoted, mut empty) = (false, true);
    let mut it = text.chars().chain(std::iter::once('\n')).peekable();
    while let Some(c) = it.next() {
        match c {
            '"' if quoted && it.peek() == Some(&'"') => _ = it.next(),
            '"' if quoted || empty => (quoted, empty) = (!quoted, false),
            '\t' if !quoted => (tabs, empty) = (tabs + 1, true),
            '\n' if !quoted => {
                if tabs == 0 || want.is_some_and(|w| w != tabs) {
                    return false;
                }
                want = Some(tabs);
                (tabs, empty) = (0, true);
            }
            '\r' => {}
            _ => {
                empty = false;
                if !c.is_whitespace() {
                    *(if tabs == 0 { &mut first } else { &mut other }) = true;
                }
            }
        }
    }
    !quoted && first && other
}

/// Wonach „Sortieren“ eine Spalte ordnet.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SortKind {
    #[default]
    Text,
    Number,
    Date,
}

impl SortKind {
    pub fn from_id(s: &str) -> Option<Self> {
        Some(match s {
            "text" => SortKind::Text,
            "number" => SortKind::Number,
            "date" => SortKind::Date,
            _ => return None,
        })
    }
}

/// Ein Sortierschlüssel: Spalte, Art, absteigend.
#[derive(Clone, Copy, Debug, Default)]
pub struct SortKey {
    pub col: usize,
    pub kind: SortKind,
    pub desc: bool,
}

/// Datum als vergleichbare Zahl: `31.12.2026`, `31.12.26`, `2026-12-31`, `12/31/2026`.
fn date_key(s: &str) -> Option<i64> {
    let n: Vec<i64> = s.trim().split(['.', '-', '/']).map(|x| x.trim().parse().ok()).collect::<Option<_>>()?;
    let [a, b, c] = n[..] else { return None };
    let (y, m, d) = if s.contains('-') && a > 31 {
        (a, b, c)
    } else if s.contains('/') {
        (c, a, b)
    } else {
        (c, b, a)
    };
    let y = if y < 100 { y + 2000 } else { y };
    ((1..=12).contains(&m) && (1..=31).contains(&d) && (0..10_000).contains(&y)).then_some(y * 10_000 + m * 100 + d)
}

/// Trennzeichen beim Umwandeln
pub fn separator(id: &str) -> Option<String> {
    Some(match id {
        "tab" => "\t".into(),
        "paragraph" => "\n".into(),
        "semicolon" => ";".into(),
        "comma" => ",".into(),
        s if s.chars().count() == 1 => s.into(),
        _ => return None,
    })
}

/// Schnelltabellen: Kennung und deutscher Name
pub const QUICK: [(&str, &str); 6] =
    [("calendar", "Kalender"), ("schedule", "Stundenplan"), ("matrix", "Matrix"), ("costs", "Kostenaufstellung"), ("list", "Tabellarische Liste"), ("compare", "Gegenüberstellung")];

/// Der laufende Monat als JJJJ-MM (Kalender ohne eigene Angabe).
pub fn this_month() -> String {
    let today = crate::engine::today_string();
    let mut p = today.split('.').skip(1);
    match (p.next(), p.next()) {
        (Some(m), Some(y)) => format!("{y}-{m}"),
        _ => String::new(),
    }
}

impl Table {
    pub fn new(rows: usize, cols: usize) -> Table {
        Table { cells: vec![vec![String::new(); cols.clamp(1, MAX_COLS)]; rows.clamp(1, MAX_ROWS)], fmt: TableFmt::default() }
    }

    /// Zellinhalt setzen; eine Formel in der Zelle ist damit überschrieben.
    pub fn set_text(&mut self, r: usize, c: usize, text: &str) -> Result<()> {
        self.check_cell(r, c)?;
        let (r, c) = self.fmt.anchor(r, c);
        let text = text.replace("\r\n", "\n").replace(['\t', '\r'], " ");
        if self.cells[r][c] != text {
            self.cells[r][c] = text;
            if let Some(f) = self.fmt.cells.get_mut(&(r, c)) {
                *f = f.without_formula();
            }
        }
        Ok(())
    }

    /// Mehrere Zellen ab (r, c) füllen; die Tabelle wächst bei Bedarf nach unten und rechts.
    pub fn paste(&mut self, r: usize, c: usize, cells: &[Vec<String>]) -> Result<()> {
        let wide = cells.iter().map(Vec::len).max().unwrap_or(0);
        if r.saturating_add(cells.len()) > MAX_ROWS || c.saturating_add(wide) > MAX_COLS {
            return Err(format!("höchstens {MAX_ROWS} Zeilen und {MAX_COLS} Spalten"));
        }
        while self.rows() < r + cells.len() {
            self.insert_row_like(self.rows(), Some(self.rows() - 1))?;
        }
        while self.cols() < c + wide {
            self.insert_col_like(self.cols(), Some(self.cols() - 1))?;
        }
        for (i, row) in cells.iter().enumerate() {
            for (j, text) in row.iter().enumerate() {
                if self.fmt.span(r + i, c + j).is_some() {
                    self.set_text(r + i, c + j, text)?;
                }
            }
        }
        Ok(())
    }

    /// Inhalte eines Bereichs löschen (das Format bleibt), wie Entf in Word.
    pub fn clear(&mut self, a: Merge) {
        for r in a.row..(a.row + a.rows).min(self.rows()) {
            for c in a.col..(a.col + a.cols).min(self.cols()) {
                self.cells[r][c].clear();
                if let Some(f) = self.fmt.cells.get_mut(&(r, c)) {
                    *f = f.without_formula();
                }
            }
        }
    }

    /// Zeilen sortieren; `header`: die erste Zeile bleibt stehen. Leere Zellen kommen ans Ende.
    pub fn sort(&mut self, keys: &[SortKey], header: bool) -> Result<()> {
        if keys.is_empty() {
            return Err("eine Spalte zum Sortieren angeben".into());
        }
        for k in keys {
            self.check_cell(0, k.col)?;
        }
        let from = usize::from(header);
        if self.fmt.merges.iter().any(|m| m.row + m.rows > from) {
            return Err("Tabellen mit verbundenen Zellen lassen sich nicht sortieren".into());
        }
        let mut order: Vec<usize> = (from..self.rows()).collect();
        order.sort_by(|&a, &b| {
            use std::cmp::Ordering::*;
            for k in keys {
                let (x, y) = (self.cells[a][k.col].as_str(), self.cells[b][k.col].as_str());
                let empty = x.trim().is_empty().cmp(&y.trim().is_empty());
                if empty != Equal {
                    return empty;
                }
                let num = |s: &str| match k.kind {
                    SortKind::Date => date_key(s).map(|d| d as f64),
                    _ => parse_number(s).map(|n| n.0),
                };
                let o = match k.kind {
                    SortKind::Text => crate::sorting::key(x).cmp(&crate::sorting::key(y)),
                    // Text ohne Zahl bzw. Datum vor die Zahlen, wie in Word
                    _ => match (num(x), num(y)) {
                        (Some(p), Some(q)) => p.total_cmp(&q),
                        (p, q) => p.is_some().cmp(&q.is_some()).then_with(|| crate::sorting::key(x).cmp(&crate::sorting::key(y))),
                    },
                };
                let o = if k.desc { o.reverse() } else { o };
                if o != Equal {
                    return o;
                }
            }
            Equal
        });
        let mut rows: Vec<Vec<String>> = std::mem::take(&mut self.cells);
        let mut out: Vec<Vec<String>> = rows.drain(..from).collect();
        let mut rest: Vec<Option<Vec<String>>> = rows.into_iter().map(Some).collect();
        out.extend(order.iter().filter_map(|&o| rest[o - from].take()));
        self.cells = out;
        let mut to = vec![0usize; self.rows()];
        for (new, &old) in order.iter().enumerate() {
            to[old] = new + from;
        }
        self.carry_rows(&to, from);
        self.recalc();
        Ok(())
    }

    /// Zellformat, Höhe und Formeln wandern mit ihrer Zeile; `to[alt]` ist die neue Zeile. Zeilen vor
    /// `from` bleiben stehen.
    fn carry_rows(&mut self, to: &[usize], from: usize) {
        for f in &mut self.fmt.fills {
            f.0 = to.get(f.0).copied().unwrap_or(f.0);
        }
        for h in &mut self.fmt.heights {
            h.0 = to.get(h.0).copied().unwrap_or(h.0);
        }
        self.fmt.cells = std::mem::take(&mut self.fmt.cells).into_iter().map(|((r, c), f)| ((to.get(r).copied().unwrap_or(r), c), f)).collect();
        // eine Formel rechnet weiter mit den Zellen, die mit ihr gewandert sind
        let moved = |(r, c): (usize, usize)| (to.get(r).copied().filter(|_| r >= from).unwrap_or(r), c);
        self.fmt.move_refs(|a| Some(moved(a)), |a, b| Some(if a.0 == b.0 { (moved(a), moved(b)) } else { (a, b) }));
    }

    /// `rows` Zeilen ab `row` mit der Zeile darüber oder darunter tauschen; verbundene Zellen
    /// bleiben dabei ganz. Liefert die neue erste Zeile, am Rand der Tabelle die alte.
    pub fn move_rows(&mut self, row: usize, rows: usize, up: bool) -> Result<usize> {
        let (n, last) = (self.rows(), row.saturating_add(rows.max(1)) - 1);
        self.check_cell(last, 0)?;
        let whole = |a: usize, b: usize| {
            let (a, _, b, _) = self.fmt.grow((a, 0, b, self.cols() - 1));
            (a, b + 1)
        };
        let (start, end) = whole(row, last);
        if start != row || end != last + 1 || if up { start == 0 } else { end == n } {
            return if start == row && end == last + 1 { Ok(row) } else { self.move_rows(start, end - start, up).map(|to| to + row - start) };
        }
        // die beiden Blöcke, die ihren Platz tauschen
        let (a, b, c) = if up { (whole(start - 1, start - 1).0, start, end) } else { (start, end, whole(end, end).1) };
        let mut to: Vec<usize> = (0..n).collect();
        for (old, new) in to.iter_mut().enumerate().take(c).skip(a) {
            *new = if old < b { old + (c - b) } else { old - (b - a) };
        }
        self.cells[a..c].rotate_left(b - a);
        for m in &mut self.fmt.merges {
            m.row = to[m.row];
        }
        self.fmt.lines_v = std::mem::take(&mut self.fmt.lines_v).into_iter().map(|((r, c), l)| ((to.get(r).copied().unwrap_or(r), c), l)).collect();
        self.carry_rows(&to, 0);
        self.recalc();
        Ok(to[start])
    }

    /// Tabelle als Text: Zellen durch `sep`, Zeilen durch Zeilenumbruch getrennt.
    pub fn to_text(&self, sep: &str) -> String {
        let line = |s: &String| s.replace('\n', " ");
        self.cells.iter().enumerate().map(|(r, row)| row.iter().enumerate().filter(|(c, _)| self.fmt.span(r, *c).is_some()).map(|(_, s)| line(s)).collect::<Vec<_>>().join(sep)).collect::<Vec<_>>().join("\n")
    }

    /// Text in eine Tabelle umwandeln. `cols`: Spaltenzahl (sonst nach den Trennzeichen); beim
    /// Trennen nach Absätzen füllt jeder Absatz eine Zelle.
    pub fn from_text(text: &str, sep: &str, cols: Option<usize>) -> Result<Table> {
        let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
        if lines.is_empty() {
            return Err("kein Text zum Umwandeln".into());
        }
        let clean = |s: &str| s.trim().replace('\t', " ");
        let mut cells: Vec<Vec<String>> = if sep == "\n" {
            lines.chunks(cols.unwrap_or(1).clamp(1, MAX_COLS)).map(|c| c.iter().map(|s| clean(s)).collect()).collect()
        } else {
            lines.iter().map(|l| l.split(sep).map(clean).collect()).collect()
        };
        let wide = cols.or_else(|| cells.iter().map(Vec::len).max()).unwrap_or(1).max(1);
        if wide > MAX_COLS || cells.len() > MAX_ROWS {
            return Err(format!("höchstens {MAX_ROWS} Zeilen und {MAX_COLS} Spalten"));
        }
        for r in &mut cells {
            // mehr Teile als Spalten: der Rest bleibt in der letzten Zelle stehen
            if r.len() > wide {
                let rest = r.split_off(wide - 1).join(sep);
                r.push(rest);
            }
            r.resize(wide, String::new());
        }
        Ok(Table { cells, fmt: TableFmt::default() })
    }

    /// Schnelltabelle nach Kennung; `month`: Monat des Kalenders als `JJJJ-MM`.
    pub fn quick(id: &str, month: &str) -> Result<Table> {
        let grid = |rows: &[&[&str]]| -> Vec<Vec<String>> { rows.iter().map(|r| r.iter().map(|s| s.to_string()).collect()).collect() };
        let mut t = Table::new(1, 1);
        t.fmt.style = "head-1".into();
        match id {
            "calendar" => return Table::calendar(month),
            "schedule" => {
                t.cells = grid(&[&["Zeit", "Mo", "Di", "Mi", "Do", "Fr"], &["8–9"], &["9–10"], &["10–11"], &["11–12"], &["13–14"], &["14–15"]]);
                t.fmt.options.first_col = true;
            }
            "matrix" => {
                t.cells = grid(&[&["", "Punkt A", "Punkt B", "Punkt C"], &["Punkt A", "–"], &["Punkt B", "", "–"], &["Punkt C", "", "", "–"]]);
                t.fmt.style = "light-1".into();
                t.fmt.options.first_col = true;
            }
            "costs" => {
                t.cells = grid(&[&["Posten", "Menge", "Preis", "Betrag"], &["Material", "2", "120,00", ""], &["Arbeit", "8", "65,00", ""], &["Versand", "1", "18,50", ""], &["Summe", "", "", ""]]);
                t.fmt.options.total = true;
            }
            "list" => {
                t.cells = grid(&[&["Name", "Aufgabe", "Termin"], &[""], &[""], &[""]]);
                t.fmt.style = "list-1".into();
            }
            "compare" => {
                t.cells = grid(&[&["Kriterium", "Variante 1", "Variante 2"], &["Vorteile"], &["Nachteile"], &["Kosten"]]);
                t.fmt.style = "listhead-1".into();
                t.fmt.options.first_col = true;
            }
            _ => return Err(format!("unbekannte Schnelltabelle „{id}“ ({})", QUICK.map(|q| q.0).join(", "))),
        }
        let cols = t.cells[0].len();
        t.cells.iter_mut().for_each(|r| r.resize(cols, String::new()));
        if id == "costs" {
            for r in 0..t.rows() {
                for c in 1..4 {
                    t.fmt.cells.insert((r, c), CellFmt { h: Some(HAlign::Right), ..Default::default() });
                }
            }
            for r in 1..4 {
                t.set_formula(r, 3, Some(&format!("=B{0}*C{0}", r + 1)), Some("#.##0,00"))?;
            }
            t.set_formula(4, 3, Some("=SUM(ABOVE)"), Some("#.##0,00"))?;
        }
        Ok(t)
    }

    fn calendar(month: &str) -> Result<Table> {
        let bad = || format!("Monat als JJJJ-MM, nicht „{month}“");
        let (y, m) = month.split_once('-').and_then(|(y, m)| Some((y.parse::<i64>().ok()?, m.parse::<usize>().ok()?))).filter(|(y, m)| (1..=9999).contains(y) && (1..=12).contains(m)).ok_or_else(bad)?;
        const NAMES: [&str; 12] = ["Januar", "Februar", "März", "April", "Mai", "Juni", "Juli", "August", "September", "Oktober", "November", "Dezember"];
        let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
        let len = [31, if leap { 29 } else { 28 }, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31][m - 1];
        // Wochentag des Monatsersten (Sakamoto), 0 = Montag
        let yy = if m < 3 { y - 1 } else { y };
        let first = ((yy + yy / 4 - yy / 100 + yy / 400 + [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4][m - 1] + 1 + 6) % 7) as usize;
        let weeks = (first + len).div_ceil(7);
        let mut t = Table::new(2 + weeks, 7);
        t.cells[0][0] = format!("{} {y}", NAMES[m - 1]);
        for (c, d) in ["Mo", "Di", "Mi", "Do", "Fr", "Sa", "So"].iter().enumerate() {
            t.cells[1][c] = d.to_string();
        }
        for d in 0..len {
            t.cells[2 + (first + d) / 7][(first + d) % 7] = (d + 1).to_string();
        }
        t.fmt.merges.push(Merge { row: 0, col: 0, rows: 1, cols: 7 });
        t.fmt.style = "head-1".into();
        t.fmt.options.band_rows = false;
        for r in 0..t.rows() {
            for c in 0..7 {
                if t.fmt.span(r, c).is_some() {
                    t.fmt.cells.insert((r, c), CellFmt { h: Some(HAlign::Center), bold: (r == 1).then_some(true), ..Default::default() });
                }
            }
        }
        Ok(t)
    }
}
