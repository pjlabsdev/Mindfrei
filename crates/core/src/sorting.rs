//! Alphabetisch ordnen, wie man es im Wörterbuch und im Dateifenster erwartet: Ä steht bei A, Groß- und
//! Kleinschreibung zählen nur bei sonst Gleichem, und Zahlen ordnen nach ihrem Wert („Punkt 2“ vor
//! „Punkt 10“, „1.9“ vor „1.10“).

use std::cmp::Ordering;

/// Buchstabe ohne Zeichen darüber oder darunter, wie ihn Wörterbücher einordnen.
fn plain(c: char) -> &'static str {
    match c {
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'ā' | 'ă' | 'ą' => "a",
        'æ' => "ae",
        'ç' | 'ć' | 'ĉ' | 'ċ' | 'č' => "c",
        'ď' | 'đ' | 'ð' => "d",
        'è' | 'é' | 'ê' | 'ë' | 'ē' | 'ĕ' | 'ė' | 'ę' | 'ě' => "e",
        'ĝ' | 'ğ' | 'ġ' | 'ģ' => "g",
        'ĥ' | 'ħ' => "h",
        'ì' | 'í' | 'î' | 'ï' | 'ĩ' | 'ī' | 'ĭ' | 'į' | 'ı' => "i",
        'ĵ' => "j",
        'ķ' => "k",
        'ĺ' | 'ļ' | 'ľ' | 'ŀ' | 'ł' => "l",
        'ñ' | 'ń' | 'ņ' | 'ň' => "n",
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' | 'ō' | 'ŏ' | 'ő' => "o",
        'œ' => "oe",
        'ŕ' | 'ŗ' | 'ř' => "r",
        'ś' | 'ŝ' | 'ş' | 'š' | 'ș' => "s",
        'ß' => "ss",
        'ţ' | 'ť' | 'ŧ' | 'ț' => "t",
        'þ' => "th",
        'ù' | 'ú' | 'û' | 'ü' | 'ũ' | 'ū' | 'ŭ' | 'ů' | 'ű' | 'ų' => "u",
        'ŵ' => "w",
        'ý' | 'ÿ' | 'ŷ' => "y",
        'ź' | 'ż' | 'ž' => "z",
        _ => "",
    }
}

/// Ein Stück des Textes: eine ganze Zahl (Ziffern ohne führende Nullen) oder ein Zeichen.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Piece {
    /// Leerzeichen und Satzzeichen stehen vor allem anderen
    Mark(char),
    /// zuerst die Länge: so ordnen auch beliebig lange Zahlen nach ihrem Wert
    Number(usize, String),
    Letter(char),
}

fn pieces(text: &str) -> Vec<Piece> {
    let mut out = Vec::new();
    let mut rest = text.trim().chars().flat_map(char::to_lowercase).peekable();
    while let Some(c) = rest.next() {
        if c.is_ascii_digit() {
            let mut n = String::from(c);
            while let Some(d) = rest.next_if(char::is_ascii_digit) {
                n.push(d);
            }
            let n = n.trim_start_matches('0').to_string();
            out.push(Piece::Number(n.len(), n));
        } else if !c.is_alphanumeric() {
            out.push(Piece::Mark(c));
        } else {
            match plain(c) {
                "" => out.push(Piece::Letter(c)),
                s => out.extend(s.chars().map(Piece::Letter)),
            }
        }
    }
    out
}

/// Schlüssel zum Ordnen vieler Texte: jeder wird nur einmal zerlegt.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
pub struct Key(Vec<Piece>, String);

pub fn key(text: &str) -> Key {
    Key(pieces(text), text.to_lowercase())
}

pub fn compare(a: &str, b: &str) -> Ordering {
    key(a).cmp(&key(b))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_by_value_and_umlauts_in_place() {
        let sorted = |list: &[&str]| {
            let mut v: Vec<String> = list.iter().map(|s| s.to_string()).collect();
            v.sort_by_key(|t| key(t));
            v
        };
        assert_eq!(sorted(&["Punkt 10", "punkt 2", "Punkt 1", "Punkt 02a"]), ["Punkt 1", "punkt 2", "Punkt 02a", "Punkt 10"]);
        assert_eq!(sorted(&["Zebra", "Ärger", "Apfel", "arg", "Öl", "Ofen"]), ["Apfel", "arg", "Ärger", "Ofen", "Öl", "Zebra"]);
        assert_eq!(sorted(&["1.10 Ende", "1.9 Mitte", "10", "9"]), ["1.9 Mitte", "1.10 Ende", "9", "10"]);
        assert_eq!(sorted(&["Straße 2", "Strasse 1", "Haus tür", "Haus", "Hausbau"]), ["Haus", "Haus tür", "Hausbau", "Strasse 1", "Straße 2"]);
        // länger, als eine Zahl im Rechner sein darf
        assert_eq!(compare(&"9".repeat(60), &format!("1{}", "0".repeat(60))), Ordering::Less);
        assert_eq!(compare("a", "a"), Ordering::Equal);
    }
}
