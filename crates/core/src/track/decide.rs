//! Änderungen annehmen und ablehnen.

use super::record::turn_of;
use super::*;
use crate::model::Side;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Accept,
    Reject,
}

const GONE: &str = "diese Änderung gibt es nicht mehr";
const NO_WAY_BACK: &str = "den alten Platz des Punkts gibt es nicht mehr";

impl Map {
    /// Nimmt die Änderung `index` am Punkt `id` an oder lehnt sie ab.
    pub fn decide(&mut self, id: NodeId, index: usize, v: Verdict) -> Result<(), String> {
        let kind = self.nodes.get(id).filter(|n| n.alive).and_then(|n| n.changes.get(index)).map(|c| c.kind).ok_or(GONE)?;
        match (kind, v) {
            (Kind::Insert, Verdict::Accept) => {
                for n in self.inserted_with(id) {
                    self.nodes[n].changes.retain(|c| c.kind != Kind::Insert);
                }
            }
            (Kind::Insert, Verdict::Reject) => self.take_out(id),
            (Kind::Delete, Verdict::Accept) => {
                self.remove(id).ok_or("das zentrale Thema kann nicht gelöscht werden")?;
            }
            (Kind::Move, Verdict::Reject) => {
                self.move_back(id, 0)?;
            }
            (Kind::Text | Kind::Content | Kind::Format, Verdict::Reject) => {
                let n = &mut self.nodes[id];
                let c = n.changes.remove(index);
                for (k, old) in c.old {
                    // hat danach noch jemand dasselbe Feld geändert, gilt dessen Stand weiter
                    match n.changes[index..].iter_mut().find_map(|c| c.old.get_mut(&k)) {
                        Some(later) => *later = old,
                        None => fields::set(n, &k, &old),
                    }
                }
            }
            (_, Verdict::Accept) | (Kind::Delete, Verdict::Reject) => {
                let c = self.nodes[id].changes.remove(index);
                if kind == Kind::Move {
                    // wer hinter ihm stand, steht jetzt hinter dem, der davor war
                    let own = self.nodes[id].uid.clone();
                    let before = self.last_before(&c);
                    self.follow(&c, Some(&own), &before, |t| t < turn_of(&c));
                }
            }
        }
        Ok(())
    }

    /// Entscheidet alle Änderungen der Seite, für die `which` gilt. Liefert, wie viele es waren.
    pub fn decide_all(&mut self, v: Verdict, which: &dyn Fn(&Map, &Entry) -> bool) -> usize {
        let mut done = 0;
        loop {
            let mut list: Vec<Entry> = self.changes().into_iter().filter(|e| which(self, e)).collect();
            // Verschobenes zuerst zurück: Sonst stünde es noch in einem Ast, der gleich wegfällt
            list.sort_by_key(|e| (e.change.kind != Kind::Move, std::cmp::Reverse(turn_of(&e.change))));
            let before = done;
            for e in &list {
                let n = &self.nodes[e.id];
                let at = if n.alive { n.changes.iter().position(|c| *c == e.change) } else { None };
                done += usize::from(at.is_some_and(|i| self.decide(e.id, i, v).is_ok()));
            }
            if done > before {
                continue;
            }
            // Verschobenes ohne alten Platz bleibt, wo es ist
            for e in list.iter().filter(|e| e.change.kind == Kind::Move) {
                self.nodes[e.id].changes.retain(|c| c.kind != Kind::Move);
                done += 1;
            }
            return done;
        }
    }

    /// Entfernt einen eingefügten Ast. Was nicht dazugehört, rückt an seine Stelle.
    fn take_out(&mut self, id: NodeId) {
        let group = self.inserted_with(id);
        let Some(parent) = self.nodes[id].parent else { return };
        let side = self.nodes[id].side;
        let strangers: Vec<NodeId> = group.iter().flat_map(|&g| self.nodes[g].children.clone()).filter(|c| !group.contains(c)).collect();
        for c in strangers.into_iter().rev() {
            // hierher verschoben: zurück an den alten Platz, falls es ihn außerhalb noch gibt
            if self.nodes[c].has_change(Kind::Move) && self.move_back(c, 0).is_ok() && !self.is_ancestor(id, c) {
                continue;
            }
            let at = self.nodes[parent].children.iter().position(|&x| x == id).map_or(0, |i| i + 1);
            self.put(c, parent, at);
            self.nodes[c].side = side;
        }
        self.remove(id);
    }

    /// Hängt `id` als `at`-tes Kind unter `parent`.
    fn put(&mut self, id: NodeId, parent: NodeId, at: usize) {
        if let Some(old) = self.nodes[id].parent {
            self.nodes[old].children.retain(|&c| c != id);
        }
        self.nodes[id].parent = Some(parent);
        let kids = &mut self.nodes[parent].children;
        kids.insert(at.min(kids.len()), id);
    }

    /// Bringt einen verschobenen Punkt an seinen alten Platz zurück.
    fn move_back(&mut self, id: NodeId, deep: usize) -> Result<(), String> {
        let c = self.nodes[id].mark(Kind::Move).cloned().ok_or(GONE)?;
        let by_uid = |map: &Map, key: &str| {
            let uid = c.old.get(key).and_then(Json::as_str).filter(|u| !u.is_empty())?;
            (0..map.nodes.len()).find(|&i| map.nodes[i].alive && map.nodes[i].uid == uid)
        };
        let parent = by_uid(self, "parent").filter(|&p| p != id && deep < 50).ok_or(NO_WAY_BACK)?;
        if self.is_ancestor(id, parent) {
            // der alte Elternpunkt hängt inzwischen darunter: zuerst den zurück, der dazwischen verschoben wurde
            let mut at = Some(parent).filter(|&p| p != id);
            while let Some(n) = at {
                if self.nodes[n].has_change(Kind::Move) {
                    break;
                }
                at = self.nodes[n].parent.filter(|&p| p != id);
            }
            self.move_back(at.ok_or(NO_WAY_BACK)?, deep + 1)?;
            if self.is_ancestor(id, parent) {
                return Err(NO_WAY_BACK.into());
            }
        }
        // steht der davor selbst noch woanders, zählt der, hinter dem er stand
        let mut anchor = c.old.get("after").cloned();
        // wer hinter einem von ihnen auszog, als der hier und die dazwischen schon fort waren, stand hinter diesem
        let mut last = turn_of(&c);
        let mut behind = vec![(anchor.clone(), last)];
        // eine beschädigte Datei kann im Kreis verweisen
        for _ in 0..self.nodes.len() {
            let own = anchor.as_ref().and_then(Json::as_str).and_then(|u| self.nodes.iter().find(|n| n.alive && n.uid == u));
            let Some(m) = own.and_then(|n| n.mark(Kind::Move)).filter(|m| m.old.get("parent") == c.old.get("parent")) else { break };
            anchor = m.old.get("after").cloned();
            last = last.max(turn_of(m));
            behind.push((anchor.clone(), last));
        }
        let after = anchor.as_ref().and_then(Json::as_str).and_then(|u| (0..self.nodes.len()).find(|&i| self.nodes[i].alive && self.nodes[i].uid == u)).filter(|&a| a != id && self.nodes[a].parent == Some(parent));
        let row: Vec<NodeId> = self.nodes[parent].children.iter().copied().filter(|&x| x != id).collect();
        let at = match &anchor {
            // das Geschwister davor gibt es nicht mehr: an die frühere Stelle
            Some(_) if after.is_none() => c.old.get("index").and_then(Json::as_u64).map_or(row.len(), |i| i as usize),
            _ => after.and_then(|a| row.iter().position(|&x| x == a)).map_or(0, |i| i + 1),
        };
        self.put(id, parent, at);
        let n = &mut self.nodes[id];
        let read = |k: &str| c.old.get(k).cloned().unwrap_or_default();
        n.side = serde_json::from_value(read("side")).unwrap_or(Side::Right);
        n.free = serde_json::from_value(read("free")).unwrap_or_default();
        n.offset = serde_json::from_value(read("offset")).unwrap_or_default();
        n.bend = None;
        n.changes.retain(|c| c.kind != Kind::Move);
        let own = Some(Json::from(self.ensure_uid(id)));
        for (from, last) in behind {
            self.follow(&c, from.as_ref().and_then(Json::as_str), &own, |t| t > last);
        }
        Ok(())
    }

    /// Der Punkt, der einmal gleich vor dem mit `c` verschobenen stand, auch wenn er früher auszog.
    fn last_before(&mut self, c: &Change) -> Option<Json> {
        let mut at = c.old.get("after").cloned();
        for _ in 0..self.nodes.len() {
            let gone = self.nodes.iter().enumerate().filter(|(_, n)| n.alive).filter_map(|(i, n)| Some((i, n.mark(Kind::Move)?)));
            let behind = gone.filter(|(_, m)| turn_of(m) < turn_of(c) && m.old.get("parent") == c.old.get("parent") && m.old.get("after") == at.as_ref());
            let Some((i, _)) = behind.max_by_key(|(_, m)| turn_of(m)) else { break };
            at = Some(self.ensure_uid(i).into());
        }
        at
    }

    /// Verschobene aus derselben Reihe wie `c`, deren alter Platz hinter `from` war, stehen künftig
    /// hinter `to`. `when`: nur Umzüge, für deren Reihenfolge das gilt.
    fn follow(&mut self, c: &Change, from: Option<&str>, to: &Option<Json>, when: impl Fn(u64) -> bool) {
        let meant = |m: &Change| m.kind == Kind::Move && when(turn_of(m)) && m.old.get("parent") == c.old.get("parent") && m.old.get("after").and_then(Json::as_str) == from;
        for id in 0..self.nodes.len() {
            if !self.nodes[id].alive || !self.nodes[id].changes.iter().any(meant) {
                continue;
            }
            for m in self.nodes[id].changes.iter_mut().filter(|m| meant(m)) {
                match to {
                    Some(to) => m.old.insert("after".into(), to.clone()),
                    None => m.old.remove("after"),
                };
            }
        }
    }
}
