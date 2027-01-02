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

/// Meldung der Statusleiste: Was in Anführungszeichen steht, ist meist ein eigener Name (Vorlage,
/// Ansicht, kopierter Wert) und steht ohne „mit Texten“ nur als Länge im Protokoll.
pub(crate) fn message(s: &str, content: bool) -> String {
    if content {
        return s.to_string();
    }
    let mut out = String::new();
    let mut rest = s;
    while let Some((i, open)) = rest.char_indices().find(|(_, c)| matches!(c, '„' | '“' | '«')) {
        let close = match open {
            '„' => '“',
            '“' => '”',
            _ => '»',
        };
        let from = i + open.len_utf8();
        let Some(len) = rest[from..].rfind(close) else { break };
        out.push_str(&rest[..from]);
        out.push_str(&hidden(&rest[from..from + len]));
        out.push(close);
        rest = &rest[from + len + close.len_utf8()..];
    }
    out + rest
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

/// Benutzerordner (auch fremde) als `~`, den Benutzernamen in anderen Pfaden als `…`; Zeilen bleiben.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn anonymous(s: &str) -> String {
    let mut s = match home() {
        Some(h) => s.replace(&h.replace('\\', "\\\\"), "~").replace(h, "~"),
        None => s.to_string(),
    };
    for (root, sep) in [("/Users/", '/'), ("/home/", '/'), (":\\Users\\", '\\'), (":\\\\Users\\\\", '\\'), (":/Users/", '/')] {
        let mut from = 0;
        while let Some(at) = s[from..].find(root).map(|i| i + from) {
            let name = at + root.len();
            let end = s[name..].find([sep, '/', '"', '\'', '\n', '“', '”', '«', '»']).map_or(s.len(), |i| i + name);
            // der Laufwerksbuchstabe gehört dazu
            let start = if root.starts_with(':') { s[..at].char_indices().next_back().map_or(at, |(i, _)| i) } else { at };
            s.replace_range(start..end, "~");
            from = start + 1;
        }
    }
    static USER: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
    let user = USER.get_or_init(|| std::env::var("USER").or_else(|_| std::env::var("USERNAME")).ok().filter(|u| u.chars().count() > 2));
    if let Some(u) = user {
        for sep in ['/', '\\'] {
            s = s.replace(&format!("{sep}{u}{sep}"), &format!("{sep}…{sep}"));
        }
    }
    s
}

/// Eine Meldung ohne Ordner und Dateinamen: Von jedem vollen Pfad bleibt nur die Endung.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn without_paths(s: &str) -> String {
    let s = anonymous(s);
    let mut out = String::with_capacity(s.len());
    let mut rest = s.as_str();
    let mut before = ' ';
    while let Some(c) = rest.chars().next() {
        let drive = c.is_ascii_alphabetic() && rest[1..].starts_with([':']) && rest[2..].starts_with(['/', '\\']);
        let starts = rest.starts_with("~/") || rest.starts_with("~\\") || rest.starts_with("\\\\") || drive || (c == '/' && rest[1..].starts_with(char::is_alphanumeric));
        if starts && !before.is_alphanumeric() && !matches!(before, '/' | '.' | ':' | '~') {
            let quote = rest.find(['"', '\n', '“', '”', '«', '»', '\'']).unwrap_or(rest.len());
            let end = [": ", " (", ", "].iter().filter_map(|e| rest[..quote].find(e)).min().unwrap_or(quote);
            let path = &rest[..end];
            out += "<...>";
            if let Some((_, ext)) = path.rsplit_once('.').filter(|(_, e)| (1..=5).contains(&e.len()) && e.chars().all(|c| c.is_ascii_alphanumeric())) {
                out.push('.');
                out.push_str(ext);
            }
            rest = &rest[end..];
            before = ' ';
            continue;
        }
        out.push(c);
        before = c;
        rest = &rest[c.len_utf8()..];
    }
    out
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

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;

    #[test]
    fn a_report_names_no_user() {
        let s = "0: x\n at /Users/ada lovelace/Code/a.rs:3\n at /home/bo/b.rs C:\\Users\\Ada L\\c.rs \"D:\\\\Users\\\\Ada\\\\d\" /Users/ada";
        assert_eq!(anonymous(s), "0: x\n at ~/Code/a.rs:3\n at ~/b.rs ~\\c.rs \"~\\\\d\" ~");
        if let Some(h) = home() {
            assert_eq!(anonymous(&format!("in {h}/Plan.mm\n")), "in ~/Plan.mm\n");
        }
    }

    #[test]
    fn a_message_keeps_only_the_kind_of_a_file() {
        for (from, to) in [
            ("open \"/Users/ada/Kunde Meier/Plan.mm\": denied", "open \"<...>.mm\": denied"),
            ("/Volumes/Büro/Kunde Meier/Plan.mm: weg", "<...>.mm: weg"),
            ("„C:\\Daten\\Ä.mm“ und \\\\server\\x", "„<...>.mm“ und <...>"),
            ("index 3 / 4, a/b, crates/ui/x.rs, https://a.de/b, ä", "index 3 / 4, a/b, crates/ui/x.rs, https://a.de/b, ä"),
        ] {
            assert_eq!(without_paths(from), to);
        }
    }
}
