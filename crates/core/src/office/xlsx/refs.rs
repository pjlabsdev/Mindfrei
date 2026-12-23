//! Bezüge zwischen den Blättern und Punkten: Termine der Listen kommen aus dem Gantt-Blatt, und die
//! Beziehungen der Mindmap stehen in eigenen Spalten.

use super::*;
use std::collections::HashMap;

/// Ein Gantt-Blatt mit der Zeile jeder Aufgabe.
pub(super) struct Plan {
    sheet: String,
    /// Titel der Seite
    pub title: String,
    /// Zeile und Text je Aufgabe
    rows: HashMap<NodeId, (usize, String)>,
}

impl Plan {
    pub fn new(sheet: &str, title: &str, map: &Map, rows: HashMap<NodeId, usize>) -> Self {
        Self { sheet: book::quoted(sheet), title: title.to_string(), rows: rows.into_iter().map(|(id, r)| (id, (r, map.nodes[id].text.clone()))).collect() }
    }

    /// Blatt und Zeile der Aufgabe.
    pub fn row(&self, map: &Map, id: NodeId) -> Option<(&str, usize)> {
        self.rows.get(&id).filter(|(_, text)| *text == map.nodes[id].text).map(|(r, _)| (self.sheet.as_str(), *r))
    }
}

/// Start, Ende und Fortschritt in die Spalten `cols` der Zeile `r`. Steht die Aufgabe auch im
/// Gantt-Blatt, zeigt die Liste dessen Werte und folgt so jeder Änderung dort.
pub(super) fn put_task(s: &mut Sheet, book: &mut Book, (r, cols): (usize, [usize; 3]), n: &Node, plan: Option<(&str, usize)>, (date, percent): (&Style, &Style)) {
    let Some((sheet, row)) = plan else {
        put_date(s, book, r, cols[0], n.attr(TASK_START), date);
        put_date(s, book, r, cols[1], n.attr(TASK_END), date);
        return put_progress(s, book, r, cols[2], n, percent);
    };
    let day = |k: &str| n.attr(k).and_then(crate::model::normalize_date).as_deref().and_then(crate::more::day_number).map(|d| serial(d) as f64);
    let from = [(gantt::START, TASK_START, day(TASK_START), date), (gantt::END, TASK_END, day(TASK_END), date), (gantt::DONE, TASK_PROGRESS, progress(n), percent)];
    for (c, (g, key, now, style)) in cols.into_iter().zip(from) {
        // feste Bezüge, damit die Liste sortiert werden kann
        let cell = format!("{sheet}!${}${row}", col_name(g));
        let f = format!("IF({cell}=\"\",\"\",{cell})");
        match (now, n.attr(key)) {
            (None, Some(t)) => s.text_formula(book, r, c, (&f, t), style),
            _ => s.formula(book, r, c, (&f, now), style),
        }
    }
}

/// So viele Beziehungen je Punkt bekommen eine eigene Spalte; weitere stehen in der letzten.
const MAX_COLUMNS: usize = 6;

/// Beziehungspfeile der Map, je Punkt.
pub(super) struct Relations {
    /// anderer Punkt und Text dazu
    of: HashMap<NodeId, Vec<(NodeId, String)>>,
    /// Zeile je Punkt der Liste
    rows: HashMap<NodeId, usize>,
}

impl Relations {
    pub fn new(map: &Map, rows: HashMap<NodeId, usize>) -> Self {
        let mut of: HashMap<NodeId, Vec<(NodeId, String)>> = HashMap::new();
        for a in map.arrows.iter().filter(|a| map.nodes[a.from].alive && map.nodes[a.to].alive) {
            let label = a.label.trim();
            for (at, other, sign) in [(a.from, a.to, '→'), (a.to, a.from, '←')] {
                if rows.contains_key(&at) {
                    let name = one_line(&map.nodes[other].text);
                    let more = if label.is_empty() { String::new() } else { format!(" ({})", one_line(label)) };
                    of.entry(at).or_default().push((other, format!("{sign} {name}{more}")));
                }
            }
        }
        Self { of, rows }
    }

    pub fn columns(&self) -> usize {
        self.of.values().map(Vec::len).max().unwrap_or(0).min(MAX_COLUMNS)
    }

    /// Köpfe der Spalten ab `c`.
    pub fn head(&self, s: &mut Sheet, book: &mut Book, c: usize) {
        for i in 0..self.columns() {
            s.text(book, 1, c + i, &if i == 0 { "Beziehung".to_string() } else { format!("Beziehung {}", i + 1) }, &list::HEAD);
            s.width(c + i, c + i, 32.0);
        }
    }

    /// Beziehungen eines Punkts ab Spalte `c`; ein Klick springt zum anderen Punkt.
    pub fn put(&self, s: &mut Sheet, book: &mut Book, (r, c): (usize, usize), id: NodeId, style: &Style) {
        let Some(list) = self.of.get(&id) else { return };
        for (i, (other, text)) in list.iter().take(MAX_COLUMNS).enumerate() {
            let rest = &list[i + 1..];
            if i + 1 == MAX_COLUMNS && !rest.is_empty() {
                let all: Vec<&str> = std::iter::once(text.as_str()).chain(rest.iter().map(|(_, t)| t.as_str())).collect();
                return s.text(book, r, c + i, &all.join("\n"), style);
            }
            let target = self.rows.get(other);
            s.text(book, r, c + i, text, &Style { link: target.is_some(), ..*style });
            if let Some(t) = target {
                s.jump(r, c + i, Sheet::at(*t, 1));
            }
        }
    }
}
