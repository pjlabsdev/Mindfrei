//! Zeitachse des Gantt-Blatts: Jahr, Monat, Kalenderwoche und Tag. Alle Köpfe sind Formeln, die am
//! Feld „Zeitachse ab“ hängen; das folgt dem frühesten Termin und lässt sich überschreiben.

use super::gantt::*;
use super::*;
use crate::more::day_number;
use crate::plan::{day_iso, Row};

/// Einteilung der Zeitachse.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Scale {
    Days,
    Weeks,
    Months,
}

impl Scale {
    /// Erster Tag des Abschnitts, in dem `day` liegt.
    pub fn floor(self, day: i64) -> i64 {
        match self {
            Scale::Days => day,
            Scale::Weeks => day - (day + 3).rem_euclid(7),
            Scale::Months => day - civil(day).2 + 1,
        }
    }
    pub fn next(self, day: i64) -> i64 {
        match self {
            Scale::Days => day + 1,
            Scale::Weeks => day + 7,
            Scale::Months => self.floor(day + 31),
        }
    }
    /// Beginn des nächsten Abschnitts als Formel.
    pub fn next_formula(self, cell: &str) -> String {
        match self {
            Scale::Days => format!("{cell}+1"),
            Scale::Weeks => format!("{cell}+7"),
            Scale::Months => format!("EDATE({cell},1)"),
        }
    }
}

const MONTHS: [&str; 12] = ["Januar", "Februar", "März", "April", "Mai", "Juni", "Juli", "August", "September", "Oktober", "November", "Dezember"];
/// So nah darf der heutige Tag vor oder nach den Aufgaben liegen, damit die Achse ihn mitnimmt.
const NEAR: i64 = 31;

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

/// Die Zeitachse beim Speichern; in Excel rechnet sie weiter.
pub(super) struct Axis {
    pub scale: Scale,
    /// erster Tag jedes Abschnitts
    pub days: Vec<i64>,
    /// Tag im Feld „Zeitachse ab“
    from: i64,
    /// frühester Termin, wenn die Achse ihm folgt; sonst ist der Anfang fest gewählt
    first: Option<i64>,
    /// heutiger Tag, wenn er gezeigt wird
    pub today: Option<i64>,
}

impl Axis {
    pub fn new(rows: &[Row], sel: &Selection, today: i64) -> Self {
        let day = |t: &Option<String>| t.as_deref().and_then(day_number);
        let today = sel.timeline.today.then_some(today);
        let first = rows.iter().filter_map(|r| r.start.or(r.end)).min().unwrap_or(0);
        let last = rows.iter().filter_map(|r| r.start.into_iter().chain(r.end).max()).max().unwrap_or(first);
        // ein gewählter Zeitraum gilt genau, außer er beginnt oder endet Jahre neben den Aufgaben
        let start = day(&sel.from).filter(|&f| f > first - 3000);
        let end = day(&sel.to).filter(|&t| t < last + 3000);
        let from = start.unwrap_or_else(|| today.filter(|&t| t < first && first - t <= NEAR).unwrap_or(first));
        let length = end.unwrap_or(last) - from;
        let scale = if length <= 200 { Scale::Days } else if length <= 1100 { Scale::Weeks } else { Scale::Months };
        // sonst ganze Wochen und dahinter Platz für Verschiebungen
        let spare = match scale {
            Scale::Days => 28,
            Scale::Weeks => 84,
            Scale::Months => 365,
        };
        let end = end.unwrap_or_else(|| Scale::Weeks.floor((last + spare).max(today.filter(|&t| t - last <= NEAR).unwrap_or(last))) + 6);
        let auto = start.is_none();
        let mut days = vec![if auto && scale == Scale::Days { Scale::Weeks.floor(from) } else { scale.floor(from) }];
        while let Some(next) = days.last().map(|&d| scale.next(d)).filter(|&n| n <= end) {
            days.push(next);
        }
        // vor März 1900 zählt Excel die Wochentage anders: dort bleibt der Anfang fest
        Self { scale, days, from, first: Some(first).filter(|&f| auto && serial(f) > 100), today }
    }

    /// Abschnitt, mit dem die Ansicht beim Öffnen beginnt: kurz vor heute, sonst der erste.
    pub fn in_view(&self) -> usize {
        let before = match self.scale {
            Scale::Days => 14,
            Scale::Weeks => 4,
            Scale::Months => 3,
        };
        let Some(today) = self.today.filter(|&t| self.days.last().is_some_and(|&d| t < self.scale.next(d))) else { return 0 };
        let at = self.days.iter().rposition(|&d| d <= today).unwrap_or(0).saturating_sub(before);
        // volle Wochen, sonst fehlt ihre Beschriftung
        if self.scale == Scale::Days { (0..=at).rev().find(|&i| i == 0 || Scale::Weeks.floor(self.days[i]) == self.days[i]).unwrap_or(0) } else { at }
    }

    /// Formel für den ersten Abschnitt aus dem Feld „Zeitachse ab“.
    fn first_formula(&self, cell: &str) -> String {
        match self.scale {
            Scale::Days if self.first.is_none() => cell.to_string(),
            Scale::Months => format!("DATE(YEAR({cell}),MONTH({cell}),1)"),
            _ => format!("{cell}-WEEKDAY({cell},2)+1"),
        }
    }
}

/// Formel und der Text, den sie jetzt ergibt.
type Label = (String, String);

/// Kopfzeilen: Jahr, Monat, Kalenderwoche und Tag, links die Namen der Spalten. `rows` ist die Zahl
/// der Zeilen darunter. Gibt die letzte Kopfzeile zurück.
pub(super) fn header(book: &mut Book, s: &mut Sheet, cols: &Columns, axis: &Axis, (year, weeks): (bool, bool), rows: usize) -> usize {
    let scale = axis.scale;
    let year = year || scale == Scale::Months;
    let weeks = weeks && scale != Scale::Months;
    let month = scale != Scale::Months;
    let lines = usize::from(year) + usize::from(month) + usize::from(weeks);
    // links stehen in den Zeilen 2 und 3 „Heute“ und „Zeitachse ab“
    let head = (2 + lines).max(4);
    let days = &axis.days;
    let cell = |i: usize| Sheet::at(head, cols.time + i);
    // Tage stehen je Woche beisammen, sonst jeder Abschnitt für sich. Verbunden wird nur, was auch
    // nach dem Verschieben der Achse zusammengehört.
    let mut groups: Vec<(usize, usize)> = Vec::new();
    for (i, &d) in days.iter().enumerate() {
        match groups.last_mut() {
            Some((a, b)) if scale == Scale::Days && Scale::Weeks.floor(days[*a]) == Scale::Weeks.floor(d) => *b = i,
            _ => groups.push((i, i)),
        }
    }
    let mut line = |r: usize, style: &Style, label: &dyn Fn(usize, usize) -> Label| {
        for &(a, b) in &groups {
            let (f, now) = label(a, b);
            s.text_formula(book, r, cols.time + a, (&f, &now), style);
            for i in a + 1..=b {
                s.blank(book, r, cols.time + i, style);
            }
            s.merge(r, cols.time + a, cols.time + b);
        }
    };
    // Jahr und Monat stehen über jeder Woche, damit sie an jeder Stelle zu sehen sind, in schmalen
    // Abschnitten nur dort, wo sie wechseln; es zählt der letzte Tag des Abschnitts
    let tail = if scale == Scale::Weeks { 6 } else { 0 };
    let plus = if tail > 0 { "+6" } else { "" };
    let change = |(a, b): (usize, usize), key: &str, same: bool, (f, now): Label| {
        if a == 0 || scale == Scale::Days {
            return (f, now);
        }
        (format!("IF({key}({}{plus})={key}({}{plus}),\"\",{f})", cell(b), cell(a - 1)), if same { String::new() } else { now })
    };
    let band = Style { align: "left", border: Border::None, ..list::HEAD };
    let mut r = head - lines;
    if year {
        line(r, &band, &|a, b| {
            let y = |i: usize| civil(days[i] + tail).0;
            change((a, b), "YEAR", a > 0 && y(a - 1) == y(b), (format!("YEAR({}{plus})&\"\"", cell(b)), y(b).to_string()))
        });
        r += 1;
    }
    if month {
        let names = MONTHS.map(word);
        let list = names.each_ref().map(|m| format!("\"{m}\"")).join(",");
        // drei Buchstaben, außer zwei Monate sähen dann gleich aus (Juin und Juillet)
        let cut = |m: &str, n: usize| m.chars().take(n).collect::<String>();
        let letters = if (0..12).all(|i| (0..i).all(|k| cut(&names[i], 3) != cut(&names[k], 3))) { 3 } else { 4 };
        let small = Style { size: if scale == Scale::Weeks { 9 } else { 0 }, ..band };
        line(r, &small, &|a, b| {
            let m = |i: usize| civil(days[i] + tail);
            let x = format!("{}{plus}", cell(b));
            let short = b - a < 2;
            let name = &names[(m(b).1 - 1).min(11)];
            let mut f = format!("CHOOSE(MONTH({x}),{list})");
            let mut now = name.to_string();
            if short {
                f = format!("LEFT({f},{letters})");
                now = cut(name, letters);
            }
            if !year {
                f = if short { format!("{f}&\" \"&RIGHT(YEAR({x}),2)") } else { format!("{f}&\" \"&YEAR({x})") };
                now = if short { format!("{now} {:02}", m(b).0 % 100) } else { format!("{now} {}", m(b).0) };
            }
            change((a, b), "MONTH", a > 0 && m(a - 1).1 == m(b).1, (f, now))
        });
        r += 1;
    }
    let small = Style { bold: false, size: 9, align: "center", ..list::HEAD };
    if weeks {
        let week = word("KW {}").replacen("{}", "", 1);
        line(r, &small, &|a, b| {
            let week = if b - a >= 2 || scale == Scale::Weeks { week.as_str() } else { "" };
            (format!("\"{week}\"&WEEKNUM({},21)", cell(a)), format!("{week}{}", iso_week(days[a])))
        });
    }
    let format = match scale {
        Scale::Days => "d",
        Scale::Weeks => "dd\\.mm\\.",
        Scale::Months => "mmm",
    };
    let begin = Sheet::at(3, END);
    for (i, &d) in days.iter().enumerate() {
        let f = if i == 0 { axis.first_formula(&begin) } else { scale.next_formula(&cell(i - 1)) };
        s.formula(book, head, cols.time + i, (&f, Some(serial(d) as f64)), &Style { num: format, ..small });
    }
    fields(book, s, cols, axis, (head + 1, head + rows));
    names(book, s, cols, axis, head);
    head
}

/// Felder „Heute“ und „Zeitachse ab“ in den Zeilen 2 und 3.
fn fields(book: &mut Book, s: &mut Sheet, cols: &Columns, axis: &Axis, (a, b): (usize, usize)) {
    let label = Style { align: "right", color: Some(Color32::from_rgb(0x61, 0x61, 0x61)), ..Default::default() };
    let date = Style { num: DATE, align: "center", bold: true, ..Default::default() };
    if let Some(t) = axis.today {
        s.text(book, 2, START, &word("Heute"), &label);
        s.formula(book, 2, END, ("TODAY()", Some(serial(t) as f64)), &Style { color: Some(TODAY), ..date });
    }
    s.text(book, 3, START, &word("Zeitachse ab"), &label);
    match axis.first {
        Some(first) => {
            let from = col_name(cols.from);
            let least = Sheet::at(2, cols.from);
            s.formula(book, 2, cols.from, (&format!("MIN({from}{a}:{from}{b})"), Some(serial(first) as f64)), &Style::default());
            let f = if axis.today.is_some() { format!("IF(AND(TODAY()<{least},{least}-TODAY()<={NEAR}),TODAY(),{least})") } else { least };
            s.formula(book, 3, END, (&f, Some(serial(axis.from) as f64)), &date);
        }
        None => s.number(book, 3, END, serial(axis.from) as f64, &date),
    }
    s.hint(3, END, "Zeitachse ab", "Folgt dem frühesten Termin. Ein anderes Datum hier verschiebt die ganze Zeitachse.");
}

/// Namen und Breiten der Spalten.
fn names(book: &mut Book, s: &mut Sheet, cols: &Columns, axis: &Axis, head: usize) {
    s.width(NO, NO, 7.0);
    s.width(NAME, NAME, 36.0);
    s.width(START, END, 12.0);
    s.width(DAYS, DAYS, 12.0);
    s.width(OWNER, OWNER, 18.0);
    s.width(DONE, DONE, 11.5);
    let mut names = vec![(NO, "Nr."), (NAME, "Aufgabe"), (START, TASK_START), (END, TASK_END), (DAYS, "Arbeitstage"), (OWNER, TASK_OWNER), (DONE, TASK_PROGRESS)];
    if let Some(c) = cols.after {
        s.width(c, c + 1, 14.0);
        s.width(c + 2, c + 2, 14.0);
        names.extend([(c, "Vorgänger"), (c + 1, "Frühestens ab"), (c + 2, "Dauer (AT)"), (cols.free(), "Frei ab")]);
    }
    if let Some(c) = cols.plan {
        s.width(c, c + 2, 12.0);
        names.extend([(c, "Plan Start"), (c + 1, "Plan Ende"), (c + 2, "Verzug (AT)")]);
    }
    s.hide(cols.from, cols.time - 1);
    names.extend([(cols.from, "Balken von"), (cols.from + 1, "Balken bis"), (cols.from + 2, "Gewicht")]);
    let w = match axis.scale {
        Scale::Days => 3.2,
        Scale::Weeks => 6.6,
        Scale::Months => 5.6,
    };
    s.width(cols.time, cols.time + axis.days.len() - 1, w);
    for (c, name) in names {
        s.text(book, head, c, &word(name), &list::HEAD);
    }
}
