//! Überprüfen: Fundstellen einer Suche mit Umgebung, Wörter zählen.

use crate::engine::{always, cmd, str_param, CommandSpec, Result, Session};
use crate::matching::{ranges, Matching};
use crate::model::{Map, NodeId, COMMENT};
use serde_json::{json, Value as Json};

/// Zeichen vor und nach der Fundstelle, die eine Trefferliste zeigt.
const AROUND: usize = 28;

/// Eine Fundstelle der Suche.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hit {
    pub id: NodeId,
    /// Seite, auf der der Punkt steht (0-basiert)
    pub page: usize,
    /// `text`, `note`, `comment`, `callout`, `cell`, `summary`, `arrow` (Beschriftung einer Beziehung) oder der Name der Angabe (z. B. „Tags“)
    pub field: String,
    pub before: String,
    pub found: String,
    pub after: String,
}

/// Zählung wie „Wörter zählen“.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    pub topics: usize,
    pub words: usize,
    /// ohne Leerzeichen
    pub chars: usize,
    pub chars_with_spaces: usize,
}

impl Counts {
    /// Zählt `t` dazu.
    pub fn add(&mut self, t: &str) {
        self.words += t.split_whitespace().filter(|w| w.chars().any(char::is_alphanumeric)).count();
        self.chars += t.chars().filter(|c| !c.is_whitespace()).count();
        self.chars_with_spaces += t.chars().filter(|c| !matches!(c, '\n' | '\r')).count();
    }
}

fn hit(id: NodeId, field: &str, text: &str, (a, b): (usize, usize)) -> Hit {
    let flat = |s: &str| s.replace(['\n', '\t', '\u{2028}'], " ");
    let from = text[..a].char_indices().rev().nth(AROUND - 1).map_or(0, |(i, _)| i);
    let to = text[b..].char_indices().nth(AROUND).map_or(text.len(), |(i, _)| b + i);
    let (dots_a, dots_b) = (if from > 0 { "…" } else { "" }, if to < text.len() { "…" } else { "" });
    Hit { id, page: 0, field: field.into(), before: format!("{dots_a}{}", flat(&text[from..a])), found: flat(&text[a..b]), after: format!("{}{dots_b}", flat(&text[b..to])) }
}

/// Zellen, deren Inhalt eine Formel ausrechnet; Ersetzen lässt sie stehen.
fn computed(n: &crate::model::Node) -> std::collections::HashSet<(usize, usize)> {
    let t = crate::table::Table::of(n);
    t.iter().flat_map(|t| t.fmt.cells.iter()).filter(|(_, f)| f.formula.is_some()).map(|(at, _)| *at).collect()
}

fn cells(t: &[Vec<String>]) -> impl Iterator<Item = ((usize, usize), &String)> {
    t.iter().enumerate().flat_map(|(r, row)| row.iter().enumerate().map(move |(c, s)| ((r, c), s)))
}

impl Map {
    /// Alle Fundstellen in Text, Tabelle, Notiz, Callout, Zusammenfassung, Kommentaren und Angaben, in Leserichtung.
    /// Die Beschriftung einer Beziehung gehört zu dem Punkt, von dem sie ausgeht.
    pub fn search(&self, query: &str) -> Vec<Hit> {
        self.search_with(query, Matching::default())
    }

    /// Wie [`Map::search`], mit Groß- und Kleinschreibung, ganzen Wörtern oder einem Muster.
    pub fn search_with(&self, query: &str, how: Matching) -> Vec<Hit> {
        let mut out = Vec::new();
        if query.is_empty() {
            return out;
        }
        for id in self.preorder() {
            let n = &self.nodes[id];
            let mut add = |field: &str, text: &str| out.extend(ranges(text, query, how).into_iter().map(|r| hit(id, field, text, r)));
            add("text", &n.text);
            for cell in n.table.iter().flat_map(|t| t.iter().flatten()) {
                add("cell", cell);
            }
            add("note", &n.note);
            add("callout", n.callout.as_deref().unwrap_or_default());
            add("summary", n.summary.as_deref().unwrap_or_default());
            for a in self.arrows.iter().filter(|a| a.from == id) {
                add("arrow", &a.label);
            }
            for (key, value) in &n.attributes {
                add(if key == COMMENT { "comment" } else { key }, value);
            }
        }
        out
    }

    /// Wie [`Map::search_with`], mit `all` auf allen Seiten der Datei in ihrer Reihenfolge.
    pub fn search_pages(&self, query: &str, how: Matching, all: bool) -> Vec<Hit> {
        let on = |j| self.page(j).map_or_else(Vec::new, |m| m.search_with(query, how));
        self.page_range(all).flat_map(|j| on(j).into_iter().map(move |h| Hit { page: j, ..h })).collect()
    }

    /// Wie [`Map::count_words`], für alle Punkte aller Seiten.
    pub fn count_all_pages(&self, extra: bool) -> Counts {
        let mut sum = Counts::default();
        for c in self.page_range(true).filter_map(|j| self.page(j)).map(|m| m.count_words(&m.preorder(), extra)) {
            sum.topics += c.topics;
            sum.words += c.words;
            sum.chars += c.chars;
            sum.chars_with_spaces += c.chars_with_spaces;
        }
        sum
    }

    /// Alles, was „Ersetzen“ an einem Punkt ändert: was auf der Map steht, mit `notes` auch die Notiz.
    pub fn written(&self, id: NodeId, notes: bool) -> Vec<&str> {
        let n = &self.nodes[id];
        let done = computed(n);
        let cells = n.table.iter().flat_map(|t| cells(t)).filter(move |(at, _)| !done.contains(at)).map(|(_, c)| c.as_str());
        let labels = [&n.callout, &n.summary].into_iter().flatten().map(String::as_str);
        let arrows = self.arrows.iter().filter(|a| a.from == id).map(|a| a.label.as_str());
        [n.text.as_str()].into_iter().chain(cells).chain(labels).chain(arrows).chain(notes.then_some(n.note.as_str())).collect()
    }

    /// Wie [`Map::written`], zum Ändern.
    pub(crate) fn written_mut(&mut self, id: NodeId, notes: bool) -> Vec<&mut String> {
        let n = &mut self.nodes[id];
        let done = computed(n);
        let cells = n.table.iter_mut().flat_map(|t| t.iter_mut().enumerate().flat_map(|(r, row)| row.iter_mut().enumerate().map(move |(c, s)| ((r, c), s))));
        let cells = cells.filter(move |(at, _)| !done.contains(at)).map(|(_, c)| c);
        let labels = [&mut n.callout, &mut n.summary].into_iter().flatten();
        let arrows = self.arrows.iter_mut().filter(|a| a.from == id).map(|a| &mut a.label);
        [&mut n.text].into_iter().chain(cells).chain(labels).chain(arrows).chain(notes.then_some(&mut n.note)).collect()
    }

    /// Wörter und Zeichen der Punkte in `ids`; `extra` zählt Notizen, Callouts, Zusammenfassungen und Kommentare mit.
    /// Als gelöscht Markiertes zählt wie in Word nicht.
    pub fn count_words(&self, ids: &[NodeId], extra: bool) -> Counts {
        // `false`: der Punkt oder einer darüber ist als gelöscht markiert
        let stays = |mut id: NodeId| loop {
            let n = &self.nodes[id];
            if n.has_change(crate::track::Kind::Delete) {
                break false;
            }
            match n.parent {
                Some(p) => id = p,
                None => break true,
            }
        };
        let marked = self.has_changes();
        let ids: Vec<NodeId> = ids.iter().copied().filter(|&i| self.nodes.get(i).is_some() && (!marked || stays(i))).collect();
        let mut c = Counts { topics: ids.len(), ..Default::default() };
        let mut add = |t: &str| c.add(t);
        for n in ids.iter().map(|&id| &self.nodes[id]) {
            add(&n.text);
            for cell in n.table.iter().flat_map(|t| t.iter().flatten()) {
                add(cell);
            }
            if extra {
                add(&n.note);
                add(n.callout.as_deref().unwrap_or_default());
                add(n.summary.as_deref().unwrap_or_default());
                for c in n.comments() {
                    add(&c.text);
                }
            }
        }
        c
    }
}

fn subtree(s: &Session, p: &Json) -> Result<Vec<NodeId>> {
    if p.get("id").is_none() && p.get("path").is_none() {
        return Ok(s.map.preorder());
    }
    let mut ids = Vec::new();
    let mut stack = vec![s.target(p)?];
    while let Some(id) = stack.pop() {
        ids.push(id);
        stack.extend(s.map.nodes[id].children.iter().copied());
    }
    Ok(ids)
}

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(query "inspect.matches", "Fundstellen", ["Start", "Suchen"], None, "{query: string, limit?: number (200), matchCase?: bool, wholeWord?: bool, regex?: bool (query ist ein regulärer Ausdruck), allPages?: bool (alle Seiten der Datei statt nur der offenen)} – alle Fundstellen in Text, Tabelle (cell), Notiz (note), Callout, Zusammenfassung (summary), Beschriftung der Beziehungen (arrow), Kommentaren (comment) und Angaben wie Tags; sonst Groß- und Kleinschreibung egal, \" und ' finden auch typografische Anführungszeichen und Apostrophe; liefert {count, hits: [{id, page (0-basiert, für page.switch), path, field, before, found, after}]}", always, |s, p| {
            let q = str_param(p, "query").filter(|q| !q.is_empty()).ok_or("`query` fehlt")?;
            let limit = p.get("limit").and_then(Json::as_u64).unwrap_or(200) as usize;
            let on = |key: &str| p.get(key).and_then(Json::as_bool).unwrap_or(false);
            let how = Matching { case: on("matchCase"), word: on("wholeWord"), pattern: on("regex") };
            crate::matching::check(q, how)?;
            let hits = s.map.search_pages(q, how, on("allPages"));
            let list: Vec<Json> = hits.iter().take(limit).map(|h| json!({"id": h.id, "page": h.page, "path": s.map.page(h.page).map_or_else(String::new, |m| m.path_of(h.id)), "field": h.field, "before": h.before, "found": h.found, "after": h.after})).collect();
            Ok(json!({"count": hits.len(), "hits": list}))
        }),
        cmd!(query "inspect.words", "Wörter zählen", ["Überprüfen", "Rechtschreibung"], None, "{id|path?: Teilbaum, notes?: bool (auch Notizen, Callouts und Kommentare), allPages?: bool (alle Seiten der Datei; nicht zusammen mit id oder path)} – {topics, words, chars, charsWithSpaces}", always, |s, p| {
            let on = |key: &str| p.get(key).and_then(Json::as_bool).unwrap_or(false);
            let part = p.get("id").is_some() || p.get("path").is_some();
            if part && on("allPages") {
                return Err("allPages zählt die ganze Datei und geht nicht zusammen mit id oder path".into());
            }
            let c = if on("allPages") { s.map.count_all_pages(on("notes")) } else { s.map.count_words(&subtree(s, p)?, on("notes")) };
            Ok(json!({"topics": c.topics, "words": c.words, "chars": c.chars, "charsWithSpaces": c.chars_with_spaces}))
        }),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session() -> Session {
        let mut s = Session::default();
        let root = s.map.root;
        s.map.nodes[root].text = "Straße ÄPFEL und Äpfel".into();
        s.map.nodes[root].note = "erste Zeile\nzweite äpfel Zeile".into();
        s.execute("node.comment", json!({"id": root, "text": "Mehr Äpfel", "author": "A", "date": "1.1."})).unwrap();
        s.execute("node.comment", json!({"id": root, "text": "zwei", "author": "B", "date": "2.1."})).unwrap();
        s
    }

    #[test]
    fn search_finds_every_place_with_context() {
        let s = session();
        let hits = s.map.search("äpfel");
        assert_eq!(hits.iter().map(|h| h.field.as_str()).collect::<Vec<_>>(), ["text", "text", "note", "comment"]);
        assert_eq!((hits[0].before.as_str(), hits[0].found.as_str(), hits[0].after.as_str()), ("Straße ", "ÄPFEL", " und Äpfel"));
        assert_eq!(hits[2].before, "erste Zeile zweite ");
        assert!(s.map.search("").is_empty() && s.map.search("gibt es nicht").is_empty());
        // Zeichen, die klein geschrieben länger werden, verschieben die Fundstelle nicht
        assert_eq!(ranges("İİabc", "abc", Matching::default()), [(4, 7)]);
        let long = "x".repeat(60) + "ziel" + &"y".repeat(60);
        let h = hit(0, "text", &long, ranges(&long, "ziel", Matching::default())[0]);
        assert_eq!(h.before.chars().count(), AROUND + 1);
        assert!(h.before.starts_with('…') && h.after.ends_with('…'));
    }

    #[test]
    fn comments_are_listed_and_cleared_in_one_step() {
        let mut s = session();
        let root = s.map.root;
        let v = s.execute("inspect.comments", json!({})).unwrap();
        assert_eq!(v[1]["text"], "zwei");
        assert_eq!(v[1]["index"], 1);
        s.execute("node.lock", json!({"id": root, "locked": true})).unwrap();
        assert_eq!(s.execute("comment.clear", json!({})).unwrap()["removed"], 0);
        s.execute("node.lock", json!({"id": root, "locked": false})).unwrap();
        assert_eq!(s.execute("comment.clear", json!({})).unwrap()["removed"], 2);
        s.execute("edit.undo", json!({})).unwrap();
        assert_eq!(s.map.nodes[root].comments().len(), 2);
    }

    #[test]
    fn words_are_counted_like_in_a_text_program() {
        let mut s = session();
        let root = s.map.root;
        let c = s.map.count_words(&[root], false);
        assert_eq!((c.topics, c.words, c.chars, c.chars_with_spaces), (1, 4, 19, 22));
        assert_eq!(s.map.count_words(&[root], true).words, 4 + 5 + 2 + 1);
        // als gelöscht Markiertes zählt nicht mehr, auch nicht, was darunter hängt
        let a = s.map.add_child(root, "eins zwei");
        let b = s.map.add_child(a, "drei");
        let all = s.map.count_words(&[root, a, b], false);
        s.execute("track.set", json!({"on": true})).unwrap();
        s.execute("node.delete", json!({"id": a})).unwrap();
        let now = s.map.count_words(&[root, a, b], false);
        assert_eq!((now.words + 3, now.topics + 2), (all.words, all.topics));
    }
}
