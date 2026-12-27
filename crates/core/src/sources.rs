//! Quellen, Verweise darauf und Literaturverzeichnis. Die Liste gilt für die ganze Datei, ein Punkt
//! nennt in [`P_CITE`] die Schlüssel der Quellen, auf die er sich stützt.

use crate::engine::{always, cmd, str_param, CommandSpec, Result, Session};
use crate::model::{clean_text, Map, NodeId};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value as Json};

mod read;
mod style;
#[cfg(not(target_arch = "wasm32"))]
mod zotero;
#[cfg(test)]
mod tests;
pub use read::{parse, FORMATS};
pub use style::{Style, STYLES};
#[cfg(not(target_arch = "wasm32"))]
pub use zotero::search as zotero_search;

/// Quellen und Zitierweise als JSON (Angabe zur Datei, siehe [`crate::props`])
pub const P_SOURCES: &str = "MINDFREI_SOURCES";
/// Verweise eines Punkts als JSON
pub const P_CITE: &str = "MINDFREI_CITE";
/// Kennzeichnet den Ast mit dem Literaturverzeichnis
pub const P_LIST: &str = "MINDFREI_BIBLIOGRAPHY";
/// Fertiger Verweis in der abgeleiteten Map; steht nie in einer Datei
pub const P_CITE_LABEL: &str = "MINDFREI_CITE_LABEL";
const MAX_SOURCES: usize = 5000;

/// Arten mit Kennung und deutschem Namen.
pub const KINDS: [(&str, &str); 8] = [
    ("book", "Buch"),
    ("chapter", "Kapitel in einem Buch"),
    ("article", "Artikel in einer Zeitschrift"),
    ("web", "Webseite"),
    ("thesis", "Hochschulschrift"),
    ("report", "Bericht"),
    ("conference", "Konferenzbeitrag"),
    ("other", "Sonstiges"),
];

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Source {
    /// eindeutiger Schlüssel, etwa „mueller2020“
    #[serde(skip_serializing_if = "String::is_empty")]
    pub key: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub kind: String,
    /// „Nachname, Vorname“; ohne Komma ist es eine Einrichtung
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub authors: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub editors: Vec<String>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub title: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub year: String,
    /// Zeitschrift, Sammelband oder Name der Website
    #[serde(skip_serializing_if = "String::is_empty")]
    pub container: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub publisher: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub place: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub edition: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub volume: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub issue: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub pages: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub doi: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub url: String,
    /// abgerufen am (JJJJ-MM-TT)
    #[serde(skip_serializing_if = "String::is_empty")]
    pub accessed: String,
}

/// Alle Quellen der Datei und wie zitiert wird.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Library {
    pub style: Style,
    pub list: Vec<Source>,
}

/// Verweis eines Punkts: Quelle und Stelle darin („S. 12“).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Cite {
    pub key: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub at: String,
}

impl Library {
    pub fn of(m: &Map) -> Library {
        crate::props::get(m, P_SOURCES).and_then(|t| serde_json::from_str(t).ok()).unwrap_or_default()
    }

    fn put(&self, m: &mut Map) {
        let t = (*self != Library::default()).then(|| serde_json::to_string(self).ok()).flatten();
        crate::props::put(m, P_SOURCES, t.as_deref());
    }

    pub fn get(&self, key: &str) -> Option<&Source> {
        self.list.iter().find(|s| s.key == key)
    }

    /// Dieselbe Quelle, auch wenn sie unter einem anderen Schlüssel kommt.
    fn known(&self, s: &Source) -> Option<usize> {
        self.list.iter().position(|o| {
            if !o.doi.is_empty() && !s.doi.is_empty() { alike(&o.doi, &s.doi) } else { o.year == s.year && o.authors == s.authors && alike(&o.title, &s.title) }
        })
    }

    /// Nimmt eine Quelle auf; gibt es sie schon, bleibt der vorhandene Eintrag. Gibt den Schlüssel zurück.
    fn add(&mut self, mut s: Source) -> (String, bool) {
        if let Some(i) = self.known(&s) {
            return (self.list[i].key.clone(), false);
        }
        let wanted = if s.key.is_empty() { s.make_key() } else { s.key.clone() };
        let mut key = wanted.clone();
        let mut n = 2;
        while self.get(&key).is_some() {
            key = format!("{wanted}-{n}");
            n += 1;
        }
        s.key.clone_from(&key);
        self.list.push(s);
        (key, true)
    }
}

/// Gleich bis auf Groß- und Kleinschreibung, Leerraum und Satzzeichen. Ohne Zwischentexte, denn beim
/// Einlesen trifft jede Quelle auf alle davor.
fn alike(a: &str, b: &str) -> bool {
    fn plain(t: &str) -> impl Iterator<Item = char> + '_ {
        t.chars().flat_map(char::to_lowercase).filter(|c| c.is_alphanumeric())
    }
    plain(a).eq(plain(b))
}

impl Source {
    fn make_key(&self) -> String {
        let from = self.authors.first().map_or(self.title.as_str(), |a| a.split(',').next().unwrap_or(a));
        let word: String = from.split_whitespace().next().unwrap_or("quelle").to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect();
        format!("{}{}", if word.is_empty() { "quelle" } else { &word }, self.year)
    }

    /// Säubert Angaben aus Dateien und Befehlen; ohne Titel ist es keine Quelle.
    fn tidy(mut self) -> Result<Source> {
        let one = |t: &str| clean_text(&t.split_whitespace().collect::<Vec<_>>().join(" ")).chars().take(2000).collect::<String>();
        for f in [
            &mut self.title, &mut self.year, &mut self.container, &mut self.publisher, &mut self.place, &mut self.edition, &mut self.volume, &mut self.issue, &mut self.pages, &mut self.doi, &mut self.url,
            &mut self.accessed,
        ] {
            *f = one(f);
        }
        self.key = one(&self.key).replace([' ', ',', ';'], "-");
        for l in [&mut self.authors, &mut self.editors] {
            *l = l.iter().map(|a| one(a)).filter(|a| !a.is_empty()).take(200).collect();
        }
        for p in ["https://doi.org/", "https://dx.doi.org/", "http://dx.doi.org/", "http://doi.org/", "doi:"] {
            if self.doi.get(..p.len()).is_some_and(|d| d.eq_ignore_ascii_case(p)) {
                self.doi = self.doi[p.len()..].trim().to_string();
            }
        }
        if !KINDS.iter().any(|k| k.0 == self.kind) {
            self.kind = if self.kind.is_empty() && !self.url.is_empty() && self.publisher.is_empty() { "web" } else if self.kind.is_empty() { "book" } else { "other" }.into();
        }
        if self.title.is_empty() { Err("eine Quelle braucht einen Titel (`title`)".into()) } else { Ok(self) }
    }
}

/// Verweise eines Punkts.
pub fn cites(m: &Map, id: NodeId) -> Vec<Cite> {
    m.nodes[id].prop(P_CITE).and_then(|t| serde_json::from_str(t).ok()).unwrap_or_default()
}

fn set_cites(m: &mut Map, id: NodeId, c: &[Cite]) {
    let t = (!c.is_empty()).then(|| serde_json::to_string(c).ok()).flatten();
    m.nodes[id].set_prop(P_CITE, t.as_deref());
}

/// Zitierte Schlüssel in der Reihenfolge, in der sie in der Datei zuerst vorkommen.
pub fn cited(m: &Map) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for page in crate::compare::pages(m) {
        for id in page.preorder() {
            for c in cites(page, id) {
                if !out.contains(&c.key) {
                    out.push(c.key);
                }
            }
        }
    }
    out
}

/// Fertige Verweise je Punkt der Seite, etwa „(Müller, 2020, S. 12)“.
pub fn labels(m: &Map) -> Vec<(NodeId, String)> {
    let any = m.nodes.iter().any(|n| n.alive && n.prop(P_CITE).is_some());
    if !any {
        return Vec::new();
    }
    let lib = Library::of(m);
    let used = cited(m);
    let writer = style::Writer::new(&lib, &used);
    m.preorder().into_iter().map(|id| (id, writer.cite(&cites(m, id)))).filter(|x| !x.1.is_empty()).collect()
}

/// Die Seiten mit den Verweisen hinter dem Text der Punkte, für Dokumente ohne eigene Verweise.
pub fn spelled_out(m: &Map) -> Option<Map> {
    let mut out: Option<Map> = None;
    let mut put = |page: Option<usize>, list: Vec<(NodeId, String)>| {
        if list.is_empty() {
            return;
        }
        let all = out.get_or_insert_with(|| m.clone());
        let to = match page {
            Some(i) => &mut all.pages[i].map,
            None => all,
        };
        for (id, t) in list {
            let n = &mut to.nodes[id];
            n.text = if n.text.trim().is_empty() { t } else { format!("{} {t}", n.text.trim_end()) };
        }
    };
    put(None, labels(m));
    if !m.pages.is_empty() {
        let lib = Library::of(m);
        let order = cited(m);
        let writer = style::Writer::new(&lib, &order);
        for (i, p) in m.pages.iter().enumerate() {
            put(Some(i), p.map.preorder().into_iter().map(|id| (id, writer.cite(&cites(&p.map, id)))).filter(|x| !x.1.is_empty()).collect());
        }
    }
    out
}

/// Einträge des Literaturverzeichnisses in der Reihenfolge der Zitierweise. `all`: auch nicht Zitiertes.
pub fn bibliography(m: &Map, all: bool) -> Vec<(String, String)> {
    let lib = Library::of(m);
    let order = cited(m);
    style::Writer::new(&lib, &order).list(all)
}

fn branch(m: &Map) -> Option<NodeId> {
    m.preorder().into_iter().find(|&i| m.nodes[i].prop(P_LIST).is_some())
}

/// Schreibt die Einträge des Verzeichnisses neu, wenn die Seite eines hat.
fn refresh(m: &mut Map) {
    let Some(id) = branch(m) else { return };
    let entries = bibliography(m, m.nodes[id].prop(P_LIST) == Some("all"));
    let old = m.nodes[id].children.clone();
    for (i, (_, text)) in entries.iter().enumerate() {
        match old.get(i) {
            Some(&c) if m.nodes[c].text == *text => {}
            Some(&c) => m.nodes[c].text.clone_from(text),
            None => {
                m.add_child(id, text);
            }
        }
    }
    for &c in old.iter().skip(entries.len()) {
        m.remove(c);
    }
}

fn some(s: &Session, _: NodeId) -> Result<()> {
    if Library::of(&s.map).list.is_empty() { Err(NONE.into()) } else { Ok(()) }
}

pub const NONE: &str = "es gibt noch keine Quellen";

fn source_param(p: &Json) -> Result<Source> {
    let mut v = p.get("source").cloned().unwrap_or_else(|| p.clone());
    // ein Name allein geht auch ohne Liste
    for k in ["authors", "editors"] {
        if let Some(t) = v.get(k).and_then(Json::as_str) {
            v[k] = json!(read::names(t));
        }
    }
    serde_json::from_value::<Source>(v).map_err(|e| format!("Quelle: {e}"))?.tidy()
}

pub fn specs() -> Vec<CommandSpec> {
    let mut v = vec![
        cmd!("source.add", "Quelle hinzufügen", ["Einfügen", "Quellen"], None, "{title: string, kind?: book|chapter|article|web|thesis|report|conference|other, authors?: [\"Nachname, Vorname\"] (Einrichtung ohne Komma), editors?, year?, container?: Zeitschrift, Sammelband oder Website, publisher?, place?, edition?, volume?, issue?, pages?, doi?, url?, accessed?: JJJJ-MM-TT, key?: eigener Schlüssel} – gibt {key, added} zurück; schon Vorhandenes entsteht nicht doppelt; zitieren mit node.cite", always, |s, p| {
            let mut lib = Library::of(&s.map);
            if lib.list.len() >= MAX_SOURCES {
                return Err(format!("höchstens {MAX_SOURCES} Quellen"));
            }
            let (key, added) = lib.add(source_param(p)?);
            lib.put(&mut s.map);
            refresh(&mut s.map);
            Ok(json!({"key": key, "added": added}))
        }),
        cmd!("source.set", "Quelle ändern", [], None, "{key: string, source: Angaben wie bei source.add (ersetzen alle bisherigen)}", some, |s, p| {
            let key = str_param(p, "key").ok_or("`key` fehlt")?.to_string();
            let mut lib = Library::of(&s.map);
            let at = lib.list.iter().position(|x| x.key == key).ok_or_else(|| format!("die Quelle „{key}“ gibt es nicht (siehe inspect.sources)"))?;
            let mut new = source_param(&json!({"source": p.get("source").ok_or("`source` fehlt")?}))?;
            new.key = key;
            lib.list[at] = new;
            lib.put(&mut s.map);
            refresh(&mut s.map);
            Ok(json!({}))
        }),
        cmd!("source.remove", "Quelle löschen", [], None, "{key: string} – nimmt auch alle Verweise darauf weg", some, |s, p| {
            let key = str_param(p, "key").ok_or("`key` fehlt")?.to_string();
            let mut lib = Library::of(&s.map);
            let n = lib.list.len();
            lib.list.retain(|x| x.key != key);
            if lib.list.len() == n {
                return Err(format!("die Quelle „{key}“ gibt es nicht (siehe inspect.sources)"));
            }
            let mut gone = 0;
            let mut clean = |m: &mut Map| {
                for id in m.preorder() {
                    let mut c = cites(m, id);
                    let before = c.len();
                    c.retain(|c| c.key != key);
                    if c.len() != before {
                        gone += before - c.len();
                        set_cites(m, id, &c);
                    }
                }
            };
            clean(&mut s.map);
            s.map.pages.iter_mut().for_each(|p| clean(&mut p.map));
            lib.put(&mut s.map);
            refresh(&mut s.map);
            Ok(json!({"cites": gone}))
        }),
        cmd!("source.style", "Zitierweise", ["Einfügen", "Quellen"], None, "{style: apa|harvard|chicago|mla|ieee}", always, |s, p| {
            let id = str_param(p, "style").ok_or("`style` fehlt")?;
            let mut lib = Library::of(&s.map);
            lib.style = STYLES.iter().find(|x| x.1 == id).map(|x| x.0).ok_or_else(|| format!("unbekannte Zitierweise „{id}“ (apa, harvard, chicago, mla, ieee)"))?;
            lib.put(&mut s.map);
            refresh(&mut s.map);
            Ok(json!({}))
        }),
        cmd!("node.cite", "Quelle zitieren", ["Einfügen", "Quellen"], None, "{id|path|find?, keys?: [Schlüssel] (ersetzt die Verweise des Punkts, leer entfernt sie), key?: Schlüssel (kommt dazu), at?: Stelle, etwa \"S. 12\"} – der Verweis steht in der Zitierweise unter dem Text, etwa (Müller, 2020, S. 12)", always, |s, p| {
            let id = s.target(p)?;
            let lib = Library::of(&s.map);
            let known = |k: &str| if lib.get(k).is_some() { Ok(k.to_string()) } else { Err(format!("die Quelle „{k}“ gibt es nicht (siehe inspect.sources)")) };
            let at = clean_text(str_param(p, "at").unwrap_or_default().trim());
            let mut c = cites(&s.map, id);
            if let Some(keys) = p.get("keys").and_then(Json::as_array) {
                let old = std::mem::take(&mut c);
                for k in keys.iter().filter_map(Json::as_str) {
                    let key = known(k)?;
                    // was schon da war, behält seine Stelle
                    c.push(old.iter().find(|o| o.key == key && at.is_empty()).cloned().unwrap_or(Cite { key, at: at.clone() }));
                }
            } else {
                let key = known(str_param(p, "key").ok_or("`key` oder `keys` fehlt")?)?;
                match c.iter_mut().find(|c| c.key == key) {
                    Some(c) => c.at = at,
                    None => c.push(Cite { key, at }),
                }
            }
            set_cites(&mut s.map, id, &c);
            refresh(&mut s.map);
            Ok(json!({"cites": c}))
        }),
        cmd!("source.bibliography", "Literaturverzeichnis", ["Einfügen", "Quellen"], None, "{all?: bool (auch nicht zitierte Quellen), title?: string (Standard „Literaturverzeichnis“)} – legt einen Hauptast mit allen Einträgen an oder bringt ihn auf den neuesten Stand; danach hält er sich selbst aktuell", some, |s, p| {
            let all = p.get("all").and_then(Json::as_bool);
            let old = branch(&s.map);
            let wide = all.unwrap_or_else(|| old.map_or(cited(&s.map).is_empty(), |i| s.map.nodes[i].prop(P_LIST) == Some("all")));
            if bibliography(&s.map, wide).is_empty() {
                return Err("noch ist keine Quelle zitiert – mit node.cite zitieren oder `all: true` angeben".into());
            }
            let id = old.unwrap_or_else(|| s.map.add_child(s.map.root, "Literaturverzeichnis"));
            if let Some(t) = str_param(p, "title").filter(|t| !t.trim().is_empty()) {
                s.map.nodes[id].text = t.trim().to_string();
            }
            s.map.nodes[id].set_prop(P_LIST, Some(if wide { "all" } else { "cited" }));
            refresh(&mut s.map);
            s.sel = id;
            Ok(json!({"id": id, "entries": s.map.nodes[id].children.len()}))
        }),
        cmd!("source.import", "Quellen einlesen", ["Einfügen", "Quellen"], None, "{text?: Inhalt, path?: Datei oder sources?: [Angaben wie bei source.add] – BibTeX (.bib), RIS (.ris) oder CSL-JSON (.json), wie Zotero, Citavi und Mendeley sie ausgeben} – {added, known, keys}", always, |s, p| {
            if let Some(list) = p.get("sources").and_then(Json::as_array) {
                let list = list.iter().map(source_param).collect::<Result<Vec<_>>>()?;
                return take_in(s, list);
            }
            let text = match (str_param(p, "text"), str_param(p, "path")) {
                (Some(t), _) => t.to_string(),
                (None, Some(f)) => {
                    let f = std::path::Path::new(f);
                    crate::disk::read(f).map(|b| crate::disk::decode(&b)).map_err(|e| crate::disk::failed(f, &e))?
                }
                _ => {
                    s.ui_requests.push(crate::engine::UiRequest::Dialog("sources"));
                    return Ok(json!({}));
                }
            };
            take_in(s, parse(&text)?)
        }),
        cmd!(query "inspect.sources", "Quellen lesen", [], None, "{} – {style, sources: [Angaben, dazu cited: Anzahl der Verweise auf dieser Seite, entry: fertiger Eintrag], styles}", always, |s, _| {
            let lib = Library::of(&s.map);
            let entries = bibliography(&s.map, true);
            let used: Vec<Cite> = s.map.preorder().into_iter().flat_map(|i| cites(&s.map, i)).collect();
            let list: Vec<Json> = lib.list.iter().map(|x| {
                let mut v = json!(x);
                v["cited"] = json!(used.iter().filter(|c| c.key == x.key).count());
                v["entry"] = json!(entries.iter().find(|e| e.0 == x.key).map(|e| &e.1));
                v
            }).collect();
            Ok(json!({"style": lib.style, "sources": list, "styles": STYLES.map(|s| json!({"style": s.1, "label": s.2}))}))
        }),
    ];
    #[cfg(not(target_arch = "wasm32"))]
    v.push(cmd!("source.zotero", "Aus Zotero übernehmen", ["Einfügen", "Quellen"], None, "{query?: Suchtext, limit?: number (Standard 50), dryRun?: bool (nur auflisten)} – holt Quellen aus dem laufenden Zotero ab Version 7 auf diesem Rechner; dort muss unter Einstellungen › Erweitert erlaubt sein, dass andere Anwendungen mit Zotero kommunizieren", always, |s, p| {
        let limit = p.get("limit").and_then(Json::as_u64).unwrap_or(50).clamp(1, 500) as usize;
        let list = zotero::search(str_param(p, "query").unwrap_or_default(), limit)?;
        if p.get("dryRun").and_then(Json::as_bool) == Some(true) {
            return Ok(json!({"found": list}));
        }
        take_in(s, list)
    }));
    v
}

fn take_in(s: &mut Session, list: Vec<Source>) -> Result<Json> {
    let mut lib = Library::of(&s.map);
    if lib.list.len() + list.len() > MAX_SOURCES {
        return Err(format!("höchstens {MAX_SOURCES} Quellen"));
    }
    let made: Vec<(String, bool)> = list.into_iter().map(|x| lib.add(x)).collect();
    lib.put(&mut s.map);
    refresh(&mut s.map);
    let added = made.iter().filter(|m| m.1).count();
    Ok(json!({"added": added, "known": made.len() - added, "keys": made.into_iter().map(|m| m.0).collect::<Vec<_>>()}))
}
