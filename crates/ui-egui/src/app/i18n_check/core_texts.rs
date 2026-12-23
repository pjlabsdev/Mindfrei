//! Meldungen des Kerns stehen im Quelltext auf Deutsch und werden erst beim Anzeigen übersetzt.
//! Hier wird jede eingesammelt und in jeder Sprache nachgeschlagen.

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

#[test]
fn core_messages_are_translated() {
    fn walk(dir: &std::path::Path, out: &mut std::collections::BTreeMap<String, String>) {
        for p in std::fs::read_dir(dir).unwrap().flatten().map(|e| e.path()) {
            if p.is_dir() {
                walk(&p, out);
            } else if p.extension().is_some_and(|e| e == "rs") && !p.to_string_lossy().contains("test") {
                let place = p.file_name().unwrap_or_default().to_string_lossy().to_string();
                // unter Windows stehen im Quelltext andere Zeilenenden
                let text = std::fs::read_to_string(&p).unwrap().replace("\r\n", "\n");
                out.extend(messages(&text).into_iter().map(|m| (m, place.clone())));
                // Gründe für Befehle ohne Wirkung zeigt das Protokoll des Entwicklermodus
                if place == "reasons.rs" {
                    let text = text.split("mod tests {").next().unwrap_or_default();
                    out.extend(text.match_indices("=> ").filter_map(|(i, m)| literal(&text[i + m.len()..])).map(|m| (m, place.clone())));
                }
            }
        }
    }
    let mut all = std::collections::BTreeMap::new();
    walk(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../core/src"), &mut all);
    all.retain(|m, _| m.chars().any(char::is_alphabetic) && !about_parameters(m));
    assert!(all.len() > 200, "nur {} Meldungen gefunden", all.len());
    let mut missing = Vec::new();
    for l in crate::i18n::languages().iter().filter(|l| l.code != "de") {
        missing.extend(all.iter().filter(|(m, _)| !l.covers(m)).map(|(m, place)| format!("{}: {m:?} ({place})", l.code)));
    }
    assert!(missing.is_empty(), "{} Meldungen ohne Übersetzung:\n{}", missing.len(), missing.join("\n"));
}

#[test]
fn literals_are_read() {
    assert_eq!(literal("format!(\"Seite {n} von {:.1}\", x)").as_deref(), Some("Seite {} von {}"));
    assert_eq!(literal(" \"„{“ ohne „}“\".into()").as_deref(), Some("„{“ ohne „}“"));
    assert_eq!(messages("x.map_err(|e| format!(\"a: {e}\")); return Err(\"b\".into())"), ["b", "a: {}"]);
}
