//! Zeilen der Gliederung mit der Maus an einen anderen Platz ziehen, wie im Navigationsbereich von Word.

use super::*;

/// Wohin gezogene Zeilen kommen: Elternpunkt und der Punkt, vor dem sie stehen sollen (`None`: ans Ende).
type Place = (NodeId, Option<NodeId>);

/// Gezogene Zeilen in der Reihenfolge der Map.
pub(in crate::app) struct RowDrag {
    ids: Vec<NodeId>,
    to: Option<Place>,
}

/// Eine gezeichnete Zeile.
pub(super) type Row = (NodeId, Rect);

/// Einzug je Ebene
pub(super) const STEP: f32 = 26.0;

impl Mindfrei {
    pub(super) fn grab_rows(&mut self, id: NodeId) {
        self.commit_edit();
        if id == self.s.map.root {
            return;
        }
        // eine nicht ausgewählte Zeile wird allein gezogen, eine ausgewählte nimmt die übrigen mit
        self.select_for_menu(id);
        self.outline_drag = Some(RowDrag { ids: self.top_targets(), to: None });
    }

    /// Inzwischen gelöschte Zeilen zieht niemand mehr; Esc nimmt `shortcuts.rs`.
    pub(super) fn check_rows(&mut self) {
        if self.outline_drag.as_ref().is_some_and(|d| d.ids.iter().any(|&i| !self.alive(i))) || self.paper.is_some() {
            self.outline_drag = None;
        }
    }

    pub(super) fn row_carried(&self, id: NodeId) -> bool {
        self.outline_drag.as_ref().is_some_and(|d| d.ids.iter().any(|&i| i == id || self.s.map.is_ancestor(i, id)))
    }

    /// Nach dem Zeichnen der Zeilen: Ziel suchen und zeigen, beim Loslassen ablegen.
    pub(super) fn move_rows(&mut self, ui: &mut Ui, k: &Tok, rows: &[Row]) {
        let Some(mut d) = self.outline_drag.take() else { return };
        let (at, down, released) = ui.input(|i| (i.pointer.latest_pos(), i.pointer.primary_down(), i.pointer.primary_released()));
        let area = ui.clip_rect();
        d.to = at.filter(|p| area.contains(*p)).and_then(|p| self.row_place(&d.ids, rows, p));
        if released {
            let steps = d.to.map(|to| self.row_steps(&d.ids, to)).unwrap_or_default();
            if !steps.is_empty() {
                self.run_steps("node.reparent", steps);
            }
            return;
        }
        if !down {
            return;
        }
        if let Some(p) = at {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
            crate::app::objects::scroll_at_edge(ui, area, p);
            self.show_place(ui, k, rows, d.to);
            // was mitkommt, steht klein neben dem Zeiger
            let text = if d.ids.len() > 1 { crate::i18n::trf("{} Punkte", &[&d.ids.len()]) } else { self.s.map.nodes[d.ids[0]].text.lines().next().unwrap_or_default().chars().take(40).collect() };
            let top = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("outline_drag")));
            let g = top.layout_no_wrap(text, FontId::proportional(13.0), k.text);
            let r = Rect::from_min_size(p + vec2(14.0, 8.0), g.size() + vec2(16.0, 8.0));
            top.rect(r, 5.0, k.card, Stroke::new(1.0, k.border), egui::StrokeKind::Inside);
            top.galley(r.min + vec2(8.0, 4.0), g, k.text);
        }
        self.outline_drag = Some(d);
    }

    /// Oberes Drittel einer Zeile: davor, unteres: dahinter, Mitte: als Unterpunkt.
    fn row_place(&self, ids: &[NodeId], rows: &[Row], p: Pos2) -> Option<Place> {
        let m = &self.s.map;
        let held = |x: NodeId| ids.iter().any(|&i| i == x || m.is_ancestor(i, x));
        let far = |r: &Row| (r.1.top() - p.y).max(p.y - r.1.bottom()).max(0.0);
        let (id, r) = *rows.iter().min_by(|a, b| far(a).total_cmp(&far(b)))?;
        if held(id) {
            return None;
        }
        // der erste Unterpunkt, der nicht selbst gezogen wird
        let first = |x: NodeId| m.nodes[x].children.iter().copied().find(|c| !ids.contains(c));
        let share = (p.y - r.top()) / r.height();
        let open = !m.nodes[id].folded && !m.nodes[id].children.is_empty();
        let Some(parent) = m.nodes[id].parent.filter(|_| self.depth_rel(id) > 0) else {
            // die oberste Zeile hat hier nichts neben sich
            return Some((id, first(id)));
        };
        if share < 0.3 {
            return Some((parent, Some(id)));
        }
        if share <= 0.7 {
            return Some((id, None));
        }
        if open {
            return Some((id, first(id)));
        }
        // unter dem letzten Unterpunkt bestimmt der Zeiger die Ebene: weiter links heißt höher
        let (mut id, mut parent) = (id, parent);
        loop {
            let next = m.nodes[parent].children.iter().copied().skip_while(|&c| c != id).skip(1).find(|c| !ids.contains(c));
            let edge = r.left() + 36.0 + self.depth_rel(id) as f32 * STEP - STEP;
            match m.nodes[parent].parent {
                Some(up) if next.is_none() && p.x < edge && self.depth_rel(parent) > 0 => (id, parent) = (parent, up),
                _ => return Some((parent, next)),
            }
        }
    }

    /// Ein Schritt je Punkt; keiner, wenn alles schon dort steht.
    fn row_steps(&self, ids: &[NodeId], (parent, before): Place) -> Vec<(&'static str, serde_json::Value)> {
        let old = &self.s.map.nodes[parent].children;
        let mut now: Vec<NodeId> = old.iter().copied().filter(|c| !ids.contains(c)).collect();
        let at = before.and_then(|b| now.iter().position(|&c| c == b)).unwrap_or(now.len());
        now.splice(at..at, ids.iter().copied());
        if now == *old {
            return Vec::new();
        }
        // von vorn nach hinten: Der Platz zählt ohne den Punkt selbst, die folgenden stehen noch woanders
        let mut have = old.clone();
        ids.iter()
            .map(|&id| {
                have.retain(|&c| c != id);
                let place = now.iter().skip_while(|&&c| c != id).skip(1).find(|&&c| !ids.contains(&c));
                let index = place.and_then(|n| have.iter().position(|c| c == n)).unwrap_or(have.len());
                have.insert(index, id);
                ("node.reparent", json!({"id": id, "parent": parent, "index": index}))
            })
            .collect()
    }

    /// Strich zwischen den Zeilen oder Rahmen um den neuen Elternpunkt.
    fn show_place(&self, ui: &Ui, k: &Tok, rows: &[Row], to: Option<Place>) {
        let Some((parent, before)) = to else { return };
        let rect = |x: NodeId| rows.iter().find(|r| r.0 == x).map(|r| r.1);
        let p = ui.painter();
        let m = &self.s.map;
        let last_child = m.nodes[parent].children.last().copied();
        let folded = m.nodes[parent].folded || last_child.is_none();
        if before.is_none() && folded {
            if let Some(r) = rect(parent) {
                p.rect_stroke(r.shrink2(vec2(12.0, 0.0)), 5.0, Stroke::new(2.0, k.accent), egui::StrokeKind::Inside);
            }
            return;
        }
        let y = match before {
            Some(b) => rect(b).map(|r| r.top()),
            // unter der letzten Zeile des Asts
            None => rows.iter().rfind(|r| m.is_ancestor(parent, r.0)).map(|r| r.1.bottom()),
        };
        let (Some(y), Some(first)) = (y, rows.first()) else { return };
        let x = first.1.left() + 22.0 + (self.depth_rel(parent) + 1) as f32 * STEP;
        p.circle_stroke(pos2(x, y), 3.5, Stroke::new(2.0, k.accent));
        p.hline(x + 3.5..=first.1.right() - 12.0, y, Stroke::new(2.0, k.accent));
        if let Some(r) = rect(parent) {
            p.rect_stroke(r.shrink2(vec2(12.0, 0.0)), 5.0, Stroke::new(1.0, k.accent), egui::StrokeKind::Inside);
        }
    }
}

#[cfg(test)]
mod tests;
