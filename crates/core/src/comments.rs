//! Kommentare wie in Word: je Punkt mehrere Threads aus Kommentar und Antworten, jeder Thread
//! offen oder aufgelöst.
//!
//! Gespeichert wird je Eintrag ein Attribut „Kommentar“ mit `Autor (Datum): Text`. Eine Antwort
//! beginnt mit [`REPLY`] und gehört zum Thread davor, ein aufgelöster Thread beginnt mit
//! [`RESOLVED`]. So bleiben alte Dateien lesbar, und andere Programme zeigen den Wortlaut.

use crate::engine::{always, cmd, str_param, CommandSpec, Result, Session};
use crate::model::{Map, Node, NodeId, COMMENT};
use serde_json::{json, Value as Json};

const REPLY: &str = "↳ ";
const RESOLVED: &str = "✓ ";
pub(crate) const NO_COMMENT: &str = "der Punkt hat keinen Kommentar";
const CLOSED: &str = "der Thread ist aufgelöst. Zuerst mit node.commentResolve {resolved: false} wieder öffnen";

/// Ein Eintrag: Kommentar oder Antwort.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Comment {
    pub author: String,
    pub date: String,
    pub text: String,
    /// Antwort im Thread davor
    pub reply: bool,
    /// Thread aufgelöst (nur am ersten Eintrag)
    pub resolved: bool,
}

/// Ein Thread: der Kommentar und seine Antworten, am Punkt hintereinander ab Nummer `index`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Thread {
    pub id: NodeId,
    pub index: usize,
    pub entries: Vec<Comment>,
}

impl Thread {
    pub fn resolved(&self) -> bool {
        self.entries.first().is_some_and(|c| c.resolved)
    }

    pub fn holds(&self, index: usize) -> bool {
        (self.index..self.index + self.entries.len()).contains(&index)
    }
}

impl Comment {
    pub(crate) fn parse(v: &str) -> Self {
        let (reply, v) = v.strip_prefix(REPLY).map_or((false, v), |v| (true, v));
        let (resolved, v) = v.strip_prefix(RESOLVED).map_or((false, v), |v| (true, v));
        let (head, text) = v.split_once(": ").unwrap_or(("", v));
        let (author, date) = match head.rsplit_once(" (") {
            Some((a, d)) => (a, d.trim_end_matches(')')),
            None => (head, ""),
        };
        Comment { author: author.into(), date: date.into(), text: text.into(), reply, resolved }
    }

    /// Wortlaut wie in der Datei. Zeichen, an denen Name, Datum und Text getrennt werden, fallen in
    /// Name und Datum weg.
    pub fn encode(&self) -> String {
        let plain = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ").replace(": ", ":");
        let author = plain(self.author.trim_start_matches(['↳', '✓', ' ']));
        let author = author.trim_end_matches(':');
        let date = plain(&self.date.replace(['(', ')'], ""));
        let mark = if self.reply { REPLY } else if self.resolved { RESOLVED } else { "" };
        if date.is_empty() { format!("{mark}{author}: {}", self.text) } else { format!("{mark}{author} ({date}): {}", self.text) }
    }
}

impl Node {
    /// Alle Kommentare und Antworten in der Reihenfolge am Punkt.
    pub fn comments(&self) -> Vec<Comment> {
        let mut out: Vec<Comment> = self.attributes.iter().filter(|(k, _)| k == COMMENT).map(|(_, v)| Comment::parse(v)).collect();
        // ohne Kommentar davor ist auch eine Antwort der Anfang eines Threads
        if let Some(first) = out.first_mut() {
            first.reply = false;
        }
        out
    }

    pub fn has_comments(&self) -> bool {
        self.attributes.iter().any(|(k, _)| k == COMMENT)
    }

    /// Stellen der Kommentare in den Attributen
    fn comment_slots(&self) -> Vec<usize> {
        self.attributes.iter().enumerate().filter(|(_, (k, _))| k == COMMENT).map(|(i, _)| i).collect()
    }
}

impl Map {
    /// Threads eines Punkts.
    pub fn threads(&self, id: NodeId) -> Vec<Thread> {
        let mut out: Vec<Thread> = Vec::new();
        for (index, c) in self.nodes[id].comments().into_iter().enumerate() {
            match out.last_mut() {
                Some(t) if c.reply => t.entries.push(c),
                _ => out.push(Thread { id, index, entries: vec![c] }),
            }
        }
        out
    }

    /// Alle Threads in Leserichtung.
    pub fn all_threads(&self) -> Vec<Thread> {
        self.preorder().into_iter().flat_map(|id| self.threads(id)).collect()
    }
}

/// Punkt, Thread und Nummer des Kommentars, den `id`/`path` und der Parameter `key` nennen.
fn named(s: &Session, p: &Json, key: &str) -> Result<(NodeId, Thread, usize)> {
    let id = s.target(p)?;
    let i = p.get(key).and_then(Json::as_u64).ok_or_else(|| format!("`{key}` fehlt"))? as usize;
    let t = s.map.threads(id).into_iter().find(|t| t.holds(i)).ok_or("kein solcher Kommentar")?;
    Ok((id, t, i))
}

/// Datum und Uhrzeit, wie sie an Kommentaren und Änderungen stehen.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn stamp(t: chrono::DateTime<chrono::Local>) -> String {
    t.format("%Y-%m-%d %H:%M").to_string()
}

/// Woran ein gespeicherter Eintrag zu erkennen ist, auch wenn sein Text oder Zustand sich ändert.
pub(crate) fn identity(v: &str) -> String {
    let c = Comment::parse(v);
    if c.author.is_empty() && c.date.is_empty() {
        return v.into();
    }
    format!("{} {} {}", c.reply, c.date, c.author)
}

/// Datum und Uhrzeit dieses Rechners.
pub fn now() -> String {
    #[cfg(not(target_arch = "wasm32"))]
    return stamp(chrono::Local::now());
    #[cfg(target_arch = "wasm32")]
    {
        let t = crate::engine::today_string();
        crate::model::normalize_date(&t).unwrap_or(t)
    }
}

fn text_of(p: &Json) -> Result<&str> {
    Ok(str_param(p, "text").filter(|t| !t.trim().is_empty()).ok_or("`text` fehlt")?)
}

/// Ersetzt den Eintrag mit der Nummer `index`; ist er schon so, bleibt alles, wie es ist.
fn put(s: &mut Session, id: NodeId, index: usize, c: &Comment) {
    let n = &mut s.map.nodes[id];
    if let Some(&at) = n.comment_slots().get(index) {
        n.attributes[at].1 = c.encode();
    }
}

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!("node.comment", "Kommentar", ["Einfügen", "Kommentar"], None, "{id|path|find?, text: string, author?: string, date?: string (JJJJ-MM-TT HH:MM, Standard: jetzt), replyTo?: number (index eines Kommentars dieses Punkts: als Antwort in seinen Thread)} – liefert {comments: Anzahl, index}", always, |s, p| {
            let text = text_of(p)?.to_string();
            let author = str_param(p, "author").filter(|a| !a.trim().is_empty()).unwrap_or("Mindfrei").to_string();
            let date = str_param(p, "date").map_or_else(now, String::from);
            let reply = p.get("replyTo").is_some_and(|v| !v.is_null());
            let c = Comment { author, date, text, reply, resolved: false };
            let (id, index) = if reply {
                let (id, t, _) = named(s, p, "replyTo")?;
                if t.resolved() {
                    return Err(CLOSED.into());
                }
                (id, t.index + t.entries.len())
            } else {
                let id = s.target(p)?;
                (id, s.map.nodes[id].comments().len())
            };
            let n = &mut s.map.nodes[id];
            let at = n.comment_slots().get(index).copied().unwrap_or(n.attributes.len());
            n.attributes.insert(at, (COMMENT.into(), c.encode()));
            Ok(json!({"comments": n.comments().len(), "index": index}))
        }),
        cmd!("node.commentSet", "Kommentar bearbeiten", ["Überprüfen", "Kommentare"], None, "{id|path|find?, index: number, text: string} – neuer Text für einen Kommentar oder eine Antwort; Name und Datum bleiben", always, |s, p| {
            let text = text_of(p)?.to_string();
            let (id, t, i) = named(s, p, "index")?;
            if t.resolved() {
                return Err(CLOSED.into());
            }
            put(s, id, i, &Comment { text, ..t.entries[i - t.index].clone() });
            Ok(json!({}))
        }),
        cmd!("node.commentResolve", "Thread auflösen", ["Überprüfen", "Kommentare"], None, "{id|path|find?, index: number, resolved?: bool (Standard true; false öffnet den Thread erneut)}", always, |s, p| {
            let (id, t, _) = named(s, p, "index")?;
            let resolved = p.get("resolved").and_then(Json::as_bool).unwrap_or(true);
            put(s, id, t.index, &Comment { resolved, ..t.entries[0].clone() });
            Ok(json!({"resolved": resolved}))
        }),
        cmd!("node.commentRemove", "Kommentar löschen", [], None, "{id|path|find?, index: number} – ein Kommentar nimmt seine Antworten mit, eine Antwort geht allein", always, |s, p| {
            let (id, t, i) = named(s, p, "index")?;
            let gone = if i == t.index { t.entries.len() } else { 1 };
            let n = &mut s.map.nodes[id];
            for at in n.comment_slots().into_iter().skip(i).take(gone).rev() {
                n.attributes.remove(at);
            }
            Ok(json!({"removed": gone}))
        }),
        cmd!(query "inspect.comments", "Kommentare auflisten", ["Überprüfen", "Kommentare"], None, "{resolved?: bool (nur aufgelöste bzw. nur offene Threads), allPages?: bool (alle Seiten der Datei)} – alle Kommentare der offenen Seite mit page (0-basiert), Punkt (id, path), index (für node.commentSet, node.commentResolve, node.commentRemove und replyTo), thread (index des ersten Kommentars im Thread), reply (Antwort), resolved, author, date und text", always, |s, p| {
            let only = p.get("resolved").and_then(Json::as_bool);
            let mut out = Vec::new();
            let all = p.get("allPages").and_then(Json::as_bool).unwrap_or(false);
            for (page, m) in s.map.page_range(all).filter_map(|j| Some((j, s.map.page(j)?))) {
                for t in m.all_threads().iter().filter(|t| only.is_none_or(|r| r == t.resolved())) {
                    let path = m.path_of(t.id);
                    for (i, c) in t.entries.iter().enumerate() {
                        out.push(json!({"page": page, "id": t.id, "path": path, "index": t.index + i, "thread": t.index, "reply": c.reply, "resolved": t.resolved(), "author": c.author, "date": c.date, "text": c.text}));
                    }
                }
            }
            Ok(json!(out))
        }),
        cmd!("comment.clear", "Alle Kommentare löschen", ["Überprüfen", "Kommentare"], None, "{id|path?: nur dieser Punkt, resolved?: true (nur aufgelöste Threads)} – löscht alle Kommentare der Seite in einem Schritt; gesperrte Themen bleiben unverändert", always, |s, p| {
            let ids = if p.get("id").is_some() || p.get("path").is_some() { vec![s.target(p)?] } else { s.map.preorder() };
            let only = p.get("resolved").and_then(Json::as_bool).unwrap_or(false);
            let mut removed = 0;
            for id in ids {
                if s.map.nodes[id].locked() {
                    continue;
                }
                let gone: Vec<usize> = s.map.threads(id).iter().filter(|t| !only || t.resolved()).flat_map(|t| t.index..t.index + t.entries.len()).collect();
                let n = &mut s.map.nodes[id];
                let slots = n.comment_slots();
                for &i in gone.iter().rev() {
                    n.attributes.remove(slots[i]);
                }
                removed += gone.len();
            }
            Ok(json!({"removed": removed}))
        }),
    ]
}

#[cfg(test)]
mod tests;
