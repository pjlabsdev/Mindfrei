//! Rückgängig und Wiederholen zeigen, was sich ändert: Liegt es außerhalb des Bildes, geht die
//! Ansicht dorthin, und wie in Word ist es danach ausgewählt.

use super::*;
use crate::model::Node;
use mindfrei_core::engine::Picked;

/// Was ein Schritt an der Seite geändert hat.
#[derive(Default)]
struct Diff {
    /// neue oder geänderte Punkte; von einem zurückgekehrten Ast nur der oberste
    changed: Vec<NodeId>,
    /// Punkte, unter denen nur etwas verschwand oder die Reihenfolge wechselte
    around: Vec<NodeId>,
}

fn diff(old: &Map, new: &Map) -> Diff {
    let mut d = Diff::default();
    let was = |i: NodeId| old.nodes.get(i).filter(|n| n.alive);
    for (i, n) in new.nodes.iter().enumerate().filter(|(_, n)| n.alive) {
        match was(i) {
            None if n.parent.is_some_and(|p| was(p).is_none()) => {}
            None => d.changed.push(i),
            Some(o) if std::ptr::eq(o, n) || o == n => {}
            Some(o) => {
                // Zahl und Seite der Nachbarn ändern sich mit, ohne dass sie gemeint wären; Ein- und
                // Ausklappen trifft oft die ganze Map und ist keine Stelle zum Hinspringen
                let same = Node { children: n.children.clone(), side: n.side, folded: n.folded, ..o.clone() } == *n;
                if !same {
                    d.changed.push(i);
                } else if o.children != n.children {
                    d.around.push(i);
                }
            }
        }
    }
    d
}

impl Mindfrei {
    /// Einen oder mehrere Schritte zurück (`edit.undo`) oder vor (`edit.redo`). `false`: Es gibt keinen.
    pub(super) fn step_history(&mut self, cmd: &str, params: serde_json::Value) -> bool {
        let old = self.s.map.clone();
        if self.exec(cmd, params).is_none() {
            return false;
        }
        let back = self.s.undo.popped_picked.take().filter(|_| cmd == "edit.undo" && self.s.undo.popped_merges == self.s.undo.merges);
        self.show_step(&old, back);
        true
    }

    /// Hält im Verlauf fest, was ausgewählt ist: in jedem Bild und vor jedem Befehl.
    pub(super) fn note_picked(&mut self) {
        let picked = Picked {
            page: self.s.map.page_index,
            topics: if self.sel_arrow.is_some() || self.no_topic() { Vec::new() } else { self.targets() },
            arrow: self.sel_arrow,
            cells: self.cell_cursor().map(|c| (c.id, c.anchor, c.head)),
        };
        self.s.undo.picked = Some(picked);
    }

    /// Wählt wieder aus, was vor dem Schritt ausgewählt war. `false`: Der Schritt geschah anderswo,
    /// etwa über MCP; dann zeigt die Ansicht, was sich geändert hat.
    fn pick_again(&mut self, back: Picked, d: &Diff, old: &Map) -> bool {
        let m = &self.s.map;
        let moved = !d.changed.is_empty() || !d.around.is_empty() || m.arrows != old.arrows;
        let folds = || m.nodes.iter().zip(old.nodes.iter()).any(|(a, b)| a.folded != b.folded);
        if back.page != m.page_index || !moved && !folds() {
            return false;
        }
        if let Some(i) = back.arrow {
            let Some(from) = m.arrows.get(i).map(|a| a.from).filter(|_| d.changed.is_empty()) else { return false };
            self.pick_arrow(i);
            self.center_on = moved.then_some(from);
            return true;
        }
        // nach einem neuen Thema auf der leeren Fläche war gar nichts ausgewählt
        if back.topics.is_empty() && d.changed.is_empty() && self.view == View::Map {
            self.deselect();
            return true;
        }
        let there = back.topics.iter().all(|&i| m.nodes.get(i).is_some_and(|n| n.alive));
        let meant = d.changed.is_empty() || back.topics.iter().any(|i| d.changed.contains(i));
        let Some(&first) = back.topics.first().filter(|_| there && meant) else { return false };
        if !matches!(self.view, View::Map | View::Outline) && !self.topics_shown().contains(&first) {
            return false;
        }
        match back.cells.filter(|(id, _, to)| self.table_of(*id).is_some_and(|t| to.0 < t.rows() && to.1 < t.cols())) {
            // wer noch in der Zelle schreibt, tut es weiter
            Some(c) if self.cell_cursor().is_some_and(|now| (now.id, now.anchor, now.head) == c) => {}
            Some((id, from, to)) => self.select_cells(id, from, to),
            None => {
                self.pick_topic(first);
                self.multi = back.topics.into_iter().skip(1).collect();
            }
        }
        if moved {
            self.center_on = Some(first);
        }
        true
    }

    fn show_step(&mut self, old: &Map, back: Option<Picked>) {
        // andere Seite oder andere Map: dort gibt es nichts zu vergleichen
        if (old.page_index, old.root) != (self.s.map.page_index, self.s.map.root) {
            return;
        }
        let mut d = diff(old, &self.s.map);
        if !matches!(self.view, View::Map | View::Outline) {
            let shown = self.topics_shown();
            d.changed.retain(|i| shown.contains(i));
            d.around.retain(|i| shown.contains(i));
        }
        if back.is_some_and(|b| self.pick_again(b, &d, old)) {
            self.leave_folded();
            return;
        }
        let sel = self.s.sel;
        if d.changed.is_empty() {
            let near = |p: &NodeId| *p == sel || self.s.map.nodes[sel].parent == Some(*p);
            if d.around.iter().any(near) {
                self.center_on = Some(sel);
            } else if let Some(&p) = d.around.first() {
                self.pick_shown(p);
            } else if let Some(a) = self.s.map.arrows.iter().find(|a| !old.arrows.contains(a)) {
                self.center_on = Some(a.from);
            }
        } else if d.changed.contains(&sel) && !self.no_topic() {
            self.center_on = Some(sel);
        } else {
            self.pick_shown(d.changed[0]);
            self.multi = d.changed.into_iter().skip(1).collect();
        }
        self.leave_folded();
        // ist der Punkt eingeklappt, zeigt die Ansicht seinen Ast
        self.center_on = self.center_on.map(|c| if hidden(&self.s.map, c) { self.s.sel } else { c });
    }
}

fn hidden(map: &Map, id: NodeId) -> bool {
    std::iter::successors(map.nodes[id].parent, |&p| map.nodes[p].parent).any(|p| map.nodes[p].folded)
}
