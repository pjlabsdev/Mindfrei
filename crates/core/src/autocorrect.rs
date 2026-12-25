//! AutoKorrektur beim Schreiben wie in Word: Zeichenfolgen werden zu Symbolen, zwei Großbuchstaben
//! am Wortanfang zu einem.

use std::ops::Range;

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
pub struct Rules {
    pub symbols: bool,
    pub capitals: bool,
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
    // erst das Zeichen hinter dem Wort zeigt, dass es fertig ist
    let last = head.chars().next_back().filter(|c| rules.capitals && !c.is_alphanumeric() && !matches!(c, '_' | '@' | '/' | '\\'))?;
    capitals_before(text, cursor - last.len_utf8())
}

/// Beim Übernehmen: das letzte Wort, hinter dem kein Zeichen mehr kam.
pub fn at_end(text: &str, rules: Rules) -> Option<Fix> {
    if rules.capitals { capitals_before(text, text.len()) } else { None }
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

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: Rules = Rules { symbols: true, capitals: true };

    /// Tippt den Text Zeichen für Zeichen und übernimmt ihn.
    fn typed(text: &str, rules: Rules) -> String {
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
        assert_eq!(typed("(c) ZWei", Rules { symbols: false, capitals: false }), "(c) ZWei");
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
}
