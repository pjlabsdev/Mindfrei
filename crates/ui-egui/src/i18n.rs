//! Sprache der Oberfläche. Schlüssel sind die deutschen Texte, Kataloge liegen in
//! `assets/i18n/<code>.tsv` (Spalten: Deutsch, Übersetzung; `\n` = Zeilenumbruch).
//! Fehlt eine Übersetzung, erscheint der deutsche Text (wie in den Crafting Apps).

use std::collections::HashMap;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum Language {
    #[default]
    De,
    En,
}

impl Language {
    pub const ALL: [Language; 2] = [Language::De, Language::En];
    pub fn name(self) -> &'static str {
        match self {
            Language::De => "Deutsch",
            Language::En => "English",
        }
    }
    pub fn code(self) -> &'static str {
        match self {
            Language::De => "de",
            Language::En => "en",
        }
    }
}

static CURRENT: AtomicU8 = AtomicU8::new(0);

pub fn set(l: Language) {
    CURRENT.store(l as u8, Ordering::Relaxed);
}

pub fn get() -> Language {
    if CURRENT.load(Ordering::Relaxed) == 1 { Language::En } else { Language::De }
}

fn parse(src: &'static str) -> HashMap<String, &'static str> {
    let mut m = HashMap::new();
    for line in src.lines() {
        if line.starts_with('#') || line.trim().is_empty() {
            continue;
        }
        if let Some((k, v)) = line.split_once('\t') {
            let v: &'static str = Box::leak(v.replace("\\n", "\n").into_boxed_str());
            m.insert(k.replace("\\n", "\n"), v);
        }
    }
    m
}

fn english() -> &'static HashMap<String, &'static str> {
    static EN: OnceLock<HashMap<String, &'static str>> = OnceLock::new();
    EN.get_or_init(|| parse(include_str!("../../../assets/i18n/en.tsv")))
}

/// Übersetzt einen deutschen Oberflächentext in die gewählte Sprache.
pub fn tr(s: &str) -> &str {
    match get() {
        Language::De => s,
        Language::En => english().get(s).copied().unwrap_or(s),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog() {
        assert!(english().len() > 250);
        assert_eq!(english().get("Rück-\ngängig").copied(), Some("Undo"));
    }
}
