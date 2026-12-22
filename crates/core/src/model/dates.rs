//! Datum ohne Jahr: „30.12“, „30.12.“, „30/12“ oder „3012“ bekommt das Jahr, das am besten passt.
//! Gerechnet wird in Tagnummern ([`crate::more::day_number`]).

use super::{normalize_date, Node, TASK_END, TASK_START};
use crate::more::day_number;

/// So weit darf ein Datum ohne Jahr zurückliegen, bevor das nächste Jahr gemeint ist.
const BACK_DAYS: i64 = 90;

/// Welches Jahr ein Datum ohne Jahr bekommt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum YearHint {
    /// das erste Mal an oder nach diesem Tag
    From(i64),
    /// das letzte Mal an oder vor diesem Tag
    Until(i64),
}

impl YearHint {
    /// Um heute herum: bis zu drei Monate zurück, sonst das nächste Mal.
    pub fn around(today: i64) -> Self {
        YearHint::From(today - BACK_DAYS)
    }
}

/// Heute als Tagnummer.
pub fn today_day() -> i64 {
    normalize_date(&crate::engine::today_string()).as_deref().and_then(day_number).unwrap_or(0)
}

/// Tag und Monat einer Eingabe ohne Jahr.
fn day_month(s: &str) -> Option<(u32, u32)> {
    let s = s.trim();
    let (d, m) = if s.len() == 4 && s.bytes().all(|c| c.is_ascii_digit()) {
        (&s[..2], &s[2..])
    } else {
        // ein Trennzeichen am Ende gehört dazu: „30.12.“
        let s = s.strip_suffix(['-', '.', '/']).unwrap_or(s);
        s.split_once(['-', '.', '/'])?
    };
    let n = |t: &str| {
        let t = t.trim();
        (matches!(t.len(), 1 | 2) && t.bytes().all(|c| c.is_ascii_digit())).then(|| t.parse::<u32>().ok()).flatten()
    };
    Some((n(d)?, n(m)?))
}

/// Datum lesen wie [`normalize_date`]; fehlt das Jahr, ergänzt es `hint`.
pub fn complete_date(s: &str, hint: YearHint) -> Option<String> {
    if let Some(d) = normalize_date(s) {
        return Some(d);
    }
    let (d, m) = day_month(s)?;
    let (YearHint::From(day) | YearHint::Until(day)) = hint;
    let year: i32 = crate::plan::day_iso(day).split('-').next()?.parse().ok()?;
    // der 29. Februar kommt höchstens acht Jahre lang nicht vor
    (0..=8).find_map(|i| {
        let y = if matches!(hint, YearHint::From(_)) { year + i } else { year - i };
        let iso = normalize_date(&format!("{y:04}-{m:02}-{d:02}"))?;
        let n = day_number(&iso)?;
        let fits = match hint {
            YearHint::From(a) => n >= a,
            YearHint::Until(b) => n <= b,
        };
        fits.then_some(iso)
    })
}

/// Start (`end` = false) oder Ende einer Aufgabe lesen. Ohne Jahr gilt: das Ende ist das erste Mal ab
/// dem Start, ein neuer Start das letzte Mal vor dem Ende, sonst zählt die Nähe zu heute – oder zum
/// bisherigen Datum, wenn die Aufgabe weiter in der Zukunft liegt.
pub fn complete_task_date(n: &Node, end: bool, s: &str, today: i64) -> Option<String> {
    let day = |k| n.attr(k).and_then(normalize_date).as_deref().and_then(day_number);
    let (own, other) = if end { (TASK_END, TASK_START) } else { (TASK_START, TASK_END) };
    let hint = match (day(own), day(other)) {
        (_, Some(start)) if end => YearHint::From(start),
        (None, Some(end)) => YearHint::Until(end),
        (Some(old), _) if old > today - BACK_DAYS + 365 => YearHint::around(old),
        _ => YearHint::around(today),
    };
    complete_date(s, hint)
}

/// Beginn und Ende eines Zeitraums; leere Angaben bleiben leer. `Err` nennt die unlesbare Eingabe.
pub fn complete_range<'a>(from: &'a str, to: &'a str, today: i64) -> Result<(Option<String>, Option<String>), &'a str> {
    let read = |s: &'a str, hint| match s.trim() {
        "" => Ok(None),
        t => complete_date(t, hint).map(Some).ok_or(t),
    };
    let a = read(from, YearHint::around(today))?;
    let hint = a.as_deref().and_then(day_number).map_or(YearHint::around(today), YearHint::From);
    let b = read(to, hint)?;
    Ok((a, b))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(s: &str) -> i64 {
        day_number(s).unwrap()
    }

    #[test]
    fn spellings_without_year() {
        let hint = YearHint::around(day("2026-12-22"));
        for t in ["30.12", "30.12.", "3012", "30/12", "30-12", " 30. 12. ", "30.12.26", "301226", "2026-12-30"] {
            assert_eq!(complete_date(t, hint).as_deref(), Some("2026-12-30"), "{t}");
        }
        assert_eq!(complete_date("1.3", hint).as_deref(), Some("2027-03-01"));
        for t in ["", "30", "30.", "2026", "31.02", "3112x", "30.13", "2026-12", "30..12", "+1.12", "ä12", "1.2.3.4"] {
            assert_eq!(complete_date(t, hint), None, "{t}");
        }
    }

    #[test]
    fn year_near_today() {
        let at = |today: &str, t: &str| complete_date(t, YearHint::around(day(today))).unwrap();
        assert_eq!(at("2026-12-22", "2.1"), "2027-01-02", "über den Jahreswechsel");
        assert_eq!(at("2026-12-22", "1.12"), "2026-12-01", "kurz zurück bleibt im Jahr");
        assert_eq!(at("2026-12-22", "1.7"), "2027-07-01", "länger zurück ist das nächste Jahr");
        assert_eq!(at("2027-01-05", "20.12"), "2026-12-20", "Anfang Januar kurz zurück");
        assert_eq!(at("2026-12-22", "29.2"), "2028-02-29", "nächstes Schaltjahr");
    }

    #[test]
    fn year_from_the_other_task_date() {
        let today = day("2026-12-22");
        let get = |start: Option<&str>, end: Option<&str>, is_end: bool, t: &str| {
            let mut map = crate::model::Map::new("M");
            let n = &mut map.nodes[0];
            n.set_attr(TASK_START, start);
            n.set_attr(TASK_END, end);
            complete_task_date(n, is_end, t, today).unwrap()
        };
        assert_eq!(get(Some("2026-12-30"), None, true, "15.1"), "2027-01-15", "Ende nach dem Start");
        assert_eq!(get(Some("2026-12-30"), None, true, "30.12"), "2026-12-30", "gleicher Tag");
        assert_eq!(get(Some("2028-03-01"), Some("2028-04-01"), true, "1.5"), "2028-05-01");
        assert_eq!(get(None, Some("2028-02-01"), false, "15.12"), "2027-12-15", "Start vor dem Ende");
        assert_eq!(get(Some("2028-03-01"), Some("2028-04-01"), false, "15.3"), "2028-03-15", "Jahr der Aufgabe");
        assert_eq!(get(Some("2026-01-10"), None, false, "20.12"), "2026-12-20", "alte Aufgabe neu planen");
        assert_eq!(get(Some("2027-06-01"), None, false, "10.1"), "2027-01-10");
    }

    #[test]
    fn ranges() {
        let today = day("2026-12-22");
        let r = |a, b| complete_range(a, b, today);
        assert_eq!(r("1.12", "31.1"), Ok((Some("2026-12-01".into()), Some("2027-01-31".into()))));
        assert_eq!(r("", " "), Ok((None, None)));
        assert_eq!(r("1.12", "bald"), Err("bald"));
    }
}
