//! Synonyme aus Wortschätzen im Format von MyThes, wie LibreOffice sie benutzt (`th_de_DE_v2.dat`).
//! Gesucht wird, wo auch die Wörterbücher liegen, dazu im eigenen Ordner, in den die Oberfläche
//! einen heruntergeladenen Wortschatz legt.

use super::{dictionary_dirs, lang_param, str_param, PERSONAL};
use crate::engine::{always, CommandSpec};
use serde_json::json;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// Ein Vorschlag, dazu ein Vermerk wie „ugs.“ (umgangssprachlich).
#[derive(Clone, Debug, PartialEq)]
pub struct Synonym {
    pub word: String,
    pub note: String,
}

/// Größer ist kein echter Wortschatz (der deutsche hat 32 MB).
const MAX_BYTES: u64 = 128 * 1024 * 1024;
/// Vermerke für Oberbegriffe: Sie kommen nach den gleichbedeutenden Wörtern.
const WIDER: [&str; 2] = ["Oberbegriff", "generic term"];
/// Vermerke, die niemandem etwas sagen
const SILENT: [&str; 1] = ["Hauptform"];

/// Ordner für heruntergeladene Wortschätze: neben dem eigenen Wörterbuch, ohne Oberfläche im
/// üblichen Datenordner.
pub fn own_dir() -> Option<PathBuf> {
    let base = PERSONAL.get().and_then(|p| p.parent()).map(Path::to_path_buf).or_else(crate::portable::app_data_dir);
    base.map(|p| p.join("Synonyme"))
}

/// Sprache aus einem Dateinamen wie `th_de_DE_v2.dat` oder `thes_fr.dat`.
fn lang_of(p: &Path) -> Option<String> {
    let name = p.file_name()?.to_str()?.strip_suffix(".dat")?;
    let lang = name.strip_prefix("thes_").or_else(|| name.strip_prefix("th_"))?;
    let lang = lang.strip_suffix("_v2").unwrap_or(lang);
    (!lang.is_empty()).then(|| lang.to_string())
}

/// Alle Wortschätze auf dem Rechner: Sprache und Datei.
pub fn available() -> Vec<(String, PathBuf)> {
    let system = ["/usr/share/mythes", "/usr/share/myspell/dicts", "/usr/local/share/mythes"].map(PathBuf::from);
    let mut out: Vec<(String, PathBuf)> = Vec::new();
    for dir in own_dir().into_iter().chain(dictionary_dirs()).chain(system) {
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        let mut files: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
        files.sort();
        for p in files {
            if let Some(lang) = lang_of(&p).filter(|l| !out.iter().any(|o| o.0 == *l)) {
                out.push((lang, p));
            }
        }
    }
    out
}

/// Wortschatz für eine Sprache wie `de_AT`: genau, sonst dieselbe Grundsprache.
pub fn source(lang: &str) -> Option<PathBuf> {
    let want = lang.split('.').next().unwrap_or("").replace('-', "_");
    let base = |l: &str| l.split('_').next().unwrap_or("").to_lowercase();
    let all = available();
    let hit = all.iter().find(|a| a.0.eq_ignore_ascii_case(&want)).or_else(|| all.iter().find(|a| base(&a.0) == base(&want)));
    hit.map(|a| a.1.clone())
}

/// Dateien bleiben nach dem ersten Lesen im Speicher.
fn load(p: &Path) -> Result<Arc<String>, String> {
    static READ: Mutex<Option<HashMap<PathBuf, Arc<String>>>> = Mutex::new(None);
    let mut read = READ.lock().unwrap_or_else(|e| e.into_inner());
    let read = read.get_or_insert_default();
    if let Some(t) = read.get(p) {
        return Ok(t.clone());
    }
    if std::fs::metadata(p).map_err(|e| crate::disk::failed(p, &e))?.len() > MAX_BYTES {
        return Err("Der Wortschatz ist zu groß".into());
    }
    let bytes = crate::disk::read(p).map_err(|e| crate::disk::failed(p, &e))?;
    let text = Arc::new(String::from_utf8(bytes).unwrap_or_else(|e| e.into_bytes().iter().map(|&b| char::from(b)).collect()));
    read.insert(p.to_path_buf(), text.clone());
    Ok(text)
}

/// Bedeutungen eines Eintrags; leer, wenn das Wort fehlt.
fn entry(text: &str, word: &str) -> Vec<Vec<Synonym>> {
    let Some(at) = text.find(&format!("\n{word}|")) else { return Vec::new() };
    let mut lines = text[at + 1..].lines();
    let count = lines.next().and_then(|l| l.rsplit('|').next()).and_then(|n| n.trim().parse::<usize>().ok()).unwrap_or(0);
    let mut out = Vec::new();
    for line in lines.take(count.min(100)) {
        let (mut same, mut wider) = (Vec::new(), Vec::new());
        for s in line.split('|').skip(1) {
            let (mut w, mut notes) = (s.trim(), Vec::new());
            while let Some((head, note)) = w.strip_suffix(')').and_then(|w| w.rsplit_once('(')).filter(|h| h.0.ends_with(' ') && !h.0.trim().is_empty()) {
                notes.insert(0, note.trim());
                w = head.trim();
            }
            // Zusätze im Wort („(sich) beeilen“, „behänd(e)“) ließen sich nicht so einsetzen
            if w.is_empty() || w.contains(['(', ')', '…']) || w.ends_with("...") || notes.contains(&"antonym") || w.eq_ignore_ascii_case(word) {
                continue;
            }
            let list = if notes.iter().any(|n| WIDER.contains(n)) { &mut wider } else { &mut same };
            notes.retain(|n| !SILENT.contains(n) && !WIDER.contains(n));
            list.push(Synonym { word: w.to_string(), note: notes.join(", ") });
        }
        same.append(&mut wider);
        if !same.is_empty() {
            out.push(same);
        }
    }
    out
}

/// Formen, unter denen ein Wort stehen kann: wie geschrieben, klein, ohne häufige Endungen.
fn forms(word: &str) -> Vec<String> {
    let low = word.to_lowercase();
    let mut out = vec![low.clone()];
    if low != word {
        out.push(word.to_string());
    }
    for end in ["es", "en", "er", "em", "e", "s", "n"] {
        if let Some(stem) = low.strip_suffix(end).filter(|s| s.chars().count() >= 3) {
            out.push(stem.to_string());
        }
    }
    // Mehrzahl mit Umlaut: „Häuser“ steht unter „Haus“
    let plain: Vec<String> = out.iter().map(|f| f.replace('ä', "a").replace('ö', "o").replace('ü', "u")).filter(|f| !out.contains(f)).collect();
    out.extend(plain);
    out
}

/// Synonyme eines Worts, je Bedeutung eine Liste. `Err`, wenn es für die Sprache keinen Wortschatz gibt.
pub fn find(lang: &str, word: &str) -> Result<Vec<Vec<Synonym>>, String> {
    let file = source(lang).ok_or_else(|| format!("Kein Wortschatz mit Synonymen für „{lang}“ gefunden"))?;
    let text = load(&file)?;
    let word = word.trim();
    if word.is_empty() || word.contains(['\n', '|']) {
        return Ok(Vec::new());
    }
    let mut found = forms(word).iter().map(|f| entry(&text, f)).find(|e| !e.is_empty()).unwrap_or_default();
    // im Deutschen steht die Großschreibung schon richtig im Wortschatz
    if !lang.starts_with("de") && word.chars().next().is_some_and(char::is_uppercase) {
        for s in found.iter_mut().flatten() {
            let mut c = s.word.chars();
            s.word = c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default();
        }
    }
    for list in &mut found {
        let mut seen: Vec<String> = Vec::new();
        list.retain(|s| s.word != word && !seen.contains(&s.word) && {
            seen.push(s.word.clone());
            true
        });
    }
    found.retain(|l| !l.is_empty());
    Ok(found)
}

pub(super) fn spec() -> CommandSpec {
    CommandSpec {
        id: "spell.synonyms",
        label: "Synonyme",
        menu: &["Überprüfen", "Rechtschreibung"],
        shortcut: None,
        params: "{word: string, lang?: string (z. B. de, en_US; sonst Sprache der Umgebung)} – Synonyme aus einem Wortschatz auf diesem Rechner (LibreOffice, mythes): {word, meanings: [[{word, note}]]}; Einsetzen mit spell.replace",
        enabled: always,
        undoable: false,
        run: |_, p| {
            let word = str_param(p, "word").ok_or("word fehlt")?;
            let found = find(&lang_param(p), word)?;
            let list: Vec<Vec<_>> = found.iter().map(|m| m.iter().map(|s| json!({"word": s.word, "note": s.note})).collect()).collect();
            Ok(json!({"word": word, "meanings": list}))
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DE: &str = "UTF-8\nhaus|2\n-|Haus (Hauptform)|Heim|Bude (ugs.)|Gebäude (Oberbegriff)|(kleines) Haus|Häusl(e)|Bau (geh.) (veraltet)\n-|Familie|Sippe\nhausen|1\n-|wohnen\n";

    fn words(m: &[Synonym]) -> Vec<&str> {
        m.iter().map(|s| s.word.as_str()).collect()
    }

    #[test]
    fn an_entry_keeps_its_meanings_and_notes() {
        let e = entry(DE, "haus");
        assert_eq!(e.len(), 2);
        assert_eq!(words(&e[0]), ["Heim", "Bude", "Bau", "Gebäude"]);
        assert_eq!((e[0][1].note.as_str(), e[0][2].note.as_str(), e[0][3].note.as_str()), ("ugs.", "geh., veraltet", ""));
        assert!(entry(DE, "hau").is_empty());
        // Anzahl passt nicht zur Datei: was da ist, zählt
        assert_eq!(entry("UTF-8\na|9\n-|b", "a").len(), 1);
        assert!(entry("UTF-8\na|x", "a").is_empty());
    }

    #[test]
    fn file_names_tell_the_language() {
        let l = |n: &str| lang_of(Path::new(n));
        assert_eq!(l("th_de_DE_v2.dat").as_deref(), Some("de_DE"));
        assert_eq!(l("thes_fr.dat").as_deref(), Some("fr"));
        assert_eq!((l("th_de_DE_v2.idx"), l("de_DE.dic"), l("th_.dat")), (None, None, None));
    }

    #[test]
    fn a_folder_with_a_thesaurus_is_used() {
        let dir = std::env::temp_dir().join(format!("mindfrei-synonyme-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        // eine Sprache, die auf keinem Testrechner liegt; die Datei ist nicht UTF-8
        std::fs::write(dir.join("th_qq_QQ.dat"), b"ISO8859-1\ncasa|1\n-|habit\xe1culo|casa|hogar|hogar\n").unwrap();
        let text = load(&dir.join("th_qq_QQ.dat")).unwrap();
        assert_eq!(words(&entry(&text, "casa")[0]), ["habitáculo", "hogar", "hogar"]);
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(find("qx", "casa").is_err());
        assert_eq!(forms("Häusern")[..2], ["häusern", "Häusern"]);
        assert!(forms("Häuser").contains(&"haus".to_string()));
    }
}
