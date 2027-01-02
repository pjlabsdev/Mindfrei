//! Aufzeichnen: aus zwei Ständen der Map die Änderungen ablesen und an die Punkte schreiben.

use super::*;
use crate::engine::Session;
use serde_json::json;

/// Befehle, die selbst keine Bearbeitung sind, auch wenn sich die Map mit ihnen ändert.
pub(crate) fn is_no_edit(id: &str) -> bool {
    id.starts_with("track.") || matches!(id, "edit.undo" | "edit.redo" | "file.restoreVersion" | "file.mergeVersions" | "file.embedImages" | "file.removePersonal")
}

/// Wer gerade ändert und wann.
pub(crate) struct Stamp {
    pub author: String,
    pub date: String,
}

impl Stamp {
    fn change(&self, kind: Kind, field: &str) -> Change {
        Change { kind, field: field.into(), author: self.author.clone(), date: self.date.clone(), old: BTreeMap::new() }
    }

    fn owns(&self, n: &Node) -> bool {
        n.mark(Kind::Insert).is_some_and(|c| c.author == self.author)
    }
}

impl Session {
    /// Zeichnet auf, was sich seit dem letzten Aufruf geändert hat. Läuft vor und nach jedem Befehl
    /// und einmal je Bild der Oberfläche; ohne Änderung kostet das nur einen Vergleich von Zeigern.
    pub fn track(&mut self) {
        if !self.map.tracking() {
            self.tracked = None;
            return;
        }
        let Some(old) = self.tracked.take().filter(|t| self.same_document(t)) else { return self.tracked = Some(self.map.clone()) };
        if old != self.map {
            let author = self.track_name();
            let by = Stamp { author, date: crate::comments::now() };
            record(&old, &mut self.map, &by, self.sel);
            // „Alle Seiten“: Ersetzen ändert auch, was nicht zu sehen ist
            for (was, now) in old.pages.iter().zip(&mut self.map.pages).map(|(a, b)| (&a.map, &mut b.map)) {
                if was.root == now.root && was.nodes.len() <= now.nodes.len() && was != now {
                    let root = now.root;
                    record(was, now, &by, root);
                }
            }
            return self.tracked = Some(self.map.clone());
        }
        self.tracked = Some(old);
    }

    /// Name an den eigenen Änderungen.
    pub(crate) fn track_name(&self) -> String {
        if self.author.trim().is_empty() { "Mindfrei".into() } else { self.author.trim().to_string() }
    }

    /// Der jetzige Stand gilt als aufgezeichnet: nach Rückgängig, Annehmen, Seitenwechsel.
    pub(crate) fn track_from_here(&mut self) {
        self.tracked = self.map.tracking().then(|| self.map.clone());
    }

    /// Schaltet um, auch mitten in einem Makro: Bis hierher gilt noch, was vorher eingestellt war.
    pub(super) fn switch_tracking(&mut self, on: bool) {
        self.track();
        self.map.set_tracking(on);
        self.track_from_here();
        (self.switched, self.dirty) = (true, true);
    }

    /// Zeigt `was` dieselbe Seite derselben Datei? Dann bedeuten die Nummern der Punkte dasselbe.
    fn same_document(&self, was: &Map) -> bool {
        was.root == self.map.root && was.page_index == self.map.page_index && was.page_count() == self.map.page_count() && was.nodes.len() <= self.map.nodes.len()
    }

    /// Führt einen Schritt aus und zeichnet ihn auf. `skip`: Er selbst ist keine Bearbeitung.
    pub(crate) fn tracked_step<T>(&mut self, skip: bool, run: impl FnOnce(&mut Self) -> crate::engine::Result<T>) -> crate::engine::Result<T> {
        self.track();
        let (nodes, on, revision) = (self.map.nodes.len(), self.map.tracking(), self.revision());
        self.switched = false;
        let pages = (self.map.page_index, self.map.page_count());
        let (author, path) = (self.author.clone(), self.path.clone());
        let out = run(self);
        if self.author.is_empty() {
            self.author = author;
        }
        let out = out?;
        if self.new_document || self.path != path {
            self.track_from_here();
        } else if skip {
            // Rückgängig und eine ältere Fassung schalten die Aufzeichnung nicht um
            if self.revision() != revision {
                self.map.set_tracking(on);
            }
            self.track_from_here();
        } else if self.map.tracking() || self.map.pages.iter().any(|p| p.map.tracking()) {
            // eine neue Seite zeichnet mit auf wie der Rest der Datei
            self.map.set_tracking(true);
            self.track();
            self.drop_empty_step(revision);
        } else if !self.switched && pages == (self.map.page_index, self.map.page_count()) {
            // Auf einer anderen Seite zählen die Nummern neu: Dort ist nichts eine Kopie.
            // Kopien von Punkten mit offenen Änderungen fangen neu an
            for id in nodes..self.map.nodes.len() {
                if !self.map.nodes[id].changes.is_empty() {
                    self.map.nodes[id].changes.clear();
                }
            }
        }
        Ok(out)
    }

    /// Hat die Aufzeichnung den Schritt aufgehoben (schon Gelöschtes noch einmal löschen), gehört er
    /// nicht in den Verlauf.
    fn drop_empty_step(&mut self, before: (u64, u64)) {
        if self.revision().0 == before.0 + 1 && self.undo.last().is_some_and(|(_, m)| *m == self.map) {
            self.undo.unpush();
        }
    }
}

/// Schreibt an `new`, was sich gegenüber `old` geändert hat. `hint`: der bearbeitete Punkt.
pub(super) fn record(old: &Map, new: &mut Map, by: &Stamp, hint: NodeId) {
    let known = old.nodes.len();
    let was = |id: NodeId| id < known && old.nodes[id].alive;
    let fresh: Vec<NodeId> = (0..new.nodes.len()).filter(|&id| new.nodes[id].alive && !was(id)).collect();
    let kept: Vec<NodeId> = (0..known).filter(|&id| old.nodes[id].alive && new.nodes[id].alive).collect();
    for &id in &fresh {
        new.nodes[id].changes = vec![by.change(Kind::Insert, "")];
    }
    moved(old, new, by, hint, &kept);
    for &id in &kept {
        if new.nodes.shared_with(&old.nodes, id) || by.owns(&new.nodes[id]) {
            continue;
        }
        let found = fields::diff(&old.nodes[id], &new.nodes[id]);
        if !found.is_empty() {
            note_fields(&mut new.nodes[id], &old.nodes[id], found, by);
        }
    }
    bring_back(old, new, by);
    // Ausschneiden und Einfügen: Die Kennung gehört dem eingefügten Punkt, Links folgen ihm
    for &id in &fresh {
        let uid = new.nodes[id].uid.clone();
        if !uid.is_empty() {
            for other in (0..new.nodes.len()).filter(|&o| o != id && new.nodes.get(o).is_some_and(|n| n.uid == uid)).collect::<Vec<_>>() {
                new.nodes[other].uid.clear();
            }
        }
    }
}

/// Geänderte Felder: Je Änderung bleibt der Stand vor der ersten eigenen Bearbeitung stehen.
fn note_fields(n: &mut Node, was: &Node, found: Vec<(Kind, String, String)>, by: &Stamp) {
    for (kind, group, key) in found {
        let last = n.changes.iter().rposition(|c| c.old.contains_key(&key) && c.kind != Kind::Move);
        let mine = n.changes.iter().rposition(|c| c.kind == kind && c.field == group && c.author == by.author).filter(|&i| last.is_none_or(|l| i >= l));
        let at = mine.unwrap_or_else(|| {
            n.changes.push(by.change(kind, &group));
            n.changes.len() - 1
        });
        let c = &mut n.changes[at];
        c.date.clone_from(&by.date);
        c.old.entry(key.clone()).or_insert_with(|| fields::get(was, &key));
    }
    drop_undone(n);
}

/// Nimmt Änderungen heraus, die wieder beim alten Stand angekommen sind.
fn drop_undone(n: &mut Node) {
    for i in (0..n.changes.len()).rev() {
        if matches!(n.changes[i].kind, Kind::Insert | Kind::Delete | Kind::Move) {
            continue;
        }
        let same: Vec<String> = n.changes[i]
            .old
            .iter()
            .filter(|(k, v)| {
                let later = n.changes[i + 1..].iter().find_map(|c| c.old.get(*k));
                later.map_or_else(|| fields::get(n, k) == **v, |l| l == *v)
            })
            .map(|(k, _)| k.clone())
            .collect();
        for k in same {
            n.changes[i].old.remove(&k);
        }
        if n.changes[i].old.is_empty() {
            n.changes.remove(i);
        }
    }
}

/// Punkte mit anderem Elternpunkt oder anderem Platz unter ihren Geschwistern.
fn moved(old: &Map, new: &mut Map, by: &Stamp, hint: NodeId, kept: &[NodeId]) {
    let mut list: Vec<NodeId> = Vec::new();
    for &id in kept {
        if new.nodes.shared_with(&old.nodes, id) {
            continue;
        }
        if old.nodes[id].parent != new.nodes[id].parent {
            list.push(id);
        }
        if old.nodes[id].children != new.nodes[id].children {
            let stays = |c: &NodeId| new.nodes[*c].alive && new.nodes[*c].parent == Some(id) && old.nodes.get(*c).is_some_and(|n| n.alive && n.parent == Some(id));
            let before: Vec<NodeId> = old.nodes[id].children.iter().copied().filter(stays).collect();
            let after: Vec<NodeId> = new.nodes[id].children.iter().copied().filter(stays).collect();
            list.extend(out_of_order(&before, &after, hint));
        }
    }
    if list.is_empty() {
        return;
    }
    // im selben Schritt der hintere zuerst: Zurück kommt dann der vordere vor dem, der hinter ihm stand
    list.sort_by_key(|&id| std::cmp::Reverse(old.nodes[id].parent.and_then(|p| old.nodes[p].children.iter().position(|&c| c == id))));
    let mut turn = new.nodes.iter().filter_map(|n| n.mark(Kind::Move)).map(turn_of).max().unwrap_or(0);
    for id in list {
        if by.owns(&new.nodes[id]) {
            continue;
        }
        if let Some(c) = new.nodes[id].mark(Kind::Move) {
            // schon einmal verschoben: Der erste Platz zählt, dort angekommen ist es keine Änderung mehr
            if back_home(new, id, c) {
                new.nodes[id].changes.retain(|c| c.kind != Kind::Move);
            }
            continue;
        }
        let Some(parent) = old.nodes[id].parent else { continue };
        let after = before_it(old, parent, id);
        let index = old.nodes[parent].children.iter().position(|&c| c == id);
        let mut c = by.change(Kind::Move, "");
        turn += 1;
        c.old.insert("turn".into(), json!(turn));
        c.old.insert("index".into(), json!(index));
        c.old.insert("parent".into(), json!(new.ensure_uid(parent)));
        c.old.insert("from".into(), json!(old.nodes[parent].text));
        if let Some(a) = after {
            c.old.insert("after".into(), json!(new.ensure_uid(a)));
        }
        let n = &old.nodes[id];
        for (k, v) in [("side", json!(n.side)), ("free", json!(n.free)), ("offset", json!(n.offset))] {
            if !v.is_null() {
                c.old.insert(k.into(), v);
            }
        }
        new.nodes[id].changes.push(c);
    }
}

/// Der wievielte Umzug: Zurück geht es in umgekehrter Reihenfolge, nur dann stimmen die Plätze.
pub(super) fn turn_of(c: &Change) -> u64 {
    c.old.get("turn").and_then(Json::as_u64).unwrap_or(0)
}

/// Das Geschwister vor `id`, das noch an seinem ersten Platz steht.
fn before_it(map: &Map, parent: NodeId, id: NodeId) -> Option<NodeId> {
    let row = &map.nodes[parent].children;
    let at = row.iter().position(|&c| c == id)?;
    row[..at].iter().rev().copied().find(|&c| !map.nodes[c].has_change(Kind::Insert) && !map.nodes[c].has_change(Kind::Move))
}

/// Steht der Punkt wieder dort, wo er vor dem Verschieben war?
fn back_home(map: &Map, id: NodeId, c: &Change) -> bool {
    let uid = |n: NodeId| map.nodes[n].uid.as_str();
    let Some(p) = map.nodes[id].parent.filter(|&p| c.old.get("parent").and_then(Json::as_str) == Some(uid(p))) else { return false };
    // fehlt hier noch ein anderer, ist der Platz erst mit ihm wieder derselbe
    let missing = |n: &Node| n.alive && n.mark(Kind::Move).is_some_and(|m| m.old.get("parent") == c.old.get("parent"));
    if map.nodes.iter().filter(|n| missing(n)).count() > 1 {
        return false;
    }
    before_it(map, p, id).map(uid) == c.old.get("after").and_then(Json::as_str)
}

/// Die wenigsten Punkte, die umgestellt wurden, damit aus der Reihe `before` die Reihe `after` wird.
pub(crate) fn out_of_order(before: &[NodeId], after: &[NodeId], hint: NodeId) -> Vec<NodeId> {
    if before == after {
        return Vec::new();
    }
    // ein Punkt rückt an seinem Nachbarn vorbei: Gemeint ist der bearbeitete, nicht der Nachbar
    if before.iter().filter(|&&c| c != hint).eq(after.iter().filter(|&&c| c != hint)) {
        return vec![hint];
    }
    let place: std::collections::HashMap<NodeId, usize> = before.iter().enumerate().map(|(i, &c)| (c, i)).collect();
    // längste Folge, die ihre Reihenfolge behalten hat; alle anderen sind umgestellt
    let mut ends: Vec<usize> = Vec::new();
    let mut prev = vec![None; after.len()];
    for (i, c) in after.iter().enumerate() {
        let k = ends.partition_point(|&e| place[&after[e]] < place[c]);
        prev[i] = k.checked_sub(1).map(|k| ends[k]);
        if k == ends.len() {
            ends.push(i);
        } else {
            ends[k] = i;
        }
    }
    let mut still = vec![false; after.len()];
    let mut at = ends.last().copied();
    while let Some(i) = at {
        still[i] = true;
        at = prev[i];
    }
    after.iter().zip(still).filter(|(_, s)| !s).map(|(&c, _)| c).collect()
}

/// Holt gelöschte Punkte zurück und markiert sie. Selbst Eingefügtes verschwindet dagegen wirklich.
fn bring_back(old: &Map, new: &mut Map, by: &Stamp) {
    let gone = |new: &Map, id: NodeId| old.nodes[id].alive && !new.nodes[id].alive;
    let order: Vec<NodeId> = if (0..old.nodes.len()).any(|id| gone(new, id)) { old.preorder() } else { return };
    let mut back = vec![false; old.nodes.len()];
    for id in order {
        if !gone(new, id) || by.owns(&old.nodes[id]) {
            continue;
        }
        // Elternpunkt oder, falls der wirklich weg ist, der nächste darüber
        let Some(direct) = old.nodes[id].parent else { continue };
        let mut parent = direct;
        while !new.nodes[parent].alive {
            let Some(p) = old.nodes[parent].parent else { break };
            parent = p;
        }
        let mut n = old.nodes[id].clone();
        // eben erst vergeben: Daran findet ein Unterpunkt, der vorher auszog, wieder heim
        if n.uid.is_empty() {
            n.uid = std::mem::take(&mut new.nodes[id].uid);
        }
        n.parent = Some(parent);
        n.children.clear();
        if !old.marked_deleted(id) && !back[parent] {
            n.changes.push(by.change(Kind::Delete, ""));
        }
        new.nodes[id] = n;
        let row = &old.nodes[direct].children;
        let at = row.iter().position(|&c| c == id).unwrap_or(0);
        let kids = &new.nodes[parent].children;
        // hinter dem nächsten Geschwister, das noch davor steht
        let slot = if direct == parent { row[..at].iter().rev().find_map(|c| kids.iter().position(|k| k == c)).map_or(0, |i| i + 1) } else { kids.len() };
        new.nodes[parent].children.insert(slot, id);
        back[id] = true;
    }
    let lost = |a: &crate::model::Arrow| back[a.from] || back[a.to];
    for a in old.arrows.iter().filter(|a| lost(a) && new.nodes[a.from].alive && new.nodes[a.to].alive) {
        new.arrows.push(a.clone());
    }
}
