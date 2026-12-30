//! Sprache einer Ausgabe: worin Word, PowerPoint und der Browser die Texte prüfen und vorlesen, und
//! wie die Bezeichnungen darin heißen, die Mindfrei selbst schreibt.

use std::cell::RefCell;
use std::sync::OnceLock;

thread_local! {
    /// Sprache der Rechtschreibprüfung in der laufenden App; auf der Kommandozeile leer.
    static CHOSEN: RefCell<String> = const { RefCell::new(String::new()) };
}

/// Meldet die Sprache der Prüfung (`de_AT`, `en`, …) für die nächsten Ausgaben dieses Threads.
pub fn set_language(lang: &str) {
    CHOSEN.with_borrow_mut(|c| {
        if c != lang {
            *c = lang.to_string();
        }
    });
}

/// Sprachkennung für Ausgaben, wie Office sie kennt: `de-AT`, `en-US`.
pub(crate) fn language() -> String {
    CHOSEN.with_borrow(|c| tag(c)).or_else(|| tag(&crate::spell::default_lang())).unwrap_or_else(|| "de-DE".into())
}

/// `de_AT.UTF-8` wird `de-AT`; ohne Land steht das übliche dabei. Was keine Sprache ist („C.UTF-8“), ergibt nichts.
fn tag(lang: &str) -> Option<String> {
    let mut parts = lang.split(['.', '@']).next()?.split(['_', '-']);
    let base = parts.next()?.to_lowercase();
    if !(2..=3).contains(&base.len()) || !base.bytes().all(|b| b.is_ascii_lowercase()) {
        return None;
    }
    // zwischen Sprache und Land kann eine Schrift oder Schreibweise stehen (`sr_Latn_RS`, `de_DE_frami`)
    let land = parts.find(|p| p.len() == 2 && p.bytes().all(|b| b.is_ascii_alphabetic())).map(str::to_uppercase);
    let usual = || match base.as_str() {
        "en" => Some("US".to_string()),
        "pt" => Some("BR".into()),
        "cs" => Some("CZ".into()),
        "da" => Some("DK".into()),
        "sv" => Some("SE".into()),
        "de" | "es" | "fr" | "it" | "nl" | "pl" | "hu" => Some(base.to_uppercase()),
        _ => None,
    };
    Some(land.or_else(usual).map_or(base.clone(), |l| format!("{base}-{l}")))
}

/// Übersetzung der Bezeichnungen (`word`) und Schreibweise eines Datums JJJJ-MM-TT (`date`).
pub struct Words {
    pub word: fn(&str) -> String,
    pub date: fn(&str) -> String,
}

static WORDS: OnceLock<Words> = OnceLock::new();

/// Der Kern kennt keine Übersetzungen; die Oberfläche meldet ihre wie den Zeichenkern an. Ohne sie bleibt es bei Deutsch.
pub fn set_words(w: Words) {
    let _ = WORDS.set(w);
}

/// Bezeichnung in der Sprache der Oberfläche.
pub(crate) fn word(s: &str) -> String {
    WORDS.get().map_or_else(|| s.to_string(), |w| (w.word)(s))
}

/// JJJJ-MM-TT, wie es die Sprache der Oberfläche schreibt.
pub(crate) fn date(iso: &str) -> String {
    if let Some(w) = WORDS.get() {
        return (w.date)(iso);
    }
    let p: Vec<&str> = iso.split('-').collect();
    if let [y, m, d] = p[..] { format!("{d}.{m}.{y}") } else { iso.to_string() }
}

/// Bezeichnungen, die der Import im eigenen Export wiederfindet, auf Deutsch, Englisch, Spanisch, Französisch und Portugiesisch.
pub const NAMES: [[&str; 5]; 7] = [
    ["Start", "Start", "Inicio", "Début", "Início"],
    ["Ende", "End", "Fin", "Fin", "Término"],
    ["Verantwortlich", "Owner", "Responsable", "Responsable", "Responsável"],
    ["Fortschritt", "Progress", "Progreso", "Avancement", "Progresso"],
    ["Tags", "Tags", "Etiquetas", "Étiquettes", "Etiquetas"],
    ["Kommentar", "Comment", "Comentario", "Commentaire", "Comentário"],
    ["Erstellt mit Mindfrei", "Created with Mindfrei", "Creado con Mindfrei", "Créé avec Mindfrei", "Criado com o Mindfrei"],
];

/// Der deutsche Name, unter dem Mindfrei die Angabe führt; `None`, wenn es keine der [`NAMES`] ist.
pub(crate) fn known(name: &str) -> Option<&'static str> {
    NAMES.iter().find(|n| n.contains(&name)).map(|n| n[0])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn languages_become_office_tags() {
        for (from, to) in [("de_AT.UTF-8", "de-AT"), ("de", "de-DE"), ("en", "en-US"), ("en-gb", "en-GB"), ("pt", "pt-BR"), ("de_DE_frami", "de-DE"), ("sr_Latn_RS", "sr-RS"), ("fi", "fi")] {
            assert_eq!(tag(from).as_deref(), Some(to), "{from}");
        }
        for none in ["", "C", "C.UTF-8", "POSIX", "1&<\""] {
            assert_eq!(tag(none), None, "{none}");
        }
    }
}
