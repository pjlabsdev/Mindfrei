//! Reihen fortsetzen: Aus „Woche 1, Woche 2“ werden die nächsten Punkte, ebenso aus Monaten,
//! Wochentagen, Daten, Quartalen und Buchstaben.

use crate::engine::{cmd, CommandSpec, Result, Session};
use crate::model::NodeId;
use serde_json::{json, Value as Json};

mod dates;
use dates::{dates, dates_within, times};

/// Namen in allen Sprachen der Oberfläche: Monate, dann Wochentage, jeweils lang und kurz.
const NAMES: &[&[&str]] = &[
    &["Januar", "Februar", "März", "April", "Mai", "Juni", "Juli", "August", "September", "Oktober", "November", "Dezember"],
    &["Jänner", "Februar", "März", "April", "Mai", "Juni", "Juli", "August", "September", "Oktober", "November", "Dezember"],
    &["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"],
    &["enero", "febrero", "marzo", "abril", "mayo", "junio", "julio", "agosto", "septiembre", "octubre", "noviembre", "diciembre"],
    &["janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août", "septembre", "octobre", "novembre", "décembre"],
    &["janeiro", "fevereiro", "março", "abril", "maio", "junho", "julho", "agosto", "setembro", "outubro", "novembro", "dezembro"],
    &["Jan", "Feb", "Mär", "Apr", "Mai", "Jun", "Jul", "Aug", "Sep", "Okt", "Nov", "Dez"],
    &["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"],
    &["Montag", "Dienstag", "Mittwoch", "Donnerstag", "Freitag", "Samstag", "Sonntag"],
    &["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"],
    &["lunes", "martes", "miércoles", "jueves", "viernes", "sábado", "domingo"],
    &["lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi", "dimanche"],
    &["segunda-feira", "terça-feira", "quarta-feira", "quinta-feira", "sexta-feira", "sábado", "domingo"],
    &["Mo", "Di", "Mi", "Do", "Fr", "Sa", "So"],
    &["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"],
];

/// Ist das Wort ein Monat in einer Sprache der Oberfläche?
pub(crate) fn is_month(word: &str) -> bool {
    let word = word.to_lowercase();
    NAMES.iter().filter(|l| l.len() == 12).any(|l| l.iter().any(|n| n.to_lowercase() == word))
}

pub const MAX_COUNT: usize = 100;
/// So viele Punkte davor zählen höchstens zur Reihe.
const MAX_BACK: usize = 50;

/// Text, in dem genau eine Stelle weiterzählt.
struct Slot {
    before: String,
    after: String,
}

impl Slot {
    fn fill(&self, t: &str) -> String {
        format!("{}{t}{}", self.before, self.after)
    }
}

/// Die nächsten `count` Texte nach `texts`; `None`, wenn darin keine Reihe zu erkennen ist.
pub fn next(texts: &[&str], count: usize) -> Option<Vec<String>> {
    let texts: Vec<&str> = texts.iter().map(|t| t.trim()).collect();
    if texts.is_empty() || texts.iter().any(|t| t.is_empty()) {
        return None;
    }
    let count = count.min(MAX_COUNT);
    dates(&texts, count).or_else(|| dates_within(&texts, count)).or_else(|| times(&texts, count)).or_else(|| names(&texts, count)).or_else(|| quarters(&texts, count)).or_else(|| numbers(&texts, count)).or_else(|| letters(&texts, count))
}

/// Gleichbleibender Abstand; ein einzelner Wert zählt um eins weiter.
fn step(v: &[i64]) -> Option<i64> {
    let [a, b, ..] = v else { return Some(1) };
    let d = b.checked_sub(*a)?;
    (d != 0 && v.windows(2).all(|w| w[1].checked_sub(w[0]) == Some(d))).then_some(d)
}

fn go_on(v: &[i64], count: usize) -> Option<Vec<i64>> {
    let (d, last) = (step(v)?, *v.last()?);
    (1..=count as i64).map(|i| d.checked_mul(i).and_then(|x| last.checked_add(x))).collect()
}

/// Wort im Text, das in einer Liste von Namen steht: Stelle und Nummer.
fn word_in(t: &str, list: &[&str]) -> Option<(Slot, i64)> {
    let mut at = 0;
    for w in t.split(|c: char| !(c.is_alphabetic() || c == '-')) {
        let from = at;
        at = from + w.len() + t[from + w.len()..].chars().next().map_or(0, char::len_utf8);
        if let Some(i) = list.iter().position(|n| n.to_lowercase() == w.to_lowercase()).filter(|_| !w.is_empty()) {
            return Some((Slot { before: t[..from].into(), after: t[from + w.len()..].into() }, i as i64));
        }
    }
    None
}

fn names(texts: &[&str], count: usize) -> Option<Vec<String>> {
    // die Liste, in der alle Namen stehen; „Mai“ allein passt zu mehreren
    NAMES.iter().find_map(|list| {
        let found: Vec<(Slot, i64)> = texts.iter().map(|t| word_in(t, list)).collect::<Option<_>>()?;
        let (n, last) = (list.len() as i64, found.last()?);
        let year = |s: &Slot| number_in(&s.after).filter(|y| n == 12 && (1000..=9999).contains(&y.1));
        // steht überall ein Jahr dabei, zählen Jahr und Monat zusammen
        let years: Option<Vec<i64>> = found.iter().map(|(s, _)| year(s).map(|y| y.1)).collect();
        // über das Ende der Woche oder des Jahres hinaus weiterzählen
        let mut v: Vec<i64> = Vec::new();
        for (_, i) in &found {
            let mut i = *i;
            while v.last().is_some_and(|p| i <= *p) {
                i += n;
            }
            v.push(i);
        }
        let back = found.len() > 1 && found.windows(2).all(|w| w[1].1 < w[0].1);
        if back {
            v = found.iter().map(|f| f.1).collect();
        }
        if let Some(years) = years {
            v = found.iter().zip(years).map(|(f, y)| y * 12 + f.1).collect();
        }
        // eine kurze Angabe mitten im Satz („Do it“) ist kein Wochentag
        let short = list[0].chars().count() <= 3;
        if short && found.iter().any(|(s, _)| s.before.chars().chain(s.after.chars()).any(char::is_alphabetic)) {
            return None;
        }
        let upper = texts[0][found[0].0.before.len()..].chars().next().is_some_and(char::is_uppercase);
        let year = year(&last.0);
        let turn = v.last()?.div_euclid(n);
        let next = go_on(&v, count)?;
        Some(next.into_iter().map(|i| {
            let name = list[i.rem_euclid(n) as usize];
            let mut c = name.chars();
            let name = if upper { c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect()) } else { name.to_lowercase() };
            let after = match &year {
                Some((s, y, _)) => s.fill(&(y + i.div_euclid(n) - turn).to_string()),
                None => last.0.after.clone(),
            };
            format!("{}{name}{after}", last.0.before)
        }).collect())
    })
}

fn quarters(texts: &[&str], count: usize) -> Option<Vec<String>> {
    let read = |t: &str| -> Option<(i64, Option<i64>)> {
        let rest = t.strip_prefix(['Q', 'q'])?;
        let q = rest.chars().next()?.to_digit(10).filter(|q| (1..=4).contains(q))? as i64;
        let tail = &rest[1..];
        if tail.is_empty() {
            return Some((q, None));
        }
        let y = tail.trim_matches([' ', '/']).parse().ok().filter(|y| (1000..=9999).contains(y))?;
        Some((q, Some(y)))
    };
    let all: Vec<(i64, Option<i64>)> = texts.iter().map(|t| read(t)).collect::<Option<_>>()?;
    let sep: String = texts[0][2..].chars().take_while(|c| !c.is_ascii_digit()).collect();
    if all.iter().any(|a| a.1.is_some() != all[0].1.is_some()) {
        return None;
    }
    let mut v: Vec<i64> = Vec::new();
    for (q, y) in &all {
        let mut n = y.unwrap_or(0) * 4 + q - 1;
        while y.is_none() && v.last().is_some_and(|p| n <= *p) {
            n += 4;
        }
        v.push(n);
    }
    let show = |n: i64| if all[0].1.is_some() { format!("Q{}{sep}{}", n.rem_euclid(4) + 1, n.div_euclid(4)) } else { format!("Q{}", n.rem_euclid(4) + 1) };
    Some(go_on(&v, count)?.into_iter().map(show).collect())
}

/// Letzte Zahl im Text mit der Zahl ihrer Stellen.
fn number_in(t: &str) -> Option<(Slot, i64, usize)> {
    runs(t).pop()
}

fn runs(t: &str) -> Vec<(Slot, i64, usize)> {
    let mut out = Vec::new();
    let b = t.as_bytes();
    let mut i = 0;
    while i < b.len() {
        let from = i;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
        if i > from {
            if let Ok(n) = t[from..i].parse() {
                out.push((Slot { before: t[..from].into(), after: t[i..].into() }, n, i - from));
            }
        } else {
            i += 1;
        }
    }
    out
}

fn numbers(texts: &[&str], count: usize) -> Option<Vec<String>> {
    let all: Vec<Vec<(Slot, i64, usize)>> = texts.iter().map(|t| runs(t)).collect();
    let n = all.iter().map(Vec::len).min().filter(|&n| n > 0 && all.iter().all(|a| a.len() == n))?;
    // die Zahl, in der sich die Texte unterscheiden; bei einem Text „1 von 10“ die erste, sonst die letzte
    let one = if texts[0].split_whitespace().next().is_some_and(|w| w.starts_with(|c: char| c.is_ascii_digit())) { 0 } else { n - 1 };
    let range: Vec<usize> = if texts.len() == 1 { vec![one] } else { (0..n).rev().collect() };
    range.into_iter().find_map(|k| {
        let (first, last) = (&all[0][k], &all.last()?[k]);
        if all.iter().any(|a| a[k].0.before != first.0.before || a[k].0.after != first.0.after) {
            return None;
        }
        let v: Vec<i64> = all.iter().map(|a| a[k].1).collect();
        // „01“, „02“: so viele Stellen behalten; auch „9“, „10“ bleibt ohne Null
        let width = if all.iter().any(|a| a[k].2 > a[k].1.to_string().len()) { first.2 } else { 0 };
        go_on(&v, count)?.into_iter().map(|n| (n >= 0).then(|| last.0.fill(&format!("{n:0width$}")))).collect()
    })
}

/// „Phase A“, „Phase B“: ein einzelner Buchstabe als letztes Wort.
fn letters(texts: &[&str], count: usize) -> Option<Vec<String>> {
    let read = |t: &str| -> Option<(String, char)> {
        let c = t.chars().next_back().filter(char::is_ascii_alphabetic)?;
        let before = &t[..t.len() - 1];
        (before.is_empty() || before.ends_with(' ')).then(|| (before.to_string(), c))
    };
    let all: Vec<(String, char)> = texts.iter().map(|t| read(t)).collect::<Option<_>>()?;
    let (before, c) = &all[0];
    if all.iter().any(|a| a.0 != *before || a.1.is_ascii_uppercase() != c.is_ascii_uppercase()) {
        return None;
    }
    let base = if c.is_ascii_uppercase() { b'A' } else { b'a' };
    let v: Vec<i64> = all.iter().map(|a| (a.1 as u8 - base) as i64).collect();
    let next: Vec<String> = go_on(&v, count)?.into_iter().take_while(|n| (0..26).contains(n)).map(|n| format!("{before}{}", (base + n as u8) as char)).collect();
    (!next.is_empty()).then_some(next)
}

/// Die Punkte der Reihe in ihrer Reihenfolge: die gewählten Geschwister oder, bei einem, alle davor,
/// mit denen er eine Reihe bildet.
pub fn members(s: &Session, ids: &[NodeId]) -> Result<Vec<NodeId>> {
    let first = *ids.first().ok_or("Punkt fehlt")?;
    let parent = s.map.nodes[first].parent.ok_or("das zentrale Thema hat keine Reihe")?;
    let row = &s.map.nodes[parent].children;
    if ids.len() > 1 {
        if ids.iter().any(|&i| s.map.nodes[i].parent != Some(parent)) {
            return Err("die Punkte müssen unter demselben Punkt liegen".into());
        }
        return Ok(row.iter().copied().filter(|c| ids.contains(c)).collect());
    }
    let at = row.iter().position(|&c| c == first).unwrap_or(0);
    // für den Abstand reichen wenige Glieder; unter Tausenden Punkten wäre die ganze Reihe zu teuer
    let start = at.saturating_sub(MAX_BACK);
    let text = |i: usize| s.map.nodes[row[i]].text.as_str();
    let mut from = at;
    while from > start {
        let texts: Vec<&str> = (from - 1..=at).map(text).collect();
        // zwei Texte bilden von selbst nur eine Reihe, wenn der eine den anderen voraussagt oder ihm gleicht
        let pair = || shape(texts[0]) == shape(texts[1]) || next(&texts[..1], 1).is_some_and(|n| n[0] == texts[1]);
        if next(&texts, 1).is_some() && (texts.len() > 2 || pair()) {
            from -= 1;
        } else {
            break;
        }
    }
    Ok(row[from..=at].to_vec())
}

/// Text ohne seine Zahlen: Nur Gleiches bildet von selbst eine Reihe.
fn shape(t: &str) -> String {
    t.chars().filter(|c| !c.is_ascii_digit()).collect()
}

pub const NOTHING: &str = "hier ist keine Reihe zu erkennen, etwa „Woche 1“, „Montag“, „Jänner“, „Q1“ oder ein Datum";

/// Was dazukäme, ohne etwas zu ändern.
pub fn preview(s: &Session, ids: &[NodeId], count: usize) -> Result<(NodeId, Vec<String>)> {
    let row = members(s, ids)?;
    let texts: Vec<&str> = row.iter().map(|&i| s.map.nodes[i].text.as_str()).collect();
    let last = *row.last().ok_or("Punkt fehlt")?;
    next(&texts, count).map(|t| (last, t)).ok_or_else(|| NOTHING.into())
}

fn not_root(s: &Session, id: NodeId) -> Result<()> {
    if id == s.map.root { Err("das zentrale Thema hat keine Reihe".into()) } else { Ok(()) }
}

pub fn specs() -> Vec<CommandSpec> {
    vec![cmd!("edit.series", "Reihe fortsetzen", ["Einfügen", "Thema"], None, "{ids?: Punkte der Reihe unter demselben Punkt (sonst id|path|find: auch passende davor zählen mit), count?: number (Standard 1), dryRun?: bool (nur zeigen, was dazukäme)} – aus „Woche 1, Woche 2“ werden die nächsten Punkte, ebenso Monate, Wochentage, Daten, Quartale, Buchstaben und jeder gleichbleibende Abstand", not_root, |s, p| {
        let ids = crate::more::ids_param(s, p)?;
        let count = p.get("count").and_then(Json::as_u64).unwrap_or(1).clamp(1, MAX_COUNT as u64) as usize;
        let (last, texts) = preview(s, &ids, count)?;
        if p.get("dryRun").and_then(Json::as_bool) == Some(true) {
            return Ok(json!({"texts": texts}));
        }
        let look = crate::standard::TopicLook::of(&s.map.nodes[last]);
        let (side, color) = (s.map.nodes[last].side, s.map.nodes[last].color.clone());
        let mut made = Vec::new();
        let mut after = last;
        for t in &texts {
            after = s.map.add_sibling(after, t).ok_or("nicht möglich")?;
            let n = &mut s.map.nodes[after];
            look.put(n);
            n.side = side;
            n.color.clone_from(&color);
            made.push(after);
        }
        s.sel = after;
        Ok(json!({"ids": made, "texts": texts}))
    })]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Map;

    #[test]
    fn rows_go_on() {
        for (from, to) in [
            (&["Woche 1", "Woche 2"][..], &["Woche 3", "Woche 4"][..]),
            (&["Woche 9"], &["Woche 10", "Woche 11"]),
            (&["Teil 10", "Teil 20"], &["Teil 30", "Teil 40"]),
            (&["Bild 08", "Bild 09"], &["Bild 10", "Bild 11"]),
            (&["1. Schritt", "2. Schritt"], &["3. Schritt", "4. Schritt"]),
            (&["Tag 1 von 10"], &["Tag 1 von 11", "Tag 1 von 12"]),
            (&["Tag 1 von 10", "Tag 2 von 10"], &["Tag 3 von 10", "Tag 4 von 10"]),
            (&["November 2026"], &["Dezember 2026", "Januar 2027"]),
            (&["Jänner", "Februar"], &["März", "April"]),
            (&["Januar", "April"], &["Juli", "Oktober"]),
            (&["Samstag"], &["Sonntag", "Montag"]),
            (&["Fr", "Sa"], &["So", "Mo"]),
            (&["mai"], &["juni", "juli"]),
            (&["Q3 2026", "Q4 2026"], &["Q1 2027", "Q2 2027"]),
            (&["Q4"], &["Q1", "Q2"]),
            (&["30.12.2026", "31.12.2026"], &["01.01.2027", "02.01.2027"]),
            (&["31.1.2027", "31.3.2027"], &["31.5.2027", "31.7.2027"]),
            (&["2026-12-26"], &["2026-12-27", "2026-12-28"]),
            (&["01.11.26", "01.12.26"], &["01.01.27", "01.02.27"]),
            (&["Januar 2026", "Januar 2028"], &["Januar 2030", "Januar 2032"]),
            (&["März 2026", "März 2025"], &["März 2024", "März 2023"]),
            (&["Mo 5.1.2026"], &["Di 6.1.2026", "Mi 7.1.2026"]),
            (&["Montag, 05.01.2026", "Montag, 12.01.2026"], &["Montag, 19.01.2026", "Montag, 26.01.2026"]),
            (&["Treffen 31.12.2026, 10 Uhr"], &["Treffen 01.01.2027, 10 Uhr", "Treffen 02.01.2027, 10 Uhr"]),
            (&["Version 1.2.3"], &["Version 1.2.4", "Version 1.2.5"]),
            (&["23:00"], &["00:00", "01:00"]),
            (&["8:00 Uhr", "8:30 Uhr"], &["9:00 Uhr", "9:30 Uhr"]),
            (&["08:00–10:00 Aufbau"], &["10:00–12:00 Aufbau", "12:00–14:00 Aufbau"]),
            (&["10:00", "09:00"], &["08:00", "07:00"]),
            (&["Plan 1:50"], &["Plan 1:51", "Plan 1:52"]),
            (&["Phase A", "Phase B"], &["Phase C", "Phase D"]),
            (&["3", "2"], &["1", "0"]),
        ] {
            assert_eq!(next(from, 2).as_deref(), Some(&to.iter().map(|t| t.to_string()).collect::<Vec<_>>()[..]), "{from:?}");
        }
        for no in [&["Idee"][..], &["", "1"], &["Woche 1", "Teil 2"], &["1", "2", "4"], &[], &["Do it now"], &["1", "0"], &["9223372036854775807"]] {
            assert_eq!(next(no, 2), None, "{no:?}");
        }
    }

    #[test]
    fn long_lists_are_read_from_the_end_only() {
        let mut m = Map::new("Plan");
        for i in 1..=3000 {
            m.add_child(m.root, &format!("Woche {i}"));
        }
        let s = Session::new(m);
        let last = *s.map.nodes[s.map.root].children.last().unwrap();
        assert_eq!(members(&s, &[last]).unwrap().len(), MAX_BACK + 1);
        assert_eq!(preview(&s, &[last], 1).unwrap().1, ["Woche 3001"]);
    }

    #[test]
    fn new_points_follow_the_last_one_and_look_alike() {
        let mut s = Session::new(Map::new("Plan"));
        for t in ["Einleitung", "Woche 1", "Woche 2", "Ende"] {
            s.execute("node.addMain", json!({"text": t})).unwrap();
        }
        s.execute("node.set", json!({"path": "2", "background": "#ff0000"})).unwrap();
        // ein Punkt allein nimmt die davor mit
        let r = s.execute("edit.series", json!({"path": "2", "count": 2})).unwrap();
        assert_eq!(r["texts"], json!(["Woche 3", "Woche 4"]));
        let row: Vec<&str> = s.map.nodes[s.map.root].children.iter().map(|&c| s.map.nodes[c].text.as_str()).collect();
        assert_eq!(row, ["Einleitung", "Woche 1", "Woche 2", "Woche 3", "Woche 4", "Ende"]);
        assert_eq!(s.map.nodes[s.resolve_path("4").unwrap()].background.as_deref(), Some("#ff0000"));
        let n = s.undo.len();
        assert_eq!(s.execute("edit.series", json!({"path": "4", "dryRun": true})).unwrap()["texts"], json!(["Woche 5"]));
        assert_eq!(s.undo.len(), n);
        for bad in [json!({"path": "5"}), json!({"path": ""}), json!({"ids": ["0", ""]})] {
            assert!(s.execute("edit.series", bad).is_err());
        }
    }
}
