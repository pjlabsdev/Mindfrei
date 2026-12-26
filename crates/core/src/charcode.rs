//! Zeichen und ihre Nummer wie mit Alt+X in Word: „20AC“ wird zu „€“ und „€“ wieder zu „20AC“.

use crate::autocorrect::Fix;
use crate::engine::{always, cmd, str_param, CommandSpec};
use serde_json::json;

/// So viele Stellen hat eine Nummer höchstens
const DIGITS: usize = 6;

/// Zeichen zu einer Nummer in hexadezimaler Schreibweise; Steuerzeichen gibt es nicht.
fn sign(code: &str) -> Option<char> {
    let code = code.strip_prefix("U+").or_else(|| code.strip_prefix("u+")).unwrap_or(code);
    if code.is_empty() || code.len() > DIGITS || !code.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    u32::from_str_radix(code, 16).ok().and_then(char::from_u32).filter(|c| !c.is_control())
}

fn code(c: char) -> String {
    format!("{:04X}", c as u32)
}

/// Was die Taste vor der Schreibmarke `cursor` (Byte) ändert: eine Nummer mit mindestens zwei Stellen
/// in ihr Zeichen, sonst das Zeichen davor in seine Nummer.
pub fn before(text: &str, cursor: usize) -> Option<Fix> {
    let head = text.get(..cursor)?;
    let digits = head.bytes().rev().take(DIGITS).take_while(u8::is_ascii_hexdigit).count();
    let marked = |n: usize| head[..head.len() - n].ends_with("U+") || head[..head.len() - n].ends_with("u+");
    // die längste Folge, die ein Zeichen ergibt
    for n in (1..=digits).rev().filter(|&n| n > 1 || marked(n)) {
        let from = head.len() - n;
        if let Some(c) = sign(&head[from..]) {
            return Some(Fix { range: if marked(n) { from - 2 } else { from }..cursor, with: c.into() });
        }
    }
    let c = head.chars().next_back().filter(|c| !c.is_control())?;
    Some(Fix { range: cursor - c.len_utf8()..cursor, with: code(c) })
}

/// Dasselbe für ausgewählten Text: eine Nummer oder genau ein Zeichen.
pub fn swapped(text: &str) -> Option<String> {
    let mut c = text.chars();
    match (c.next(), c.next()) {
        (Some(one), None) if !one.is_control() => Some(code(one)),
        _ => sign(text).map(String::from),
    }
}

pub(crate) fn specs() -> Vec<CommandSpec> {
    vec![cmd!(query "inspect.charCode", "Zeichencode", [], None, "{text: Nummer wie 20AC oder ein Zeichen} – wie Alt+X in Word: die Nummer (Unicode, hexadezimal) wird zum Zeichen und das Zeichen zur Nummer; result", always, |_, p| {
        let text = str_param(p, "text").ok_or("`text` fehlt")?;
        Ok(json!({"result": swapped(text).ok_or("das ist weder die Nummer eines Zeichens noch ein einzelnes Zeichen")?}))
    })]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(text: &str) -> String {
        let mut t = text.to_string();
        if let Some(f) = before(text, text.len()) {
            t.replace_range(f.range, &f.with);
        }
        t
    }

    #[test]
    fn codes_and_signs_swap() {
        for (from, to) in [("20AC", "€"), ("Preis 5 20ac", "Preis 5 €"), ("€", "20AC"), ("U+1F600", "😀"), ("😀", "1F600"), ("xU+A9", "x©"), ("ß", "00DF"), ("g", "0067"), ("a", "0061")] {
            assert_eq!(press(from), to, "{from}");
        }
        assert_eq!(before("", 0), None);
        assert_eq!(before("ä", 1), None, "mitten in einem Zeichen");
        assert_eq!(swapped("2192").as_deref(), Some("→"));
        assert_eq!(swapped("→").as_deref(), Some("2192"));
        assert_eq!((swapped("0007"), swapped("Wort"), swapped("D800")), (None, None, None));
    }
}
