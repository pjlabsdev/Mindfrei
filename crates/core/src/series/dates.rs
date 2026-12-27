//! Reihen aus Daten, Wochentagen mit Datum und Uhrzeiten.

use super::{go_on, step, word_in, Slot, NAMES};
use crate::model::date_day;

/// Datum mit zwei- oder vierstelligem Jahr; „1.2.3“ ist eine Versionsnummer.
fn day_in(t: &str) -> Option<i64> {
    let year = t.trim().rsplit(['.', '-', '/']).next().is_some_and(|y| y.len() >= 2);
    year.then(|| date_day(t)).flatten()
}

/// Ein Datum je Text: täglich, im gleichen Abstand oder monatlich am selben Tag.
pub(super) fn dates(texts: &[&str], count: usize) -> Option<Vec<String>> {
    // nur ausgeschriebene Daten: „2026“ oder „0112“ ist eine Zahl
    let iso = texts[0].contains('-');
    if texts.iter().any(|t| !t.contains(['.', '-', '/']) || t.contains('-') != iso) {
        return None;
    }
    let days: Vec<i64> = texts.iter().map(|t| day_in(t)).collect::<Option<_>>()?;
    let parts = |day: i64| -> Option<(i64, i64, i64)> {
        let t = crate::plan::day_iso(day);
        let mut p = t.split('-').map(|x| x.parse().ok());
        Some((p.next()??, p.next()??, p.next()??))
    };
    let ymd: Vec<(i64, i64, i64)> = days.iter().map(|&d| parts(d)).collect::<Option<_>>()?;
    let months: Vec<i64> = ymd.iter().map(|p| p.0 * 12 + p.1 - 1).collect();
    let show = |(y, m, d): (i64, i64, i64)| {
        let short = texts[0].rsplit(['.', '/', '-']).next().is_some_and(|x| x.len() == 2) && !iso;
        let year = if short { format!("{:02}", y.rem_euclid(100)) } else { format!("{y:04}") };
        let sep = if texts[0].contains('/') { "/" } else { "." };
        let zero = !texts.iter().any(|t| t.split(['.', '/']).take(2).any(|p| p.trim().len() == 1));
        match (iso, zero) {
            (true, _) => format!("{y:04}-{m:02}-{d:02}"),
            (_, true) => format!("{d:02}{sep}{m:02}{sep}{year}"),
            _ => format!("{d}{sep}{m}{sep}{year}"),
        }
    };
    // immer derselbe Tag im Monat: monatlich weiter, am Monatsende der letzte
    if texts.len() > 1 && ymd.iter().all(|p| p.2 == ymd[0].2) && step(&months).is_some() {
        let last = |y: i64, m: i64| (28..=31).rev().find(|d| date_day(&format!("{y:04}-{m:02}-{d:02}")).is_some()).unwrap_or(28);
        return Some(go_on(&months, count)?.into_iter().map(|n| (n.div_euclid(12), n.rem_euclid(12) + 1)).map(|(y, m)| show((y, m, ymd[0].2.min(last(y, m))))).collect());
    }
    go_on(&days, count)?.into_iter().map(|d| parts(d).map(show)).collect()
}

/// Datum mitten im Text, auch mit Wochentag: „Mo 5.1.2026“, „Treffen 30.12.2026, 10 Uhr“.
pub(super) fn dates_within(texts: &[&str], count: usize) -> Option<Vec<String>> {
    let inside = |c: char| c.is_ascii_digit() || matches!(c, '.' | '-' | '/');
    // Stelle des einzigen Datums
    let place = |t: &str| -> Option<(usize, usize)> {
        let mut found = None;
        let mut at = 0;
        for run in t.split(|c| !inside(c)) {
            let from = at + run.len() - run.trim_start_matches(['.', '-', '/']).len();
            let word = run.trim_matches(['.', '-', '/']);
            at += run.len() + t[at + run.len()..].chars().next().map_or(0, char::len_utf8);
            if word.contains(['.', '-', '/']) && day_in(word).is_some() && found.replace((from, from + word.len())).is_some() {
                return None;
            }
        }
        found
    };
    let at: Vec<(usize, usize)> = texts.iter().map(|t| place(t)).collect::<Option<_>>()?;
    let only: Vec<&str> = texts.iter().zip(&at).map(|(t, &(a, b))| &t[a..b]).collect();
    // Wochentag davor oder danach, in derselben Sprache wie im ersten Text
    let around = |i: usize| (&texts[i][..at[i].0], &texts[i][at[i].1..]);
    let week = |i: usize, list: &[&str]| -> Option<(bool, Slot, i64)> {
        let (a, b) = around(i);
        word_in(a, list).map(|w| (true, w.0, w.1)).or_else(|| word_in(b, list).map(|w| (false, w.0, w.1)))
    };
    let list = NAMES.iter().filter(|l| l.len() == 7).find(|l| (0..texts.len()).all(|i| week(i, l).is_some()));
    // der Rest des Texts muss überall gleich sein
    let rest = |i: usize| match list.and_then(|l| week(i, l)) {
        Some((true, s, _)) => (s.fill("\0"), around(i).1.to_string()),
        Some((false, s, _)) => (around(i).0.to_string(), s.fill("\0")),
        None => (around(i).0.to_string(), around(i).1.to_string()),
    };
    let last = texts.len() - 1;
    if (0..last).any(|i| rest(i) != rest(last)) {
        return None;
    }
    let (day, name) = (date_day(only[last])?, list.and_then(|l| Some((l, week(last, l)?))));
    let (before, after) = rest(last);
    let next = dates(&only, count)?;
    next.into_iter().map(|d| {
        let t = format!("{before}{d}{after}");
        Some(match &name {
            Some((l, (_, _, i))) => t.replace('\0', l[(i + date_day(&d)? - day).rem_euclid(7) as usize]),
            None => t,
        })
    }).collect()
}

/// Uhrzeiten: „08:00, 08:30“ zählt in halben Stunden weiter und nach Mitternacht von vorn; eine
/// Spanne „08:00–10:00“ rückt um ihre Länge vor.
pub(super) fn times(texts: &[&str], count: usize) -> Option<Vec<String>> {
    const DAY: i64 = 24 * 60;
    // Text zwischen den Uhrzeiten und die Uhrzeiten in Minuten
    let read = |t: &str| -> Option<(Vec<String>, Vec<i64>, bool)> {
        let (mut gaps, mut v, mut zero) = (vec![String::new()], Vec::new(), true);
        for run in t.split_inclusive(|c: char| !(c.is_ascii_digit() || c == ':')) {
            let word = run.trim_end_matches(|c: char| !(c.is_ascii_digit() || c == ':'));
            let time = word.split_once(':').filter(|(h, m)| (1..=2).contains(&h.len()) && m.len() == 2 && !m.contains(':'));
            // „1:50“ ist ein Maßstab, „8:00“ und „8:15 Uhr“ sind Uhrzeiten
            let time = time.filter(|(h, m)| h.len() == 2 || *m == "00" || t.contains("Uhr"));
            let min = time.and_then(|(h, m)| Some((h.parse::<i64>().ok()?, m.parse::<i64>().ok()?))).filter(|&(h, m)| h < 24 && m < 60);
            match min {
                Some((h, m)) => {
                    zero &= word.len() == 5;
                    v.push(h * 60 + m);
                    gaps.push(run[word.len()..].to_string());
                }
                None => gaps.last_mut()?.push_str(run),
            }
        }
        (!v.is_empty()).then_some((gaps, v, zero))
    };
    let all: Vec<(Vec<String>, Vec<i64>, bool)> = texts.iter().map(|t| read(t)).collect::<Option<_>>()?;
    let (gaps, last, _) = all.last()?;
    if all.iter().any(|a| a.0 != *gaps) {
        return None;
    }
    let step = match &all[..] {
        [_] => if let [a, b] = last[..] { (b - a).rem_euclid(DAY) } else { 60 },
        [a, b, ..] => (b.1[0] - a.1[0]).rem_euclid(DAY),
        [] => return None,
    };
    if step == 0 || all.windows(2).any(|w| w[0].1.iter().zip(&w[1].1).any(|(a, b)| (b - a).rem_euclid(DAY) != step)) {
        return None;
    }
    let zero = all.iter().all(|a| a.2);
    let show = |m: i64| if zero { format!("{:02}:{:02}", m / 60, m % 60) } else { format!("{}:{:02}", m / 60, m % 60) };
    Some((1..=count as i64).map(|k| {
        let mut t = gaps[0].clone();
        for (m, g) in last.iter().zip(&gaps[1..]) {
            t.push_str(&show((m + step * k).rem_euclid(DAY)));
            t.push_str(g);
        }
        t
    }).collect())
}
