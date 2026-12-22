//! Soll-Ist-Vergleich: festgehaltener Plan unter den Balken, Überfälliges, Fortschritt ziehen.

use super::*;

impl Mindfrei {
    /// Aufgabe ist überfällig: Ende vorbei und noch nicht fertig.
    pub(super) fn gantt_overdue(&self, r: &rows::Row, today: Option<i64>) -> bool {
        self.gantt.overdue && !r.summary && r.progress < 1.0 && r.end.or(r.start).zip(today).is_some_and(|(end, today)| end < today)
    }

    /// Dünner Balken mit dem ursprünglichen Plan unter dem Balken der Aufgabe.
    pub(super) fn gantt_baseline(&self, p: &egui::Painter, k: &Tok, bar: Rect, id: NodeId, ax: Axis) {
        if !self.gantt.baseline {
            return;
        }
        if let Some((s, e)) = crate::plan::baseline(&self.s.map.nodes[id]) {
            let y = bar.center().y + 9.5;
            // auf Papier endet auch der Plan am gewählten Zeitraum
            let (s, e) = if self.paper.is_some() { (s.max(ax.min), (e + 1).min(ax.max)) } else { (s, e + 1) };
            if s < e {
                p.rect_filled(Rect::from_min_max(pos2(ax.x(s), y), pos2(ax.x(e), y + 3.0)), 1.0, k.dim);
            }
        }
    }

    /// Griff unter dem Balken: Fortschritt in Schritten von 5 % ziehen. Sichtbar, solange der Zeiger
    /// in der Zeile ist.
    pub(super) fn gantt_progress_handle(&mut self, ui: &mut Ui, p: &egui::Painter, k: &Tok, bar: Rect, r: &rows::Row, hovered: bool) {
        let dragging = self.gantt_view.progress.filter(|d| d.0 == r.id);
        let milestone = crate::more::is_milestone(&self.s.map.nodes[r.id]);
        if bar.width() < 24.0 || milestone || self.gantt_drag.is_some() || self.gantt_links.from.is_some() {
            return;
        }
        let tip = pos2(bar.left() + bar.width() * r.progress, bar.bottom() - 3.0);
        let hit = Rect::from_min_max(tip - vec2(6.0, 0.0), tip + vec2(6.0, 10.0)).intersect(p.clip_rect());
        if !hit.is_positive() && dragging.is_none() {
            return;
        }
        let resp = ui.interact(hit, ui.scope_id().with(("gantt-progress", r.id)), Sense::drag()).on_hover_and_drag_cursor(egui::CursorIcon::ResizeHorizontal);
        if hovered || dragging.is_some() {
            let pts = vec![tip, tip + vec2(5.0, 7.0), tip + vec2(-5.0, 7.0)];
            p.add(egui::Shape::convex_polygon(pts, if resp.hovered() || dragging.is_some() { k.accent } else { k.card }, Stroke::new(1.2, k.accent)));
        }
        if resp.drag_started_by(egui::PointerButton::Primary) {
            self.pick_topic(r.id);
            self.gantt_view.progress = Some((r.id, r.progress));
        } else if dragging.is_none() {
            resp.tip_icon(crate::i18n::trf("Fortschritt {} % (ziehen)", &[&format!("{:.0}", r.progress * 100.0)]));
            return;
        }
        let Some((_, mut now)) = self.gantt_view.progress else { return };
        if let Some(at) = ui.input(|i| i.pointer.latest_pos()) {
            now = (((at.x - bar.left()) / bar.width()).clamp(0.0, 1.0) * 20.0).round() / 20.0;
            self.gantt_view.progress = Some((r.id, now));
        }
        if resp.drag_stopped() {
            self.gantt_view.progress = None;
            self.exec("node.task", json!({"id": r.id, "progress": (now * 100.0).round()}));
        } else {
            resp.show_tooltip_text(format!("{:.0} %", now * 100.0));
            ui.ctx().request_repaint();
        }
    }

    /// Esc bricht das Ziehen des Fortschritts ab.
    pub(super) fn gantt_progress_cancel(&mut self, ui: &Ui) {
        if self.gantt_view.progress.is_some() && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            self.gantt_view.progress = None;
            ui.ctx().stop_dragging();
        }
    }

    /// Aufklappmenü „Soll-Ist“ in der Werkzeugzeile; liefert den gewählten Befehl.
    pub(super) fn gantt_track_menu(&self, ui: &mut Ui) -> Option<&'static str> {
        let mut out = None;
        let button = crate::app::syslook::pane_menu(ui, crate::i18n::tr("Soll-Ist"));
        crate::app::syslook::popup(&button).show(|ui| {
            if ui.button(crate::i18n::tr("Jetzigen Plan festhalten")).tip(crate::i18n::tr("Merkt sich die Termine aller Aufgaben; ein dünner Balken zeigt danach, was sich verschoben hat")).clicked() {
                out = Some("task.keepPlan");
                ui.close();
            }
            let kept = self.s.map.nodes.iter().any(|n| n.alive && crate::plan::baseline(n).is_some());
            if ui.add_enabled(kept, egui::Button::new(crate::i18n::tr("Festgehaltenen Plan löschen"))).clicked() {
                out = Some("task.dropPlan");
                ui.close();
            }
            ui.separator();
            for (on, label, cmd) in [(self.gantt.baseline, "Ursprünglichen Plan zeigen", "view.ganttBaseline"), (self.gantt.overdue, "Überfälliges rot zeigen", "view.ganttOverdue")] {
                let mut v = on;
                if ui.sys_checkbox(&mut v, crate::i18n::tr(label)).changed() {
                    out = Some(cmd);
                }
            }
        });
        out
    }
}
