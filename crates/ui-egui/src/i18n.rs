//! Sprache der Oberfläche.
//!
//! Die Texte stehen im Code auf Deutsch; sie sind zugleich die Schlüssel. Jede weitere Sprache ist
//! eine Datei `assets/i18n/<code>.tsv` (Sprachcode nach ISO 639-1, z. B. `fr`) mit zwei Spalten:
//! deutscher Text, Übersetzung (`\n` = Zeilenumbruch). Die erste Zeile `# Deutsch<Tab><Name>`
//! nennt den Namen der Sprache in ihr selbst. `build.rs` findet die Dateien von allein – eine
//! neue Sprache braucht also keinen Code.
//!
//! Platzhalter: `{}` der Reihe nach, `{0}`, `{1}` … für eine andere Reihenfolge in der Übersetzung.
//! Fehlt ein Text in einer Sprache, gilt Englisch, dann Deutsch.

use std::collections::{HashMap, HashSet};
use std::fmt::Display;
#[cfg(not(test))]
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};

include!(concat!(env!("OUT_DIR"), "/catalogs.rs"));

/// Eine Sprache der Oberfläche.
pub struct Lang {
    /// ISO-639-1-Code, z. B. `de`, `en`, `pt`
    pub code: &'static str,
    /// Name in der Sprache selbst, z. B. „Français“
    pub name: &'static str,
    texts: HashMap<String, &'static str>,
    /// Schlüssel mit Platzhaltern `{}`, für [`tr_dyn`]
    patterns: Vec<(Vec<String>, &'static str)>,
    /// siehe [`Lang::values`]
    shown: OnceLock<HashSet<&'static str>>,
}

impl Lang {
    /// Gibt es für diesen deutschen Text eine Übersetzung?
    pub fn has(&self, key: &str) -> bool {
        self.texts.contains_key(key)
    }
    /// Übersetzung dieses deutschen Textes.
    pub fn text(&self, key: &str) -> Option<&'static str> {
        self.texts.get(key).copied()
    }
    /// Wird ein fertig zusammengesetzter Text ganz übersetzt? (für Prüfungen)
    #[cfg(test)]
    pub fn covers(&self, s: &str) -> bool {
        let number = s.trim_end_matches('%').trim().parse::<f64>().is_ok();
        number || self.has(s) || self.patterns.iter().any(|(p, _)| p.iter().any(|x| x.len() > 3) && match_pattern(p, s).is_some()) || s.split_once(": ").is_some_and(|(a, b)| self.covers(a) && self.covers(b))
    }
    /// Alle übersetzten Texte.
    pub fn values(&self) -> &HashSet<&'static str> {
        self.shown.get_or_init(|| self.texts.values().copied().collect())
    }
}

fn unescape(s: &str) -> String {
    s.replace("\\n", "\n").replace("\\t", "\t")
}

fn parse(code: &'static str, src: &'static str) -> Lang {
    let mut name: &'static str = code;
    let mut texts = HashMap::new();
    for (i, line) in src.lines().enumerate() {
        if line.starts_with('#') {
            if i == 0 {
                if let Some((_, n)) = line.split_once('\t') {
                    name = n.trim();
                }
            }
            continue;
        }
        if let Some((k, v)) = line.split_once('\t') {
            if !k.is_empty() && !v.is_empty() {
                let v: &'static str = Box::leak(unescape(v).into_boxed_str());
                texts.insert(unescape(k), v);
            }
        }
    }
    let patterns = texts.iter().filter(|(k, _)| k.contains("{}")).map(|(k, v)| (k.split("{}").map(str::to_string).collect(), *v)).collect();
    Lang { code, name, texts, patterns, shown: OnceLock::new() }
}

/// Alle Sprachen; die erste ist Deutsch (die Sprache des Codes).
pub fn languages() -> &'static [Lang] {
    static ALL: OnceLock<Vec<Lang>> = OnceLock::new();
    ALL.get_or_init(|| {
        let mut v = vec![Lang { code: "de", name: "Deutsch", texts: HashMap::new(), patterns: Vec::new(), shown: OnceLock::new() }];
        let mut rest: Vec<Lang> = CATALOGS.iter().filter(|(c, _)| *c != "de").map(|(c, s)| parse(c, s)).collect();
        rest.sort_by_key(|l| (l.code != "en", l.name.to_lowercase()));
        v.extend(rest);
        v
    })
}

#[cfg(not(test))]
static CURRENT: AtomicUsize = AtomicUsize::new(0);
#[cfg(not(test))]
fn cur() -> usize {
    CURRENT.load(Ordering::Relaxed)
}
#[cfg(not(test))]
fn store(i: usize) {
    CURRENT.store(i, Ordering::Relaxed);
}
// in Tests je Faden, damit parallele Tests sich die Sprache nicht gegenseitig umstellen
#[cfg(test)]
thread_local! {
    static CURRENT: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}
#[cfg(test)]
fn cur() -> usize {
    CURRENT.with(|c| c.get())
}
#[cfg(test)]
fn store(i: usize) {
    CURRENT.with(|c| c.set(i));
}

fn index_of(code: &str) -> Option<usize> {
    let base = code.split(['-', '_', '.', '@']).next().unwrap_or_default().to_ascii_lowercase();
    languages().iter().position(|l| l.code == base)
}

/// Sprache des Systems, sofern es dafür einen Katalog gibt (sonst Englisch).
pub fn system_code() -> &'static str {
    // Tests laufen auf Deutsch, egal wie der Rechner eingestellt ist
    #[cfg(test)]
    return "de";
    #[cfg(all(not(test), not(target_arch = "wasm32")))]
    {
        for loc in sys_locale::get_locales() {
            if let Some(i) = index_of(&loc) {
                return languages()[i].code;
            }
        }
    }
    #[allow(unreachable_code)]
    "en"
}

/// Wählt die Sprache: ein Code wie `fr` oder `None` für die Sprache des Systems.
pub fn set(code: Option<&str>) {
    let i = code.and_then(index_of).or_else(|| index_of(system_code())).unwrap_or(0);
    store(i);
}

/// Die gewählte Sprache.
pub fn current() -> &'static Lang {
    let all = languages();
    &all[cur().min(all.len() - 1)]
}

/// Zahl mit höchstens `places` Nachkommastellen, mit Dezimalkomma außer auf Englisch.
pub fn number(v: f64, places: i32) -> String {
    let f = 10f64.powi(places);
    localized(format!("{}", (v * f).round() / f))
}

/// Anzahl mit dem Tausenderzeichen der Sprache: 12.345, auf Englisch 12,345, auf Französisch 12 345.
pub fn count(n: usize) -> String {
    let mark = match current().code {
        "en" => ',',
        "fr" => '\u{a0}',
        _ => '.',
    };
    let digits = n.to_string();
    let mut out = String::new();
    for (i, d) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(mark);
        }
        out.push(d);
    }
    out
}

/// Setzt in einer fertig geschriebenen Zahl das Dezimalkomma der Sprache.
pub fn localized(t: String) -> String {
    if current().code == "en" { t } else { t.replace('.', ",") }
}

/// Eingabe mit Komma oder Punkt; eine Einheit dahinter stört nicht.
pub fn parse_number(t: &str) -> Option<f64> {
    let t = t.trim().replace('−', "-");
    let end = t.find(|c: char| !(c.is_ascii_digit() || matches!(c, '-' | '+' | '.' | ','))).unwrap_or(t.len());
    t[..end].replace(',', ".").parse().ok()
}

/// Datum (JJJJ-MM-TT, auch mit Uhrzeit dahinter) in der Schreibweise der Sprache: 30.12.2026,
/// 30/12/2026, auf Englisch 2026-12-30. Alles andere bleibt, wie es ist.
pub fn date(iso: &str) -> String {
    let (day, rest) = iso.split_at_checked(10).unwrap_or((iso, ""));
    let mut parts = day.split('-');
    let (Some(y), Some(m), Some(d), None) = (parts.next(), parts.next(), parts.next(), parts.next()) else { return iso.to_string() };
    match current().code {
        _ if y.len() != 4 || m.len() != 2 || d.len() != 2 => iso.to_string(),
        "en" => iso.to_string(),
        "de" => format!("{d}.{m}.{y}{rest}"),
        _ => format!("{d}/{m}/{y}{rest}"),
    }
}

/// Steht dieser Text so in der Oberfläche? Alles andere hat jemand geschrieben oder es ist
/// zusammengesetzt.
pub fn ours(s: &str) -> bool {
    let (l, en) = (current(), english());
    if l.code == "de" {
        return en.is_some_and(|e| e.has(s));
    }
    l.values().contains(s) || en.is_some_and(|e| e.values().contains(s))
}

/// Wie [`ours`], nur mit eingesetzten Werten: „Markierung Rot“ aus „Markierung {}“. `fine` sagt, ob
/// ein eingesetzter Teil in Ordnung ist.
pub fn ours_filled(s: &str, fine: impl Fn(&str) -> bool) -> bool {
    let (l, en) = (current(), english());
    let fits = |pieces: &[String]| match_pattern(pieces, s).is_some_and(|v| v.iter().all(|c| fine(c)));
    if l.code == "de" {
        return en.is_some_and(|e| e.patterns.iter().any(|(p, _)| fits(p)));
    }
    let given = |t: &str| fits(&t.split("{}").map(str::to_string).collect::<Vec<_>>());
    [Some(l), en].into_iter().flatten().any(|l| l.patterns.iter().any(|(_, t)| given(t)))
}

/// Beginnt ein Text der Oberfläche so? Für den Anfang eines Infotexts, in dem Tasten eingesetzt sind.
pub fn ours_begins(s: &str) -> bool {
    let (l, en) = (current(), english());
    let any = |l: &Lang| l.values().iter().any(|v| v.starts_with(s));
    s.chars().count() > 3 && if l.code == "de" { en.is_some_and(|e| e.texts.keys().any(|k| k.starts_with(s))) } else { any(l) || en.is_some_and(any) }
}

fn english() -> Option<&'static Lang> {
    languages().iter().find(|l| l.code == "en")
}

/// Übersetzt einen deutschen Oberflächentext in die gewählte Sprache.
pub fn tr(s: &str) -> &str {
    let l = current();
    if l.code == "de" {
        return s;
    }
    l.texts.get(s).copied().or_else(|| english().and_then(|e| e.texts.get(s).copied())).unwrap_or(s)
}

/// Übersetzt ein Wort, das je nach Stelle anders heißt (z. B. „Links“ = links oder Hyperlinks):
/// Schlüssel im Katalog `Kontext|Text`, sonst wie [`tr`].
pub fn trc<'a>(context: &str, s: &'a str) -> &'a str {
    let l = current();
    if l.code == "de" {
        return s;
    }
    let key = format!("{context}|{s}");
    l.texts.get(&key).copied().or_else(|| english().and_then(|e| e.texts.get(&key).copied())).unwrap_or_else(|| tr(s))
}

/// Setzt Werte in einen übersetzten Text ein: `{}` der Reihe nach oder `{0}`, `{1}` …
pub fn fill(t: &str, args: &[&dyn Display]) -> String {
    let mut out = String::with_capacity(t.len() + 16);
    let mut next = 0;
    let mut rest = t;
    while let Some(i) = rest.find('{') {
        out.push_str(&rest[..i]);
        let after = &rest[i + 1..];
        let Some(j) = after.find('}') else {
            out.push_str(&rest[i..]);
            return out;
        };
        let inner = &after[..j];
        let idx = if inner.is_empty() {
            next += 1;
            Some(next - 1)
        } else {
            inner.parse::<usize>().ok()
        };
        match idx.and_then(|k| args.get(k)) {
            Some(a) => out.push_str(&a.to_string()),
            None => {
                out.push('{');
                out.push_str(inner);
                out.push('}');
            }
        }
        rest = &after[j + 1..];
    }
    out.push_str(rest);
    out
}

/// Text für eine Anzahl: `one` bei genau einem, sonst `many` mit der Zahl darin.
pub fn trn(n: usize, one: &str, many: &str) -> String {
    if n == 1 { tr(one).into() } else { trf(many, &[&n]) }
}

/// Übersetzt einen Text mit Platzhaltern und setzt die Werte ein.
pub fn trf(t: &str, args: &[&dyn Display]) -> String {
    fill(tr(t), args)
}

fn match_pattern<'a>(pieces: &[String], s: &'a str) -> Option<Vec<&'a str>> {
    let (first, last) = (pieces.first()?, pieces.last()?);
    if pieces.len() < 2 || !s.starts_with(first.as_str()) || !s.ends_with(last.as_str()) || s.len() < first.len() + last.len() {
        return None;
    }
    let mut caps = Vec::new();
    let mut rest = &s[first.len()..s.len() - last.len()];
    for p in &pieces[1..pieces.len() - 1] {
        let i = if p.is_empty() { 0 } else { rest.find(p.as_str())? };
        caps.push(&rest[..i]);
        rest = &rest[i + p.len()..];
    }
    caps.push(rest);
    Some(caps)
}

fn lookup_dyn(l: &Lang, s: &str) -> Option<String> {
    if let Some(t) = l.texts.get(s) {
        return Some((*t).to_string());
    }
    // längster passender Schlüssel gewinnt (der genaueste)
    let mut best: Option<(usize, String)> = None;
    for (pieces, t) in &l.patterns {
        let fixed: usize = pieces.iter().map(String::len).sum();
        if best.as_ref().is_some_and(|(b, _)| *b >= fixed) {
            continue;
        }
        if let Some(caps) = match_pattern(pieces, s) {
            let caps: Vec<String> = caps.iter().map(|c| tr_dyn(c)).collect();
            let args: Vec<&dyn Display> = caps.iter().map(|c| c as &dyn Display).collect();
            best = Some((fixed, fill(t, &args)));
        }
    }
    best.map(|b| b.1)
}

/// „Name: Wert“ aus fertig übersetzten Teilen; im Französischen steht vor dem Doppelpunkt ein Leerzeichen.
pub fn with_colon(name: &str, value: &str) -> String {
    format!("{name}{}{value}", if current().code == "fr" { " : " } else { ": " })
}

fn translate_dyn(s: &str) -> String {
    let l = current();
    if l.code == "de" || s.is_empty() {
        return s.to_string();
    }
    // Schritt des Verlaufs für mehrere Punkte: „Punkt löschen (2×)“
    if let Some((name, n)) = s.strip_suffix("×)").and_then(|r| r.rsplit_once(" (")).filter(|(_, n)| n.parse::<usize>().is_ok()) {
        return format!("{} ({n}×)", translate_dyn(name));
    }
    if let Some(t) = lookup_dyn(l, s).or_else(|| english().and_then(|e| lookup_dyn(e, s))) {
        return t;
    }
    // „befehl.id: Meldung“ oder „Datei: Meldung“ – beide Teile einzeln
    if let Some((a, b)) = s.split_once(": ") {
        let (ta, tb) = (translate_dyn(a), translate_dyn(b));
        if ta != a || tb != b {
            return with_colon(&ta, &tb);
        }
    }
    s.to_string()
}

/// Übersetzt einen fertig zusammengesetzten Text (Meldungen aus dem Kern), auch wenn er Werte
/// enthält: Schlüssel mit `{}` passen auf beliebige Werte an ihrer Stelle.
pub fn tr_dyn(s: &str) -> String {
    static CACHE: OnceLock<Mutex<HashMap<(usize, String), String>>> = OnceLock::new();
    let key = (cur(), s.to_string());
    let cache = CACHE.get_or_init(Default::default);
    if let Some(t) = cache.lock().ok().and_then(|c| c.get(&key).cloned()) {
        return t;
    }
    let t = translate_dyn(s);
    if let Ok(mut c) = cache.lock() {
        if c.len() > 2000 {
            c.clear();
        }
        c.insert(key, t.clone());
    }
    t
}

#[cfg(test)]
mod tests {
    use super::*;

    fn placeholders(s: &str) -> Vec<String> {
        let mut v: Vec<String> = Vec::new();
        let mut rest = s;
        while let Some(i) = rest.find('{') {
            let Some(j) = rest[i..].find('}') else { break };
            let inner = &rest[i + 1..i + j];
            if inner.chars().all(|c| c.is_ascii_digit()) {
                v.push(rest[i..i + j + 1].to_string());
            }
            rest = &rest[i + 1..];
        }
        v
    }

    /// Verlauf, Seitennamen und Meldungen aus zwei Teilen folgen der Sprache ganz.
    #[test]
    fn composed_texts_are_translated_whole() {
        crate::app::register_renderer();
        let quality = mindfrei_core::page::TbPreset::find("quality").unwrap();
        for (code, undo, page) in [("de", "Punkt löschen (2×)", "Seite 2"), ("en", "Delete topic (2×)", "Page 2"), ("fr", "supprimer le sujet (2×)", "Page 2")] {
            set(Some(code));
            assert!(tr_dyn("Punkt löschen (2×)").eq_ignore_ascii_case(undo), "{code}: {}", tr_dyn("Punkt löschen (2×)"));
            let mut s = mindfrei_core::engine::Session::new(mindfrei_core::model::Map::new("Plan"));
            s.execute("page.add", serde_json::json!({})).unwrap();
            assert_eq!(s.map.title_of_page(), page, "{code}");
            let refused = tr_dyn("Datei: Abbrechen");
            assert_eq!(refused.contains(" : "), code == "fr", "{refused}");
            assert_eq!(quality.fields_owned().iter().any(|f| f.1 == "Entwurf"), code == "de");
        }
        set(Some("de"));
    }

    #[test]
    fn catalogs_load() {
        let codes: Vec<&str> = languages().iter().map(|l| l.code).collect();
        for c in ["de", "en", "es", "pt", "fr"] {
            assert!(codes.contains(&c), "{c} fehlt: {codes:?}");
        }
        let en = english().expect("en");
        assert_eq!(en.texts.get("Rück-\ngängig").copied(), Some("Undo"));
        for l in languages() {
            assert!(!l.name.is_empty() && l.name != l.code, "{}: Name fehlt in der ersten Zeile", l.code);
        }
    }

    /// Jede Sprache hat alle Texte des englischen Katalogs, mit denselben Platzhaltern.
    #[test]
    fn icon_library_translated() {
        let mut missing = Vec::new();
        for l in languages().iter().filter(|l| l.code != "de") {
            for g in mindfrei_core::model::ICON_GROUPS {
                if !l.texts.contains_key(g.title) {
                    missing.push(format!("{}: {}", l.code, g.title));
                }
                for (_, label) in g.icons {
                    if !l.texts.contains_key(*label) && lookup_dyn(l, label).is_none() {
                        missing.push(format!("{}: {label}", l.code));
                    }
                }
            }
        }
        assert!(missing.is_empty(), "{missing:#?}");
    }

    #[test]
    fn motifs_translated() {
        let mut missing = Vec::new();
        for l in languages().iter().filter(|l| l.code != "de") {
            missing.extend(mindfrei_core::edraw::things::all().iter().filter(|t| !l.texts.contains_key(format!("Motiv|{}", t.name).as_str())).map(|t| format!("{}: {}", l.code, t.name)));
        }
        assert!(missing.is_empty(), "{missing:#?}");
    }

    #[test]
    fn catalogs_complete() {
        let en = english().expect("en");
        let mut problems = Vec::new();
        for l in languages().iter().filter(|l| l.code != "de") {
            for k in en.texts.keys() {
                match l.texts.get(k) {
                    None => problems.push(format!("{}: fehlt {k:?}", l.code)),
                    Some(t) => {
                        let (mut a, mut b) = (placeholders(k), placeholders(t));
                        if b.iter().any(|p| p[1..p.len() - 1].parse::<usize>().is_ok()) {
                            // nummerierte Platzhalter: nur die Anzahl zählt
                            if a.len() != b.len() {
                                problems.push(format!("{}: Platzhalter in {k:?}", l.code));
                            }
                            continue;
                        }
                        a.sort();
                        b.sort();
                        if a != b {
                            problems.push(format!("{}: Platzhalter in {k:?} → {t:?}", l.code));
                        }
                    }
                }
            }
            for k in l.texts.keys() {
                if !en.texts.contains_key(k) {
                    problems.push(format!("{}: unbekannter Schlüssel {k:?} (nicht in en.tsv)", l.code));
                }
            }
        }
        assert!(problems.is_empty(), "{} Probleme:\n{}", problems.len(), problems.join("\n"));
    }

    #[test]
    fn numbers_follow_the_language() {
        set(Some("de"));
        assert_eq!((number(1.15f32.into(), 2), number(2.0, 2)), ("1,15".into(), "2".into()));
        assert_eq!((parse_number("1,5"), parse_number(" 12.5 mm"), parse_number("abc")), (Some(1.5), Some(12.5), None));
        set(Some("en"));
        assert_eq!(number(1.15f32.into(), 2), "1.15");
        set(Some("de"));
    }

    #[test]
    fn fill_and_patterns() {
        assert_eq!(fill("{} von {}", &[&1, &2]), "1 von 2");
        assert_eq!(fill("{1} of {0}", &[&1, &2]), "2 of 1");
        let p: Vec<String> = "Seite {} gibt es nicht".split("{}").map(str::to_string).collect();
        assert_eq!(match_pattern(&p, "Seite 7 gibt es nicht"), Some(vec!["7"]));
        assert_eq!(match_pattern(&p, "Seite 7 gibt es"), None);
        set(Some("en"));
        assert_eq!(tr_dyn("Gespeichert: a.mm"), "Saved: a.mm");
        assert_eq!(tr("Abbrechen"), "Cancel");
        set(Some("fr"));
        assert_eq!(tr("Abbrechen"), "Annuler");
        set(Some("pt_BR.UTF-8"));
        assert_eq!(current().code, "pt");
        set(Some("de"));
        assert_eq!(tr("Abbrechen"), "Abbrechen");
    }
}
