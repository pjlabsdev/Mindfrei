//! Gantt-Diagramm als Blatt: links die Aufgaben mit echten Daten, rechts die Zeitachse. Balken,
//! Fortschritt, Wochenenden und Heute-Linie sind bedingte Formate, Sammelzeilen und Arbeitstage
//! Formeln. Ändert man in Excel einen Termin, ziehen alle nach.

use super::after::After;
use super::axis::{header, Axis, Scale};
use super::book::Look;
use super::*;
use crate::more::workdays;
use crate::plan::Row;
use std::collections::HashMap;

pub(super) const TODAY: Color32 = Color32::from_rgb(0xE5, 0x48, 0x4D);
pub(super) const LATE: Color32 = Color32::from_rgb(0xC4, 0x2B, 0x1C);

/// Spalten der Tabelle links.
pub(super) struct Columns {
    /// Vorgänger, frühester eigener Start, Dauer
    pub after: Option<usize>,
    pub plan: Option<usize>,
    /// ausgeblendet: erster Tag, letzter Tag, Gewicht in Arbeitstagen, mit Vorgängern auch der erste freie Tag
    pub from: usize,
    pub time: usize,
}

impl Columns {
    /// Spalte mit dem ersten Tag nach allen Vorgängern.
    pub fn free(&self) -> usize {
        self.from + 3
    }
}

pub(super) const NO: usize = 0;
pub(super) const NAME: usize = 1;
pub(super) const START: usize = 2;
pub(super) const END: usize = 3;
pub(super) const DAYS: usize = 4;
pub(super) const OWNER: usize = 5;
pub(super) const DONE: usize = 6;

/// Zeilen `list` als Bezüge auf Spalte `c`, zusammenhängende als Bereich.
fn runs(list: &[usize]) -> Vec<(usize, usize)> {
    let mut v: Vec<(usize, usize)> = Vec::new();
    for &r in list {
        match v.last_mut() {
            Some((_, b)) if *b + 1 == r => *b = r,
            _ => v.push((r, r)),
        }
    }
    v
}

/// Das Blatt und die Zeile jeder Aufgabe darin.
pub(super) fn sheet(book: &mut Book, map: &Map, rows: &[Row], sel: &Selection, today: i64) -> R<(Sheet, HashMap<NodeId, usize>)> {
    let Timeline { year, weeks, .. } = sel.timeline;
    let axis = Axis::new(rows, sel, today);
    let links = After::new(map, rows);
    let has_plan = rows.iter().any(|r| !r.summary && crate::plan::baseline(&map.nodes[r.id]).is_some());
    let mut next = DONE + 1;
    let mut take = |on: bool, n: usize| {
        let at = next;
        next += if on { n } else { 0 };
        on.then_some(at)
    };
    let after = take(!links.is_empty(), 3);
    let plan = take(has_plan, 3);
    let from = next;
    let cols = Columns { after, plan, from, time: from + if after.is_some() { 4 } else { 3 } };

    let mut s = Sheet { grid: true, tab: Some(Color32::from_rgb(0x00, 0x83, 0x8A)), ..Default::default() };
    let head = header(book, &mut s, &cols, &axis, (year, weeks), rows.len());
    let first = head + 1;
    // Beim Öffnen stehen Aufgabe und Termine links, daneben gleich die Balken um den heutigen Tag. Die
    // übrigen Spalten liegen dazwischen
    s.freeze = (END + 1, head);
    s.scroll = Some(cols.time + axis.in_view());
    s.titles = Some((2, head));
    s.text(book, 1, 0, &one_line(&map.nodes[map.root].text), &Style { bold: true, size: 16, ..Default::default() });
    s.height(1, 26.0);

    let row_of: HashMap<NodeId, usize> = rows.iter().enumerate().map(|(i, r)| (r.id, first + i)).collect();
    // nächste Zeile darüber, zu der ein Punkt gehört
    let owner_of = |id: NodeId| std::iter::successors(map.nodes[id].parent, |&p| map.nodes[p].parent).find(|p| row_of.contains_key(p));
    let mut under: HashMap<NodeId, Vec<usize>> = HashMap::new();
    let mut level: HashMap<NodeId, usize> = HashMap::new();
    for r in rows {
        if let Some(p) = owner_of(r.id) {
            under.entry(p).or_default().push(row_of[&r.id]);
            level.insert(r.id, level.get(&p).copied().unwrap_or(0) + 1);
        }
    }
    let mut weight: HashMap<usize, f64> = HashMap::new();
    for r in rows.iter().rev() {
        let at = row_of[&r.id];
        let w = match under.get(&r.id).filter(|_| r.summary) {
            Some(u) => u.iter().map(|u| weight.get(u).copied().unwrap_or(0.0)).sum(),
            None => r.start.or(r.end).zip(r.end.or(r.start)).map_or(0.0, |(a, b)| workdays(a, b).max(1) as f64),
        };
        weight.insert(at, w);
    }
    let none = Vec::new();
    let placed: HashMap<NodeId, (usize, Row)> = rows.iter().map(|r| (r.id, (row_of[&r.id], *r))).collect();
    for r in rows {
        let at = row_of[&r.id];
        s.outline(at, level.get(&r.id).copied().unwrap_or(0));
        let linked = links.cells(book, &mut s, map, r, &cols, &placed);
        row(book, &mut s, map, r, &cols, (at, weight[&at], if r.summary { under.get(&r.id).unwrap_or(&none) } else { &none }), linked);
    }
    let chart = Chart { axis: &axis, head, first };
    today_line(book, &mut s, rows, &cols, &chart);
    if !links.is_empty() {
        links.lines(book, &mut s, &cols, &placed, &chart);
    }
    bars(book, &mut s, map, rows, &cols, &chart);
    Ok((s, rows.iter().filter(|r| !r.summary).map(|r| (r.id, row_of[&r.id])).collect()))
}

/// Eine Zeile der Tabelle. `under`: Zeilen direkt unter einer Sammelzeile, `start` und `end`: Formeln
/// einer Aufgabe, die ihren Vorgängern folgt.
fn row(book: &mut Book, s: &mut Sheet, map: &Map, r: &Row, cols: &Columns, (at, weight, under): (usize, f64, &[usize]), (start, end): (Option<String>, Option<String>)) {
    let n = &map.nodes[r.id];
    let depth = map.depth(r.id);
    let plain = Style { bold: r.summary, ..Default::default() };
    let date = Style { num: DATE, align: "center", ..plain };
    let whole = Style { num: "0", align: "center", ..plain };
    let cell = |c: usize| Sheet::at(at, c);
    let (from, to, share) = (cols.from, cols.from + 1, cols.from + 2);
    let (a, b) = (r.start.or(r.end).unwrap_or(0), r.end.or(r.start).unwrap_or(0));
    let ser = |d: i64| Some(serial(d) as f64);
    s.text(book, at, NO, &map.number(r.id).unwrap_or_default(), &Style::default());
    // die Zeilen sind so hoch wie die Balken: die Größe bleibt
    let style = Style { size: 0, ..Letters::of(n).cell(book, Style { bold: r.summary || depth <= 1, indent: depth.saturating_sub(1).min(12) as u8, ..Default::default() }) };
    s.text(book, at, NAME, &one_line(&n.text), &style);
    if let Some(l) = &n.link {
        s.link(at, NAME, l);
    }
    // eine Formel nimmt höchstens 255 Angaben und 8192 Zeichen auf; darüber bleibt das Ergebnis fest
    let parts = runs(under);
    let live = r.summary && !parts.is_empty() && parts.len() <= 100;
    let list = |c: usize| parts.iter().map(|&(x, y)| if x == y { Sheet::at(x, c) } else { format!("{}:{}", Sheet::at(x, c), Sheet::at(y, c)) }).collect::<Vec<_>>().join(",");
    let put = |s: &mut Sheet, book: &mut Book, c: usize, f: String, now: Option<f64>, style: &Style| match now {
        Some(v) if r.summary && !live => s.number(book, at, c, v, style),
        _ => s.formula(book, at, c, (&f, now), style),
    };
    if r.summary {
        put(s, book, START, format!("MIN({})", list(from)), ser(a), &date);
        put(s, book, END, format!("MAX({})", list(to)), ser(b), &date);
    } else {
        for (c, f, now, key) in [(START, start, a, TASK_START), (END, end, b, TASK_END)] {
            match f {
                Some(f) => s.formula(book, at, c, (&f, ser(now)), &date),
                None => put_date(s, book, at, c, n.attr(key), &date),
            }
        }
    }
    let (sc, ec, fc, tc) = (cell(START), cell(END), cell(from), cell(to));
    let both = r.start.is_some() && r.end.is_some();
    s.formula(book, at, DAYS, (&format!("IF(COUNT({sc},{ec})=2,ABS(NETWORKDAYS({sc},{ec})),\"\")"), both.then(|| workdays(a, b) as f64)), &whole);
    s.text(book, at, OWNER, n.attr(TASK_OWNER).unwrap_or(""), &Style::default());
    let percent = Style { num: PERCENT, align: "center", ..plain };
    if r.summary {
        let sum = parts.iter().map(|&(x, y)| if x == y { format!("{}*{}", Sheet::at(x, share), Sheet::at(x, DONE)) } else { format!("SUMPRODUCT({}:{},{}:{})", Sheet::at(x, share), Sheet::at(y, share), Sheet::at(x, DONE), Sheet::at(y, DONE)) }).collect::<Vec<_>>().join("+");
        put(s, book, DONE, format!("IFERROR(({sum})/{},0)", cell(share)), Some((f64::from(r.progress) * 1e4).round() / 1e4), &percent);
    } else {
        put_progress(s, book, at, DONE, n, &percent);
    }
    if let (Some(c), Some((pa, pb))) = (cols.plan, crate::plan::baseline(n).filter(|_| !r.summary)) {
        s.number(book, at, c, serial(pa) as f64, &date);
        s.number(book, at, c + 1, serial(pb) as f64, &date);
        // Arbeitstage zwischen geplantem und jetzigem Ende, früher = negativ
        let p = cell(c + 1);
        let f = format!("IF({tc}=\"\",\"\",IF({tc}>{p},NETWORKDAYS({p}+1,{tc}),IF({tc}<{p},-NETWORKDAYS({tc}+1,{p}),0)))");
        s.formula(book, at, c + 2, (&f, crate::plan::delay(n).map(|d| d as f64)), &whole);
    }
    s.formula(book, at, from, (&format!("IF(ISNUMBER({sc}),{sc},IF(ISNUMBER({ec}),{ec},\"\"))"), ser(a)), &Style::default());
    s.formula(book, at, to, (&format!("IF(ISNUMBER({ec}),{ec},IF(ISNUMBER({sc}),{sc},\"\"))"), ser(b)), &Style::default());
    let own = format!("IFERROR(MAX(1,ABS(NETWORKDAYS({fc},{tc}))),0)");
    put(s, book, share, if r.summary { format!("SUM({})", list(share)) } else { own }, Some(weight), &Style::default());
}

pub(super) struct Chart<'a> {
    pub axis: &'a Axis,
    pub head: usize,
    /// erste Zeile mit einer Aufgabe
    pub first: usize,
}

/// Art eines Balkens; Zeilen gleicher Art und Farbe teilen sich ihre bedingten Formate.
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Task,
    Summary,
    Milestone,
}

/// Senkrechter Strich beim heutigen Tag, sein Kopf ist rot.
fn today_line(book: &mut Book, s: &mut Sheet, rows: &[Row], cols: &Columns, ch: &Chart) {
    if ch.axis.today.is_none() {
        return;
    }
    let (c0, c1) = (cols.time, cols.time + ch.axis.days.len() - 1);
    let day = format!("{}${}", col_name(c0), ch.head);
    let f = format!("AND(TODAY()>={day},TODAY()<{})", ch.axis.scale.next_formula(&day));
    let look = book.look(Look { left: Some(TODAY), ..Default::default() });
    s.when(&format!("{}:{}", Sheet::at(ch.first, c0), Sheet::at(ch.first + rows.len() - 1, c1)), &f, look);
    let look = book.look(Look { text: Some(Color32::WHITE), fill: Some(TODAY), ..Default::default() });
    s.when(&format!("{}:{}", Sheet::at(ch.head, c0), Sheet::at(ch.head, c1)), &f, look);
}

fn bars(book: &mut Book, s: &mut Sheet, map: &Map, rows: &[Row], cols: &Columns, ch: &Chart) {
    let last_row = ch.first + rows.len() - 1;
    let (c0, c1) = (cols.time, cols.time + ch.axis.days.len() - 1);
    let day = format!("{}${}", col_name(c0), ch.head);
    let next = ch.axis.scale.next_formula(&day);
    let area = |a: usize, b: usize| format!("{}:{}", Sheet::at(a, c0), Sheet::at(b, c1));
    let refs = |r: usize| (format!("${}{r}", col_name(cols.from)), format!("${}{r}", col_name(cols.from + 1)), format!("${}{r}", col_name(DONE)));
    let kind = |r: &Row| (if r.summary { Kind::Summary } else if crate::more::is_milestone(&map.nodes[r.id]) { Kind::Milestone } else { Kind::Task }, color_of(map, r.id));
    let mut a = 0;
    while a < rows.len() {
        let (k, color) = kind(&rows[a]);
        let b = (a..rows.len()).take_while(|&i| kind(&rows[i]) == (k, color)).last().unwrap_or(a);
        let (ra, rb) = (ch.first + a, ch.first + b);
        let (from, to, done) = refs(ra);
        if k == Kind::Milestone {
            for (r, row) in (ra..=rb).zip(&rows[a..=b]) {
                let end = row.end.or(row.start).unwrap_or(0);
                for (i, &d) in ch.axis.days.iter().enumerate() {
                    let at = format!("{}${}", col_name(c0 + i), ch.head);
                    let to = refs(r).1;
                    let now = if (d..ch.axis.scale.next(d)).contains(&end) { "◆" } else { "" };
                    s.text_formula(book, r, c0 + i, (&format!("IF(AND({to}>={at},{to}<{}),\"◆\",\"\")", ch.axis.scale.next_formula(&at)), now), &Style { color: Some(color), align: "center", size: 12, ..Default::default() });
                }
            }
        } else {
            let strong = if k == Kind::Summary { mix(color, Color32::BLACK, 0.35) } else { color };
            // Mitte des Abschnitts liegt im erledigten Teil
            let full = book.look(Look { fill: Some(strong), ..Default::default() });
            s.when(&area(ra, rb), &format!("AND(ISNUMBER({from}),{from}<{next},{to}>={day},(MAX({day},{from})+MIN({next},{to}+1))/2<={from}+({to}-{from}+1)*N({done}))"), full);
            let open = book.look(Look { fill: Some(mix(Color32::WHITE, strong, 0.45)), ..Default::default() });
            s.when(&area(ra, rb), &format!("AND(ISNUMBER({from}),{from}<{next},{to}>={day})"), open);
        }
        if k != Kind::Summary {
            let late = book.look(Look { text: Some(LATE), ..Default::default() });
            s.when(&format!("{}:{}", Sheet::at(ra, NAME), Sheet::at(rb, NAME)), &format!("AND(ISNUMBER({to}),{to}<TODAY(),N({done})<1)"), late);
        }
        a = b + 1;
    }
    if ch.axis.scale == Scale::Days {
        let look = book.look(Look { fill: Some(Color32::from_rgb(0xF0, 0xF0, 0xF0)), ..Default::default() });
        s.when(&area(ch.first, last_row), &format!("WEEKDAY({day},2)>5"), look);
        // Monatswechsel, nur im Kopf: quer durch die Balken würde er stören
        let look = book.look(Look { left: Some(Color32::from_rgb(0xA0, 0xA0, 0xA0)), ..Default::default() });
        s.when(&area(ch.head, ch.head), &format!("DAY({day})=1"), look);
    }
}
