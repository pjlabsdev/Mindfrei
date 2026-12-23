//! Gantt-Diagramm als Blatt: links die Aufgaben mit echten Daten, rechts die Zeitachse. Balken,
//! Fortschritt, Wochenenden und Heute-Linie sind bedingte Formate, Sammelzeilen und Arbeitstage
//! Formeln. Ändert man in Excel einen Termin, ziehen alle nach.

use super::book::Look;
use super::*;
use crate::more::{day_number, workdays};
use crate::plan::{day_iso, Row};
use std::collections::HashMap;

/// Einteilung der Zeitachse.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Scale {
    Days,
    Weeks,
    Months,
}

impl Scale {
    /// Erster Tag des Abschnitts, in dem `day` liegt.
    fn floor(self, day: i64) -> i64 {
        match self {
            Scale::Days => day,
            Scale::Weeks => day - (day + 3).rem_euclid(7),
            Scale::Months => day - civil(day).2 + 1,
        }
    }
    fn next(self, day: i64) -> i64 {
        match self {
            Scale::Days => day + 1,
            Scale::Weeks => day + 7,
            Scale::Months => self.floor(day + 31),
        }
    }
    /// Beginn des nächsten Abschnitts als Formel.
    fn next_formula(self, cell: &str) -> String {
        match self {
            Scale::Days => format!("{cell}+1"),
            Scale::Weeks => format!("{cell}+7"),
            Scale::Months => format!("EDATE({cell},1)"),
        }
    }
}

const MONTHS: [&str; 12] = ["Januar", "Februar", "März", "April", "Mai", "Juni", "Juli", "August", "September", "Oktober", "November", "Dezember"];
const TODAY: Color32 = Color32::from_rgb(0xE5, 0x48, 0x4D);
const LATE: Color32 = Color32::from_rgb(0xC4, 0x2B, 0x1C);

/// Jahr, Monat, Tag einer Tagnummer.
fn civil(day: i64) -> (i64, usize, i64) {
    let iso = day_iso(day);
    let mut p = iso.split('-').filter_map(|t| t.parse::<i64>().ok());
    (p.next().unwrap_or(1970), p.next().unwrap_or(1) as usize, p.next().unwrap_or(1))
}

/// Kalenderwoche nach ISO 8601: die Woche gehört zum Jahr ihres Donnerstags.
fn iso_week(day: i64) -> i64 {
    let thursday = Scale::Weeks.floor(day) + 3;
    let first = day_number(&format!("{:04}-01-01", civil(thursday).0)).unwrap_or(thursday);
    (thursday - first) / 7 + 1
}

/// Zeitachse: erster Tag jedes Abschnitts.
fn axis(rows: &[Row], sel: &Selection) -> (Scale, Vec<i64>) {
    let day = |t: &Option<String>| t.as_deref().and_then(day_number);
    let first = rows.iter().filter_map(|r| r.start.into_iter().chain(r.end).min()).min().unwrap_or(0);
    let last = rows.iter().filter_map(|r| r.start.into_iter().chain(r.end).max()).max().unwrap_or(first);
    let (from, to) = (day(&sel.from), day(&sel.to));
    // ein gewählter Zeitraum gilt genau, außer er beginnt oder endet Jahre neben den Aufgaben
    let start = from.filter(|&f| f > first - 3000);
    let end = to.filter(|&t| t < last + 3000);
    let length = end.unwrap_or(last) - start.unwrap_or(first);
    let scale = if length <= 200 { Scale::Days } else if length <= 1100 { Scale::Weeks } else { Scale::Months };
    // sonst ganze Wochen und dahinter Platz für Verschiebungen
    let start = start.unwrap_or_else(|| Scale::Weeks.floor(first));
    let spare = match scale {
        Scale::Days => 7,
        Scale::Weeks => 56,
        Scale::Months => 180,
    };
    let end = end.unwrap_or_else(|| Scale::Weeks.floor(last + spare) + 6);
    let mut v = vec![scale.floor(start)];
    while let Some(next) = v.last().map(|&d| scale.next(d)).filter(|&n| n <= end) {
        v.push(next);
    }
    (scale, v)
}

/// Spalten der Tabelle links; `usize::MAX` = nicht dabei.
struct Columns {
    after: Option<usize>,
    plan: Option<usize>,
    /// ausgeblendet: erster Tag, letzter Tag, Gewicht in Arbeitstagen
    from: usize,
    time: usize,
}

const NO: usize = 0;
const NAME: usize = 1;
const START: usize = 2;
const END: usize = 3;
const DAYS: usize = 4;
const OWNER: usize = 5;
const DONE: usize = 6;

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

pub(super) fn sheet(book: &mut Book, map: &Map, rows: &[Row], sel: &Selection) -> R<Sheet> {
    let Timeline { today, year, weeks } = sel.timeline;
    let (scale, axis) = axis(rows, sel);
    let links = crate::plan::links(map);
    let has_plan = rows.iter().any(|r| !r.summary && crate::plan::baseline(&map.nodes[r.id]).is_some());
    let mut next = DONE + 1;
    let mut take = |on: bool, n: usize| {
        let at = next;
        next += if on { n } else { 0 };
        on.then_some(at)
    };
    let after = take(!links.is_empty(), 1);
    let plan = take(has_plan, 3);
    let from = next;
    let cols = Columns { after, plan, from, time: from + 3 };

    let mut s = Sheet { grid: true, tab: Some(Color32::from_rgb(0x00, 0x83, 0x8A)), ..Default::default() };
    let head = header(book, &mut s, &cols, scale, &axis, (year, weeks));
    let first = head + 1;
    s.freeze = (NAME + 1, head);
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
    for r in rows {
        let at = row_of[&r.id];
        s.outline(at, level.get(&r.id).copied().unwrap_or(0));
        row(book, &mut s, map, r, &cols, (at, weight[&at], if r.summary { under.get(&r.id).unwrap_or(&none) } else { &none }));
        if let Some(c) = cols.after {
            let names: Vec<String> = links
                .iter()
                .filter(|l| l.to == r.id)
                .map(|l| {
                    let name = map.number(l.from).unwrap_or_else(|| one_line(&map.nodes[l.from].text));
                    if l.lag > 0 { format!("{name} +{} AT", l.lag) } else { name }
                })
                .collect();
            s.text(book, at, c, &names.join("; "), &Style::default());
        }
    }
    bars(book, &mut s, map, rows, &cols, &Chart { scale, axis: &axis, head, first, today });
    Ok(s)
}

/// Kopfzeilen: Jahr, Monat, Kalenderwoche und Tag, links die Namen der Spalten. Gibt die letzte zurück.
fn header(book: &mut Book, s: &mut Sheet, cols: &Columns, scale: Scale, axis: &[i64], (year, weeks): (bool, bool)) -> usize {
    let year = year || scale == Scale::Months;
    let weeks = weeks && scale != Scale::Months;
    let month = scale != Scale::Months;
    let head = 2 + usize::from(year) + usize::from(month) + usize::from(weeks);
    let band = Style { align: "left", ..list::HEAD };
    // zusammengehörige Abschnitte verbinden und einmal beschriften
    let mut group = |r: usize, key: &dyn Fn(i64) -> i64, label: &dyn Fn(i64, usize) -> String, style: &Style| {
        let mut a = 0;
        while a < axis.len() {
            let b = (a..axis.len()).take_while(|&i| key(axis[i]) == key(axis[a])).last().unwrap_or(a);
            s.text(book, r, cols.time + a, &label(axis[a], b - a + 1), style);
            for i in a + 1..=b {
                s.blank(book, r, cols.time + i, style);
            }
            s.merge(r, cols.time + a, cols.time + b);
            a = b + 1;
        }
    };
    let mut r = 2;
    if year {
        group(r, &|d| civil(d).0, &|d, _| civil(d).0.to_string(), &band);
        r += 1;
    }
    if month {
        let label = |d: i64, n: usize| {
            let (y, m, _) = civil(d);
            let name = MONTHS[(m - 1).min(11)];
            // schmale Monate am Rand abkürzen, sonst schneidet Excel mitten im Wort ab
            let name: String = if n * if scale == Scale::Days { 3 } else { 6 } < name.len() + if year { 1 } else { 6 } { name.chars().take(3).collect() } else { name.into() };
            if year { name } else { format!("{name} {y}") }
        };
        group(r, &|d| civil(d).0 * 12 + civil(d).1 as i64, &label, &band);
        r += 1;
    }
    let small = Style { bold: false, size: 9, align: "center", ..list::HEAD };
    if weeks {
        group(r, &|d| Scale::Weeks.floor(d), &|d, n| if n >= 3 || scale == Scale::Weeks { format!("KW {}", iso_week(d)) } else { iso_week(d).to_string() }, &small);
    }
    let format = match scale {
        Scale::Days => "d",
        Scale::Weeks => "dd\\.mm\\.",
        Scale::Months => "mmm",
    };
    for (i, &d) in axis.iter().enumerate() {
        s.number(book, head, cols.time + i, serial(d) as f64, &Style { num: format, ..small });
    }
    s.width(NO, NO, 7.0);
    s.width(NAME, NAME, 42.0);
    s.width(START, END, 11.5);
    s.width(DAYS, DAYS, 12.0);
    s.width(OWNER, OWNER, 18.0);
    s.width(DONE, DONE, 11.0);
    let mut names = vec![(NO, "Nr."), (NAME, "Aufgabe"), (START, TASK_START), (END, TASK_END), (DAYS, "Arbeitstage"), (OWNER, TASK_OWNER), (DONE, TASK_PROGRESS)];
    if let Some(c) = cols.after {
        s.width(c, c, 14.0);
        names.push((c, "Vorgänger"));
    }
    if let Some(c) = cols.plan {
        s.width(c, c + 2, 12.0);
        names.extend([(c, "Plan Start"), (c + 1, "Plan Ende"), (c + 2, "Verzug (AT)")]);
    }
    s.hide(cols.from, cols.from + 2);
    names.extend([(cols.from, "Balken von"), (cols.from + 1, "Balken bis"), (cols.from + 2, "Gewicht")]);
    let w = match scale {
        Scale::Days => 3.2,
        Scale::Weeks => 6.6,
        Scale::Months => 5.6,
    };
    s.width(cols.time, cols.time + axis.len() - 1, w);
    for (c, name) in names {
        s.text(book, head, c, name, &list::HEAD);
    }
    head
}

/// Eine Zeile der Tabelle. `under`: Zeilen direkt unter einer Sammelzeile.
fn row(book: &mut Book, s: &mut Sheet, map: &Map, r: &Row, cols: &Columns, (at, weight, under): (usize, f64, &[usize])) {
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
    s.text(book, at, NAME, &one_line(&n.text), &Style { bold: r.summary || depth <= 1, indent: depth.saturating_sub(1).min(12) as u8, ..Default::default() });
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
        put_date(s, book, at, START, n.attr(TASK_START), &date);
        put_date(s, book, at, END, n.attr(TASK_END), &date);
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

struct Chart<'a> {
    scale: Scale,
    axis: &'a [i64],
    head: usize,
    first: usize,
    today: bool,
}

/// Art eines Balkens; Zeilen gleicher Art und Farbe teilen sich ihre bedingten Formate.
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Task,
    Summary,
    Milestone,
}

fn bars(book: &mut Book, s: &mut Sheet, map: &Map, rows: &[Row], cols: &Columns, ch: &Chart) {
    let last_row = ch.first + rows.len() - 1;
    let (c0, c1) = (cols.time, cols.time + ch.axis.len() - 1);
    let day = format!("{}${}", col_name(c0), ch.head);
    let next = ch.scale.next_formula(&day);
    let area = |a: usize, b: usize| format!("{}:{}", Sheet::at(a, c0), Sheet::at(b, c1));
    let refs = |r: usize| (format!("${}{r}", col_name(cols.from)), format!("${}{r}", col_name(cols.from + 1)), format!("${}{r}", col_name(DONE)));
    if ch.today {
        let look = book.look(Look { left: Some(TODAY), ..Default::default() });
        s.when(&format!("{}:{}", Sheet::at(ch.first, c0), Sheet::at(last_row, c1)), &format!("AND(TODAY()>={day},TODAY()<{next})"), look);
        let look = book.look(Look { text: Some(Color32::WHITE), fill: Some(TODAY), ..Default::default() });
        s.when(&format!("{}:{}", Sheet::at(ch.head, c0), Sheet::at(ch.head, c1)), &format!("AND(TODAY()>={day},TODAY()<{next})"), look);
    }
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
                for (i, &d) in ch.axis.iter().enumerate() {
                    let at = format!("{}${}", col_name(c0 + i), ch.head);
                    let to = refs(r).1;
                    let now = if (d..ch.scale.next(d)).contains(&end) { "◆" } else { "" };
                    s.text_formula(book, r, c0 + i, (&format!("IF(AND({to}>={at},{to}<{}),\"◆\",\"\")", ch.scale.next_formula(&at)), now), &Style { color: Some(color), align: "center", size: 12, ..Default::default() });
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
    if ch.scale == Scale::Days {
        let look = book.look(Look { fill: Some(Color32::from_rgb(0xF0, 0xF0, 0xF0)), ..Default::default() });
        s.when(&area(ch.first, last_row), &format!("WEEKDAY({day},2)>5"), look);
    }
}
