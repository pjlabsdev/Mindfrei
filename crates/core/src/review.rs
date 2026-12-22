//! Überprüfen: Fundstellen einer Suche mit Umgebung, alle Kommentare der Map, Wörter zählen.

use crate::engine::{always, cmd, str_param, CommandSpec, Result, Session};
use crate::model::{Map, NodeId, COMMENT};
use serde_json::{json, Value as Json};

/// Zeichen vor und nach der Fundstelle, die eine Trefferliste zeigt.
const AROUND: usize = 28;

/// Eine Fundstelle der Suche.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hit {
    pub id: NodeId,
    /// `text`, `note`, `comment`, `callout`, `cell` oder der Name der Angabe (z. B. „Tags“)
    pub field: String,
    pub before: String,
    pub found: String,
    pub after: String,
}

/// Ein Kommentar der Map.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommentRef {
    pub id: NodeId,
    /// Nummer am Punkt, wie bei `node.commentRemove`
    pub index: usize,
    pub author: String,
    pub date: String,
    pub text: String,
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

/// Bytebereiche aller Fundstellen, ohne Rücksicht auf Groß- und Kleinschreibung.
fn ranges(text: &str, query: &str) -> Vec<(usize, usize)> {
    let q: Vec<char> = query.chars().flat_map(char::to_lowercase).collect();
    if q.is_empty() {
        return Vec::new();
    }
    // kleingeschriebene Zeichen mit ihrer Stelle im Original („İ“ wird zu zwei Zeichen)
    let low: Vec<(char, usize, usize)> = text.char_indices().flat_map(|(i, c)| c.to_lowercase().map(move |l| (l, i, i + c.len_utf8()))).collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i + q.len() <= low.len() {
        if low[i..i + q.len()].iter().zip(&q).all(|(a, b)| a.0 == *b) {
            out.push((low[i].1, low[i + q.len() - 1].2));
            i += q.len();
        } else {
            i += 1;
        }
    }
    out
}

fn hit(id: NodeId, field: &str, text: &str, (a, b): (usize, usize)) -> Hit {
    let flat = |s: &str| s.replace(['\n', '\t', '\u{2028}'], " ");
    let from = text[..a].char_indices().rev().nth(AROUND - 1).map_or(0, |(i, _)| i);
    let to = text[b..].char_indices().nth(AROUND).map_or(text.len(), |(i, _)| b + i);
    let (dots_a, dots_b) = (if from > 0 { "…" } else { "" }, if to < text.len() { "…" } else { "" });
    Hit { id, field: field.into(), before: format!("{dots_a}{}", flat(&text[from..a])), found: flat(&text[a..b]), after: format!("{}{dots_b}", flat(&text[b..to])) }
}

impl Map {
    /// Alle Fundstellen in Text, Tabelle, Notiz, Callout, Kommentaren und Angaben, in Leserichtung.
    pub fn search(&self, query: &str) -> Vec<Hit> {
        let mut out = Vec::new();
        if query.is_empty() {
            return out;
        }
        for id in self.preorder() {
            let n = &self.nodes[id];
            let mut add = |field: &str, text: &str| out.extend(ranges(text, query).into_iter().map(|r| hit(id, field, text, r)));
            add("text", &n.text);
            for cell in n.table.iter().flat_map(|t| t.iter().flatten()) {
                add("cell", cell);
            }
            add("note", &n.note);
            add("callout", n.callout.as_deref().unwrap_or_default());
            for (key, value) in &n.attributes {
                add(if key == COMMENT { "comment" } else { key }, value);
            }
        }
        out
    }

    /// Alle Kommentare in Leserichtung.
    pub fn all_comments(&self) -> Vec<CommentRef> {
        self.preorder()
            .into_iter()
            .flat_map(|id| self.nodes[id].comments().into_iter().enumerate().map(move |(index, (author, date, text))| CommentRef { id, index, author, date, text }))
            .collect()
    }

    /// Wörter und Zeichen der Punkte in `ids`; `extra` zählt Notizen, Callouts und Kommentare mit.
    pub fn count_words(&self, ids: &[NodeId], extra: bool) -> Counts {
        let mut c = Counts { topics: ids.len(), ..Default::default() };
        let mut add = |t: &str| {
            c.words += t.split_whitespace().filter(|w| w.chars().any(char::is_alphanumeric)).count();
            c.chars += t.chars().filter(|c| !c.is_whitespace()).count();
            c.chars_with_spaces += t.chars().filter(|c| !matches!(c, '\n' | '\r')).count();
        };
        for n in ids.iter().filter_map(|&id| self.nodes.get(id)) {
            add(&n.text);
            for cell in n.table.iter().flat_map(|t| t.iter().flatten()) {
                add(cell);
            }
            if extra {
                add(&n.note);
                add(n.callout.as_deref().unwrap_or_default());
                for (_, _, text) in n.comments() {
                    add(&text);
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
        cmd!(query "inspect.matches", "Fundstellen", ["Start", "Suchen"], None, "{query: string, limit?: number (200)} – alle Fundstellen in Text, Tabelle (cell), Notiz (note), Callout, Kommentaren (comment) und Angaben wie Tags; Groß- und Kleinschreibung egal; liefert {count, hits: [{id, path, field, before, found, after}]}", always, |s, p| {
            let q = str_param(p, "query").filter(|q| !q.is_empty()).ok_or("`query` fehlt")?;
            let limit = p.get("limit").and_then(Json::as_u64).unwrap_or(200) as usize;
            let hits = s.map.search(q);
            let list: Vec<Json> = hits.iter().take(limit).map(|h| json!({"id": h.id, "path": s.path_of(h.id), "field": h.field, "before": h.before, "found": h.found, "after": h.after})).collect();
            Ok(json!({"count": hits.len(), "hits": list}))
        }),
        cmd!(query "inspect.comments", "Kommentare auflisten", ["Überprüfen", "Kommentare"], None, "{} – alle Kommentare der Seite mit Punkt (id, path), index (für node.commentRemove), author, date und text", always, |s, _| {
            Ok(json!(s.map.all_comments().iter().map(|c| json!({"id": c.id, "path": s.path_of(c.id), "index": c.index, "author": c.author, "date": c.date, "text": c.text})).collect::<Vec<_>>()))
        }),
        cmd!(query "inspect.words", "Wörter zählen", ["Überprüfen", "Rechtschreibung"], None, "{id|path?: Teilbaum, notes?: bool (auch Notizen, Callouts und Kommentare)} – {topics, words, chars, charsWithSpaces}", always, |s, p| {
            let c = s.map.count_words(&subtree(s, p)?, p.get("notes").and_then(Json::as_bool).unwrap_or(false));
            Ok(json!({"topics": c.topics, "words": c.words, "chars": c.chars, "charsWithSpaces": c.chars_with_spaces}))
        }),
        cmd!("comment.clear", "Alle Kommentare löschen", ["Überprüfen", "Kommentare"], None, "{id|path?: nur dieser Punkt} – löscht alle Kommentare der Seite in einem Schritt; gesperrte Themen bleiben unverändert", always, |s, p| {
            let ids = if p.get("id").is_some() || p.get("path").is_some() { vec![s.target(p)?] } else { s.map.preorder() };
            let mut removed = 0;
            for id in ids {
                let n = &mut s.map.nodes[id];
                if n.locked() {
                    continue;
                }
                let before = n.attributes.len();
                n.attributes.retain(|(k, _)| k != COMMENT);
                removed += before - n.attributes.len();
            }
            Ok(json!({"removed": removed}))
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
        assert_eq!(ranges("İİabc", "abc"), [(4, 7)]);
        let long = "x".repeat(60) + "ziel" + &"y".repeat(60);
        let h = hit(0, "text", &long, ranges(&long, "ziel")[0]);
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
        assert_eq!(s.map.all_comments().len(), 2);
    }

    #[test]
    fn words_are_counted_like_in_a_text_program() {
        let s = session();
        let root = s.map.root;
        let c = s.map.count_words(&[root], false);
        assert_eq!((c.topics, c.words, c.chars, c.chars_with_spaces), (1, 4, 19, 22));
        assert_eq!(s.map.count_words(&[root], true).words, 4 + 5 + 2 + 1);
    }
}
