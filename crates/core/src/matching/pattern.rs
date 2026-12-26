//! Suchen mit Mustern (reguläre Ausdrücke): `\d+` findet Zahlen, `(\w+), (\w+)` zwei Wörter, die das
//! Ersetzen mit `$2 $1` vertauscht. `^` und `$` gelten je Zeile.

use super::{whole_word, Matching};
use regex::{Captures, Regex, RegexBuilder};
use std::cell::RefCell;

/// Größte übersetzte Form eines Musters in Byte: genug für alles Sinnvolle, zu wenig für eine Falle
const SIZE: usize = 2 << 20;

thread_local! {
    /// Letztes Muster: Die Suche fragt für jeden Punkt nach demselben
    static LAST: RefCell<Option<(String, bool, Option<Regex>)>> = const { RefCell::new(None) };
}

fn build(query: &str, case: bool) -> Result<Regex, regex::Error> {
    RegexBuilder::new(query).case_insensitive(!case).multi_line(true).size_limit(SIZE).build()
}

fn compiled(query: &str, case: bool) -> Option<Regex> {
    LAST.with(|l| {
        let mut l = l.borrow_mut();
        if let Some((_, _, r)) = l.as_ref().filter(|(q, c, _)| q == query && *c == case) {
            return r.clone();
        }
        let r = build(query, case).ok();
        *l = Some((query.into(), case, r.clone()));
        r
    })
}

/// Lässt sich so suchen? Bei einem Muster, das keines ist, mit Grund.
pub fn check(query: &str, how: Matching) -> Result<(), String> {
    if !how.pattern {
        return Ok(());
    }
    match build(query, how.case) {
        Ok(_) => Ok(()),
        Err(regex::Error::CompiledTooBig(_)) => Err("Das Muster ist zu groß".into()),
        // die ausführliche Meldung ist englisch und zeigt nur noch einmal das Muster
        Err(_) => Err("Das Muster ist nicht vollständig, zum Beispiel fehlt eine Klammer".into()),
    }
}

fn hits<'t>(r: &Regex, text: &'t str, how: Matching) -> Vec<(usize, usize, Captures<'t>)> {
    let span = |c: &Captures| c.get(0).map(|m| (m.start(), m.end()));
    r.captures_iter(text).filter_map(|c| span(&c).map(|(a, b)| (a, b, c))).filter(|(a, b, _)| a < b && (!how.word || whole_word(text, *a, *b))).collect()
}

pub(super) fn ranges(text: &str, query: &str, how: Matching) -> Vec<(usize, usize)> {
    let Some(r) = compiled(query, how.case) else { return Vec::new() };
    r.find_iter(text).map(|m| (m.start(), m.end())).filter(|&(a, b)| a < b && (!how.word || whole_word(text, a, b))).collect()
}

/// `\n` und `\t` im Ersatz sind Zeilenumbruch und Tabulator, `\\` ein Schrägstrich.
fn signs(with: &str) -> String {
    let mut out = String::new();
    let mut rest = with.chars().peekable();
    while let Some(c) = rest.next() {
        let to = (c == '\\').then(|| rest.peek().copied()).flatten().and_then(|n| match n {
            'n' => Some('\n'),
            't' => Some('\t'),
            '\\' => Some('\\'),
            _ => None,
        });
        out.push(to.unwrap_or(c));
        if to.is_some() {
            rest.next();
        }
    }
    out
}

pub(super) fn replace(text: &str, find: &str, with: &str, all: bool, how: Matching) -> Option<(String, usize)> {
    let r = compiled(find, how.case)?;
    let mut hits = hits(&r, text, how);
    if !all {
        hits.truncate(1);
    }
    let with = signs(with);
    let mut out = String::new();
    let mut pos = 0;
    for (start, end, c) in &hits {
        out.push_str(&text[pos..*start]);
        c.expand(&with, &mut out);
        pos = *end;
    }
    out.push_str(&text[pos..]);
    (!hits.is_empty()).then_some((out, hits.len()))
}

#[cfg(test)]
mod tests {
    use crate::matching::{check, ranges, replace, Matching};

    const P: Matching = Matching { case: false, word: false, pattern: true };

    #[test]
    fn patterns_find_and_replace() {
        assert_eq!(ranges("Raum 12, Raum 7", r"\d+", P), [(5, 7), (14, 15)]);
        assert_eq!(replace("Muster, Anna", r"(\w+), (\w+)", "$2 $1", true, P), Some(("Anna Muster".into(), 1)));
        assert_eq!(replace("a;b;c", ";", r"\n", true, P), Some(("a\nb\nc".into(), 2)));
        assert_eq!(replace("a;b;c", ";", r"\\", false, P), Some((r"a\b;c".into(), 1)));
        assert_eq!(replace("eins\nzwei", r"^\w", "x", true, P), Some(("xins\nxwei".into(), 2)), "^ gilt je Zeile");
        assert_eq!(ranges("ABC abc", "abc", Matching { case: true, ..P }), [(4, 7)]);
        assert_eq!(ranges("Rad Radweg", "rad", Matching { word: true, ..P }), [(0, 3)]);
        // leere Fundstellen gibt es nicht
        assert!(ranges("abc", "x*", P).is_empty() && replace("abc", "x*", "-", true, P).is_none());
        // ohne Muster sind die Zeichen nur Zeichen
        assert_eq!(ranges("a.c abc", "a.c", Matching::default()), [(0, 3)]);
    }

    #[test]
    fn a_broken_pattern_says_so() {
        assert!(check("(", P).is_err() && check("(", Matching::default()).is_ok() && check(r"\d", P).is_ok());
        assert_eq!(check("((a{200}){200}){200}", P).unwrap_err(), "Das Muster ist zu groß");
        assert!(ranges("(", "(", P).is_empty() && replace("(", "(", "x", true, P).is_none());
    }
}
