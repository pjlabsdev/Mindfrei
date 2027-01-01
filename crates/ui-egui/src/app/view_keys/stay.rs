//! Löschen und Einrücken in Ansichten, die nicht jeden Punkt zeigen: Danach ist etwas ausgewählt,
//! was man sieht. Ebenso beim Wechsel zurück in die Mindmap.

use super::*;

impl Mindfrei {
    /// Führt `act` aus. Ist der ausgewählte Punkt danach in Gantt, Kanban oder Brainstorming nicht
    /// mehr zu sehen, geht die Auswahl auf einen sichtbaren über: nach dem Einrücken auf den, der ihn
    /// enthält, nach dem Löschen wie in Excel auf den nächsten derselben Reihe, sonst auf den davor.
    pub(in crate::app) fn staying_seen(&mut self, act: impl FnOnce(&mut Self)) {
        if matches!(self.view, View::Map | View::Outline) {
            return act(self);
        }
        let (view, was, order) = (self.view, self.s.sel, self.topics_shown());
        let Some(at) = order.iter().position(|&i| i == was) else { return act(self) };
        let row = self.s.map.nodes[was].parent;
        act(self);
        if self.view != view {
            return;
        }
        let shown = self.topics_shown();
        self.multi.retain(|i| shown.contains(i));
        if shown.contains(&self.s.sel) {
            return;
        }
        let holder = self.seen_at(was);
        let left = |i: &&NodeId| shown.contains(i);
        let next = || order[at + 1..].iter().filter(left).find(|&&i| self.s.map.nodes[i].parent == row);
        let to = holder.or_else(|| next().or_else(|| order[..at].iter().rfind(left)).or(shown.first()).copied());
        if let Some(id) = to {
            let multi = std::mem::take(&mut self.multi);
            self.pick_shown(id);
            self.multi = multi.into_iter().filter(|&i| i != id).collect();
        }
    }

    /// `id`, wenn die Ansicht ihn zeigt, sonst der nächste sichtbare darüber.
    pub(in crate::app) fn seen_at(&self, id: NodeId) -> Option<NodeId> {
        let shown = self.topics_shown();
        let start = Some(id).filter(|&i| i < self.s.map.nodes.len() && self.alive(i));
        std::iter::successors(start, |&p| self.s.map.nodes[p].parent).find(|p| shown.contains(p))
    }

    /// Zurück in Mindmap oder Gliederung: Gantt und Tafel zeigen auch, was dort eingeklappt ist oder
    /// außerhalb des Fokus liegt. Ausgewählt bliebe es ungesehen, und Entf träfe es.
    pub(in crate::app) fn arrive(&mut self) {
        let (was, on_map) = self.last_view;
        self.last_view.0 = self.view;
        if was != self.view && matches!(self.view, View::Map | View::Outline) && self.alive(self.s.sel) {
            if self.view_root.is_some_and(|r| r != self.s.sel && !self.s.map.is_ancestor(r, self.s.sel)) {
                self.view_root = None;
            }
            match self.edit.as_ref().map(|e| e.id) {
                Some(id) if self.alive(id) => self.reveal(id),
                _ => self.leave_folded(),
            }
            // hat sich nichts geändert, bleibt der Ausschnitt der Mindmap, wie er war
            if !self.fit_next && (self.view == View::Outline || self.s.sel != on_map) {
                self.center_on = Some(self.s.sel);
            }
        } else if was != self.view && !self.fit_next && !self.no_topic() && self.topics_shown().contains(&self.s.sel) {
            // Gantt und Tafel rollen wie die Gliederung zum ausgewählten Punkt
            self.center_on = Some(self.s.sel);
        }
        if self.view == View::Map {
            self.last_view.1 = self.s.sel;
        }
    }
}
