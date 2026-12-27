//! Eigene Einträge der AutoKorrektur („mfg“ → „Mit freundlichen Grüßen“) und Ausnahmen, die beim
//! Schreiben stehen bleiben. Beides liegt in `AutoKorrektur.json` im Datenordner und gilt für alle
//! Maps; App, Kommandozeile und MCP-Server lesen dieselbe Datei.

use super::Fix;
use crate::engine::{always, str_param, CommandSpec, Result};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

/// So viele Einträge und Ausnahmen gehen, und so lang dürfen sie sein (Zeichen)
const MOST: usize = 2000;
const LONGEST_FROM: usize = 60;
const LONGEST_TO: usize = 2000;

static FILE: OnceLock<PathBuf> = OnceLock::new();
/// Zuletzt gelesener Stand: Beim Schreiben fragt jeder Tastendruck danach
static SEEN: Mutex<Option<(Instant, Arc<Own>)>> = Mutex::new(None);
const FRESH: Duration = Duration::from_secs(1);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub from: String,
    pub to: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Own {
    pub entries: Vec<Entry>,
    pub exceptions: Vec<String>,
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

impl Own {
    /// Bleibt diese Stelle, wie sie ist?
    pub(super) fn keeps(&self, text: &str) -> bool {
        self.exceptions.iter().any(|e| e == text)
    }

    /// Eintrag, dessen Kürzel gerade fertig wurde. Endet es mit einem Buchstaben, zeigt das erst das
    /// Zeichen dahinter; „->“ gilt sofort.
    pub(super) fn after_typing(&self, head: &str) -> Option<Fix> {
        let last = head.chars().next_back()?;
        let before = head.len() - last.len_utf8();
        self.ending_at(head, head.len(), false).or_else(|| if is_word(last) { None } else { self.ending_at(head, before, true) })
    }

    /// Der längste passende Eintrag, der bei `end` endet; `words`: nur solche mit einem Buchstaben am Ende.
    pub(super) fn ending_at(&self, text: &str, end: usize, words: bool) -> Option<Fix> {
        let head = &text[..end];
        let fits = |e: &&Entry| -> bool {
            let Some(start) = start_of(head, &e.from) else { return false };
            let first = e.from.chars().next().is_some_and(is_word);
            e.from.chars().next_back().is_some_and(is_word) == words && !(first && head[..start].chars().next_back().is_some_and(|c| is_word(c) || matches!(c, '@' | '/' | '\\' | '.')))
        };
        let e = self.entries.iter().filter(fits).max_by_key(|e| e.from.len())?;
        let start = start_of(head, &e.from)?;
        let typed = &head[start..];
        if typed == e.to {
            return None;
        }
        // „Mfg“ am Satzanfang wird groß geschrieben, „MFG“ bleibt bei der Schreibweise des Eintrags
        let raised = typed.chars().next().is_some_and(char::is_uppercase) && e.from.chars().all(|c| !c.is_uppercase());
        let mut c = e.to.chars();
        let with = match c.next().filter(|_| raised) {
            Some(first) => first.to_uppercase().chain(c).collect(),
            None => e.to.clone(),
        };
        Some(Fix { range: start..end, with })
    }

    /// Nimmt einen Eintrag auf; ein Kürzel gibt es nur einmal.
    pub fn add(&mut self, from: &str, to: &str) -> Result<()> {
        let from = from.trim();
        if from.is_empty() || to.trim().is_empty() {
            return Err("Kürzel und Text dürfen nicht leer sein".into());
        }
        if from.contains(char::is_whitespace) {
            return Err("Das Kürzel darf keine Leerzeichen enthalten".into());
        }
        if from.chars().count() > LONGEST_FROM || to.chars().count() > LONGEST_TO {
            return Err("Der Eintrag ist zu lang".into());
        }
        self.remove(from);
        if self.entries.len() >= MOST {
            return Err("Die Liste ist voll".into());
        }
        self.entries.push(Entry { from: from.into(), to: to.into() });
        self.entries.sort_by_cached_key(|e| crate::sorting::key(&e.from));
        Ok(())
    }

    /// `false`, wenn es den Eintrag nicht gab.
    pub fn remove(&mut self, from: &str) -> bool {
        let n = self.entries.len();
        self.entries.retain(|e| e.from.to_lowercase() != from.trim().to_lowercase());
        self.entries.len() < n
    }

    pub fn except(&mut self, word: &str) -> Result<()> {
        let word = word.trim();
        if word.is_empty() || word.chars().count() > LONGEST_FROM {
            return Err("Die Ausnahme ist leer oder zu lang".into());
        }
        if !self.keeps(word) {
            if self.exceptions.len() >= MOST {
                return Err("Die Liste ist voll".into());
            }
            self.exceptions.push(word.into());
            self.exceptions.sort_by_cached_key(|e| crate::sorting::key(e));
        }
        Ok(())
    }

    /// Nur Gültiges, etwa aus einer von Hand geänderten Datei.
    pub fn checked(self) -> Own {
        let mut o = Own::default();
        for e in &self.entries {
            let _ = o.add(&e.from, &e.to);
        }
        for e in &self.exceptions {
            let _ = o.except(e);
        }
        o
    }

    /// Ergänzt die eigenen Einträge um die einer Einstellungsdatei.
    pub fn join(&mut self, more: Own) {
        for e in more.entries {
            let _ = self.add(&e.from, &e.to);
        }
        for e in more.exceptions {
            let _ = self.except(&e);
        }
    }
}

/// Wo `from` beginnt, wenn `head` damit endet; Groß- und Kleinschreibung egal.
fn start_of(head: &str, from: &str) -> Option<usize> {
    let mut at = head.len();
    let mut have = head.char_indices().rev();
    for want in from.chars().rev() {
        let (i, c) = have.next()?;
        if c != want && !c.to_lowercase().eq(want.to_lowercase()) {
            return None;
        }
        at = i;
    }
    Some(at)
}

/// Datei festlegen; sie gilt vor `MINDFREI_AUTOKORREKTUR`, damit Tests nie die des Benutzers anfassen.
pub fn set_file(p: PathBuf) {
    let _ = FILE.set(p);
}

fn file() -> Option<PathBuf> {
    FILE.get().cloned().or_else(|| std::env::var_os("MINDFREI_AUTOKORREKTUR").map(PathBuf::from)).or_else(|| crate::sheet::data_base().map(|b| b.join("AutoKorrektur.json")))
}

fn read(file: &Path) -> Own {
    std::fs::read_to_string(file).ok().and_then(|t| serde_json::from_str::<Own>(&t).ok()).unwrap_or_default().checked()
}

/// Einträge und Ausnahmen; höchstens eine Sekunde alt, wenn sie ein anderes Programm ändert.
pub fn load() -> Arc<Own> {
    let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, o)) = seen.as_ref().filter(|x| x.0.elapsed() < FRESH) {
        return o.clone();
    }
    let o = Arc::new(file().map(|f| read(&f)).unwrap_or_default());
    *seen = Some((Instant::now(), o.clone()));
    o
}

/// Ändert die Liste in der Datei.
pub fn change<T>(f: impl FnOnce(&mut Own) -> Result<T>) -> Result<T> {
    let (out, o) = change_in(&file().ok_or("Es gibt keinen Ordner für die AutoKorrektur")?, f)?;
    *SEEN.lock().unwrap_or_else(|e| e.into_inner()) = Some((Instant::now(), Arc::new(o)));
    Ok(out)
}

/// Bleibt alles, wie es war, wird nichts geschrieben: Auf einem ausgelasteten Datenträger dauert das
/// Sekunden.
fn change_in<T>(file: &Path, f: impl FnOnce(&mut Own) -> Result<T>) -> Result<(T, Own)> {
    let old = read(file);
    let mut o = old.clone();
    let out = f(&mut o)?;
    if o != old {
        if let Some(d) = file.parent() {
            std::fs::create_dir_all(d).map_err(|e| crate::disk::failed(d, &e))?;
        }
        let text = serde_json::to_string_pretty(&o).unwrap_or_default() + "\n";
        crate::disk::replace(file, text.as_bytes()).map_err(|e| crate::disk::failed(file, &e))?;
    }
    Ok((out, o))
}

pub(crate) fn specs() -> Vec<CommandSpec> {
    let spec = |id, label, params, run| CommandSpec { id, label, menu: &[], shortcut: None, params, enabled: always, undoable: false, run };
    vec![
        spec("autocorrect.list", "AutoKorrektur-Einträge", "{} – eigene Einträge der AutoKorrektur (entries: from, to) und Ausnahmen (exceptions), für alle Maps", |_, _| Ok(json!(*load()))),
        spec("autocorrect.add", "AutoKorrektur-Eintrag anlegen", "{from: Kürzel ohne Leerzeichen, to: Text} oder {exception: Schreibweise, die nie korrigiert wird} – gilt beim Schreiben in der App, vorhandener Text bleibt; ein Eintrag mit demselben Kürzel wird ersetzt", |_, p| {
            if let Some(word) = str_param(p, "exception") {
                change(|o| o.except(word))?;
            } else {
                let (from, to) = (str_param(p, "from").ok_or("`from` fehlt")?, str_param(p, "to").ok_or("`to` fehlt")?);
                change(|o| o.add(from, to))?;
            }
            Ok(json!(*load()))
        }),
        spec("autocorrect.remove", "AutoKorrektur-Eintrag löschen", "{from: Kürzel} oder {exception: Schreibweise}", |_, p| {
            let gone = match str_param(p, "exception") {
                Some(word) => change(|o| {
                    let n = o.exceptions.len();
                    o.exceptions.retain(|e| e != word);
                    Ok(o.exceptions.len() < n)
                })?,
                None => {
                    let from = str_param(p, "from").ok_or("`from` fehlt")?;
                    change(|o| Ok(o.remove(from)))?
                }
            };
            if !gone {
                return Err("diesen Eintrag gibt es nicht".into());
            }
            Ok(json!(*load()))
        }),
    ]
}

#[cfg(test)]
mod tests {
    use super::super::tests::typed;
    use super::super::Rules;
    use super::*;

    fn own() -> Own {
        let mut o = Own::default();
        for (a, b) in [("mfg", "mit freundlichen Grüßen"), ("->", "→"), ("btw", "übrigens"), ("ß2", "Paragraf"), ("GmbH2", "Gesellschaft")] {
            o.add(a, b).unwrap();
        }
        o.except("ZWei").unwrap();
        o.except("(c)").unwrap();
        o
    }

    #[test]
    fn own_entries_and_exceptions() {
        let o = own();
        let rules = Rules { symbols: true, capitals: true, quotes: None, own: Some(&o) };
        for (from, to) in [
            ("mfg, Anna", "mit freundlichen Grüßen, Anna"),
            ("Mfg Anna", "Mit freundlichen Grüßen Anna"),
            ("so mfg", "so mit freundlichen Grüßen"),
            ("a -> b", "a → b"),
            ("gmbh2.", "Gesellschaft."),
            ("btw\n", "übrigens\n"),
            ("ZWei DRei", "ZWei Drei"),
            ("(c) (r)", "(c) ®"),
        ] {
            assert_eq!(typed(from, rules), to, "{from}");
        }
        for same in ["xmfg ", "mfgs ", "a@mfg ", "www.mfg "] {
            assert_eq!(typed(same, rules), same);
        }
    }

    #[test]
    fn the_list_stays_tidy() {
        let mut o = own();
        assert!(o.add("zwei Wörter", "x").is_err() && o.add(" ", "x").is_err() && o.add("x", "  ").is_err());
        let n = o.entries.len();
        o.add("MFG", "neu").unwrap();
        assert_eq!(o.entries.len(), n, "dasselbe Kürzel gibt es nur einmal");
        assert!(o.remove("mfg") && !o.remove("mfg"));
        let bad: Own = serde_json::from_str(r#"{"entries": [{"from": "a b", "to": "x"}, {"from": "ok", "to": "gut"}], "exceptions": ["", "X"]}"#).unwrap();
        let bad = bad.checked();
        assert_eq!((bad.entries.len(), bad.exceptions), (1, vec!["X".to_string()]));
    }

    #[test]
    fn nothing_changed_writes_nothing() {
        let f = std::env::temp_dir().join(format!("mindfrei-autokorrektur-{}.json", std::process::id()));
        let text = r#"{"entries": [{"from": "ok", "to": "gut"}]}"#;
        std::fs::write(&f, text).unwrap();
        assert!(!change_in(&f, |o| Ok(o.remove("fehlt"))).unwrap().0);
        assert_eq!(std::fs::read_to_string(&f).unwrap(), text);
        assert!(change_in(&f, |o| Ok(o.remove("ok"))).unwrap().0);
        assert!(read(&f).entries.is_empty());
        std::fs::remove_file(f).unwrap();
    }
}
