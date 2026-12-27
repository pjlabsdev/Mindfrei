//! Überblick über ein Protokoll, statt Tausende Zeilen zu lesen: gleiche Probleme zusammengefasst mit
//! den Handlungen, die dazu führten, die langsamsten Stellen und die Markierungen.

use super::{Line, LEVELS};
use serde_json::{json, Value as Json};

/// Wie die Art „Dauer“ in jeder Sprache der Oberfläche heißt.
pub const TIME: &[&str] = &["Dauer", "Duration", "Duración", "Duração", "Durée"];
/// Einträge je Liste
const MOST: usize = 20;

struct Problem<'a> {
    key: String,
    first: &'a Line<'a>,
    last: &'a Line<'a>,
    count: usize,
    actions: Vec<u64>,
}

/// Derselbe Fehler mit anderen Zahlen (Punkt 3, Punkt 7) ist derselbe.
fn key(rest: &str) -> String {
    let mut out = String::new();
    let mut digits = false;
    // die Stelle im Quelltext gehört ganz dazu: zwei Stellen, zwei Probleme
    let (text, at) = rest.rsplit_once(" [").unwrap_or((rest, ""));
    for c in text.chars() {
        if c.is_ascii_digit() {
            if !digits {
                out.push('0');
            }
        } else {
            out.push(c);
        }
        digits = c.is_ascii_digit();
    }
    out + at
}

pub(super) fn of(lines: &[&Line]) -> Json {
    let time = |l: &Line| TIME.iter().any(|t| l.rest.split_whitespace().next() == Some(t));
    let mut problems: Vec<Problem> = Vec::new();
    for l in lines.iter().filter(|l| l.level <= 1 && !time(l)) {
        let k = key(l.rest);
        let i = problems.iter().position(|p| p.key == k).unwrap_or_else(|| {
            problems.push(Problem { key: k, first: l, last: l, count: 0, actions: Vec::new() });
            problems.len() - 1
        });
        let p = &mut problems[i];
        (p.last, p.count) = (l, p.count + 1);
        if let Some(a) = l.action.filter(|a| p.actions.last() != Some(a)) {
            p.actions.push(a);
        }
    }
    // Fehler vor Absagen, dann was am öftesten vorkam
    problems.sort_by_key(|p| (p.first.level, std::cmp::Reverse(p.count)));
    let slow: Vec<&str> = lines.iter().filter(|l| time(l) && l.level <= 1).map(|l| l.whole).collect();
    let pace: Vec<&str> = lines.iter().filter(|l| time(l) && l.level > 1 && l.action.is_none()).map(|l| l.whole).collect();
    let levels: serde_json::Map<String, Json> = LEVELS.iter().enumerate().map(|(i, n)| (n.to_lowercase(), json!(lines.iter().filter(|l| l.level == i).count()))).collect();
    let found = problems.len();
    json!({
        "from": lines.first().map(|l| l.time),
        "to": lines.last().map(|l| l.time),
        "levels": levels,
        "problems_found": found,
        "problems": problems.iter().take(MOST).map(|p| json!({
            "level": LEVELS[p.first.level], "text": p.last.rest, "count": p.count, "first": p.first.time, "last": p.last.time,
            "actions": &p.actions[p.actions.len().saturating_sub(5)..],
        })).collect::<Vec<_>>(),
        "slow": &slow[slow.len().saturating_sub(MOST)..],
        "pace": &pace[pace.len().saturating_sub(5)..],
        "next": "Weg zu einem Problem: action = eine Nummer aus actions, dazu before = 5. Zeilen rundherum: query und context.",
    })
}

#[cfg(test)]
mod tests {
    use super::super::parse;
    use super::*;

    #[test]
    fn the_same_problem_counts_once() {
        let text = [
            "t1 INFO  #1    Klick           „Fett“",
            "t2 WARN  #1    Nicht ausgelöst Punkt 3 gibt es nicht [a.rs:7]",
            "t3 WARN  #4    Nicht ausgelöst Punkt 12 gibt es nicht [a.rs:7]",
            "t4 WARN  #5    Nicht ausgelöst Punkt 12 gibt es nicht [b.rs:7]",
            "t5 ERROR -     Fehler          Platte voll",
            "t6 WARN  #6    Dauer           Langsam: Ein Bild hat 812,0 ms gedauert",
            "t7 DEBUG -     Durée           Vue d’ensemble",
            "kaputte Zeile",
        ];
        let lines: Vec<Line> = text.iter().filter_map(|l| parse(l)).collect();
        assert_eq!(lines.len(), 7);
        let s = of(&lines.iter().collect::<Vec<_>>());
        let p = s["problems"].as_array().unwrap();
        assert_eq!((p.len(), p[0]["level"].as_str(), p[1]["count"].as_u64()), (3, Some("ERROR"), Some(2)), "{s}");
        assert_eq!((p[1]["actions"].clone(), p[1]["first"].as_str(), p[1]["last"].as_str()), (json!([1, 4]), Some("t2"), Some("t3")));
        assert_eq!((s["slow"].as_array().unwrap().len(), s["pace"].as_array().unwrap().len()), (1, 1));
    }
}
