//! Gantt-Ansicht: Aufgaben als Balken auf einer Zeitachse.

use super::*;
use std::collections::{HashMap, HashSet};

mod axis;
mod calendar;
mod drag;
mod links;
mod names;
mod route;
mod rows;
mod summary;
mod track;
mod zoom;
pub use axis::GanttShow;
pub use summary::{SummaryBars, SummaryShape};
pub(in crate::app) use drag::GanttDrag;
pub(in crate::app) use links::GanttLinks;
pub(in crate::app) use zoom::{GanttView, DAY_W, SCALES};
pub(super) use calendar::{civil, today_days};
pub(in crate::app) use calendar::{iso_week, month_len, month_name, today_days as current_day};
use axis::Axis;
#[cfg(test)]
mod tests;

/// Breite der Namensspalte und Höhe einer Zeile
const NAME_W: f32 = 280.0;
const ROW_H: f32 = 30.0;
/// Breite und Höhe der Raute eines Meilensteins
const DIAMOND: f32 = ROW_H - 12.0;
/// Freier Rand rechts und unten
const MARGIN: f32 = 20.0;

impl Mindfrei {
    pub(in crate::app) fn gantt_view(&mut self, ui: &mut Ui) {
        let (t, k) = self.ui_theme();
        self.gantt_drag_cancel(ui);
        self.gantt_link_keys(ui);
        self.gantt_progress_cancel(ui);
        let drag = self.gantt_drag;
        let map = &self.s.map;
        let links = crate::plan::links(map);
        // beim Ziehen: die neuen Daten des Balkens und seiner nachrückenden Nachfolger
        let preview: HashMap<NodeId, crate::plan::Dates> = drag.map(|d| std::iter::once((d.id, d.dates())).chain(d.pushed(map, &links)).collect()).unwrap_or_default();
        let dates = |id: NodeId| preview.get(&id).copied().unwrap_or_else(|| crate::plan::dates_of(&map.nodes[id]));
        let mut rows = rows::rows(map, dates, &self.gantt_view.closed);
        if let Some((id, now)) = self.gantt_view.progress {
            rows.iter_mut().filter(|r| r.id == id).for_each(|r| r.progress = now);
        }
        let critical: HashSet<NodeId> = if self.gantt.critical {
            // auch zugeklappte Aufgaben zählen
            let tasks: Vec<_> = crate::plan::tasks(map).into_iter().map(|(id, _)| (id, dates(id))).collect();
            crate::plan::slack(&tasks, &links).into_iter().filter(|(_, n)| *n == 0).map(|(id, _)| id).collect()
        } else {
            HashSet::new()
        };
        let paper = self.paper.clone();
        if let Some(pv) = &paper {
            // nur Aufgaben, die in den gewählten Zeitraum reichen
            rows.retain(|r| r.end.or(r.start).zip(pv.from).is_none_or(|(e, f)| e >= f) && r.start.or(r.end).zip(pv.to).is_none_or(|(s, t)| s <= t));
        }
        let frame = egui::Frame::NONE.fill(k.card).inner_margin(egui::Margin::same(16));
        let mut tool: Option<&'static str> = None;
        let mut add = false;
        let mut finish = None;
        frame.show(ui, |ui| {
            ui.set_min_size(ui.available_size());
            if paper.is_none() {
                ui.horizontal_wrapped(|ui| {
                    add = crate::app::syslook::pane_button(ui, super::super::icons::Icon::Plus, crate::i18n::tr("Aufgabe")).tip(crate::i18n::tr("Neue Aufgabe nach der ausgewählten anlegen (Enter)")).clicked();
                    let diamond = rows.iter().any(|r| r.id == self.s.sel && !r.summary) && crate::more::is_milestone(&self.s.map.nodes[self.s.sel]);
                    let task = gate(self.targets().iter().any(|t| rows.iter().any(|r| r.id == *t && !r.summary)), "Zuerst eine Aufgabe im Diagramm anklicken");
                    let mark = ui.gated(task.clone(), "Meilenstein", |ui| crate::app::syslook::pane_toggle(ui, diamond, crate::i18n::tr("Meilenstein"))).inner;
                    if mark.tip(crate::i18n::tr("Ausgewählte Aufgabe als Meilenstein (Raute) markieren")).clicked() {
                        tool = Some("task.milestone");
                    }
                    #[cfg(not(target_arch = "wasm32"))]
                    if crate::app::syslook::pane_button(ui, super::super::icons::Icon::Export, crate::i18n::tr("Als Tabelle exportieren …")).tip(crate::i18n::tr("Aufgaben mit Zeitachse für Excel oder als CSV für andere Tabellenprogramme")).clicked() {
                        tool = Some("file.exportTasks");
                    }
                    #[cfg(not(target_arch = "wasm32"))]
                    if crate::app::syslook::pane_button(ui, super::super::icons::Icon::Export, crate::i18n::tr("Diagramm exportieren …")).tip(crate::i18n::tr("Gantt-Diagramm als PDF oder Bild, Zeitraum und Inhalt wählbar")).clicked() {
                        tool = Some("file.exportPage");
                    }
                    let linking = self.gantt_links.by_click;
                    let ready = if linking { Gate::OPEN } else { gate(rows.iter().any(|r| r.id == self.s.sel && !r.summary), "Zuerst eine Aufgabe im Diagramm anklicken") };
                    let link = ui.gated(ready, "Verknüpfen", |ui| crate::app::syslook::pane_toggle(ui, linking, crate::i18n::tr("Verknüpfen"))).inner;
                    if link.tip(crate::i18n::tr("Ausgewählte Aufgabe mit der nächsten angeklickten verknüpfen: die zweite beginnt erst nach der ersten")).clicked() {
                        self.gantt_link_toggle();
                    }
                    let mut show_critical = self.gantt.critical;
                    if ui.sys_checkbox(&mut show_critical, crate::i18n::tr("Kritischer Pfad")).tip(crate::i18n::tr("Aufgaben hervorheben, die das Ende des Plans bestimmen: verspätet sich eine, verspätet sich alles")).changed() {
                        tool = Some("view.ganttCritical");
                    }
                    if let Some(cmd) = self.gantt_track_menu(ui).or(self.gantt_scale_tools(ui)) {
                        tool = Some(cmd);
                    }
                    // Legende nur, wenn sie ganz in die Zeile passt (sonst bricht sie mitten im Satz um)
                    let legend = ui.painter().layout_no_wrap(crate::i18n::tr("AT = Arbeitstage (Montag bis Freitag)").into(), FontId::proportional(11.5), k.dim);
                    if legend.size().x < ui.available_size_before_wrap().x {
                        ui.label(legend);
                    }
                });
                ui.add_space(6.0);
            }
            if rows.is_empty() {
                if std::mem::take(&mut self.gantt_view.go_today) {
                    self.no_change(gates::name_of("view.ganttGoToday"), "Noch keine Aufgaben mit Datum");
                }
                ui.add_space(40.0);
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new(crate::i18n::tr("Noch keine Aufgaben mit Datum")).size(18.0).color(k.text));
                    ui.label(RichText::new(crate::i18n::tr("Punkt auswählen › Einfügen › Aufgabe › Start und Ende eintragen (z. B. 2026-03-01).")).color(k.dim));
                });
                return;
            }
            finish = self.gantt_chart(ui, &t, &k, &rows, &links, &critical);
        });
        self.finish_edit(finish, false);
        if add {
            self.add_task();
        }
        // Ansicht gewechselt oder Punkt gelöscht, während gezogen wurde
        if !ui.input(|i| i.pointer.any_down()) {
            self.gantt_drag = None;
            self.gantt_view.progress = None;
            if !self.gantt_links.by_click {
                self.gantt_links.from = None;
            }
        }
        if let Some(cmd) = tool {
            self.run(cmd);
        }
    }

    /// Namensspalte, Zeitachse und Balken. Kopf und Namen bleiben beim Rollen stehen. Ergebnis: Der
    /// Name, der gerade bearbeitet wird, gilt (`true`) oder wird verworfen.
    fn gantt_chart(&mut self, ui: &mut Ui, t: &Theme, k: &Tok, rows: &[rows::Row], links: &[crate::plan::Link], critical: &HashSet<NodeId>) -> Option<bool> {
        let mut finish = None;
        let drag = self.gantt_drag;
        let paper = self.paper.clone();
        let min = rows.iter().filter_map(|r| r.start.or(r.end)).min().unwrap_or(0) - 2;
        // auf Papier gilt der gewählte Zeitraum genau (außer er beginnt Jahre vor der ersten Aufgabe)
        let min = paper.as_ref().and_then(|p| p.from).filter(|&f| f > min - 3000).unwrap_or(min);
        let last = rows.iter().filter_map(|r| r.end.or(r.start)).max().unwrap_or(min + 30) + 3;
        // mindestens eine Woche (auf Papier darf der gewählte Zeitraum kürzer sein), höchstens zehn Jahre
        let least = if paper.as_ref().is_some_and(|p| p.from.is_some() && p.to.is_some()) { 1 } else { 7 };
        let max = paper.as_ref().and_then(|p| p.to).map_or(last, |t| t + 1).max(min + least).min(min + 3650);
        // beim Ziehen bleibt die Zeitachse stehen und wächst nur nach rechts
        let (min, max) = drag.map_or((min, max), |d| (d.min, max.max(d.max).min(d.min + 3650)));
        let days = (max - min) as f32;
        let name_w = if paper.is_some() { self.gantt_paper_names(ui, rows) } else { NAME_W };
        let owners = self.gantt_owners(ui, rows, k.dim, (min, max));
        // Platz der Zeitachse; dahinter bleibt ein schmaler Rand
        let room = ui.available_width() - name_w - MARGIN;
        // lange Zeiträume auf Papier zusammenschieben statt über das Blatt hinaus zu zeichnen
        let fit = names::fit(owners.values(), days, room).clamp(if paper.is_some() { 1.2 } else { 6.0 }, 40.0);
        let goal = if self.gantt.day_w > 0.0 { self.gantt.day_w } else { fit };
        let day_w = drag.map_or_else(|| if paper.is_some() { goal } else { self.gantt_view.width_now(ui.ctx(), goal) }, |d| d.day_w);
        // das Raster reicht bis hinter den letzten Namen, bei fester Skala füllt es die Fläche
        let reach = names::reach(owners.values(), day_w);
        let filled = if drag.is_none() && self.gantt.day_w > 0.0 { reach.max(room) } else { reach };
        // auf Papier endet ein gewählter Zeitraum genau am letzten Tag
        let max = if paper.as_ref().is_some_and(|p| p.to.is_some()) { max } else { max.max(min + (filled / day_w) as i64).min(min + 3650) };
        let days = (max - min) as f32;
        let last_w = std::mem::replace(&mut self.gantt_view.day_w, day_w);
        let (x, wide) = self.gantt_view.seen_x;
        if drag.is_none() && paper.is_none() && last_w > 0.0 && last_w != day_w && self.gantt_view.scroll_x.is_none() && x > 0.0 {
            // andere Skala: was in der Mitte steht, bleibt dort
            self.gantt_view.scroll_x = Some(((x + wide / 2.0) * day_w / last_w - wide / 2.0).max(0.0));
        }
        let mut scroll = egui::ScrollArea::both().auto_shrink([false, false]);
        if std::mem::take(&mut self.gantt_view.go_today) {
            match today_days() {
                Some(today) if (min..max).contains(&today) => {
                    let half = (ui.available_width() - name_w) / 2.0;
                    self.gantt_view.scroll_x = Some(((today - min) as f32 * day_w - half).max(0.0));
                }
                Some(today) => {
                    let why = if today < min { "Der ganze Plan liegt nach dem heutigen Tag" } else { "Der ganze Plan liegt vor dem heutigen Tag" };
                    self.no_change(gates::name_of("view.ganttGoToday"), why);
                }
                None => {}
            }
        }
        if let Some(x) = self.gantt_view.scroll_x.take() {
            scroll = scroll.horizontal_scroll_offset(x);
        }
        let head = self.gantt.head();
        scroll.show_viewport(ui, |ui, view| {
            let total = vec2(name_w + (days * day_w + MARGIN).max(reach), head + rows.len() as f32 * ROW_H + MARGIN);
            let (area, _) = ui.allocate_exact_size(total, Sense::hover());
            // sichtbarer Ausschnitt: hier stehen Kopf und Namensspalte
            let seen = Rect::from_min_size(area.min + view.min.to_vec2(), view.size());
            let ax = Axis { x0: area.left() + name_w, min, max, day_w };
            let (top, bottom) = (area.top() + head, area.top() + head + rows.len() as f32 * ROW_H);
            let span = Rect::from_min_max(pos2(ax.x0, top), pos2(ax.x(max), bottom));
            if let Some(pv) = &mut self.paper {
                pv.area = Some(Rect::from_min_max(area.min, pos2(area.right(), bottom)));
                pv.head = Some(top);
                pv.breaks = (0..rows.len()).map(|i| top + i as f32 * ROW_H).collect();
            }
            let clip = ui.painter().clip_rect();
            let chart_left = seen.left() + name_w;
            if paper.is_none() {
                self.gantt_view.seen_x = (view.min.x, view.width() - name_w);
            }
            let body = Rect::everything_below(seen.top() + head);
            let right = Rect::everything_right_of(chart_left);
            let names = ui.painter().with_clip_rect(clip.intersect(body));
            let chart = ui.painter().with_clip_rect(clip.intersect(body).intersect(right));
            let heading = ui.painter().with_clip_rect(clip.intersect(right));
            self.gantt_wheel(ui, seen.intersect(right), chart_left, view.min.x);
            self.gantt_axis_input(ui, Rect::from_min_max(pos2(chart_left, seen.top()), pos2(seen.right(), seen.top() + head)));
            // Überschriften der Namensspalte, wie in der Tabelle von MS Project
            let (left, y) = (seen.left(), seen.top() + head - 15.0);
            let names_head = ui.painter();
            names_head.text(pos2(left + 6.0, y), Align2::LEFT_CENTER, crate::i18n::tr("Aufgabe"), FontId::proportional(12.5), k.text);
            names_head.text(pos2(chart_left - 8.0, y), Align2::RIGHT_CENTER, crate::i18n::tr("Dauer"), FontId::proportional(12.5), k.text);
            names_head.hline(left..=seen.right(), seen.top() + head - 0.5, Stroke::new(1.0, k.border));
            ax.draw(&heading, &chart, k, self.gantt, seen.top(), (top, bottom));
            // Lage aller Balken; ein Meilenstein ist eine Raute am Endtag
            let place = |i: usize, r: &rows::Row| {
                let y = top + i as f32 * ROW_H;
                let sd = r.start.or(r.end).unwrap_or(min);
                let ed = r.end.or(r.start).unwrap_or(sd);
                if !r.summary && crate::more::is_milestone(&self.s.map.nodes[r.id]) {
                    Rect::from_center_size(pos2(ax.x(ed.clamp(min, max)) + day_w / 2.0, y + ROW_H / 2.0), Vec2::splat(DIAMOND))
                } else {
                    Rect::from_min_max(pos2(ax.x(sd), y + 7.0), pos2(ax.x(ed + 1).max(ax.x(sd) + 2.0), y + ROW_H - 7.0))
                }
            };
            let mut bars: HashMap<NodeId, Rect> = rows.iter().enumerate().map(|(i, r)| (r.id, place(i, r))).collect();
            // zuklappen, sortieren, neue Termine: Zeilen und Balken gleiten an ihren Platz
            let hand = drag.is_some() || ui.input(|i| i.pointer.any_down());
            self.gantt_view.slots.begin(ui.ctx(), (day_w.to_bits(), min, head as i32, self.document), if paper.is_some() { usize::MAX } else { rows.len() }, hand);
            let mut fading: HashMap<NodeId, f32> = HashMap::new();
            if paper.is_none() {
                for r in rows {
                    let Some(bar) = bars.get_mut(&r.id) else { continue };
                    let seen = self.gantt_view.slots.place(ui.ctx(), r.id, (bar.min - area.min).to_pos2());
                    *bar = bar.translate(seen.shift);
                    if seen.alpha < 1.0 {
                        fading.insert(r.id, seen.alpha);
                    }
                }
            }
            // auf Papier enden Balken am Rand des gewählten Zeitraums
            let shown = |whole: Rect| if paper.is_some() { whole.intersect(span) } else { whole };
            let names_at = owners.iter().map(|(&id, o)| (id, o.rect(shown(bars[&id]), paper.is_some()))).collect();
            let places = links::Places { bars, names: names_at };
            // erst alle Zeilen, dann die Verknüpfungen, darüber Namen und Balken
            let mut row_resp = Vec::with_capacity(rows.len());
            for (i, r) in rows.iter().enumerate() {
                let y = top + i as f32 * ROW_H;
                let row = Rect::from_min_size(pos2(seen.left(), y), vec2(seen.width(), ROW_H));
                let resp = ui.interact(row.intersect(names.clip_rect()), ui.scope_id().with(("gantt", r.id)), Sense::click()).means(|| crate::i18n::trf("Punkt {}", &[&r.id]));
                if (self.s.sel == r.id || self.multi.contains(&r.id)) && paper.is_none() {
                    names.rect_filled(row, 4.0, k.accent_soft);
                } else if resp.contains_pointer() {
                    names.rect_filled(row, 4.0, k.hover);
                }
                names.line_segment([row.left_bottom(), row.right_bottom()], Stroke::new(0.5, k.border));
                // ausgewählt per Taste oder neu angelegt: ins Bild rollen, unter den stehenden Kopf
                if self.center_on == Some(r.id) && paper.is_none() {
                    let x = seen.center().x;
                    ui.scroll_to_rect(Rect::from_min_max(pos2(x, y - head), pos2(x, y + ROW_H)), None);
                    self.center_on = None;
                }
                resp.context_menu(|ui| {
                    crate::app::syslook::menu_style(ui);
                    self.context_menu_task(ui, r.id, r.summary);
                });
                row_resp.push(resp);
            }
            let today = today_days();
            // auf Papier nur Pfeile, die ganz im gewählten Zeitraum liegen
            let links: Vec<_> = links.iter().filter(|l| paper.is_none() || [l.from, l.to].iter().all(|id| places.bars.get(id).is_some_and(|b| span.contains_rect(*b)))).copied().collect();
            self.gantt_links_draw(ui, &chart, k, &links, &places, critical);
            let (all_names, all_chart) = (&names, &chart);
            for (r, resp) in rows.iter().zip(row_resp) {
                let whole = places.bars[&r.id];
                // nur zeichnen, was im Fenster steht; Papier zeigt immer alles
                if paper.is_none() && !clip.y_range().expand(ROW_H).contains(whole.center().y) && !resp.contains_pointer() {
                    continue;
                }
                let (mut names, mut chart) = (all_names.clone(), all_chart.clone());
                if let Some(&a) = fading.get(&r.id) {
                    names.multiply_opacity(a);
                    chart.multiply_opacity(a);
                }
                let bar = shown(whole);
                let done = ((whole.left() + whole.width() * r.progress - bar.left()) / bar.width().max(0.1)).clamp(0.0, 1.0);
                let y = bar.center().y;
                let late = self.gantt_overdue(r, today);
                let edited = self.gantt_name(ui, &names, if late { links::CRITICAL } else { t.text }, k, r, (seen.left(), y, name_w));
                finish = finish.or(edited);
                // Arbeitstage rechts in der Namensspalte
                if let (Some(a), Some(b)) = (r.start, r.end) {
                    names.text(pos2(chart_left - 8.0, y), Align2::RIGHT_CENTER, crate::i18n::trf("{} AT", &[&crate::more::workdays(a, b)]), FontId::proportional(10.5), k.dim);
                }
                // mit kritischem Pfad treten alle übrigen Aufgaben grau zurück
                let col = match (self.gantt.critical, critical.contains(&r.id)) {
                    (false, _) => draw::branch_color(&self.s.map, t, r.id),
                    (true, true) => links::CRITICAL,
                    (true, false) => k.dim,
                };
                if !r.summary || self.gantt.summary.show {
                    self.gantt_baseline(&chart, k, bar, r.id, ax);
                }
                if r.summary {
                    self.gantt.summary.draw(&chart, bar, done, (col, k.dim), t.background);
                } else if crate::more::is_milestone(&self.s.map.nodes[r.id]) {
                    let (c, h) = (bar.center(), bar.height() / 2.0);
                    chart.add(egui::Shape::convex_polygon(vec![c - vec2(0.0, h), c + vec2(h, 0.0), c + vec2(0.0, h), c - vec2(h, 0.0)], col, Stroke::NONE));
                } else {
                    chart.rect_filled(bar, 4.0, draw::mix(t.background, col, 0.45));
                    if done > 0.0 {
                        chart.rect_filled(Rect::from_min_size(bar.min, vec2(bar.width() * done, bar.height())), 4.0, col);
                    }
                    if late {
                        chart.rect_stroke(bar, 4.0, Stroke::new(1.5, links::CRITICAL), egui::StrokeKind::Outside);
                    }
                }
                if let (Some(o), Some(at)) = (owners.get(&r.id), places.names.get(&r.id)) {
                    chart.galley(at.min, o.text.clone(), k.dim);
                }
                if !r.summary && paper.is_none() {
                    self.gantt_link_handle(ui, &chart, k, bar, r.id, resp.contains_pointer());
                    self.gantt_bar_input(ui, &chart, bar, r.id, (r.start, r.end), ax);
                    self.gantt_progress_handle(ui, &chart, k, bar, r, resp.contains_pointer());
                }
                if resp.secondary_clicked() {
                    self.select_for_menu(r.id);
                }
                if resp.clicked() {
                    self.gantt_pick(r.id, ui.input(|i| i.modifiers));
                }
                if resp.double_clicked() {
                    self.pick_topic(r.id);
                    if r.summary {
                        self.gantt_toggle(r.id);
                    } else {
                        self.run("node.taskEdit");
                    }
                }
            }
            let target = ui.input(|i| i.pointer.latest_pos()).filter(|at| at.y >= top.max(chart.clip_rect().top()) && at.y < bottom).and_then(|at| rows.get(((at.y - top) / ROW_H) as usize)).filter(|r| !r.summary).map(|r| r.id);
            self.gantt_link_drag(ui, &chart, k, &places, target);
        });
        finish
    }

    /// Auf Papier lässt sich kein Name durch Zeigen lesen: Spalte so breit wie der längste.
    fn gantt_paper_names(&self, ui: &Ui, rows: &[rows::Row]) -> f32 {
        let w = |r: &rows::Row| {
            let d = self.s.map.depth(r.id);
            let font = FontId::new(13.0, family(r.summary || draw::is_bold(&self.s.map, r.id, d)));
            ui.painter().layout_no_wrap(self.s.map.nodes[r.id].text.replace('\n', " "), font, Color32::BLACK).size().x + d as f32 * 14.0
        };
        (rows.iter().map(w).fold(0.0, f32::max) + 64.0).clamp(160.0, 460.0)
    }

    /// Name in der Namensspalte, bei Punkten mit Aufgaben darunter mit Dreieck zum Zuklappen.
    fn gantt_name(&mut self, ui: &mut Ui, p: &egui::Painter, color: Color32, k: &Tok, r: &rows::Row, (left, y, name_w): (f32, f32, f32)) -> Option<bool> {
        // tiefe Ebenen rücken nicht über die halbe Spalte hinaus ein
        let indent = (self.s.map.depth(r.id) as f32 * 14.0).min(name_w / 2.0);
        let x = left + 6.0 + indent;
        if r.parent && self.paper.is_none() {
            let c = pos2(x - 8.0, y);
            let hit = Rect::from_center_size(c, Vec2::splat(16.0)).intersect(p.clip_rect());
            let resp = ui.interact(hit, ui.scope_id().with(("gantt-fold", r.id)), Sense::click()).means(|| crate::i18n::trf("Klappzeichen an Punkt {}", &[&r.id]));
            let closed = self.gantt_view.closed.contains(&r.id);
            let col = if resp.hovered() { k.accent } else { k.dim };
            let pts = if closed { vec![c + vec2(-2.5, -4.0), c + vec2(3.0, 0.0), c + vec2(-2.5, 4.0)] } else { vec![c + vec2(-4.0, -2.5), c + vec2(4.0, -2.5), c + vec2(0.0, 3.0)] };
            p.add(egui::Shape::convex_polygon(pts, col, Stroke::NONE));
            if resp.tip_icon(crate::i18n::tr(if closed { "Aufgaben darunter zeigen" } else { "Aufgaben darunter ausblenden" })).clicked() {
                self.gantt_toggle(r.id);
            }
        }
        if self.paper.is_none() && self.edit.as_ref().is_some_and(|e| e.id == r.id) {
            let field = Rect::from_min_max(pos2(x - 4.0, y - ROW_H / 2.0 + 3.0), pos2(left + name_w - 44.0, y + ROW_H / 2.0 - 3.0));
            return self.gantt_name_field(ui, field);
        }
        let name = self.s.map.nodes[r.id].text.replace('\n', " ");
        let mut job = egui::text::LayoutJob::simple_singleline(name, FontId::new(13.0, family(r.summary || draw::is_bold(&self.s.map, r.id, self.s.map.depth(r.id)))), color);
        job.wrap = egui::text::TextWrapping::truncate_at_width(name_w - if self.paper.is_some() { 60.0 } else { 50.0 } - indent);
        let g = p.layout_job(job);
        p.galley(pos2(x, y - g.size().y / 2.0), g, color);
        None
    }

    /// Eingabefeld für den Namen in seiner Zeile; Ergebnis: übernehmen, verwerfen oder weiter tippen.
    fn gantt_name_field(&mut self, ui: &mut Ui, r: Rect) -> Option<bool> {
        let take = |k: Key| ui.input_mut(|i| i.consume_key(Modifiers::NONE, k));
        let (enter, esc) = (take(Key::Enter), take(Key::Escape));
        let e = self.edit.as_mut()?;
        let out = ui.put(r, egui::TextEdit::singleline(&mut e.text).font(FontId::proportional(13.0)).margin(egui::Margin::symmetric(4, 2)).desired_width(r.width()));
        if std::mem::take(&mut e.focus) {
            out.request_focus();
            self.center_on = Some(e.id);
        } else if out.lost_focus() && !enter && !esc {
            return Some(true);
        }
        if esc {
            Some(false)
        } else {
            enter.then_some(true)
        }
    }
}
