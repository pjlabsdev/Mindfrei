//! Gruppen der Designvorlagen: welche die Galerien „Alle Designs“ und „Farben“ zeigen und welche dort zugeklappt sind.
//! Die Wahl liegt als `Designgruppen.json` im Datenordner, damit App, Kommandozeile und MCP-Server
//! dieselbe haben (Befehle `inspect.designGroups` und `style.designGroups`).

use crate::condition::same;
use crate::engine::{always, cmd, str_param, CommandSpec, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value as Json};
use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

mod color_favorites;
mod favorites;
pub use favorites::{Favorite, PLACES};

pub use crate::edraw::own::GROUPS;
/// Abschnitt mit den gespeicherten Designs: lässt sich zuklappen, aber nicht ausblenden.
pub const OWN: &str = "Eigene Designs";
const MAX_FILE: u64 = 64 * 1024;

/// Abweichungen vom Normalfall (alles sichtbar und aufgeklappt); neue Gruppen sind dadurch gleich zu sehen.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Choice {
    /// ausgeblendete Gruppen
    pub hidden: Vec<String>,
    /// zugeklappte Gruppen
    pub closed: Vec<String>,
    /// Favoriten vorne im Menüband, je Platz ein Name; leer = frei (siehe [`Favorite`])
    pub favorites: Vec<String>,
    /// Farbschemata, die in „Farben“ ganz oben stehen
    pub colors: Vec<String>,
}

fn put(list: &mut Vec<String>, name: &str, there: bool) {
    list.retain(|n| n != name);
    if there {
        list.push(name.into());
    }
}

impl Choice {
    pub fn shown(&self, group: &str) -> bool {
        group == OWN || !self.hidden.iter().any(|n| n == group)
    }

    pub fn open(&self, group: &str) -> bool {
        !self.closed.iter().any(|n| n == group)
    }

    pub fn show(&mut self, group: &str, on: bool) {
        put(&mut self.hidden, group, !on && group != OWN);
    }

    pub fn unfold(&mut self, group: &str, on: bool) {
        put(&mut self.closed, group, !on);
    }
}

static FILE: OnceLock<PathBuf> = OnceLock::new();
/// Zuletzt gelesener Stand; die Galerie fragt in jedem Bild danach. Ohne Zeit gibt es keine Datei
/// (Browser, dort gibt es auch keine Uhr): Dann gilt er, solange die App läuft.
static SEEN: Mutex<Option<(Option<Instant>, Choice)>> = Mutex::new(None);
const FRESH: Duration = Duration::from_secs(1);

thread_local! {
    static ALONE: RefCell<Option<Choice>> = const { RefCell::new(None) };
}

/// Ab jetzt gilt die Wahl nur in diesem Thread und ohne Datei: Tests, die nebeneinander laufen,
/// klappen einander sonst die Gruppen zu.
pub fn keep_to_this_thread() {
    ALONE.with_borrow_mut(|c| {
        c.get_or_insert_default();
    });
}

/// Datei festlegen; sie gilt vor `MINDFREI_DESIGNGRUPPEN`, damit Tests nie die des Benutzers anfassen.
pub fn set_file(p: PathBuf) {
    let _ = FILE.set(p);
}

pub fn file() -> Option<PathBuf> {
    FILE.get().cloned().or_else(|| std::env::var_os("MINDFREI_DESIGNGRUPPEN").map(PathBuf::from)).or_else(|| crate::sheet::data_base().map(|b| b.join("Designgruppen.json")))
}

fn now() -> Option<Instant> {
    file().map(|_| Instant::now())
}

fn read() -> Option<Choice> {
    let f = file()?;
    if std::fs::metadata(&f).ok()?.len() > MAX_FILE {
        return None;
    }
    serde_json::from_str(&crate::disk::read_text(&f).ok()?).ok()
}

/// Die geltende Wahl; höchstens eine Sekunde alt, wenn ein anderes Programm sie ändert.
pub fn load() -> Choice {
    if let Some(c) = ALONE.with_borrow(Clone::clone) {
        return c;
    }
    let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    match seen.as_ref() {
        Some((at, c)) if at.is_none_or(|at| at.elapsed() < FRESH) => c.clone(),
        _ => {
            let c = read().unwrap_or_default();
            *seen = Some((now(), c.clone()));
            c
        }
    }
}

/// Speichert die Wahl. Sie gilt auch dann bis auf Weiteres, wenn sich die Datei nicht schreiben lässt.
pub fn store(c: &Choice) -> Result<()> {
    if ALONE.with_borrow(Option::is_some) {
        ALONE.set(Some(c.clone()));
        return Ok(());
    }
    *SEEN.lock().unwrap_or_else(|e| e.into_inner()) = Some((now(), c.clone()));
    let Some(f) = file() else { return Ok(()) };
    if let Some(d) = f.parent() {
        std::fs::create_dir_all(d).map_err(|e| crate::disk::failed(d, &e))?;
    }
    let text = serde_json::to_string_pretty(c).unwrap_or_default() + "\n";
    crate::disk::replace(&f, text.as_bytes()).map_err(|e| crate::disk::failed(&f, &e))
}

/// Alle Designvorlagen der Gruppen, die gezeigt werden, in der Reihenfolge der Galerie.
pub fn visible() -> Vec<crate::theme::Design> {
    let c = load();
    crate::theme::designs().into_iter().filter(|d| c.shown(d.group)).collect()
}

/// Gruppe eines Farbschemas: die des ersten Designs, zu dem es gehört.
pub fn palette_group(id: u16) -> &'static str {
    static OF: OnceLock<std::collections::HashMap<u16, &'static str>> = OnceLock::new();
    let all = OF.get_or_init(|| {
        let mut m = std::collections::HashMap::new();
        for d in crate::theme::designs() {
            if let Some(e) = crate::edraw::design(d.edraw) {
                m.entry(e.palette).or_insert(d.group);
            }
        }
        m
    });
    all.get(&id).copied().unwrap_or(GROUPS[GROUPS.len() - 1])
}

fn listing(c: &Choice) -> Json {
    let all = crate::theme::designs();
    let row = |g: &str, n: usize| json!({"name": g, "designs": n, "shown": c.shown(g), "open": c.open(g)});
    std::iter::once(row(OWN, crate::designs::list().len())).chain(GROUPS.iter().map(|g| row(g, all.iter().filter(|d| d.group == *g).count()))).collect()
}

pub(crate) fn specs() -> Vec<CommandSpec> {
    let mut all = vec![
        cmd!(query "inspect.designGroups", "Designgruppen", [], None, "{} – Gruppen der Galerien „Alle Designs“ und „Farben“: [{name, designs: Anzahl, shown: bool, open: bool}]", always, |_, _| Ok(listing(&load()))),
        cmd!(query "style.designGroups", "Designgruppen einstellen", [], None, "{name?: Gruppe (sonst alle), shown?: bool (in der Galerie zeigen), open?: bool (aufgeklappt)} – gilt für alle Maps und ändert keine; Ergebnis wie inspect.designGroups", always, |_, p| {
            let one = str_param(p, "name").map(|n| std::iter::once(&OWN).chain(&GROUPS).find(|g| same(g, n)).copied().ok_or_else(|| format!("Designgruppe „{}“ nicht gefunden", n.trim()))).transpose()?;
            let flag = |key: &str| p.get(key).and_then(Json::as_bool);
            let (shown, open) = (flag("shown"), flag("open"));
            if shown.is_none() && open.is_none() {
                return Err("`shown` oder `open` fehlt".into());
            }
            if one == Some(OWN) && shown == Some(false) {
                return Err("„Eigene Designs“ lässt sich nur zuklappen, nicht ausblenden".into());
            }
            let mut c = load();
            for g in std::iter::once(&OWN).chain(&GROUPS).filter(|g| one.is_none_or(|o| o == **g)) {
                if let Some(on) = shown {
                    c.show(g, on);
                }
                if let Some(on) = open {
                    c.unfold(g, on);
                }
            }
            store(&c)?;
            Ok(listing(&c))
        }),
    ];
    all.extend(favorites::specs());
    all.extend(color_favorites::specs());
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Jedes Design steht in einer Gruppe, die die Galerie kennt, und keine Gruppe ist leer.
    #[test]
    fn every_design_is_in_a_known_group() {
        let all = crate::theme::designs();
        for d in &all {
            assert!(GROUPS.contains(&d.group), "{}: Gruppe „{}“ fehlt in GROUPS", d.name, d.group);
        }
        for g in GROUPS {
            assert!(all.iter().any(|d| d.group == g), "{g} ist leer");
        }
    }

    #[test]
    fn only_differences_are_kept() {
        let mut c = Choice::default();
        c.show("Tiere", false);
        c.show("Tiere", false);
        c.unfold("Essen", false);
        c.show(OWN, false);
        assert_eq!((c.hidden.len(), c.shown("Tiere"), c.open("Essen"), c.shown(OWN)), (1, false, false, true));
        c.show("Tiere", true);
        c.unfold("Essen", true);
        assert_eq!(c, Choice::default());
    }
}
