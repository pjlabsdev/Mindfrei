//! AutoKorrektur beim Schreiben wie in Word: Zeichenfolgen werden zu Symbolen, zwei Großbuchstaben
//! am Wortanfang zu einem, gerade Anführungszeichen zu typografischen.

use std::ops::Range;

pub mod own;
mod quotes;
pub use quotes::Quotes;

/// Was ersetzt wird, längere Folgen vor kürzeren mit demselben Ende.
const SYMBOLS: [(&str, &str); 10] = [
    ("(tm)", "™"),
    ("(c)", "©"),
    ("(r)", "®"),
    ("<=>", "⇔"),
    ("<--", "←"),
    ("-->", "→"),
    ("<==", "⇐"),
    ("==>", "⇒"),
    ("+/-", "±"),
    ("...", "…"),
];

/// Schreibweisen, die mit zwei Großbuchstaben richtig sind. Mehrzahlen wie „PCs“ prüft [`one_capital`].
const TWO_CAPITALS: [&str; 18] = ["KFz", "LKw", "PKw", "KBit", "MBit", "GBit", "TBit", "KByte", "MByte", "GByte", "TByte", "KHz", "MHz", "GHz", "THz", "KWh", "MWh", "GWh"];

/// Welche Ersetzungen gewünscht sind.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rules<'a> {
    pub symbols: bool,
    pub capitals: bool,
    /// Zeichen der Sprache, `None` = gerade lassen
    pub quotes: Option<Quotes>,
    /// eigene Einträge und Ausnahmen
    pub own: Option<&'a own::Own>,
}

/// Eine Ersetzung: Bytes `range` durch `with`.
#[derive(Clone, Debug, PartialEq)]
pub struct Fix {
    pub range: Range<usize>,
    pub with: String,
}

/// Was nach dem Zeichen vor `cursor` (Byte) zu ersetzen ist.
pub fn after_typing(text: &str, cursor: usize, rules: Rules) -> Option<Fix> {
    let head = text.get(..cursor)?;
    if let Some(f) = rules.own.and_then(|o| o.after_typing(head)) {
        return Some(f);
    }
    built_in(text, cursor, rules).filter(|f| !rules.own.is_some_and(|o| o.keeps(&text[f.range.clone()])))
}

/// Was Mindfrei von sich aus ersetzt.
fn built_in(text: &str, cursor: usize, rules: Rules) -> Option<Fix> {
    let head = text.get(..cursor)?;
    if rules.symbols {
        for (from, to) in SYMBOLS {
            let start = cursor.checked_sub(from.len()).filter(|&s| head.is_char_boundary(s));
            if let Some(start) = start.filter(|&s| head[s..].eq_ignore_ascii_case(from)) {
                // aus vier und mehr Punkten oder Strichen wird nichts: Das ist eine Linie
                let first = from.chars().next();
                if matches!(first, Some('.' | '-' | '=')) && head[..start].chars().next_back() == first {
                    return None;
                }
                return Some(Fix { range: start..cursor, with: to.into() });
            }
        }
    }
    if let Some(f) = rules.quotes.and_then(|q| q.after_typing(head)) {
        return Some(f);
    }
    // erst das Zeichen hinter dem Wort zeigt, dass es fertig ist
    let last = head.chars().next_back().filter(|c| rules.capitals && !c.is_alphanumeric() && !matches!(c, '_' | '@' | '/' | '\\'))?;
    capitals_before(text, cursor - last.len_utf8())
}

/// Beim Übernehmen: das letzte Wort, hinter dem kein Zeichen mehr kam.
pub fn at_end(text: &str, rules: Rules) -> Option<Fix> {
    let own = rules.own.and_then(|o| o.ending_at(text, text.len(), true));
    own.or_else(|| capitals_before(text, text.len()).filter(|f| rules.capitals && !rules.own.is_some_and(|o| o.keeps(&text[f.range.clone()]))))
}

/// Das Wort, das bei `end` endet, mit nur einem Großbuchstaben, falls es zwei hat.
fn capitals_before(text: &str, end: usize) -> Option<Fix> {
    let head = &text[..end];
    let start = head.char_indices().rev().take_while(|(_, c)| c.is_alphanumeric()).last()?.0;
    // Teile von Adressen, Pfaden und Kennungen bleiben
    if matches!(head[..start].chars().next_back(), Some('_' | '@' | '/' | '\\' | '.')) {
        return None;
    }
    one_capital(&head[start..]).map(|with| Fix { range: start..end, with })
}

/// „ZWei“ → „Zwei“; `None`, wenn das Wort so stimmen kann.
fn one_capital(word: &str) -> Option<String> {
    let c: Vec<char> = word.chars().collect();
    let twice = c.len() > 2 && c[..2].iter().all(|c| c.is_uppercase()) && c[2..].iter().all(|c| c.is_lowercase());
    // „PCs“, „AGs“: Abkürzung in der Mehrzahl
    let plural = c.len() == 3 && c[2] == 's';
    if !twice || plural || TWO_CAPITALS.contains(&word) {
        return None;
    }
    Some(std::iter::once(c[0]).chain(c[1].to_lowercase()).chain(c[2..].iter().copied()).collect())
}

/// Fehlt beim Einfügen von `pasted` hinter `before` das Leerzeichen nach dem Satzende? Adressen,
/// Dateinamen und Zahlen („example.“ + „com“, „3.“ + „14“) bleiben, wie sie sind.
pub fn space_missing(before: &str, pasted: &str) -> bool {
    let Some(first) = pasted.chars().next() else { return false };
    let Some(word) = before.split_whitespace().next_back().filter(|_| before.ends_with(['.', '!', '?'])) else { return false };
    // Chinesisch, Japanisch und Thailändisch setzen dort keins
    let spaced = !matches!(first as u32, 0x0E00..=0x0EFF | 0x2E80..=0x9FFF | 0xF900..=0xFAFF | 0x20000..=0x3FFFF);
    let sentence = first.is_uppercase() || (first.is_alphabetic() && pasted.trim().contains(char::is_whitespace));
    let body = word.trim_end_matches(['.', '!', '?']);
    let address = body.contains(['.', '/', '\\', '@']) && !pasted.trim().contains(char::is_whitespace);
    spaced && sentence && body.chars().any(char::is_alphanumeric) && !address
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    const ALL: Rules<'static> = Rules { symbols: true, capitals: true, quotes: None, own: None };

    /// Tippt den Text Zeichen für Zeichen und übernimmt ihn.
    pub(super) fn typed(text: &str, rules: Rules) -> String {
        let mut out = String::new();
        for c in text.chars() {
            out.push(c);
            if let Some(f) = after_typing(&out, out.len(), rules) {
                out.replace_range(f.range, &f.with);
            }
        }
        if let Some(f) = at_end(&out, rules) {
            out.replace_range(f.range, &f.with);
        }
        out
    }

    #[test]
    fn symbols_like_word() {
        for (from, to) in [("(c) 2026", "© 2026"), ("(C)", "©"), ("Marke(TM)", "Marke™"), ("A --> B", "A → B"), ("A <-- B", "A ← B"), ("A ==> B", "A ⇒ B"), ("A <=> B", "A ⇔ B"), ("und so weiter...", "und so weiter…"), ("+/-5", "±5")] {
            assert_eq!(typed(from, ALL), to, "{from}");
        }
        for same in ["(a)", "--", "----->", "=====>", "a.b", "1 < 2"] {
            assert_eq!(typed(same, ALL), same);
        }
        assert_eq!(typed("(c) ZWei", Rules { symbols: false, capitals: false, quotes: None, own: None }), "(c) ZWei");
        assert_eq!(after_typing("ä(c", 1, ALL), None, "mitten in einem Zeichen");
    }

    #[test]
    fn two_capitals_become_one() {
        for (from, to) in [("ZWei", "Zwei"), ("DIe Übung", "Die Übung"), ("ÜBung, dann", "Übung, dann"), ("Rad-WEg", "Rad-Weg"), ("(ZWei)", "(Zwei)")] {
            assert_eq!(typed(from, ALL), to, "{from}");
        }
        for same in ["PCs", "KFz", "MBit/s", "USA", "PDFs", "EU", "iPhone", "GmbH", "H2O", "http://x.de/ABc", "a_ABc", "x@ABcd.de"] {
            assert_eq!(typed(same, ALL), same);
        }
    }

    #[test]
    fn pasting_after_a_sentence_needs_a_space() {
        for (before, pasted) in [("Satz eins.", "Satz zwei."), ("Geht das?", "Ja"), ("Halt!", "und weiter geht es"), ("Kapitel 3.", "Übersicht"), ("Siehe example.org.", "Das ist neu")] {
            assert!(space_missing(before, pasted), "{before}|{pasted}");
        }
        for (before, pasted) in [
            ("Satz eins. ", "Satz zwei."),
            ("Satz eins.", " Satz zwei."),
            ("Satz eins", "Satz zwei."),
            ("", "Satz"),
            ("Satz.", ""),
            ("example.", "com"),
            ("www.example.", "COM"),
            ("plan.", "txt"),
            ("3.", "14"),
            ("...", "Ende"),
            ("https://example.org/a?", "Name=1"),
            ("Satz.", "日本語です"),
            ("Satz.", ", und"),
        ] {
            assert!(!space_missing(before, pasted), "{before}|{pasted}");
        }
    }
}
