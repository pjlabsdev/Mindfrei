//! Rechtschreibprüfung mit Hunspell-Wörterbüchern, die schon auf dem Rechner liegen
//! (Linux: /usr/share/hunspell, macOS: ~/Library/Spelling oder LibreOffice, Windows: LibreOffice).
//! Mindfrei liefert selbst kein Wörterbuch mit; eigene Wörter stehen in einer Textdatei,
//! deren Ort die Oberfläche mit [`set_personal_path`] festlegt.

use crate::engine::{always, str_param, CommandSpec};
use crate::model::{Map, NodeId};
use serde_json::{json, Value as Json};
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;

/// Wörter, die in dieser Datei nicht angestrichen werden (am Wurzelthema, durch Leerzeichen getrennt).
pub const P_IGNORE: &str = "MINDFREI_SPELL_IGNORE";

static PERSONAL: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

/// Datei mit eigenen Wörtern (ein Wort je Zeile). Ohne Aufruf gibt es kein eigenes Wörterbuch.
pub fn set_personal_path(p: PathBuf) {
    let _ = PERSONAL.set(p);
}

/// Ein gefundenes Wörterbuch: Sprachkürzel wie `de_AT` und die beiden Dateien.
#[derive(Clone, Debug, PartialEq)]
pub struct DictFile {
    pub lang: String,
    pub aff: PathBuf,
    pub dic: PathBuf,
}

/// Ordner, in denen nach `*.aff`/`*.dic` gesucht wird; `DICPATH` und `MINDFREI_DICT_PATH` zuerst.
pub fn dictionary_dirs() -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = Vec::new();
    for var in ["MINDFREI_DICT_PATH", "DICPATH"] {
        if let Some(s) = std::env::var_os(var) {
            v.extend(std::env::split_paths(&s));
        }
    }
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from);
    if let Some(h) = &home {
        v.push(h.join(".local/share/hunspell"));
        v.push(h.join("Library/Spelling"));
    }
    for d in ["/usr/share/hunspell", "/usr/share/myspell", "/usr/share/myspell/dicts", "/usr/local/share/hunspell", "/opt/homebrew/share/hunspell", "/Library/Spelling"] {
        v.push(PathBuf::from(d));
    }
    // LibreOffice bringt Wörterbücher als Erweiterungen mit (je Sprache ein Ordner dict-xx)
    let mut lo = vec![PathBuf::from("/Applications/LibreOffice.app/Contents/Resources/extensions"), PathBuf::from("/usr/lib/libreoffice/share/extensions")];
    for var in ["ProgramFiles", "ProgramFiles(x86)"] {
        if let Some(p) = std::env::var_os(var) {
            lo.push(PathBuf::from(p).join("LibreOffice/share/extensions"));
        }
    }
    if let Some(l) = std::env::var_os("LOCALAPPDATA") {
        v.push(PathBuf::from(l).join("Mindfrei/dict"));
    }
    for base in lo {
        if let Ok(rd) = std::fs::read_dir(&base) {
            let mut sub: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("dict"))).collect();
            sub.sort();
            v.extend(sub);
        }
    }
    v
}

/// Alle Wörterbücher auf dem Rechner, nach Sprache sortiert, jede Sprache einmal.
pub fn available() -> Vec<DictFile> {
    let mut out: Vec<DictFile> = Vec::new();
    for dir in dictionary_dirs() {
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        let mut files: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
        files.sort();
        for aff in files.into_iter().filter(|p| p.extension().is_some_and(|e| e == "aff")) {
            let dic = aff.with_extension("dic");
            let Some(lang) = aff.file_stem().and_then(|s| s.to_str()) else { continue };
            if dic.is_file() && !lang.starts_with("hyph") && !out.iter().any(|d| d.lang == lang) {
                out.push(DictFile { lang: lang.to_string(), aff, dic });
            }
        }
    }
    out.sort_by(|a, b| a.lang.cmp(&b.lang));
    out
}

/// Passendes Wörterbuch zu einer Sprache wie `de`, `de-AT` oder `de_AT.UTF-8`:
/// genau, sonst gleiche Grundsprache (de_DE vor anderen), sonst keins.
pub fn pick(lang: &str, dicts: &[DictFile]) -> Option<DictFile> {
    let want = lang.split('.').next().unwrap_or("").replace('-', "_");
    let base = want.split('_').next().unwrap_or("").to_lowercase();
    if base.is_empty() {
        return None;
    }
    if let Some(d) = dicts.iter().find(|d| d.lang.eq_ignore_ascii_case(&want)) {
        return Some(d.clone());
    }
    let same: Vec<&DictFile> = dicts.iter().filter(|d| d.lang.split(['_', '-']).next().is_some_and(|b| b.eq_ignore_ascii_case(&base))).collect();
    let main = format!("{base}_{}", base.to_uppercase());
    same.iter().find(|d| d.lang.eq_ignore_ascii_case(&main)).or(same.first()).map(|d| (*d).clone())
}

/// Sprache der Umgebung (LANG/LC_ALL), sonst Deutsch.
pub fn default_lang() -> String {
    ["LC_ALL", "LC_MESSAGES", "LANG"].iter().filter_map(|v| std::env::var(v).ok()).find(|v| !v.is_empty() && v != "C" && v != "POSIX").unwrap_or_else(|| "de".into())
}

/// Liest eine Wörterbuchdatei; ältere Wörterbücher sind in ISO-8859-1 gespeichert.
fn read_text(p: &std::path::Path) -> Option<String> {
    let bytes = std::fs::read(p).ok()?;
    Some(match String::from_utf8(bytes) {
        Ok(s) => s,
        Err(e) => e.into_bytes().into_iter().map(char::from).collect(),
    })
}

pub struct Speller {
    pub lang: String,
    dict: spellbook::Dictionary,
}

impl Speller {
    pub fn check(&self, word: &str) -> bool {
        self.dict.check(word)
    }
    pub fn suggest(&self, word: &str, max: usize) -> Vec<String> {
        let mut v = Vec::new();
        self.dict.suggest(word, &mut v);
        v.truncate(max);
        v
    }
}

thread_local! {
    static CACHE: RefCell<HashMap<String, Option<Rc<RefCell<Speller>>>>> = RefCell::new(HashMap::new());
}

/// Geladenes Wörterbuch für eine Sprache (einmal je Sprache gelesen) mit den eigenen Wörtern.
pub fn speller(lang: &str) -> Option<Rc<RefCell<Speller>>> {
    if let Some(s) = CACHE.with(|c| c.borrow().get(lang).cloned()) {
        return s;
    }
    let made = pick(lang, &available()).and_then(|d| {
        let aff = read_text(&d.aff)?;
        let dic = read_text(&d.dic)?;
        let mut dict = spellbook::Dictionary::new(&aff, &dic).ok()?;
        for w in personal_words() {
            let _ = dict.add(&w);
        }
        Some(Rc::new(RefCell::new(Speller { lang: d.lang, dict })))
    });
    CACHE.with(|c| c.borrow_mut().insert(lang.to_string(), made.clone()));
    made
}

fn personal_words() -> Vec<String> {
    PERSONAL.get().and_then(|p| std::fs::read_to_string(p).ok()).map(|s| s.lines().map(str::trim).filter(|l| !l.is_empty()).map(String::from).collect()).unwrap_or_default()
}

/// Nimmt ein Wort ins eigene Wörterbuch auf (Datei und alle geladenen Sprachen).
pub fn learn(word: &str) -> Result<(), String> {
    let w = word.trim();
    if w.is_empty() || w.contains(char::is_whitespace) {
        return Err("ein einzelnes Wort angeben".into());
    }
    if let Some(p) = PERSONAL.get() {
        let mut words = personal_words();
        if !words.iter().any(|x| x == w) {
            words.push(w.to_string());
            if let Some(dir) = p.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            std::fs::write(p, words.join("\n") + "\n").map_err(|e| format!("eigenes Wörterbuch: {e}"))?;
        }
    }
    CACHE.with(|c| {
        for s in c.borrow().values().flatten() {
            let _ = s.borrow_mut().dict.add(w);
        }
    });
    Ok(())
}

/// Wörter eines Textes mit Byte-Lage. Zahlen, Adressen und Wörter mit Ziffern bleiben außen vor;
/// Bindestrich-Wörter werden in ihre Teile zerlegt.
pub fn words(text: &str) -> Vec<(usize, &str)> {
    let mut out = Vec::new();
    for (start, token) in split_keep(text, |c: char| c.is_whitespace()) {
        if token.contains("://") || token.contains('@') || token.starts_with("www.") {
            continue;
        }
        for (s, w) in split_keep(token, |c: char| !(c.is_alphanumeric() || c == '\'' || c == '’')) {
            let w = w.trim_matches(|c| c == '\'' || c == '’');
            let s2 = s + token[s..].find(w).unwrap_or(0);
            if w.chars().count() < 2 || w.chars().any(|c| c.is_numeric()) {
                continue;
            }
            out.push((start + s2, w));
        }
    }
    out
}

fn split_keep(t: &str, sep: impl Fn(char) -> bool) -> Vec<(usize, &str)> {
    let mut v = Vec::new();
    let mut begin: Option<usize> = None;
    for (i, c) in t.char_indices() {
        if sep(c) {
            if let Some(b) = begin.take() {
                v.push((b, &t[b..i]));
            }
        } else if begin.is_none() {
            begin = Some(i);
        }
    }
    if let Some(b) = begin {
        v.push((b, &t[b..]));
    }
    v
}

/// Wörter, die die Datei selbst ignoriert.
pub fn ignored(map: &Map) -> Vec<String> {
    map.nodes[map.root].prop(P_IGNORE).map(|s| s.split_whitespace().map(String::from).collect()).unwrap_or_default()
}

/// Ist ein Wort falsch geschrieben? Wörter in Großbuchstaben (Abkürzungen) gelten als richtig.
pub fn wrong(sp: &Speller, ignore: &[String], w: &str) -> bool {
    if ignore.iter().any(|i| i == w) {
        return false;
    }
    let letters: Vec<char> = w.chars().filter(|c| c.is_alphabetic()).collect();
    if letters.len() > 1 && letters.iter().all(|c| c.is_uppercase()) {
        return false;
    }
    !sp.check(w)
}

/// Fundstelle: Punkt, Feld (text/note), Wort und Vorschläge.
pub fn check_map(map: &Map, sp: &Speller, notes: bool, suggestions: usize) -> Vec<Json> {
    let ignore = ignored(map);
    let mut out = Vec::new();
    for id in map.preorder() {
        let n = &map.nodes[id];
        let mut fields = vec![("text", n.text.as_str())];
        if notes {
            fields.push(("note", n.note.as_str()));
        }
        for (field, t) in fields {
            for (at, w) in words(t) {
                if wrong(sp, &ignore, w) {
                    out.push(json!({"id": id, "field": field, "at": at, "word": w, "suggestions": sp.suggest(w, suggestions)}));
                }
            }
        }
    }
    out
}

fn lang_param(p: &Json) -> String {
    str_param(p, "lang").map(String::from).unwrap_or_else(default_lang)
}

fn node_param(s: &crate::engine::Session, p: &Json) -> Result<NodeId, String> {
    match p.get("id").and_then(Json::as_u64) {
        Some(i) if (i as usize) < s.map.nodes.len() && s.map.nodes[i as usize].alive => Ok(i as usize),
        Some(_) => Err("keinen solchen Punkt".into()),
        None => Ok(s.sel),
    }
}

pub fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec {
            id: "spell.languages",
            label: "Wörterbücher auflisten",
            menu: &["Überprüfen", "Rechtschreibung"],
            shortcut: None,
            params: "{} – Hunspell-Wörterbücher auf diesem Rechner",
            enabled: always,
            undoable: false,
            run: |_, _| Ok(json!(available().iter().map(|d| json!({"lang": d.lang, "aff": d.aff.display().to_string()})).collect::<Vec<_>>())),
        },
        CommandSpec {
            id: "spell.check",
            label: "Rechtschreibung prüfen",
            menu: &["Überprüfen", "Rechtschreibung"],
            shortcut: None,
            params: "{lang?: string (z. B. de, de_AT, en_US; sonst Sprache der Umgebung), notes?: bool, suggestions?: number (Vorschläge je Wort, 5)} – liefert {lang, words: [{id, field, at, word, suggestions}]}",
            enabled: always,
            undoable: false,
            run: |s, p| {
                let lang = lang_param(p);
                let sp = speller(&lang).ok_or_else(|| format!("kein Wörterbuch für „{lang}“ gefunden – Hunspell-Wörterbuch installieren oder MINDFREI_DICT_PATH setzen"))?;
                let notes = p.get("notes").and_then(Json::as_bool).unwrap_or(false);
                let n = p.get("suggestions").and_then(Json::as_u64).unwrap_or(5).min(20) as usize;
                let sp = sp.borrow();
                Ok(json!({"lang": sp.lang, "words": check_map(&s.map, &sp, notes, n)}))
            },
        },
        CommandSpec {
            id: "spell.replace",
            label: "Wort ersetzen",
            menu: &["Überprüfen", "Rechtschreibung"],
            shortcut: None,
            params: "{id?: Punkt, field?: text|note, at: number (Byte-Lage), word: string, with: string}",
            enabled: always,
            undoable: true,
            run: |s, p| {
                let id = node_param(s, p)?;
                let word = str_param(p, "word").ok_or("`word` fehlt")?;
                let with = str_param(p, "with").ok_or("`with` fehlt")?;
                let at = p.get("at").and_then(Json::as_u64).ok_or("`at` fehlt")? as usize;
                if s.map.nodes[id].locked() {
                    return Err("der Punkt ist gesperrt".into());
                }
                let n = &mut s.map.nodes[id];
                let t = if str_param(p, "field") == Some("note") { &mut n.note } else { &mut n.text };
                if t.get(at..at + word.len()) != Some(word) {
                    return Err("das Wort steht dort nicht mehr".into());
                }
                t.replace_range(at..at + word.len(), with);
                Ok(json!({}))
            },
        },
        CommandSpec {
            id: "spell.ignore",
            label: "In dieser Datei ignorieren",
            menu: &["Überprüfen", "Rechtschreibung"],
            shortcut: None,
            params: "{word: string, remove?: bool}",
            enabled: always,
            undoable: true,
            run: |s, p| {
                let w = str_param(p, "word").map(str::trim).filter(|w| !w.is_empty() && !w.contains(char::is_whitespace)).ok_or("ein einzelnes Wort angeben")?;
                let mut list = ignored(&s.map);
                list.retain(|x| x != w);
                if !p.get("remove").and_then(Json::as_bool).unwrap_or(false) {
                    list.push(w.to_string());
                }
                let root = s.map.root;
                let v = list.join(" ");
                s.map.nodes[root].set_prop(P_IGNORE, Some(v.as_str()).filter(|v| !v.is_empty()));
                Ok(json!({"ignored": list}))
            },
        },
        CommandSpec {
            id: "spell.learn",
            label: "Zum Wörterbuch hinzufügen",
            menu: &["Überprüfen", "Rechtschreibung"],
            shortcut: None,
            params: "{word: string} – ins eigene Wörterbuch (gilt für alle Dateien)",
            enabled: always,
            undoable: false,
            run: |_, p| {
                learn(str_param(p, "word").ok_or("`word` fehlt")?)?;
                Ok(json!({}))
            },
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_words() {
        let w: Vec<&str> = words("Hallo Welt, E-Mail an x@y.at: 3 Äpfel (v2) https://a.b/c don't").into_iter().map(|(_, w)| w).collect();
        assert_eq!(w, ["Hallo", "Welt", "Mail", "an", "Äpfel", "don't"]);
        let t = "Grüße, Größe";
        for (at, w) in words(t) {
            assert_eq!(&t[at..at + w.len()], w);
        }
    }

    #[test]
    fn picks_dictionary() {
        let d = |l: &str| DictFile { lang: l.into(), aff: PathBuf::new(), dic: PathBuf::new() };
        let all = [d("de_AT"), d("de_DE"), d("en_GB"), d("en_US")];
        assert_eq!(pick("de", &all).map(|d| d.lang), Some("de_DE".into()));
        assert_eq!(pick("de-AT", &all).map(|d| d.lang), Some("de_AT".into()));
        assert_eq!(pick("en_US.UTF-8", &all).map(|d| d.lang), Some("en_US".into()));
        assert_eq!(pick("en", &all).map(|d| d.lang), Some("en_GB".into()));
        assert_eq!(pick("fr", &all), None);
    }

    #[test]
    fn checks_with_a_small_dictionary() {
        let dict = spellbook::Dictionary::new("SET UTF-8\n", "3\nHaus\nBaum\nGarten\n").expect("Wörterbuch");
        let sp = Speller { lang: "xx".into(), dict };
        let mut m = Map::new("Haus");
        let r = m.root;
        let a = m.add_child(r, "Baum Gartne");
        m.add_child(r, "NASA Haus");
        let found = check_map(&m, &sp, false, 3);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0]["id"], a);
        assert_eq!(found[0]["word"], "Gartne");
        assert!(found[0]["suggestions"].as_array().is_some_and(|s| s.iter().any(|x| x == "Garten")));
        assert!(!wrong(&sp, &["Gartne".into()], "Gartne"));
    }

    #[test]
    fn replace_and_ignore_commands() {
        let mut s = crate::engine::Session::new(Map::new("Wurzel"));
        let r = s.map.root;
        let a = s.map.add_child(r, "ein Tset hier");
        s.execute("spell.replace", json!({"id": a, "at": 4, "word": "Tset", "with": "Test"})).expect("ersetzen");
        assert_eq!(s.map.nodes[a].text, "ein Test hier");
        assert!(s.execute("spell.replace", json!({"id": a, "at": 4, "word": "Tset", "with": "Test"})).is_err());
        s.execute("spell.ignore", json!({"word": "Mindfrei"})).expect("ignorieren");
        assert_eq!(ignored(&s.map), ["Mindfrei"]);
        s.execute("spell.ignore", json!({"word": "Mindfrei", "remove": true})).expect("zurück");
        assert!(ignored(&s.map).is_empty());
    }
}
