//! Meldungen des Kerns stehen im Quelltext auf Deutsch und werden erst beim Anzeigen übersetzt;
//! was nur im Protokoll des Entwicklermodus steht, zeigt keine Fläche. Hier wird jeder dieser Texte
//! eingesammelt und in jeder Sprache nachgeschlagen.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Steht vor einer Fehlermeldung.
const MARKS: [&str; 4] = ["Err(", "ok_or(", "ok_or_else(||", "map_err(|"];

/// Der Text direkt am Anfang von `s`, auch in `format!(…)`; aus `{name}` wird `{}`.
fn literal(s: &str) -> Option<String> {
    let s = s.trim_start();
    let s = s.strip_prefix("format!(").unwrap_or(s).trim_start().strip_prefix('"')?;
    let mut out = String::new();
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => return Some(out),
            '\\' => match chars.next()? {
                'n' => out.push('\n'),
                '\n' => return None,
                c => out.push(c),
            },
            '{' => {
                let inner: String = chars.clone().take_while(|c| c.is_alphanumeric() || "_:.?".contains(*c)).collect();
                out.push('{');
                if chars.clone().nth(inner.chars().count()) == Some('}') {
                    chars.by_ref().take(inner.chars().count()).for_each(drop);
                }
            }
            c => out.push(c),
        }
    }
    None
}

/// Alle Fehlermeldungen einer Quelldatei.
fn messages(text: &str) -> Vec<String> {
    let text = text.split("#[cfg(test)]\nmod ").next().unwrap_or_default();
    let mut out = Vec::new();
    for mark in MARKS {
        for (i, _) in text.match_indices(mark) {
            let mut rest = &text[i + mark.len()..];
            if mark.ends_with("(|") {
                let Some((_, body)) = rest.split_once('|') else { continue };
                rest = body;
            }
            out.extend(literal(rest));
        }
    }
    out
}

/// Falsche Angaben in Skripten und Makros: Die Oberfläche schickt nur gültige.
fn about_parameters(m: &str) -> bool {
    let named = m.split_once(": ").is_some_and(|(k, _)| k.chars().all(|c| c.is_ascii_alphanumeric()) && k.starts_with(|c: char| c.is_ascii_lowercase()));
    named || m.contains('`') || ["unbekannte ", "unbekannter ", "unbekanntes "].iter().any(|w| m.starts_with(w))
}

/// Datei oder alle Dateien eines Ordners ohne Tests: Dateiname und Quelltext.
fn sources(at: PathBuf, out: &mut Vec<(String, String)>) {
    if at.is_dir() {
        for e in std::fs::read_dir(at).unwrap().flatten() {
            sources(e.path(), out);
        }
    } else if at.extension().is_some_and(|e| e == "rs") && !at.to_string_lossy().contains("test") {
        // unter Windows stehen im Quelltext andere Zeilenenden
        let text = std::fs::read_to_string(&at).unwrap().replace("\r\n", "\n");
        out.push((at.file_name().unwrap_or_default().to_string_lossy().to_string(), text));
    }
}

/// `all`: Text und die Datei, in der er steht.
fn assert_translated(all: &BTreeMap<String, String>) {
    let mut missing = Vec::new();
    for l in crate::i18n::languages().iter().filter(|l| l.code != "de") {
        missing.extend(all.iter().filter(|(m, _)| !l.covers(m)).map(|(m, place)| format!("{}: {m:?} ({place})", l.code)));
    }
    assert!(missing.is_empty(), "{} Meldungen ohne Übersetzung:\n{}", missing.len(), missing.join("\n"));
}

#[test]
fn core_messages_are_translated() {
    let mut files = Vec::new();
    sources(Path::new(env!("CARGO_MANIFEST_DIR")).join("../core/src"), &mut files);
    let mut all = BTreeMap::new();
    for (place, text) in files {
        all.extend(messages(&text).into_iter().map(|m| (m, place.clone())));
        // Gründe für Befehle ohne Wirkung zeigt das Protokoll des Entwicklermodus
        if place == "reasons.rs" {
            let text = text.split("mod tests {").next().unwrap_or_default();
            all.extend(text.match_indices("=> ").filter_map(|(i, m)| literal(&text[i + m.len()..])).map(|m| (m, place.clone())));
        }
    }
    all.retain(|m, _| m.chars().any(char::is_alphabetic) && !about_parameters(m));
    assert!(all.len() > 200, "nur {} Meldungen gefunden", all.len());
    assert_translated(&all);
}

/// Die Übersetzung bekommen Texte, die an `tr` gehen; die übrigen sind an ihrem ersten Wort zu
/// erkennen: „Klick“ statt „pj_log“ oder „WARN“.
#[test]
fn log_texts_are_translated() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    for at in ["devlog.rs", "devlog", "app/devmode.rs", "app/devmode"] {
        sources(src.join(at), &mut files);
    }
    let word = |t: &str| {
        let mut c = t.chars();
        c.next().is_some_and(char::is_uppercase) && c.next().is_some_and(char::is_lowercase)
    };
    let mut all = BTreeMap::new();
    // Namen von Systemen bleiben, wie sie sind
    files.retain(|(place, _)| place != "machine.rs");
    for (place, text) in files {
        let given = ["tr(", "trf("].iter().flat_map(|mark| text.match_indices(mark)).filter_map(|(i, m)| literal(&text[i + m.len()..]));
        let named = text.match_indices('"').filter_map(|(i, _)| literal(&text[i..])).filter(|t| word(t));
        all.extend(given.chain(named).map(|t| (t, place.clone())));
    }
    // so nennen sich Balken, Karten und Zeilen, die zu einem Punkt gehören
    let mut app = Vec::new();
    sources(src.join("app"), &mut app);
    for (place, text) in app {
        for (i, m) in text.match_indices(".means(|") {
            let (rest, mut open) = (&text[i + m.len()..], 1);
            let end = rest.find(|c| {
                open += i32::from(c == '(') - i32::from(c == ')');
                open == 0
            });
            let name = &rest[..end.expect("Klammer zu")];
            let texts = name.match_indices('"').filter_map(|(i, _)| literal(&name[i..])).filter(|t| word(t));
            all.extend(texts.map(|t| (t, place.clone())));
        }
    }
    assert!(all.contains_key("Balken von Punkt {}"));
    assert!(all.len() > 120, "nur {} Texte gefunden", all.len());
    assert_translated(&all);
}

#[test]
fn literals_are_read() {
    assert_eq!(literal("format!(\"Seite {n} von {:.1}\", x)").as_deref(), Some("Seite {} von {}"));
    assert_eq!(literal(" \"„{“ ohne „}“\".into()").as_deref(), Some("„{“ ohne „}“"));
    assert_eq!(messages("x.map_err(|e| format!(\"a: {e}\")); return Err(\"b\".into())"), ["b", "a: {}"]);
}

/// Einzahl und Mehrzahl: beide Fassungen sind übersetzt.
#[test]
fn counted_texts_are_translated() {
    let mut files = Vec::new();
    sources(Path::new(env!("CARGO_MANIFEST_DIR")).join("src/app"), &mut files);
    let mut all = BTreeMap::new();
    for (place, text) in files {
        for (i, m) in text.match_indices("trn(") {
            let line = text[i + m.len()..].lines().next().unwrap_or_default();
            // „ids“ und Ähnliches steht für die Zahl selbst
            let texts = line.match_indices('"').filter_map(|(i, _)| literal(&line[i..])).filter(|t| t.starts_with("1 ") || t.starts_with("mit 1 ") || t.contains("{}"));
            all.extend(texts.map(|t| (t, place.clone())));
        }
    }
    assert!(all.len() > 15, "nur {} Texte gefunden", all.len());
    assert_translated(&all);
}
