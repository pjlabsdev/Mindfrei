//! Textstellen finden: für Suchen, Ersetzen und Filtern überall nach denselben Regeln.
//!
//! Was auf der Tastatur steht, findet auch seine typografische Form: `"` alle Anführungszeichen, `'` jeden
//! Apostroph, ein Leerzeichen auch das geschützte und `-` auch den geschützten Bindestrich. Wer die typografische Form selbst
//! eingibt, meint genau sie. Unsichtbare Zeichen wie das weiche Trennzeichen stören nicht.

mod pattern;
pub use pattern::check;

/// Wie gesucht wird.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Matching {
    /// Groß- und Kleinschreibung beachten
    pub case: bool,
    /// nur ganze Wörter
    pub word: bool,
    /// `query` ist ein Muster (regulärer Ausdruck), kein Text
    pub pattern: bool,
}

/// Die Taste, die für dieses Zeichen steht.
fn plain(c: char) -> char {
    match c {
        '„' | '“' | '”' | '‟' | '«' | '»' | '″' => '"',
        '’' | '‘' | '‚' | '‛' | '‹' | '›' | 'ʼ' | '′' | '´' | '`' => '\'',
        '\u{a0}' | '\u{202f}' | '\u{2007}' | '\u{2009}' | '\u{200a}' => ' ',
        '\u{2011}' => '-',
        c => c,
    }
}

/// Zeichen ohne eigene Breite, die nur sagen, wo eine Zeile umbrechen darf.
fn invisible(c: char) -> bool {
    matches!(c, '\u{ad}' | '\u{200b}' | '\u{2060}' | '\u{feff}')
}

/// Bytebereiche aller Fundstellen, von links nach rechts und ohne Überschneidung.
pub fn ranges(text: &str, query: &str, how: Matching) -> Vec<(usize, usize)> {
    if how.pattern {
        return pattern::ranges(text, query, how);
    }
    let fold = |c: char| {
        let low = (!how.case).then(|| c.to_lowercase());
        low.into_iter().flatten().chain(how.case.then_some(c))
    };
    let shown: Vec<char> = query.chars().filter(|c| !invisible(*c)).collect();
    // nur unsichtbare Zeichen gesucht: dann genau diese
    let exact = shown.is_empty();
    let query: Vec<char> = if exact { query.chars().collect() } else { shown.into_iter().flat_map(fold).collect() };
    if query.is_empty() {
        return Vec::new();
    }
    // Zeichen in gleicher Schreibweise mit ihrer Stelle im Original („İ“ wird zu zwei Zeichen)
    let hay: Vec<(char, usize, usize)> =
        text.char_indices().filter(|(_, c)| exact || !invisible(*c)).flat_map(|(i, c)| fold(c).map(move |l| (l, i, i + c.len_utf8()))).collect();
    let mut out: Vec<(usize, usize)> = Vec::new();
    let mut i = 0;
    while i + query.len() <= hay.len() {
        let here = &hay[i..i + query.len()];
        let (start, end) = (here[0].1, here[query.len() - 1].2);
        let hit = here.iter().zip(&query).all(|(h, q)| h.0 == *q || plain(h.0) == *q)
            && out.last().is_none_or(|l| l.1 <= start)
            && (!how.word || whole_word(text, start, end));
        if hit {
            out.push((start, end));
            i += query.len();
        } else {
            i += 1;
        }
    }
    out
}

/// Kommt `query` vor? Ohne Rücksicht auf Groß- und Kleinschreibung.
pub fn contains(text: &str, query: &str) -> bool {
    query.is_empty() || !ranges(text, query, Matching::default()).is_empty()
}

/// Der Ersatz in der Schreibweise der Fundstelle, wie in Word ohne „Groß-/Kleinschreibung beachten“: Wer
/// „haus“ durch „gebäude“ ersetzt, bekommt aus „Haus“ „Gebäude“ und aus „HAUS“ „GEBÄUDE“. Eigene
/// Großbuchstaben im Ersatz gelten, und genau so gefunden wie getippt bleibt auch der Ersatz wie getippt.
fn in_case_of(found: &str, find: &str, with: &str) -> Option<String> {
    use crate::engine::capital;
    let first = found.chars().next()?;
    if found == find || !first.is_uppercase() || with.chars().any(char::is_uppercase) {
        return None;
    }
    let mut cased = found.chars().filter(|&c| c.is_uppercase() || capital(c) != c);
    let all = cased.clone().nth(1).is_some() && cased.all(char::is_uppercase);
    let mut out = with.chars();
    Some(if all { out.map(capital).collect() } else { out.next().map(capital).into_iter().chain(out).collect() })
}

/// Ersetzt alle oder nur die erste Fundstelle; `None`, wenn es keine gibt.
pub fn replace(text: &str, find: &str, with: &str, all: bool, how: Matching) -> Option<(String, usize)> {
    if how.pattern {
        return pattern::replace(text, find, with, all, how);
    }
    let mut hits = ranges(text, find, how);
    if !all {
        hits.truncate(1);
    }
    let mut out = String::new();
    let mut pos = 0;
    for &(start, end) in &hits {
        out.push_str(&text[pos..start]);
        let cased = (!how.case).then(|| in_case_of(&text[start..end], find, with)).flatten();
        out.push_str(cased.as_deref().unwrap_or(with));
        pos = end;
    }
    out.push_str(&text[pos..]);
    (!hits.is_empty()).then_some((out, hits.len()))
}

/// Steht `t[start..end]` für sich, ohne Buchstaben oder Ziffern daneben? Beginnt oder endet die Stelle
/// selbst mit einem anderen Zeichen („C++“), gibt es auf dieser Seite kein Wort, zu dem sie gehören könnte.
fn whole_word(t: &str, start: usize, end: usize) -> bool {
    let word = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
    let hit = &t[start..end];
    !(word(t[..start].chars().next_back()) && word(hit.chars().next())) && !(word(hit.chars().next_back()) && word(t[end..].chars().next()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found<'a>(text: &'a str, query: &str) -> Vec<&'a str> {
        ranges(text, query, Matching::default()).into_iter().map(|(a, b)| &text[a..b]).collect()
    }

    #[test]
    fn keys_find_the_typographic_form() {
        for (text, query) in [
            ("Er sagt „Hallo“.", "\"Hallo\""),
            ("Er sagt «Hallo».", "\"hallo\""),
            ("So geht’s", "geht's"),
            ("z.\u{a0}B. so", "z. b."),
            ("10\u{202f}000 Euro", "10 000"),
            ("E\u{2011}Mail", "e-mail"),
            ("Silben\u{ad}trennung", "Silbentrennung"),
        ] {
            assert_eq!(found(text, query).len(), 1, "{query}");
        }
        assert_eq!(found("Silben\u{ad}trennung hier", "silbentrennung"), ["Silben\u{ad}trennung"], "samt dem unsichtbaren Zeichen");
    }

    #[test]
    fn a_typographic_query_means_itself() {
        assert!(found("Er sagt \"Hallo\" und «Hallo».", "„Hallo“").is_empty());
        assert_eq!(found("Er sagt „Hallo“.", "„"), ["„"]);
        assert!(found("a - b", "a – b").is_empty());
        assert_eq!(found("a\u{ad}b", "\u{ad}"), ["\u{ad}"]);
        assert!(found("abc", "").is_empty());
        assert!(contains("abc", "") && contains("ABC", "b") && !contains("abc", "x"));
    }

    /// Ohne „Groß-/Kleinschreibung beachten“ übernimmt der Ersatz die Schreibweise der Fundstelle.
    #[test]
    fn the_replacement_takes_the_case_of_what_it_replaces() {
        let any = Matching::default();
        let put = |text: &str, find: &str, with: &str, how| replace(text, find, with, true, how).unwrap().0;
        assert_eq!(put("Haus, HAUS, haus", "haus", "gebäude", any), "Gebäude, GEBÄUDE, gebäude");
        assert_eq!(put("Haus, HAUS, haus", "haus", "PV-Anlage", any), "PV-Anlage, PV-Anlage, PV-Anlage");
        assert_eq!(put("Haus HAUS", "Haus", "gebäude", any), "gebäude GEBÄUDE", "wie getippt gefunden, wie getippt ersetzt");
        assert_eq!(put("MAß Maß", "maß", "straße", any), "STRAßE Straße");
        assert_eq!(put("A1 a1", "a1", "b2", any), "B2 b2");
        assert_eq!(put("Haus", "haus", "", any), "");
        assert_eq!(put("Haus haus", "haus", "hof", Matching { case: true, ..any }), "Haus hof");
        assert_eq!(put("Haus", "haus", "hof", Matching { pattern: true, ..any }), "hof");
    }

    #[test]
    fn replacing_follows_the_same_rules() {
        let any = Matching::default();
        assert_eq!(replace("„a“ und \"b\"", "\"", "*", true, any), Some(("*a* und *b*".into(), 4)));
        assert_eq!(replace("„a“ und “b”", "„", "«", true, any), Some(("«a“ und “b”".into(), 1)));
        assert_eq!(replace("geht’s", "geht's", "läuft es", false, any), Some(("läuft es".into(), 1)));
        assert_eq!(replace("Rad’ rad’", "rad'", "x", true, Matching { case: true, ..any }), Some(("Rad’ x".into(), 1)));
        assert_eq!(replace("abc", "x", "y", true, any), None);
    }
}
