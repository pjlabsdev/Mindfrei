//! Gerade Anführungszeichen und Apostrophe beim Schreiben durch die der Sprache ersetzen.

use super::Fix;

/// Anführungszeichen einer Sprache: auf und zu, doppelt und einfach.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quotes {
    double: (&'static str, &'static str),
    single: (&'static str, &'static str),
}

const APOSTROPHE: &str = "’";
const GERMAN: Quotes = Quotes { double: ("„", "“"), single: ("‚", "‘") };
const ENGLISH: Quotes = Quotes { double: ("“", "”"), single: ("‘", "’") };
/// mit geschütztem Leerzeichen innen
const FRENCH: Quotes = Quotes { double: ("«\u{a0}", "\u{a0}»"), single: ("‘", "’") };
const POINTED: Quotes = Quotes { double: ("«", "»"), single: ("‹", "›") };
const POLISH: Quotes = Quotes { double: ("„", "”"), single: ("‚", "’") };
const NORDIC: Quotes = Quotes { double: ("”", "”"), single: ("’", "’") };

impl Quotes {
    /// Zeichen für ein Sprachkürzel wie `de`, `de_CH` oder `fr-FR`.
    pub fn of(lang: &str) -> Quotes {
        let lang = lang.to_lowercase().replace('-', "_");
        let mut parts = lang.split('_');
        match (parts.next().unwrap_or(""), parts.next().unwrap_or("")) {
            // die Schweiz setzt in allen Sprachen Spitzen ohne Leerzeichen
            (_, "ch" | "li") => POINTED,
            ("de" | "cs" | "sk" | "sl" | "bg" | "is" | "lt" | "et", _) => GERMAN,
            ("fr", _) => FRENCH,
            ("ru" | "uk" | "be" | "el" | "nb" | "no" | "nn", _) => POINTED,
            ("pl" | "hu" | "ro" | "hr" | "sr", _) => POLISH,
            ("sv" | "fi", _) => NORDIC,
            _ => ENGLISH,
        }
    }

    /// Was für das eben getippte gerade Zeichen am Ende von `head` stehen soll.
    pub(super) fn after_typing(&self, head: &str) -> Option<Fix> {
        let typed = head.chars().next_back().filter(|c| matches!(c, '"' | '\''))?;
        let at = head.len() - 1;
        let before = &head[..at];
        let last = before.chars().next_back();
        let (open, close) = if typed == '"' { self.double } else { self.single };
        let begins = last.is_none_or(|c| c.is_whitespace() && c != '\u{a0}' || "([{<–—/-„“‚‘«‹\"'".contains(c)) && !self.just_closed(before);
        let waiting = self.waiting(before, open.trim(), close.trim());
        let with = if begins {
            open
        } else if typed == '"' && !waiting && last.is_some_and(|c| c.is_ascii_digit()) {
            // 5" sind Zoll
            return None;
        } else if typed == '\'' && !waiting {
            if last.is_some_and(|c| c.is_ascii_digit()) {
                return None;
            }
            APOSTROPHE
        } else {
            close
        };
        Some(Fix { range: at..head.len(), with: with.into() })
    }

    /// Endet der Text mit einem schließenden Zeichen, das in dieser Sprache auch öffnen könnte?
    fn just_closed(&self, before: &str) -> bool {
        [self.double, self.single].iter().any(|(open, close)| {
            let (open, close) = (open.trim(), close.trim());
            before.strip_suffix(close).is_some_and(|b| self.waiting(b, open, close))
        })
    }

    /// Ist in dieser Zeile noch ein Anführungszeichen offen?
    fn waiting(&self, before: &str, open: &str, close: &str) -> bool {
        let line = before.rsplit('\n').next().unwrap_or(before);
        if open == close {
            return line.matches(open).count() % 2 == 1;
        }
        line.rfind(open).is_some_and(|o| !line[o + open.len()..].contains(close))
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::typed;
    use super::super::Rules;
    use super::*;

    fn write(lang: &str, text: &str) -> String {
        typed(text, Rules { symbols: false, capitals: false, quotes: Some(Quotes::of(lang)), own: None })
    }

    #[test]
    fn every_language_has_its_own() {
        for (lang, want) in [
            ("de_DE", "Er sagt „so“."),
            ("de-CH", "Er sagt «so»."),
            ("en_US", "Er sagt “so”."),
            ("fr_FR", "Er sagt «\u{a0}so\u{a0}»."),
            ("fr_CH", "Er sagt «so»."),
            ("pl", "Er sagt „so”."),
            ("sv_SE", "Er sagt ”so”."),
            ("pt_BR", "Er sagt “so”."),
            ("", "Er sagt “so”."),
        ] {
            assert_eq!(write(lang, "Er sagt \"so\"."), want, "{lang}");
        }
    }

    #[test]
    fn apostrophes_and_nested_quotes() {
        assert_eq!(write("de", "Wie geht's?"), "Wie geht’s?");
        assert_eq!(write("en", "It's Anna's"), "It’s Anna’s");
        assert_eq!(write("de", "\"Er rief 'Halt'\", sagt sie"), "„Er rief ‚Halt‘“, sagt sie");
        assert_eq!(write("en", "\"He said 'no'\" (\"yes\")"), "“He said ‘no’” (“yes”)");
        assert_eq!(write("de", "\"a\" und \"b\"\n\"c\""), "„a“ und „b“\n„c“");
        assert_eq!(write("sv", "\"a\" och \"b\""), "”a” och ”b”");
        assert_eq!(write("fr", "l'eau \"a\" et \"b\""), "l’eau «\u{a0}a\u{a0}» et «\u{a0}b\u{a0}»");
    }

    #[test]
    fn inches_and_feet_stay_straight() {
        assert_eq!(write("de", "Monitor 27\" und 6' hoch"), "Monitor 27\" und 6' hoch");
        assert_eq!(write("de", "\"Plan 2027\""), "„Plan 2027“", "hier war ein Zeichen offen");
    }
}
