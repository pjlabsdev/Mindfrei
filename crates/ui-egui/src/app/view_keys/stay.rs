//! Löschen und Einrücken in Ansichten, die nicht jeden Punkt zeigen: Danach ist etwas ausgewählt,
//! was man sieht.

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
        let holder = if self.alive(was) {
            std::iter::successors(self.s.map.nodes[was].parent, |&p| self.s.map.nodes[p].parent).find(|p| shown.contains(p))
        } else {
            None
        };
        let left = |i: &&NodeId| shown.contains(i);
        let next = || order[at + 1..].iter().filter(left).find(|&&i| self.s.map.nodes[i].parent == row);
        let to = holder.or_else(|| next().or_else(|| order[..at].iter().rfind(left)).or(shown.first()).copied());
        if let Some(id) = to {
            let multi = std::mem::take(&mut self.multi);
            self.pick_shown(id);
            self.multi = multi.into_iter().filter(|&i| i != id).collect();
        }
    }
}
