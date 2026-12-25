//! Ziehen mit der Maus auf der Map: Alles Ausgewählte geht gemeinsam mit, nicht nur der Punkt
//! unter dem Zeiger.

use super::*;
use std::collections::HashSet;

/// Ein mitgezogener Punkt und seine Lage vor dem Ziehen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Start {
    pub id: NodeId,
    free: Option<(f32, f32)>,
    offset: Option<(f32, f32)>,
}

const FIXED: &str = "Freie Lage ist aus: Umschalt + Ziehen verschiebt die Auswahl";

impl Mindfrei {
    /// Punkt anfassen: Gehört er zur Auswahl, bleibt sie, sonst ist nur noch er ausgewählt.
    pub(super) fn grab(&mut self, id: NodeId) {
        // eine gewählte Beziehung ist es danach nicht mehr, sonst träfe „Löschen“ sie statt den Punkt
        (self.sel_arrow, self.deselected) = (None, None);
        if id == self.s.sel {
            return;
        }
        if self.multi.remove(&id) {
            self.multi.insert(self.s.sel);
        } else {
            self.multi.clear();
        }
        self.s.sel = id;
    }

    /// Merkt sich, was beim Ziehen an `id` mitgeht. Unterpunkte gehen mit ihrem Elternpunkt;
    /// gesperrte Punkte bleiben, das sagt dann ein Hinweis.
    pub(super) fn start_group(&mut self, layout: &Layout, id: NodeId) {
        let m = &self.s.map;
        let chosen: HashSet<NodeId> = self.targets().into_iter().filter(|&i| layout.get(i).is_some()).collect();
        let locked = chosen.iter().filter(|&&i| m.nodes[i].locked()).count();
        let goes = |i: NodeId| chosen.contains(&i) && !m.nodes[i].locked();
        let mut ids = Vec::new();
        let mut stack = vec![layout.root];
        while let Some(n) = stack.pop() {
            if n != layout.root && goes(n) {
                ids.push(n);
            } else {
                stack.extend(m.nodes[n].children.iter().rev());
            }
        }
        // die Mitte bewegt sich ohne ihre Äste, umhängen lässt sie sich nicht
        let center = layout.root == m.root && goes(m.root) && (self.drag_moving || id == m.root);
        if center {
            ids.push(m.root);
        }
        // angefasst wird, was sich wirklich bewegt: bei einem Unterpunkt sein ausgewählter Elternpunkt
        let lead = ids.iter().copied().find(|&i| i == id || (i != m.root && m.is_ancestor(i, id))).unwrap_or(id);
        let mut fixed = 0;
        if !self.drag_moving && m.nodes[lead].free.is_some() {
            // ohne freie Lage lassen sich nur freie Themen verschieben
            let all = ids.len();
            ids.retain(|&i| m.nodes[i].free.is_some());
            fixed = all - ids.len();
        }
        let whole = center && self.drag_moving && ids.len() > 1 && !layout.kind.center_moves_alone();
        self.drag_group = ids.into_iter().map(|id| Start { id, free: m.nodes[id].free, offset: m.nodes[id].offset }).collect();
        self.drag_node = Some(lead);
        if whole {
            // die Mitte ist fester Teil der Zeichnung: mit ihr bewegt sich die ganze Map
            self.drag_map = Some(Vec2::ZERO);
        } else if locked > 0 {
            self.left_out("Verschieben", locked, chosen.len(), gates::LOCKED);
        } else if fixed > 0 {
            self.left_out("Verschieben", fixed, chosen.len(), FIXED);
        }
    }

    /// Losgelassen, aber nichts ist mitgegangen: sagen, woran es lag. Der Zeiger muss den Punkt
    /// verlassen haben, sonst war es nur ein unruhiger Klick.
    pub(super) fn stuck(&mut self, lead: Option<Rect>, pos: Pos2, moving: bool) {
        if lead.is_none_or(|r| r.expand(4.0).contains(pos)) {
            return;
        }
        if moving {
            self.refuse(Some("Verschieben"), "Ein anderer Punkt ist im Weg");
        } else {
            self.refuse(Some("Umhängen"), "Dafür auf einem anderen Punkt loslassen. Umschalt + Ziehen verschiebt frei.");
        }
    }

    /// Geht der Punkt beim Ziehen mit, selbst oder mit einem Elternpunkt?
    pub(super) fn in_drag(&self, id: NodeId) -> bool {
        self.drag_group.iter().any(|d| id == d.id || self.s.map.is_ancestor(d.id, id))
    }

    pub(super) fn dragged(&self) -> Vec<NodeId> {
        self.drag_group.iter().map(|d| d.id).collect()
    }

    pub(super) fn shift_dragged(&mut self, (dx, dy): (f32, f32)) {
        for d in &self.drag_group {
            let n = &mut self.s.map.nodes[d.id];
            if let Some((x, y)) = n.free {
                n.free = Some((x + dx, y + dy));
            } else {
                let (x, y) = n.offset.unwrap_or_default();
                n.offset = Some((x + dx, y + dy));
            }
        }
    }

    /// Alles wieder dorthin, wo es vor dem Ziehen lag.
    pub(super) fn group_back(&mut self) {
        for d in &self.drag_group {
            let n = &mut self.s.map.nodes[d.id];
            (n.free, n.offset) = (d.free, d.offset);
        }
    }

    /// Losgelassen: Verschiebung als ein Schritt im Verlauf festhalten.
    /// Ergebnis: ob sich etwas bewegt hat.
    pub(super) fn drop_moved(&mut self) -> bool {
        let Some(&first) = self.drag_group.first() else { return true };
        let n = &self.s.map.nodes[first.id];
        let now = (n.free, n.offset);
        if now == (first.free, first.offset) {
            return false;
        }
        let (dx, dy) = self.dragged_by();
        self.group_back();
        if self.drag_group.len() > 1 {
            // inzwischen gesperrte bleiben liegen
            let mut ids = self.dragged();
            ids.retain(|&i| !self.s.map.nodes[i].locked());
            if self.exec("node.move", json!({"ids": ids, "dx": dx, "dy": dy})).is_some() {
                self.status = crate::i18n::trf("{} Punkte frei verschoben – „Lage zurücksetzen“ holt sie zurück", &[&ids.len()]);
            }
            return true;
        }
        self.s.checkpoint("Frei verschieben");
        let n = &mut self.s.map.nodes[first.id];
        (n.free, n.offset) = now;
        self.s.rec_typed("node.move", first.id, json!({"dx": dx, "dy": dy}));
        self.status = "Frei verschoben – „Lage zurücksetzen“ holt ihn zurück".into();
        true
    }

    /// Wie in Word: Mit Strg (Mac: Wahltaste) kopiert das Ziehen, statt zu verschieben. Das zentrale
    /// Thema gibt es nur einmal.
    pub(super) fn drag_copies(&self, m: Modifiers) -> bool {
        let key = if cfg!(target_os = "macos") { m.alt } else { m.command };
        key && self.drag_map.is_none() && self.drag_group.iter().any(|d| d.id != self.s.map.root)
    }

    /// Mit der Kopiertaste losgelassen: Die Originale liegen wieder, wo sie waren, die Kopien dort, wo
    /// der Zeiger sie hingebracht hat, oder unter dem Punkt `to`. Ergebnis: ob etwas kopiert wurde.
    pub(super) fn drop_copies(&mut self, painter: &egui::Painter, lead: NodeId, to: Option<NodeId>) -> bool {
        let ids: Vec<NodeId> = self.dragged().into_iter().filter(|&i| i != self.s.map.root).collect();
        let by = self.dragged_by();
        self.group_back();
        if ids.is_empty() || to.is_none() && by == (0.0, 0.0) {
            return false;
        }
        let was = self.cached_layout(painter, self.view_root.unwrap_or(self.s.map.root)).1;
        let places: Vec<_> = ids.iter().map(|&i| was.get(i).map(|p| p.rect.center()).map(|(x, y)| (x + by.0, y + by.1))).collect();
        let one = |&i: &NodeId| match to {
            Some(to) => ("node.copyInto", json!({"id": i, "to": to})),
            None => ("edit.duplicate", json!({"id": i, "dx": by.0, "dy": by.1})),
        };
        let steps = ids.iter().map(one).collect();
        let Some((out, _)) = self.steps_out("edit.duplicate", steps) else { return false };
        if to.is_none() {
            self.place_copies(painter, &places, &out);
        }
        self.pick_copies(&out, &ids, lead);
        self.status = if ids.len() > 1 { crate::i18n::trf("{} Punkte kopiert", &[&ids.len()]) } else { "Punkt kopiert".into() };
        true
    }

    /// Kopien in der Reihe der Geschwister rücken diese weiter: gleicht aus, was das an der Stelle
    /// ändert, an der losgelassen wurde.
    fn place_copies(&mut self, painter: &egui::Painter, places: &[Option<(f32, f32)>], out: &[serde_json::Value]) {
        let now = self.cached_layout(painter, self.view_root.unwrap_or(self.s.map.root)).1;
        for (place, v) in places.iter().zip(out) {
            let Some(new) = v["id"].as_u64().map(|i| i as usize) else { continue };
            let (Some(a), Some(b)) = (place, now.get(new).map(|p| p.rect.center())) else { continue };
            if let Some((x, y)) = self.s.map.nodes[new].offset {
                self.s.map.nodes[new].offset = Some((x + a.0 - b.0, y + a.1 - b.1));
            }
        }
    }

    /// Wie weit der erste mitgezogene Punkt gewandert ist.
    fn dragged_by(&self) -> (f32, f32) {
        let Some(first) = self.drag_group.first() else { return (0.0, 0.0) };
        let n = &self.s.map.nodes[first.id];
        let at = |free: Option<(f32, f32)>, offset: Option<(f32, f32)>| {
            let (f, o) = (free.unwrap_or_default(), offset.unwrap_or_default());
            (f.0 + o.0, f.1 + o.1)
        };
        let (a, b) = (at(first.free, first.offset), at(n.free, n.offset));
        (b.0 - a.0, b.1 - a.1)
    }

    /// Auf einem anderen Punkt losgelassen: alles dort anhängen, in der bisherigen Reihenfolge.
    pub(super) fn drop_onto(&mut self, to: NodeId, floating: bool) {
        let mut ids = self.dragged();
        ids.retain(|&i| i != self.s.map.root && (floating || self.s.map.nodes[i].parent != Some(to)));
        let n = ids.len();
        if n == 0 {
            return;
        }
        let steps = ids.into_iter().map(|i| ("node.reparent", json!({"id": i, "parent": to}))).collect();
        if self.run_steps("node.reparent", steps).is_some() {
            self.status = if n > 1 { crate::i18n::trf("{} Punkte umgehängt", &[&n]) } else { "Punkt umgehängt".into() };
        }
    }

    /// Hauptast einer Anordnung mit zwei Seiten: Loslassen im Leeren wechselt die Seite.
    pub(super) fn sides_possible(&self, id: NodeId) -> bool {
        self.s.map.nodes[id].parent == Some(self.s.map.root) && self.s.map.style.layout.two_sided()
    }

    /// Ergebnis: ob etwas die Seite gewechselt hat.
    pub(super) fn drop_side(&mut self, side: Side) -> bool {
        let word = if side == Side::Left { "left" } else { "right" };
        let steps: Vec<_> = self.dragged().into_iter().filter(|&i| self.sides_possible(i) && self.s.map.nodes[i].side != side).map(|i| ("node.set", json!({"id": i, "side": word}))).collect();
        let any = !steps.is_empty();
        self.run_steps("node.set", steps);
        any
    }

    /// Mit Umschalt im Leeren losgelassen: werden zu freien Themen, zueinander wie vorher.
    pub(super) fn drop_loose(&mut self, layout: &Layout, lead: NodeId, (x, y): (f32, f32)) {
        let mid = |i: NodeId| layout.get(i).map(|p| p.rect.center()).unwrap_or_default();
        let (l, a) = (mid(lead), layout.anchor);
        let mut ids = self.dragged();
        ids.retain(|&i| i != self.s.map.root);
        let steps = ids.into_iter().map(|i| ("node.float", json!({"id": i, "x": x - a.0 + mid(i).0 - l.0, "y": y - a.1 + mid(i).1 - l.1}))).collect();
        self.run_steps("node.float", steps);
    }
}

#[cfg(test)]
mod tests;
