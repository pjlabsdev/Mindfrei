//! Verknüpfungen im Gantt-Blatt: Aufgaben mit Vorgängern rechnen Start und Ende selbst und rücken
//! nach wie in der App (nur nach hinten, bei gleich vielen Arbeitstagen).

use super::gantt::*;
use super::*;
use crate::more::workdays;
use crate::plan::{nth_workday, Link, Row};
use std::collections::{HashMap, HashSet};

/// Mehr Linien würden Excel spürbar bremsen; gerechnet wird trotzdem mit allen Verknüpfungen.
const MAX_LINES: usize = 400;
/// Eine Formel nimmt höchstens 255 Angaben auf.
const MAX_AFTER: usize = 200;

/// Vorgänger, mit denen Excel rechnen kann, je Aufgabe.
pub(super) struct After {
    links: Vec<Link>,
    live: HashMap<NodeId, Vec<Link>>,
}

impl After {
    pub fn new(map: &Map, rows: &[Row]) -> Self {
        let tasks: HashSet<NodeId> = rows.iter().filter(|r| !r.summary).map(|r| r.id).collect();
        let links: Vec<Link> = crate::plan::links(map).into_iter().filter(|l| tasks.contains(&l.from) && tasks.contains(&l.to)).collect();
        // im Kreis (nur in fremden Dateien) würde Excel einen Zirkelbezug melden
        let sound: HashSet<NodeId> = crate::plan::ordered(&links).into_iter().collect();
        let mut live: HashMap<NodeId, Vec<Link>> = HashMap::new();
        for l in links.iter().filter(|l| sound.contains(&l.to)) {
            live.entry(l.to).or_default().push(*l);
        }
        live.retain(|_, v| v.len() <= MAX_AFTER);
        Self { links, live }
    }

    pub fn is_empty(&self) -> bool {
        self.links.is_empty()
    }

    /// Spalten Vorgänger, Frühestens ab, Dauer und Frei ab. Gibt Formeln für Start und Ende zurück,
    /// wo die Aufgabe ihren Vorgängern folgt.
    pub fn cells(&self, book: &mut Book, s: &mut Sheet, map: &Map, r: &Row, cols: &Columns, rows: &HashMap<NodeId, (usize, Row)>) -> (Option<String>, Option<String>) {
        let none = (None, None);
        let Some(c) = cols.after else { return none };
        let at = rows[&r.id].0;
        let names: Vec<String> = self
            .links
            .iter()
            .filter(|l| l.to == r.id)
            .map(|l| {
                let name = map.number(l.from).unwrap_or_else(|| one_line(&map.nodes[l.from].text));
                if l.lag > 0 { format!("{name} +{} {}", l.lag, word("AT")) } else { name }
            })
            .collect();
        s.text(book, at, c, &names.join("; "), &Style::default());
        let Some(list) = self.live.get(&r.id) else { return none };
        s.hint(at, c, "Vorgänger", "Nur zur Anzeige. Verknüpfungen legen Sie in Mindfrei an.");
        let (Some(from), Some(to)) = (r.start.or(r.end), r.end.or(r.start)) else { return none };
        // erster Tag, der nach allen Vorgängern und ihrem Abstand frei ist
        let mut free = i64::MIN;
        let mut parts = Vec::new();
        for l in list {
            let (row, p) = &rows[&l.from];
            let (cell, end) = (Sheet::at(*row, cols.from + 1), p.end.or(p.start).unwrap_or(0));
            let lag = i64::from(l.lag);
            free = free.max(if lag == 0 { end + 1 } else { nth_workday(end + 1, lag, 1) + 1 });
            parts.push(if lag == 0 { format!("N({cell})+1") } else { format!("WORKDAY(N({cell}),{lag})+1") });
        }
        let free_cell = Sheet::at(at, cols.free());
        s.formula(book, at, cols.free(), (&format!("MAX({})", parts.join(",")), Some(serial(free) as f64)), &Style::default());
        // liegt die Aufgabe schon jetzt vor ihrem Vorgänger, bleibt sie stehen und wird rot
        if from < free || from > to || serial(from.min(free)) < 100 {
            return none;
        }
        let date = Style { num: DATE, align: "center", ..Default::default() };
        let (own, days) = (Sheet::at(at, c + 1), Sheet::at(at, c + 2));
        s.number(book, at, c + 1, serial(from) as f64, &date);
        s.hint(at, c + 1, "Frühestens ab", "Hier verschieben Sie die Aufgabe. Endet ein Vorgänger später, rückt sie von selbst nach.");
        let start = format!("IF(N({own})>={free_cell},{own},WORKDAY({free_cell}-1,1))");
        let note = "Folgt den Vorgängern. Zum Verschieben „Frühestens ab“ oder „Dauer“ ändern; ein Datum hier löst die Verknüpfung.";
        if r.start.is_none() || r.end.is_none() {
            s.hint(at, if r.start.is_some() { START } else { END }, "Verknüpft", note);
            return if r.start.is_some() { (Some(start), None) } else { (None, Some(start)) };
        }
        s.hint(at, START, "Verknüpft", note);
        s.hint(at, END, "Verknüpft", note);
        let n = workdays(from, to);
        s.number(book, at, c + 2, n as f64, &Style { num: "0", align: "center", ..Default::default() });
        s.hint(at, c + 2, "Dauer", "Arbeitstage von Montag bis Freitag; das Ende rechnet Excel daraus.");
        let begin = Sheet::at(at, START);
        let extra = if n < 1 { to - from } else { 0 };
        let mut end = format!("IF(N({days})<1,{begin}+{extra},WORKDAY({begin}-1,{days}))");
        // endet sie am Wochenende, bleibt das so, bis sie sich bewegt
        if n >= 1 && nth_workday(from, n, 1) != to {
            end = format!("IF(AND({begin}={},{days}={n}),{},{end})", serial(from), serial(to));
        }
        (Some(start), Some(end))
    }

    /// Rote Termine vor dem Ende eines Vorgängers und Linien zwischen den Balken: unter dem Vorgänger
    /// bis zum Start des Nachfolgers und dort senkrecht zu ihm. Beide folgen den Terminen.
    pub fn lines(&self, book: &mut Book, s: &mut Sheet, cols: &Columns, rows: &HashMap<NodeId, (usize, Row)>, ch: &Chart) {
        let last = ch.first + rows.len() - 1;
        let free = format!("${}{}", col_name(cols.free()), ch.first);
        let start = format!("${}{}", col_name(cols.from), ch.first);
        let early = book.look(book::Look { text: Some(Color32::WHITE), fill: Some(LATE), ..Default::default() });
        s.when(&format!("{}:{}", Sheet::at(ch.first, START), Sheet::at(last, END)), &format!("AND(ISNUMBER({free}),ISNUMBER({start}),{start}<{free})"), early);
        let line = Some(Color32::from_rgb(0x50, 0x50, 0x50));
        let down = book.look(book::Look { bottom: line, ..Default::default() });
        let up = book.look(book::Look { top: line, ..Default::default() });
        let side = book.look(book::Look { left: line, ..Default::default() });
        let (c0, c1) = (cols.time, cols.time + ch.axis.days.len() - 1);
        let day = format!("{}${}", col_name(c0), ch.head);
        let next = ch.axis.scale.next_formula(&day);
        for l in self.links.iter().take(MAX_LINES) {
            let (a, b) = (rows[&l.from].0, rows[&l.to].0);
            let end = format!("${}${a}", col_name(cols.from + 1));
            let begin = format!("${}${b}", col_name(cols.from));
            s.when(&format!("{}:{}", Sheet::at(a, c0), Sheet::at(a, c1)), &format!("AND(ISNUMBER({end}),ISNUMBER({begin}),{day}>{end},{next}<={begin})"), if a < b { down } else { up });
            let (top, bottom) = (a.min(b) + 1, a.max(b) - 1);
            if top <= bottom {
                s.when(&format!("{}:{}", Sheet::at(top, c0), Sheet::at(bottom, c1)), &format!("AND(ISNUMBER({end}),ISNUMBER({begin}),{begin}>{end},{begin}>={day},{begin}<{next})"), side);
            }
        }
    }
}
