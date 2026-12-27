//! Änderungen nachverfolgen wie in Word: Jeder Punkt merkt sich, wer ihn wann eingefügt, gelöscht,
//! verschoben, umbenannt oder anders formatiert hat, bis jemand die Änderung annimmt oder ablehnt.
//!
//! Aufgezeichnet wird durch Vergleich ([`record`]): Die Sitzung behält den Stand nach dem letzten
//! Schritt und sieht nach jedem nach, worin sich die Map davon unterscheidet. So zählt alles, was
//! Befehle, Makros, MCP oder die Oberfläche direkt ändern, ohne dass sie davon wissen müssen.
//! Gelöschte Punkte bleiben bis zur Entscheidung als gelöscht markiert in der Map.
//!
//! Nicht nachverfolgt werden Lage, Einklappen, Kommentare, Beziehungen und die Gestaltung der Map.

use crate::model::{Map, Node, NodeId};
use serde::{Deserialize, Serialize};
use serde_json::Value as Json;
use std::collections::BTreeMap;

mod commands;
mod decide;
mod diff;
mod fields;
mod record;
pub(crate) use record::out_of_order;
mod view;
pub use commands::specs;
pub use decide::Verdict;
pub use diff::{merged, Merged, Origin};
pub use fields::field_label;
pub(crate) use record::is_no_edit;
pub use view::{Markup, MARKUPS};

/// Aufzeichnung an („true“), am zentralen Thema jeder Seite
pub const P_TRACK: &str = "MINDFREI_TRACK";
/// Grund, wenn ein schon markierter Punkt noch einmal gelöscht werden soll
pub const ALREADY_DELETED: &str = "der Punkt ist schon als gelöscht markiert";
/// Attribut der .mm-Datei mit den Änderungen eines Punkts
pub(crate) const FILE_KEY: &str = "MINDFREI_CHANGES";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// neuer Punkt
    Insert,
    /// Punkt samt allem darunter gelöscht
    Delete,
    /// Punkt an anderer Stelle
    Move,
    /// anderer Text
    Text,
    /// anderer Inhalt: Notiz, Link, Bild, Aufgabe … ([`Change::field`])
    Content,
    /// anderes Aussehen
    Format,
}

/// Eine offene Änderung an einem Punkt.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Change {
    pub kind: Kind,
    /// welcher Inhalt, nur bei [`Kind::Content`]
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub field: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub date: String,
    /// Stand davor: Feld und Wert, beim Verschieben der alte Platz
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub old: BTreeMap<String, Json>,
}

impl Change {
    /// Text vor der Änderung.
    pub fn old_text(&self) -> Option<&str> {
        self.old.get("text").and_then(Json::as_str)
    }
}

/// Eine Zeile der Änderungsliste: die Änderung `index` am Punkt `id`.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub id: NodeId,
    pub index: usize,
    pub change: Change,
    /// so viele Punkte darunter gehören dazu (eingefügt im selben Zug bzw. mit gelöscht)
    pub below: usize,
}

impl Node {
    fn mark(&self, kind: Kind) -> Option<&Change> {
        self.changes.iter().find(|c| c.kind == kind)
    }

    /// Alter und neuer Text in einem, wenn jemand den Text geändert hat. Haben ihn mehrere
    /// geändert, zählt der Stand vor der ersten Änderung.
    pub fn merged_text(&self) -> Option<Merged> {
        self.mark(Kind::Text).and_then(Change::old_text).filter(|_| !self.has_change(Kind::Insert)).map(|old| merged(old, &self.text))
    }

    /// Jetziger Wert eines Felds aus [`Change::old`].
    pub fn tracked_value(&self, field: &str) -> Json {
        fields::get(self, field)
    }

    pub fn has_change(&self, kind: Kind) -> bool {
        self.mark(kind).is_some()
    }
}

impl Map {
    /// Werden Änderungen aufgezeichnet?
    pub fn tracking(&self) -> bool {
        self.nodes[self.root].prop(P_TRACK) == Some("true")
    }

    /// Schaltet die Aufzeichnung auf allen Seiten.
    pub fn set_tracking(&mut self, on: bool) {
        let value = on.then_some("true");
        let put = |m: &mut Map| {
            if m.tracking() != on {
                let root = m.root;
                m.nodes[root].set_prop(P_TRACK, value);
            }
        };
        put(self);
        self.pages.iter_mut().for_each(|p| put(&mut p.map));
    }

    /// Liegt der Punkt in einem als gelöscht markierten Ast?
    pub fn marked_deleted(&self, id: NodeId) -> bool {
        let mut at = Some(id);
        while let Some(n) = at.and_then(|i| self.nodes.get(i)) {
            if n.has_change(Kind::Delete) {
                return true;
            }
            at = n.parent;
        }
        false
    }

    pub fn has_changes(&self) -> bool {
        self.nodes.iter().any(|n| n.alive && !n.changes.is_empty())
    }

    /// Kam seit `was` etwas hinzu, das als Änderung zählt? Annehmen und Ablehnen zählen nicht.
    pub fn recorded_since(&self, was: &crate::model::Nodes) -> bool {
        self.nodes.iter().enumerate().any(|(id, n)| match was.get(id) {
            _ if !n.alive || n.changes.is_empty() => false,
            Some(old) => n.changes.len() > old.changes.len() || (n.changes.len() == old.changes.len() && !fields::diff(old, n).is_empty()),
            None => true,
        })
    }

    /// Gibt es auf irgendeiner Seite offene Änderungen?
    pub fn any_changes(&self) -> bool {
        self.has_changes() || self.pages.iter().any(|p| p.map.has_changes())
    }

    /// Alle offenen Änderungen der Seite in Leserichtung. Im selben Zug eingefügte Äste sind eine.
    pub fn changes(&self) -> Vec<Entry> {
        if !self.has_changes() {
            return Vec::new();
        }
        let mut out = Vec::new();
        for id in self.preorder() {
            for (index, change) in self.nodes[id].changes.iter().enumerate() {
                let below = match change.kind {
                    Kind::Insert if self.nodes[id].parent.is_some_and(|p| self.nodes[p].changes.iter().any(|c| same_step(c, change))) => continue,
                    Kind::Insert => self.inserted_with(id).len() - 1,
                    Kind::Delete => self.descendants(id),
                    _ => 0,
                };
                out.push(Entry { id, index, change: change.clone(), below });
            }
        }
        out
    }

    /// Änderungen auf den anderen Seiten der Datei.
    pub fn changes_elsewhere(&self) -> usize {
        self.pages.iter().map(|p| p.map.changes().len()).sum()
    }

    fn descendants(&self, id: NodeId) -> usize {
        let mut n = 0;
        let mut stack = self.nodes[id].children.clone();
        while let Some(c) = stack.pop() {
            n += 1;
            stack.extend(&self.nodes[c].children);
        }
        n
    }

    /// Der eingefügte Punkt `id` und was im selben Zug darunter eingefügt wurde.
    fn inserted_with(&self, id: NodeId) -> Vec<NodeId> {
        let Some(own) = self.nodes[id].mark(Kind::Insert) else { return Vec::new() };
        let mut out = vec![id];
        let mut i = 0;
        while let Some(&at) = out.get(i) {
            out.extend(self.nodes[at].children.iter().copied().filter(|&c| self.nodes[c].changes.iter().any(|x| same_step(x, own))));
            i += 1;
        }
        out
    }
}

/// Zwei Einfügungen derselben Person zur selben Zeit.
fn same_step(a: &Change, b: &Change) -> bool {
    a.kind == Kind::Insert && b.kind == Kind::Insert && a.author == b.author && a.date == b.date
}

/// Worin sich zwei Stände eines Punkts unterscheiden: Art, Gruppe und Feld (ohne Lage und Kommentare).
pub(crate) fn differences(a: &Node, b: &Node) -> Vec<(Kind, String, String)> {
    fields::diff(a, b)
}

pub(crate) fn read_field(n: &Node, field: &str) -> Json {
    fields::get(n, field)
}

pub(crate) fn write_field(n: &mut Node, field: &str, v: &Json) {
    fields::set(n, field, v)
}

/// Änderungen, wie sie in der Datei stehen.
pub(crate) fn encode(list: &[Change]) -> String {
    serde_json::to_string(list).unwrap_or_default()
}

/// Gegenstück zu [`encode`]. Was nicht lesbar ist, fällt weg.
pub(crate) fn decode(s: &str) -> Vec<Change> {
    let list: Vec<Json> = serde_json::from_str(s).unwrap_or_default();
    list.into_iter().filter_map(|v| serde_json::from_value(v).ok()).collect()
}

#[cfg(test)]
mod tests;
