//! Was nicht ins Protokoll gehört: Kennwörter nie, Texte aus Mindmaps nur auf Wunsch, der
//! Benutzername im Pfad nie. Zeilenumbrüche und Steuerzeichen werden sichtbar gemacht, damit kein
//! eingefügter Text eine Zeile des Protokolls vortäuschen kann.

use crate::i18n::trf;
use serde_json::Value;

/// längste Zeile (ein Aufrufstapel ist länger als alles andere)
const MAX_LINE: usize = 8000;
/// längster einzelner Text, wenn Texte mitgeschrieben werden
const MAX_TEXT: usize = 200;

/// Parameter, in denen steht, was jemand geschrieben hat.
const CONTENT: &[&str] = &[
    "text", "newText", "oldText", "title", "name", "to", "label", "note", "notes", "quote", "author", "find", "replace", "with", "query", "value", "fields", "cells", "rows", "cols", "csv", "header", "footer", "watermark", "description", "tag", "tags", "tex",
    "formula", "words", "link", "url", "resource", "owner", "summary", "callout", "steps", "autor", "titel",
];
const SECRET: &[&str] = &["password", "kennwort"];

fn cut(s: &str, max: usize) -> String {
    match s.char_indices().nth(max) {
        Some((i, _)) => format!("{}…", &s[..i]),
        None => s.to_string(),
    }
}

/// Platzhalter für einen Text, der nicht mitgeschrieben wird.
pub(crate) fn hidden(s: &str) -> String {
    trf("‹{} Zeichen›", &[&s.chars().count()])
}

fn text(key: &str, s: &str, content: bool) -> String {
    if SECRET.contains(&key) {
        return "•••".into();
    }
    // eingebettete Bilder und Ähnliches
    if s.starts_with("data:") || s.len() > 20_000 {
        return hidden(s);
    }
    if content {
        return cut(s, MAX_TEXT);
    }
    let path = matches!(key, "path" | "file" | "dir" | "files");
    // Kennungen, Farben, Datumsangaben: ohne Leerzeichen und kurz
    let plain = s.len() <= 32 && s.chars().all(|c| c.is_ascii_alphanumeric() || "-_#.,:/%+".contains(c));
    let plain = plain || (s.len() <= 25 && s.chars().all(|c| c.is_ascii_digit() || "-: T".contains(c)));
    if path || s.is_empty() || (plain && !CONTENT.contains(&key)) { s.to_string() } else { hidden(s) }
}

/// Parameter eines Befehls, wie sie im Protokoll stehen; `content` = mit Texten.
pub(crate) fn params(v: &Value, content: bool) -> Value {
    fn walk(key: &str, v: &Value, content: bool) -> Value {
        match v {
            Value::String(s) => Value::String(text(key, s, content)),
            Value::Array(a) => {
                let mut out: Vec<Value> = a.iter().take(20).map(|x| walk(key, x, content)).collect();
                if a.len() > 20 {
                    out.push(Value::String(format!("… {}", a.len())));
                }
                Value::Array(out)
            }
            // unter einem Inhalt ist auch jedes Feld darin Inhalt (z. B. Felder des Schriftkopfs)
            Value::Object(o) => Value::Object(o.iter().map(|(k, x)| (k.clone(), walk(if CONTENT.contains(&key) && !SECRET.contains(&k.as_str()) { key } else { k }, x, content))).collect()),
            other => other.clone(),
        }
    }
    walk("", v, content)
}

fn home() -> Option<&'static str> {
    static HOME: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
    HOME.get_or_init(|| std::env::var("HOME").or_else(|_| std::env::var("USERPROFILE")).ok().filter(|h| h.len() > 3)).as_deref()
}

/// Eine Zeile, wie sie in die Datei darf.
pub(crate) fn scrub(s: &str) -> String {
    let s = cut(s, MAX_LINE);
    let s = match home() {
        // in JSON stehen Windows-Pfade mit doppelten Schrägstrichen
        Some(h) => s.replace(&h.replace('\\', "\\\\"), "~").replace(h, "~"),
        None => s,
    };
    let mut out = String::with_capacity(s.len());
    for c in s.trim_end().chars() {
        match c {
            '\n' => out.push('⏎'),
            '\r' => {}
            '\t' => out.push(' '),
            // auch die unsichtbaren Zeichen, die Schreibrichtung oder Zeile wechseln
            c if c.is_control() || matches!(c, '\u{2028}' | '\u{2029}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}') => out.push('�'),
            c => out.push(c),
        }
    }
    out
}
