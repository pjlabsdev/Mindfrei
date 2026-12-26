//! Kästchen überstreichen: Mit gedrückter Maustaste über mehrere Kästchen fahren hakt sie alle ab
//! oder öffnet sie wieder. Das erste bestimmt, was geschieht; alles zusammen ist ein Schritt.

use super::*;

pub(super) struct Sweep {
    /// Symbol, das die überstrichenen Kästchen bekommen
    to: &'static str,
    last: Pos2,
    /// ist schon ein Schritt im Verlauf?
    begun: bool,
}

const OPEN: &str = "todo-open";
const DONE: &str = "todo-done";
/// Abstand der Stellen, die bei einer schnellen Bewegung geprüft werden (Pixel): kleiner als ein Kästchen
const STEP: f32 = 4.0;

impl Mindfrei {
    pub(super) fn begin_sweep(&mut self, from: Option<Pos2>) {
        let Some((at, (_, icon))) = from.and_then(|p| Some((p, draw::icon_hit(p)?))) else { return };
        let to = match icon.as_str() {
            OPEN => DONE,
            DONE => OPEN,
            _ => return,
        };
        self.commit_edit();
        self.sweep = Some(Sweep { to, last: at, begun: false });
        self.tick_between(at, at);
    }

    /// In jedem Bild, solange die Taste gedrückt ist.
    pub(super) fn sweep_boxes(&mut self, ctx: &egui::Context) {
        let Some(s) = &self.sweep else { return };
        let (down, now) = ctx.input(|i| (i.pointer.primary_down(), i.pointer.latest_pos()));
        let last = s.last;
        if let Some(now) = now.filter(|n| *n != last) {
            self.tick_between(last, now);
        }
        if !down {
            self.sweep = None;
        }
    }

    fn tick_between(&mut self, from: Pos2, to: Pos2) {
        let n = ((to - from).length() / STEP).ceil().clamp(1.0, 2000.0) as usize;
        for i in 0..=n {
            let at = from + (to - from) * (i as f32 / n as f32);
            if let Some((id, icon)) = draw::icon_hit(at) {
                self.tick(id, &icon);
            }
        }
        if let Some(s) = &mut self.sweep {
            s.last = to;
        }
    }

    fn tick(&mut self, id: NodeId, icon: &str) {
        let Some(s) = &mut self.sweep else { return };
        // die Trefferflächen stammen aus dem letzten Bild: Es zählt, was der Punkt jetzt trägt
        let Some(n) = self.s.map.nodes.get(id).filter(|n| n.alive && !n.locked()) else { return };
        if !matches!(icon, OPEN | DONE) || n.icons.iter().any(|i| i == s.to) || !n.icons.iter().any(|i| i == OPEN || i == DONE) {
            return;
        }
        let quiet = std::mem::replace(&mut s.begun, true);
        let to = s.to;
        let before = std::mem::replace(&mut self.s.quiet, quiet);
        self.exec("node.icon", json!({"id": id, "icon": to}));
        self.s.quiet = before;
    }
}

#[cfg(test)]
mod tests {
    use super::super::buttons::Probe;
    use super::*;

    #[test]
    fn one_drag_ticks_all_boxes_in_one_step() {
        let mut p = Probe::new(0);
        let root = p.app.s.map.root;
        let ids: Vec<NodeId> = p.app.s.map.nodes[root].children.clone();
        for &i in &ids {
            p.app.s.map.nodes[i].icons = vec![OPEN.into()];
        }
        p.still();
        p.frames(vec![], 4);
        let mut spots: Vec<(Pos2, NodeId)> = draw::icon_hits().into_iter().filter(|h| h.2 == OPEN && ids.contains(&h.1)).map(|h| (h.0.center(), h.1)).collect();
        spots.sort_by(|a, b| a.0.y.total_cmp(&b.0.y));
        assert!(spots.len() > 1, "{spots:?}");
        let (a, b) = (spots[0], spots[1]);
        let steps = p.app.s.undo.len();
        let button = |pos: Pos2, pressed: bool| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
        p.frames(vec![egui::Event::PointerMoved(a.0)], 1);
        p.frames(vec![button(a.0, true)], 1);
        for t in [0.3, 1.0] {
            p.frames(vec![egui::Event::PointerMoved(a.0 + (b.0 - a.0) * t)], 1);
        }
        p.frames(vec![button(b.0, false)], 2);
        for (_, id) in [a, b] {
            assert_eq!(p.app.s.map.nodes[id].icons, [DONE]);
        }
        assert_eq!(p.app.s.undo.len(), steps + 1);
        assert!(p.app.sweep.is_none() && p.app.drag_node.is_none());
        p.app.undo();
        assert_eq!(p.app.s.map.nodes[b.1].icons, [OPEN]);
    }
}
