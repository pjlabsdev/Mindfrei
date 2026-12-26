//! Wo zuletzt etwas geändert wurde: abgelesen aus dem Verlauf, nicht eigens mitgeschrieben.

use super::history::History;
use super::*;
use crate::model::Node;

/// Der Punkt, um den es bei einem Schritt ging. `changed` sind die Punkte mit ihrem Stand davor,
/// `len` ihre Zahl davor und `grown` danach.
fn place<'a>(changed: impl Iterator<Item = (NodeId, &'a Node)>, len: usize, grown: usize, now: &Map) -> Option<NodeId> {
    let alive = |i: NodeId| now.nodes.get(i).filter(|n| n.alive);
    // ein neuer Punkt; kamen mehrere auf einmal, der oberste davon
    if let Some(new) = (len..grown).find(|&i| alive(i).is_some()) {
        return Some(new);
    }
    let mut parent = None;
    for (i, old) in changed {
        let Some(n) = alive(i) else { continue };
        if n.children == old.children {
            // nur ein- oder ausgeklappt ist nicht bearbeitet
            let only_folded = n.folded != old.folded && { let mut o = old.clone(); o.folded = n.folded; o == *n };
            if !only_folded {
                return Some(i);
            }
        } else {
            parent = parent.or(Some(i));
        }
    }
    parent
}

impl History {
    /// Punkte der jüngsten Schritte, neuester zuerst, jeder einmal und höchstens `max`.
    fn places(&self, now: &Map, max: usize) -> Vec<NodeId> {
        let mut out: Vec<NodeId> = Vec::new();
        let mut put = |p: Option<NodeId>| {
            if let Some(p) = p.filter(|p| !out.contains(p)) {
                out.push(p);
            }
            out.len() < max
        };
        let Some((_, top)) = self.last() else { return out };
        if top.page_index == now.page_index {
            let changed = top.nodes.iter().enumerate().filter(|(i, n)| !top.nodes.shared_with(&now.nodes, *i) && now.nodes.get(*i) != Some(n));
            if !put(place(changed, top.nodes.len(), now.nodes.len(), now)) {
                return out;
            }
        }
        let mut grown = top.nodes.len();
        for (len, page, nodes) in self.steps_back() {
            // Nummern gelten nur auf ihrer Seite
            if page != now.page_index {
                break;
            }
            if !put(place(nodes, len, grown, now)) {
                break;
            }
            grown = len;
        }
        out
    }
}

impl Session {
    /// Wo zuletzt etwas geändert wurde, neueste Stelle zuerst, höchstens `max`.
    pub fn last_edits(&self, max: usize) -> Vec<NodeId> {
        self.undo.places(&self.map, max)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_places_come_from_the_history() {
        let mut s = Session::new(Map::new("Mitte"));
        assert!(s.last_edits(3).is_empty());
        let add = |s: &mut Session, t: &str| s.execute("node.addChild", json!({"id": 0, "text": t})).unwrap()["id"].as_u64().unwrap() as usize;
        let (a, b, c) = (add(&mut s, "a"), add(&mut s, "b"), add(&mut s, "c"));
        assert_eq!(s.last_edits(3), [c, b, a]);
        s.execute("node.edit", json!({"id": a, "newText": "neu"})).unwrap();
        assert_eq!(s.last_edits(2), [a, c]);
        // gelöscht: die Stelle ist der Punkt darüber
        s.execute("node.delete", json!({"id": c})).unwrap();
        assert_eq!(s.last_edits(2), [0, a]);
        let v = s.execute("inspect.lastEdits", json!({"max": 2})).unwrap();
        assert_eq!((v[0]["id"].as_u64(), v[1]["text"].as_str()), (Some(0), Some("neu")));
        // die Gestaltung der Map gehört zu keinem Punkt
        s.execute("style.set", json!({"rainbow": true})).unwrap();
        assert_eq!(s.last_edits(1), [0]);
    }
}
