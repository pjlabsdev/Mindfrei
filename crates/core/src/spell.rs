//! Rechtschreibprüfung mit Hunspell-Wörterbüchern, die schon auf dem Rechner liegen
//! (Linux: /usr/share/hunspell, macOS: ~/Library/Spelling oder LibreOffice, Windows: LibreOffice).
//! Auf dem Mac prüft sonst das System selbst (`system.rs`), dieselbe Prüfung wie in Mail und Notizen.
//! Mindfrei liefert selbst kein Wörterbuch mit; eigene Wörter stehen in einer Textdatei,
//! deren Ort die Oberfläche mit [`set_personal_path`] festlegt.

use crate::engine::{always, str_param, CommandSpec};
use crate::model::{Map, NodeId};
use serde_json::{json, Value as Json};
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;

pub mod synonyms;
#[cfg(target_os = "macos")]
mod system;

/// Wörter, die in dieser Datei nicht angestrichen werden (am Wurzelthema, durch Leerzeichen getrennt).
pub const P_IGNORE: &str = "MINDFREI_SPELL_IGNORE";

static PERSONAL: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

/// Datei mit eigenen Wörtern (ein Wort je Zeile). Ohne Aufruf gibt es kein eigenes Wörterbuch.
pub fn set_personal_path(p: PathBuf) {
    let _ = PERSONAL.set(p);
}

/// Ein gefundenes Wörterbuch: Sprachkürzel wie `de_AT` und woher es kommt.
#[derive(Clone, Debug, PartialEq)]
pub struct Dict {
    pub lang: String,
    pub source: Source,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Source {
    Files { aff: PathBuf, dic: PathBuf },
    /// Rechtschreibprüfung des Betriebssystems
    System,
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
pub fn available() -> Vec<Dict> {
    #[cfg(target_os = "macos")]
    let system = system::languages();
    #[cfg(not(target_os = "macos"))]
    let system = Vec::new();
    with_system(installed(), system)
}

/// Eigens installierte Wörterbücher gehen vor: Das System ergänzt nur Sprachen, für die keines da ist.
fn with_system(mut dicts: Vec<Dict>, system: Vec<String>) -> Vec<Dict> {
    let base = |l: &str| l.split(['_', '-']).next().unwrap_or("").to_lowercase();
    let have: Vec<String> = dicts.iter().map(|d| base(&d.lang)).collect();
    dicts.extend(system.into_iter().filter(|l| !have.contains(&base(l))).map(|lang| Dict { lang, source: Source::System }));
    dicts.sort_by(|a, b| a.lang.cmp(&b.lang));
    dicts
}

fn installed() -> Vec<Dict> {
    let mut out: Vec<Dict> = Vec::new();
    for dir in dictionary_dirs() {
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        let mut files: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
        files.sort();
        for aff in files.into_iter().filter(|p| p.extension().is_some_and(|e| e == "aff")) {
            let dic = aff.with_extension("dic");
            let Some(lang) = aff.file_stem().and_then(|s| s.to_str()) else { continue };
            if dic.is_file() && !lang.starts_with("hyph") && !out.iter().any(|d| d.lang == lang) {
                out.push(Dict { lang: lang.to_string(), source: Source::Files { aff, dic } });
            }
        }
    }
    out
}

/// Passendes Wörterbuch zu einer Sprache wie `de`, `de-AT` oder `de_AT.UTF-8`:
/// genau, sonst gleiche Grundsprache (de_DE vor anderen), sonst keins.
pub fn pick(lang: &str, dicts: &[Dict]) -> Option<Dict> {
    let want = lang.split('.').next().unwrap_or("").replace('-', "_");
    let base = want.split('_').next().unwrap_or("").to_lowercase();
    if base.is_empty() {
        return None;
    }
    if let Some(d) = dicts.iter().find(|d| d.lang.eq_ignore_ascii_case(&want)) {
        return Some(d.clone());
    }
    let same: Vec<&Dict> = dicts.iter().filter(|d| d.lang.split(['_', '-']).next().is_some_and(|b| b.eq_ignore_ascii_case(&base))).collect();
    let main = format!("{base}_{}", base.to_uppercase());
    same.iter().find(|d| d.lang.eq_ignore_ascii_case(&main)).or(same.first()).map(|d| (*d).clone())
}

/// Name eines Wörterbuchs in seiner eigenen Sprache, wie in der Sprachliste von Word: „de_AT“ wird
/// „Deutsch (Österreich)“. Unbekannte Kürzel bleiben, wie sie sind.
pub fn lang_name(code: &str) -> String {
    let short = code.split('.').next().unwrap_or("").replace('-', "_");
    let (base, land) = short.split_once('_').unwrap_or((&short, ""));
    let find = |list: &[(&str, &'static str)], c: &str| list.iter().find(|e| e.0.eq_ignore_ascii_case(c)).map(|e| e.1);
    let Some(name) = find(&LANGUAGES, base) else { return code.to_string() };
    // Zusätze wie „frami“ (de_DE_frami) sagen niemandem etwas
    let land = land.split('_').next().unwrap_or("");
    match find(&LANDS, land) {
        _ if land.is_empty() => name.to_string(),
        Some(l) => format!("{name} ({l})"),
        None => format!("{name} ({land})"),
    }
}

// Schriften, die die Oberfläche nicht zeichnen kann, stehen in Umschrift
const LANGUAGES: [(&str, &str); 40] = [
    ("de", "Deutsch"),
    ("en", "English"),
    ("es", "Español"),
    ("fr", "Français"),
    ("pt", "Português"),
    ("it", "Italiano"),
    ("nl", "Nederlands"),
    ("pl", "Polski"),
    ("cs", "Čeština"),
    ("hu", "Magyar"),
    ("da", "Dansk"),
    ("sv", "Svenska"),
    ("hr", "Hrvatski"),
    ("sl", "Slovenščina"),
    ("sk", "Slovenčina"),
    ("ro", "Română"),
    ("bg", "Български"),
    ("ru", "Русский"),
    ("uk", "Українська"),
    ("kk", "Қазақ"),
    ("el", "Ελληνικά"),
    ("tr", "Türkçe"),
    ("fi", "Suomi"),
    ("nb", "Norsk bokmål"),
    ("nn", "Norsk nynorsk"),
    ("lt", "Lietuvių"),
    ("lv", "Latviešu"),
    ("ca", "Català"),
    ("vi", "Tiếng Việt"),
    ("ar", "Al-Arabiya"),
    ("he", "Ivrit"),
    ("hi", "Hindi"),
    ("ko", "Hangugeo"),
    ("bn", "Bangla"),
    ("gu", "Gujarati"),
    ("pa", "Punjabi"),
    ("ta", "Tamil"),
    ("te", "Telugu"),
    ("mr", "Marathi"),
    ("ur", "Urdu"),
];

const LANDS: [(&str, &str); 18] = [
    ("DE", "Deutschland"),
    ("AT", "Österreich"),
    ("CH", "Schweiz"),
    ("US", "United States"),
    ("GB", "United Kingdom"),
    ("AU", "Australia"),
    ("CA", "Canada"),
    ("ES", "España"),
    ("MX", "México"),
    ("FR", "France"),
    ("PT", "Portugal"),
    ("BR", "Brasil"),
    ("IT", "Italia"),
    ("NL", "Nederland"),
    ("PL", "Polska"),
    ("CZ", "Česko"),
    ("HU", "Magyarország"),
    ("DK", "Danmark"),
];

/// Sprache der Umgebung (LANG/LC_ALL), sonst Deutsch.
pub fn default_lang() -> String {
    ["LC_ALL", "LC_MESSAGES", "LANG"].iter().filter_map(|v| std::env::var(v).ok()).find(|v| !v.is_empty() && v != "C" && v != "POSIX").unwrap_or_else(|| "de".into())
}

/// Zeichensatz eines Wörterbuchs, wie ihn die Zeile `SET` der aff-Datei nennt; ohne sie ISO-8859-1.
fn charset(aff: &[u8]) -> &'static encoding_rs::Encoding {
    let name = aff.split(|b| *b == b'\n').find_map(|l| l.strip_prefix(b"SET ")).unwrap_or_default();
    let name = String::from_utf8_lossy(name).trim().to_lowercase().replace("microsoft-", "");
    encoding_rs::Encoding::for_label(name.as_bytes()).unwrap_or(encoding_rs::WINDOWS_1252)
}

/// Text einer Wörterbuchdatei: UTF-8, ältere Wörterbücher in ihrem eigenen Zeichensatz.
fn text_of(bytes: Vec<u8>, set: &'static encoding_rs::Encoding) -> String {
    String::from_utf8(bytes).unwrap_or_else(|e| set.decode_without_bom_handling(e.as_bytes()).0.into_owned())
}

/// Regeln und Wörter eines Wörterbuchs.
fn read_files(aff: &std::path::Path, dic: &std::path::Path) -> Option<(String, String)> {
    let (aff, dic) = (std::fs::read(aff).ok()?, std::fs::read(dic).ok()?);
    let set = charset(&aff);
    Some((text_of(aff, set), text_of(dic, set)))
}

pub struct Speller {
    pub lang: String,
    engine: Engine,
}

enum Engine {
    Hunspell(Box<spellbook::Dictionary>),
    /// mit den eigenen Wörtern, die das System nicht kennt
    #[cfg(target_os = "macos")]
    System(std::collections::HashSet<String>),
}

impl Speller {
    pub fn check(&self, word: &str) -> bool {
        match &self.engine {
            Engine::Hunspell(d) => d.check(word),
            #[cfg(target_os = "macos")]
            Engine::System(own) => own.contains(word) || system::check(&self.lang, word),
        }
    }
    pub fn suggest(&self, word: &str, max: usize) -> Vec<String> {
        let mut v = Vec::new();
        match &self.engine {
            Engine::Hunspell(d) => d.suggest(word, &mut v),
            #[cfg(target_os = "macos")]
            Engine::System(_) => v = system::suggest(&self.lang, word),
        }
        v.truncate(max);
        v
    }
    fn add(&mut self, word: &str) {
        match &mut self.engine {
            Engine::Hunspell(d) => {
                let _ = d.add(word);
            }
            #[cfg(target_os = "macos")]
            Engine::System(own) => {
                own.insert(word.to_string());
            }
        }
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
    let made = crate::watch::task("Wörterbuch laden", || load(lang), |_| None);
    CACHE.with(|c| c.borrow_mut().insert(lang.to_string(), made.clone()));
    made
}

fn load(lang: &str) -> Option<Rc<RefCell<Speller>>> {
    pick(lang, &available()).and_then(|d| {
        let engine = match &d.source {
            Source::Files { aff, dic } => {
                let (aff, dic) = read_files(aff, dic)?;
                Engine::Hunspell(Box::new(spellbook::Dictionary::new(&aff, &dic).ok()?))
            }
            #[cfg(target_os = "macos")]
            Source::System => Engine::System(Default::default()),
            #[cfg(not(target_os = "macos"))]
            Source::System => return None,
        };
        let mut sp = Speller { lang: d.lang, engine };
        for w in personal_words() {
            sp.add(&w);
        }
        Some(Rc::new(RefCell::new(sp)))
    })
}

/// Weckt die Prüfung des Systems im Hintergrund. Auf dem Mac startet sie beim ersten Wort ein eigenes
/// Programm; ohne das stockt die App, sobald man den ersten Buchstaben tippt.
pub fn warm_up() {
    #[cfg(target_os = "macos")]
    std::thread::spawn(|| {
        if let Some(l) = system::languages().first() {
            system::check(l, "Mindfrei");
        }
    });
}

/// Wörterbuch für `lang` aus Texten statt aus Dateien, nur in diesem Thread; für Tests.
#[doc(hidden)]
pub fn preload(lang: &str, aff: &str, dic: &str) {
    let engine = Engine::Hunspell(Box::new(spellbook::Dictionary::new(aff, dic).expect("Wörterbuch")));
    CACHE.with(|c| c.borrow_mut().insert(lang.into(), Some(Rc::new(RefCell::new(Speller { lang: lang.into(), engine })))));
}

/// Wörter im eigenen Wörterbuch.
pub fn personal_words() -> Vec<String> {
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
            s.borrow_mut().add(w);
        }
    });
    Ok(())
}

/// Trennstelle, die nur am Zeilenende zu sehen ist
const SOFT_HYPHEN: char = '\u{ad}';

/// Wörter eines Textes mit Byte-Lage. Zahlen, Adressen und Wörter mit Ziffern bleiben außen vor;
/// Bindestrich-Wörter werden in ihre Teile zerlegt.
pub fn words(text: &str) -> Vec<(usize, &str)> {
    let mut out = Vec::new();
    for (start, token) in split_keep(text, |c: char| c.is_whitespace()) {
        if token.contains("://") || token.contains('@') || token.starts_with("www.") {
            continue;
        }
        for (s, w) in split_keep(token, |c: char| !(c.is_alphanumeric() || matches!(c, '\'' | '’' | SOFT_HYPHEN | '\u{300}'..='\u{36f}'))) {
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

/// Wörter, die die Datei selbst ignoriert, gleich auf welcher Seite sie dazukamen.
pub fn ignored(map: &Map) -> Vec<String> {
    let mut all = own_ignored(map);
    for w in map.pages.iter().flat_map(|p| own_ignored(&p.map)) {
        if !all.contains(&w) {
            all.push(w);
        }
    }
    all
}

fn own_ignored(map: &Map) -> Vec<String> {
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
    // das Wörterbuch kennt weder Trennstellen noch Buchstaben aus zwei Zeichen
    !sp.check(&crate::model::composed(&w.replace(SOFT_HYPHEN, "")))
}

/// Wie [`check_map`], mit `all` auf allen Seiten der Datei; jede Fundstelle nennt ihre Seite (`page`).
pub fn check_pages(map: &Map, sp: &Speller, notes: bool, suggestions: usize, all: bool) -> Vec<Json> {
    let ignore = ignored(map);
    let on = |j| {
        let mut list = map.page(j).map_or_else(Vec::new, |m| findings(m, sp, &ignore, notes, suggestions));
        list.iter_mut().for_each(|f| f["page"] = json!(j));
        list
    };
    crate::watch::task("Rechtschreibung prüfen", || map.page_range(all).flat_map(on).collect(), |_| None)
}

/// Fundstelle: Punkt, Feld (text/note/callout/summary/cell/arrow), Wort und Vorschläge.
pub fn check_map(map: &Map, sp: &Speller, notes: bool, suggestions: usize) -> Vec<Json> {
    crate::watch::task("Rechtschreibung prüfen", || findings(map, sp, &ignored(map), notes, suggestions), |_| None)
}

fn findings(map: &Map, sp: &Speller, ignore: &[String], notes: bool, suggestions: usize) -> Vec<Json> {
    let mut out = Vec::new();
    for id in map.preorder() {
        let n = &map.nodes[id];
        let mut fields = vec![("text", n.text.as_str())];
        if notes {
            fields.push(("note", n.note.as_str()));
        }
        fields.extend(n.callout.as_deref().map(|t| ("callout", t)));
        fields.extend(n.summary.as_deref().map(|t| ("summary", t)));
        for (field, t) in fields {
            for (at, w) in words(t) {
                if wrong(sp, ignore, w) {
                    out.push(json!({"id": id, "field": field, "at": at, "word": w, "suggestions": sp.suggest(w, suggestions)}));
                }
            }
        }
        for (i, a) in map.arrows.iter().enumerate().filter(|(_, a)| a.from == id) {
            for (at, w) in words(&a.label) {
                if wrong(sp, ignore, w) {
                    out.push(json!({"id": id, "field": "arrow", "index": i, "at": at, "word": w, "suggestions": sp.suggest(w, suggestions)}));
                }
            }
        }
        let Some(t) = crate::table::Table::of(n) else { continue };
        for (row, col, text) in own_cells(&t) {
            for (at, w) in words(text) {
                if wrong(sp, ignore, w) {
                    out.push(json!({"id": id, "field": "cell", "row": row, "col": col, "at": at, "word": w, "suggestions": sp.suggest(w, suggestions)}));
                }
            }
        }
    }
    out
}

/// Zellen mit eigenem Text; was eine Formel ausgerechnet hat, gehört nicht dazu.
fn own_cells(t: &crate::table::Table) -> impl Iterator<Item = (usize, usize, &str)> {
    let cells = t.cells.iter().enumerate().flat_map(|(r, row)| row.iter().enumerate().map(move |(c, s)| (r, c, s.as_str())));
    cells.filter(|(r, c, _)| t.fmt.cells.get(&(*r, *c)).is_none_or(|f| f.formula.is_none()))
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
        synonyms::spec(),
        CommandSpec {
            id: "spell.languages",
            label: "Wörterbücher auflisten",
            menu: &["Überprüfen", "Rechtschreibung"],
            shortcut: None,
            params: "{} – Wörterbücher auf diesem Rechner: [{lang, aff}], auf dem Mac auch die Sprachen des Systems [{lang, system: true}]",
            enabled: always,
            undoable: false,
            run: |_, _| Ok(json!(available().iter().map(|d| match &d.source {
                Source::Files { aff, .. } => json!({"lang": d.lang, "aff": aff.display().to_string()}),
                Source::System => json!({"lang": d.lang, "system": true}),
            }).collect::<Vec<_>>())),
        },
        CommandSpec {
            id: "spell.check",
            label: "Rechtschreibung prüfen",
            menu: &["Überprüfen", "Rechtschreibung"],
            shortcut: None,
            params: "{lang?: string (z. B. de, de_AT, en_US; sonst Sprache der Umgebung), notes?: bool, suggestions?: number (Vorschläge je Wort, 5), allPages?: bool (alle Seiten der Datei statt nur der offenen)} – liefert {lang, words: [{id, page (0-basiert; zum Ersetzen zuerst page.switch), field: text|note|callout|summary|cell|arrow, row?, col?, index? (Beziehung), at, word, suggestions}]}",
            enabled: always,
            undoable: false,
            run: |s, p| {
                let lang = lang_param(p);
                let sp = speller(&lang).ok_or_else(|| format!("kein Wörterbuch für „{lang}“ gefunden – Hunspell-Wörterbuch installieren oder MINDFREI_DICT_PATH setzen"))?;
                let notes = p.get("notes").and_then(Json::as_bool).unwrap_or(false);
                let n = p.get("suggestions").and_then(Json::as_u64).unwrap_or(5).min(20) as usize;
                let sp = sp.borrow();
                Ok(json!({"lang": sp.lang, "words": check_pages(&s.map, &sp, notes, n, p.get("allPages").and_then(Json::as_bool).unwrap_or(false))}))
            },
        },
        CommandSpec {
            id: "spell.replace",
            label: "Wort ersetzen",
            menu: &["Überprüfen", "Rechtschreibung"],
            shortcut: None,
            params: "{id?: Punkt, field?: text|note|callout|summary|cell|arrow, row?, col? (Zelle bei cell), index? (Beziehung bei arrow), at: number (Byte-Lage), word: string, with: string}",
            enabled: always,
            undoable: true,
            run: |s, p| {
                let id = node_param(s, p)?;
                let word = str_param(p, "word").ok_or("`word` fehlt")?;
                let with = str_param(p, "with").ok_or("`with` fehlt")?;
                let at = p.get("at").and_then(Json::as_u64).ok_or("`at` fehlt")? as usize;
                if s.map.nodes[id].locked() {
                    return Err(crate::engine::LOCKED.into());
                }
                let put = |t: &mut String| {
                    if t.get(at..at.saturating_add(word.len())) != Some(word) {
                        return Err("das Wort steht dort nicht mehr".to_string());
                    }
                    t.replace_range(at..at + word.len(), with);
                    Ok(json!({}))
                };
                let place = |key: &str| p.get(key).and_then(Json::as_u64).map(|n| n as usize);
                const GONE: &str = "das Wort steht dort nicht mehr";
                if str_param(p, "field") == Some("arrow") {
                    let a = place("index").and_then(|i| s.map.arrows.get_mut(i)).filter(|a| a.from == id);
                    return put(&mut a.ok_or(GONE)?.label);
                }
                let n = &mut s.map.nodes[id];
                match str_param(p, "field") {
                    Some("callout") => put(n.callout.as_mut().ok_or(GONE)?),
                    Some("summary") => put(n.summary.as_mut().ok_or(GONE)?),
                    Some("cell") => {
                        let mut t = crate::table::Table::of(n).ok_or("der Punkt hat keine Tabelle")?;
                        let cell = place("row").zip(place("col")).and_then(|(r, c)| t.cells.get_mut(r)?.get_mut(c));
                        put(cell.ok_or("das Wort steht dort nicht mehr")?)?;
                        t.store(n);
                        Ok(json!({}))
                    }
                    Some("note") => put(&mut n.note),
                    _ => put(&mut n.text),
                }
            },
        },
        CommandSpec {
            id: "spell.replaceAll",
            label: "Wort überall ersetzen",
            menu: &["Überprüfen", "Rechtschreibung"],
            shortcut: None,
            params: "{word: string, with: string, allPages?: bool (alle Seiten der Datei statt nur der offenen)} – ersetzt das Wort in allen Punkten, Notizen, Tabellen und Beschriftungen; liefert {replaced, topics, locked}: ersetzte Stellen, geänderte Punkte und übergangene gesperrte",
            enabled: always,
            undoable: true,
            run: |s, p| {
                let word = str_param(p, "word").map(str::trim).filter(|w| !w.is_empty()).ok_or("`word` fehlt")?;
                let with = str_param(p, "with").ok_or("`with` fehlt")?;
                let (mut replaced, mut topics, mut locked) = (0, 0, 0);
                let everywhere = p.get("allPages").and_then(Json::as_bool).unwrap_or(false);
                let places: Vec<(usize, NodeId)> = s.map.page_range(everywhere).filter_map(|j| Some((j, s.map.page(j)?.preorder()))).flat_map(|(j, ids)| ids.into_iter().map(move |id| (j, id))).collect();
                for (j, id) in places {
                    if !s.map.page(j).is_some_and(|m| m.written(id, true).iter().any(|t| t.contains(word))) {
                        continue;
                    }
                    let Some(m) = s.map.page_mut(j) else { continue };
                    let shut = m.nodes[id].locked();
                    let mut hits = 0;
                    let mut change = |t: &mut String| {
                        let at: Vec<usize> = words(t).into_iter().filter(|(_, w)| *w == word).map(|(at, _)| at).collect();
                        hits += at.len();
                        for at in at.iter().rev().filter(|_| !shut) {
                            t.replace_range(*at..at + word.len(), with);
                        }
                    };
                    m.written_mut(id, true).into_iter().for_each(&mut change);
                    match (hits, shut) {
                        (0, _) => {}
                        (_, true) => locked += 1,
                        (_, false) => (replaced, topics) = (replaced + hits, topics + 1),
                    }
                }
                match (replaced, locked) {
                    (0, 0) => Err("das Wort kommt nicht vor".into()),
                    (0, _) => Err(crate::engine::LOCKED.into()),
                    _ => Ok(json!({"replaced": replaced, "topics": topics, "locked": locked})),
                }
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
                let remove = p.get("remove").and_then(Json::as_bool).unwrap_or(false);
                let here = s.map.page_range(false).start;
                // steht es auf einer anderen Seite schon in der Liste, bleibt es beim Aufheben sonst ignoriert
                for j in s.map.page_range(true) {
                    let Some(m) = s.map.page_mut(j) else { continue };
                    let mut list = own_ignored(m);
                    if list.iter().any(|x| x == w) || (j == here && !remove) {
                        list.retain(|x| x != w);
                        if j == here && !remove {
                            list.push(w.to_string());
                        }
                        let (root, v) = (m.root, list.join(" "));
                        m.nodes[root].set_prop(P_IGNORE, Some(v.as_str()).filter(|v| !v.is_empty()));
                    }
                }
                Ok(json!({"ignored": ignored(&s.map)}))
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
mod tests;
