//! Weitere Ansichten: Gliederung, Gantt, Präsentation – und das Fenster „Suchen und Ersetzen“.

use super::draw::{self, Scene};
use super::ribbon::Tok;
use super::*;
use egui::{RichText, Ui};

impl Mindfrei {
    // ---------- Gliederung ----------

    /// Thema für Ansichten, die auf der Fläche der Bedienoberfläche liegen (Gliederung, Gantt):
    /// Schrift, Links und Astfarben passend zur hellen oder dunklen Oberfläche, nicht zum Papier.
    fn ui_theme(&self) -> (Theme, Tok) {
        let mut t = self.theme().clone();
        let k = Tok::of(&t);
        t.background = k.card;
        readable_on(&mut t, k.card);
        t.text = k.text;
        t.muted = k.dim;
        t.root_fill = legible(t.root_fill, k.card);
        for b in &mut t.branches {
            *b = legible(*b, k.card);
        }
        (t, k)
    }

    pub(super) fn outline_view(&mut self, ui: &mut Ui) {
        let (t, k) = self.ui_theme();
        let rows = self.visible_order();
        let mut finish: Option<bool> = None;
        let mut then_child = false;
        let narrow = self.outline_narrow;
        let mut toggle = false;
        // schmal: Blatt Papier in der Mitte auf grauem Grund; breit: über die ganze Fläche
        egui::Frame::NONE.fill(if narrow { k.window } else { k.card }).show(ui, |ui| {
            ui.set_min_size(ui.available_size());
            let full = ui.max_rect();
            let seg = Rect::from_min_size(pos2(full.right() - 170.0, full.top() + 8.0), vec2(150.0, 24.0));
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                let avail = ui.available_width();
                let w = if narrow { avail.min(780.0) } else { avail };
                let paper = ui.painter().add(egui::Shape::Noop);
                let top = ui.cursor().top();
                ui.horizontal_top(|ui| {
                ui.add_space((avail - w) / 2.0);
                ui.vertical(|ui| {
                ui.set_width(w);
                ui.add_space(if narrow { 40.0 } else { 18.0 });
                for id in rows {
                    let d = self.depth_rel(id);
                    let n = self.s.map.nodes[id].clone();
                    let selected = self.s.sel == id;
                    let fs = match d {
                        0 => 20.0,
                        1 => 16.0,
                        _ => 14.0,
                    };
                    let h = fs * 1.55 + if n.has_task() || !n.tags().is_empty() { 16.0 } else { 0.0 };
                    let (row, resp) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::click());
                    if self.center_on == Some(id) {
                        ui.scroll_to_rect(row, None);
                        self.center_on = None;
                    }
                    let painter = ui.painter().clone();
                    let p = &painter;
                    if selected {
                        p.rect_filled(row.shrink2(vec2(12.0, 0.0)), 5.0, k.accent_soft);
                    } else if resp.hovered() {
                        p.rect_filled(row.shrink2(vec2(12.0, 0.0)), 5.0, k.hover);
                    }
                    let x0 = row.left() + 36.0 + d as f32 * 26.0;
                    let cy = row.top() + fs * 0.78;
                    let col = legible(draw::branch_color(&self.s.map, &t, id), k.card);
                    // Aufklapp-Dreieck
                    let tri = Rect::from_center_size(pos2(x0 - 14.0, cy), vec2(16.0, 16.0));
                    if !n.children.is_empty() && d > 0 {
                        let pts = if n.folded {
                            vec![pos2(tri.left() + 5.0, tri.top() + 3.0), pos2(tri.right() - 4.0, tri.center().y), pos2(tri.left() + 5.0, tri.bottom() - 3.0)]
                        } else {
                            vec![pos2(tri.left() + 3.0, tri.top() + 5.0), pos2(tri.right() - 3.0, tri.top() + 5.0), pos2(tri.center().x, tri.bottom() - 4.0)]
                        };
                        p.add(egui::Shape::convex_polygon(pts, k.dim, Stroke::NONE));
                    } else if d > 0 {
                        p.circle_filled(pos2(tri.center().x, cy), 3.0, col);
                    }
                    let mut x = x0;
                    if self.s.map.style.numbering {
                        if let Some(num) = self.s.map.number(id) {
                            let g = p.layout_no_wrap(num, FontId::new(fs * 0.9, family(false)), k.dim);
                            let w = g.size().x;
                            p.galley(pos2(x, cy - g.size().y / 2.0), g, k.dim);
                            x += w + 8.0;
                        }
                    }
                    for ic in draw::icons_of(&self.s.map, id) {
                        draw::paint_icon(&mut draw::EguiPen { painter: p }, &ic, pos2(x + 8.0, cy), 14.0);
                        x += 18.0;
                    }
                    let editing = self.edit.as_ref().is_some_and(|e| e.id == id);
                    if editing {
                        let r = Rect::from_min_max(pos2(x - 4.0, row.top() + 1.0), pos2(row.right() - 40.0, row.top() + fs * 1.5));
                        let enter = ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter));
                        let tab = ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Tab));
                        let esc = ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
                        if let Some(e) = &mut self.edit {
                            let out = ui.put(r, egui::TextEdit::singleline(&mut e.text).font(FontId::new(fs, family(d <= 1))).desired_width(r.width()));
                            if e.focus {
                                out.request_focus();
                                e.focus = false;
                            } else if out.lost_focus() && !enter && !tab && !esc {
                                finish = Some(true);
                            }
                        }
                        if enter || tab {
                            finish = Some(true);
                            then_child = tab;
                        }
                        if esc {
                            finish = Some(false);
                        }
                    } else {
                        let color = if d == 1 { col } else { t.text };
                        let text = n.text.replace('\n', " ");
                        let g = p.layout_no_wrap(text, FontId::new(fs, family(draw::is_bold(&self.s.map, id, d))), color);
                        let w = g.size().x;
                        p.galley(pos2(x, cy - g.size().y / 2.0), g, color);
                        let mut mx = x + w + 10.0;
                        if !n.note.is_empty() {
                            p.text(pos2(mx, cy), Align2::LEFT_CENTER, crate::i18n::tr("Notiz"), FontId::proportional(11.0), k.dim);
                            mx += 40.0;
                        }
                        if let Some(l) = &n.link {
                            p.text(pos2(mx, cy), Align2::LEFT_CENTER, l, FontId::proportional(11.0), t.link);
                        }
                    }
                    if n.has_task() || !n.tags().is_empty() {
                        let mut parts = n.tags().into_iter().map(|tg| format!("#{tg}")).collect::<Vec<_>>();
                        if let Some(tl) = draw::task_line(&self.s.map, id) {
                            parts.push(tl);
                        }
                        p.text(pos2(x, row.top() + fs * 1.45), Align2::LEFT_TOP, parts.join("   "), FontId::proportional(11.5), k.dim);
                    }
                    if resp.clicked() {
                        if let Some(pos) = resp.interact_pointer_pos() {
                            if tri.expand(4.0).contains(pos) && !n.children.is_empty() {
                                self.toggle_fold(id);
                                continue;
                            }
                        }
                        if !editing {
                            self.commit_edit();
                        }
                        self.s.sel = id;
                    }
                    if resp.double_clicked() {
                        self.start_edit(id, false, None);
                    }
                }
                ui.add_space(40.0);
                });
                });
                if narrow {
                    let left = ui.min_rect().left() + (avail - w) / 2.0;
                    let r = Rect::from_min_max(pos2(left, top + 16.0), pos2(left + w, ui.min_rect().bottom()));
                    let shadow = egui::epaint::Shadow { offset: [0, 2], blur: 12, spread: 0, color: Color32::from_black_alpha(40) }.as_shape(r, 4.0);
                    ui.painter().set(paper, egui::Shape::Vec(vec![shadow.into(), egui::Shape::rect_filled(r, 4.0, k.card)]));
                }
            });
            // Umschalter schmal/breit oben rechts
            let p = ui.painter_at(full);
            p.rect_filled(seg, 6.0, k.card);
            p.rect_stroke(seg, 6.0, Stroke::new(1.0, k.border), egui::StrokeKind::Inside);
            for (i, (label, on)) in [(crate::i18n::tr("Schmal"), narrow), (crate::i18n::tr("Breit"), !narrow)].into_iter().enumerate() {
                let r = Rect::from_min_size(seg.min + vec2(i as f32 * seg.width() / 2.0, 0.0), vec2(seg.width() / 2.0, seg.height())).shrink(2.0);
                let resp = ui.interact(r, egui::Id::unique("outline_width").with(i), Sense::click());
                if on {
                    p.rect_filled(r, 5.0, k.accent_soft);
                } else if resp.hovered() {
                    p.rect_filled(r, 5.0, k.hover);
                }
                p.text(r.center(), Align2::CENTER_CENTER, label, FontId::proportional(12.0), if on { k.text } else { k.dim });
                if resp.clicked() && !on {
                    toggle = true;
                }
            }
        });
        if toggle {
            self.run(if narrow { "view.outlineWide" } else { "view.outlineNarrow" });
        }
        self.finish_edit(finish, then_child);
    }

    // ---------- Gantt ----------

    pub(super) fn gantt_view(&mut self, ui: &mut Ui) {
        let (t, k) = self.ui_theme();
        let map = &self.s.map;
        // Aufgaben mit Datum
        let mut rows: Vec<(NodeId, Option<i64>, Option<i64>, f32)> = Vec::new();
        for id in map.preorder() {
            let n = &map.nodes[id];
            let s = n.attr(crate::model::TASK_START).and_then(draw::parse_date).map(|(y, m, d)| draw::day_number(y, m, d));
            let e = n.attr(crate::model::TASK_END).and_then(draw::parse_date).map(|(y, m, d)| draw::day_number(y, m, d));
            if s.is_some() || e.is_some() {
                let p = n.attr(crate::model::TASK_PROGRESS).and_then(|v| v.trim_end_matches('%').trim().parse::<f32>().ok()).unwrap_or(0.0);
                rows.push((id, s, e, p / 100.0));
            }
        }
        let frame = egui::Frame::NONE.fill(k.card).inner_margin(egui::Margin::same(16));
        let mut tool: Option<&'static str> = None;
        frame.show(ui, |ui| {
            ui.set_min_size(ui.available_size());
            ui.horizontal(|ui| {
                if ui.button(crate::i18n::tr("Meilenstein")).on_hover_text(crate::i18n::tr("Ausgewählte Aufgabe als Meilenstein (Raute) markieren")).clicked() {
                    tool = Some("task.milestone");
                }
                #[cfg(not(target_arch = "wasm32"))]
                if ui.button(crate::i18n::tr("Als Tabelle exportieren …")).on_hover_text(crate::i18n::tr("Aufgaben mit Arbeitstagen als CSV für Tabellenprogramme")).clicked() {
                    tool = Some("file.exportTasks");
                }
                ui.label(RichText::new(crate::i18n::tr("AT = Arbeitstage (Montag bis Freitag)")).size(11.5).color(k.dim));
            });
            ui.add_space(6.0);
            if rows.is_empty() {
                ui.add_space(40.0);
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new(crate::i18n::tr("Noch keine Aufgaben mit Datum")).size(18.0).color(k.text));
                    ui.label(RichText::new(crate::i18n::tr("Punkt auswählen › Einfügen › Aufgabe › Start und Ende eintragen (z. B. 2026-03-01).")).color(k.dim));
                });
                return;
            }
            let min = rows.iter().filter_map(|r| r.1.or(r.2)).min().unwrap_or(0) - 2;
            let max = (rows.iter().filter_map(|r| r.2.or(r.1)).max().unwrap_or(min + 30) + 3).min(min + 3650);
            let days = (max - min).max(7) as f32;
            let name_w = 280.0;
            let avail = ui.available_width() - name_w - 10.0;
            let day_w = (avail / days).clamp(6.0, 40.0);
            let row_h = 30.0;
            egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
                let total = vec2(name_w + days * day_w + 20.0, 46.0 + rows.len() as f32 * row_h + 20.0);
                let (area, _) = ui.allocate_exact_size(total, Sense::hover());
                let painter = ui.painter().clone();
                let p = &painter;
                let x0 = area.left() + name_w;
                let top = area.top() + 46.0;
                // Kopf: Monate und Tage
                let mut last_month = 0;
                for dd in 0..=days as i64 {
                    let day = min + dd;
                    let (y, m, d) = civil(day);
                    let x = x0 + dd as f32 * day_w;
                    let weekend = (day + 3).rem_euclid(7) >= 5; // 1970-01-01 war ein Donnerstag (Montag = 0)
                    if weekend && dd < days as i64 {
                        p.rect_filled(Rect::from_min_size(pos2(x, top), vec2(day_w, rows.len() as f32 * row_h)), 0.0, k.window);
                    }
                    if m != last_month {
                        // Platz bis zum nächsten Monatsanfang (oder Ende der Zeitachse)
                        let left = days as i64 - dd;
                        let in_month = (month_len(y, m) as i64 - d as i64 + 1).min(left.max(1));
                        let room = in_month as f32 * day_w - 6.0;
                        let font = FontId::proportional(12.5);
                        let fits = |t: &str| p.layout_no_wrap(t.to_string(), font.clone(), k.text).size().x <= room;
                        let long = format!("{} {y}", month_name(m));
                        let short = format!("{} {:02}", &month_name(m)[..month_name(m).char_indices().nth(3).map_or(month_name(m).len(), |(i, _)| i)], y % 100);
                        if let Some(label) = [long, short].into_iter().find(|t| fits(t)) {
                            p.text(pos2(x + 3.0, area.top() + 4.0), Align2::LEFT_TOP, label, font, k.text);
                        }
                        p.line_segment([pos2(x, area.top() + 2.0), pos2(x, top + rows.len() as f32 * row_h)], Stroke::new(1.0, k.border));
                        last_month = m;
                    }
                    if day_w >= 16.0 || d == 1 || d % 7 == 1 {
                        p.text(pos2(x + day_w / 2.0, area.top() + 26.0), Align2::CENTER_TOP, d.to_string(), FontId::proportional(10.5), k.dim);
                    }
                }
                // heute
                if let Some(today) = today_days() {
                    if today >= min && today <= max {
                        let x = x0 + (today - min) as f32 * day_w + day_w / 2.0;
                        p.line_segment([pos2(x, top - 4.0), pos2(x, top + rows.len() as f32 * row_h)], Stroke::new(1.5, Color32::from_rgb(0xE5, 0x48, 0x4D)));
                    }
                }
                for (i, (id, s, e, prog)) in rows.iter().enumerate() {
                    let y = top + i as f32 * row_h;
                    let row = Rect::from_min_size(pos2(area.left(), y), vec2(total.x, row_h));
                    let resp = ui.interact(row, ui.scope_id().with(("gantt", *id)), Sense::click());
                    if self.s.sel == *id {
                        p.rect_filled(row, 4.0, k.accent_soft);
                    } else if resp.hovered() {
                        p.rect_filled(row, 4.0, k.hover);
                    }
                    p.line_segment([pos2(area.left(), y + row_h), pos2(area.right(), y + row_h)], Stroke::new(0.5, k.border));
                    let d = self.s.map.depth(*id);
                    let name = self.s.map.nodes[*id].text.replace('\n', " ");
                    let mut job = egui::text::LayoutJob::simple_singleline(name, FontId::new(13.0, family(d <= 1)), t.text);
                    job.wrap = egui::text::TextWrapping::truncate_at_width(name_w - 20.0 - d as f32 * 14.0);
                    let g = p.layout_job(job);
                    p.galley(pos2(area.left() + 6.0 + d as f32 * 14.0, y + row_h / 2.0 - g.size().y / 2.0), g, t.text);
                    let sd = s.or(*e).unwrap_or(min);
                    let ed = e.or(*s).unwrap_or(sd);
                    let bx = x0 + (sd - min) as f32 * day_w;
                    let bw = ((ed - sd + 1) as f32 * day_w).max(day_w);
                    let mut bar = Rect::from_min_size(pos2(bx, y + 7.0), vec2(bw, row_h - 14.0));
                    let col = draw::branch_color(&self.s.map, &t, *id);
                    if crate::more::is_milestone(&self.s.map.nodes[*id]) {
                        // Meilenstein: Raute am Endtag
                        let c = pos2(x0 + (ed - min) as f32 * day_w + day_w / 2.0, y + row_h / 2.0);
                        let h = (row_h - 12.0) / 2.0;
                        p.add(egui::Shape::convex_polygon(vec![c - vec2(0.0, h), c + vec2(h, 0.0), c + vec2(0.0, h), c - vec2(h, 0.0)], col, Stroke::NONE));
                        bar = Rect::from_center_size(c, vec2(2.0 * h, 2.0 * h));
                    } else {
                        p.rect_filled(bar, 4.0, draw::mix(t.background, col, 0.45));
                        p.rect_filled(Rect::from_min_size(bar.min, vec2(bar.width() * prog.clamp(0.0, 1.0), bar.height())), 4.0, col);
                    }
                    // Arbeitstage rechts in der Namensspalte
                    if let (Some(a), Some(b)) = (s, e) {
                        p.text(pos2(x0 - 8.0, y + row_h / 2.0), Align2::RIGHT_CENTER, crate::i18n::trf("{} AT", &[&crate::more::workdays(*a, *b)]), FontId::proportional(10.5), k.dim);
                    }
                    if let Some(o) = self.s.map.nodes[*id].attr(crate::model::TASK_OWNER) {
                        p.text(pos2(bar.right() + 6.0, bar.center().y), Align2::LEFT_CENTER, o, FontId::proportional(11.5), k.dim);
                    }
                    if resp.clicked() {
                        self.s.sel = *id;
                    }
                    if resp.double_clicked() {
                        self.s.sel = *id;
                        self.run("node.taskEdit");
                    }
                }
            });
        });
        if let Some(cmd) = tool {
            self.run(cmd);
        }
    }

    // ---------- Präsentation ----------

    /// Werkzeugleiste und Zeichnen auf der Folie. Gibt `true` zurück, wenn ein Werkzeug den Klick
    /// verbraucht hat (dann blättert der Klick nicht weiter).
    fn ink(&mut self, ui: &Ui, painter: &egui::Painter, resp: &egui::Response, slide: usize) -> bool {
        let ctx = ui.ctx().clone();
        let k = Tok::of(self.theme());
        // Tasten: L Laser, P Stift, M Marker, R Radierer, C Folie leeren, 0 ohne Werkzeug
        ctx.input_mut(|i| {
            for (key, tool) in [(Key::L, InkTool::Laser), (Key::P, InkTool::Pen), (Key::M, InkTool::Marker), (Key::R, InkTool::Eraser), (Key::Num0, InkTool::None)] {
                if i.consume_key(Modifiers::NONE, key) {
                    self.ink.tool = if self.ink.tool == tool { InkTool::None } else { tool };
                }
            }
            if i.consume_key(Modifiers::NONE, Key::C) {
                self.ink.strokes.remove(&slide);
            }
        });
        // Werkzeugleiste oben in der Mitte
        let tools = [(InkTool::None, "Zeiger", "0"), (InkTool::Laser, "Laserpointer", "L"), (InkTool::Pen, "Stift", "P"), (InkTool::Marker, "Marker", "M"), (InkTool::Eraser, "Radierer", "R")];
        let bw = 92.0;
        let bar = Rect::from_center_size(pos2(resp.rect.center().x, resp.rect.top() + 26.0), vec2(bw * (tools.len() as f32 + 1.0) + 12.0, 34.0));
        let over_bar = ctx.pointer_hover_pos().is_some_and(|p| bar.contains(p));
        let show_bar = over_bar || ctx.pointer_hover_pos().is_some_and(|p| p.y < resp.rect.top() + 70.0) || self.ink.tool != InkTool::None;
        let mut used = false;
        if show_bar {
            painter.rect_filled(bar, 8.0, k.card.gamma_multiply(0.95));
            painter.rect_stroke(bar, 8.0, Stroke::new(1.0, k.border), egui::StrokeKind::Inside);
            for (i, (tool, label, key)) in tools.iter().enumerate() {
                let r = Rect::from_min_size(pos2(bar.left() + 6.0 + i as f32 * bw, bar.top() + 4.0), vec2(bw - 4.0, 26.0));
                let on = self.ink.tool == *tool;
                let hit = ui.interact(r, ui.scope_id().with(("ink", i)), Sense::click());
                if on || hit.hovered() {
                    painter.rect_filled(r, 5.0, if on { k.accent_soft } else { k.hover });
                }
                painter.text(r.center(), Align2::CENTER_CENTER, format!("{} ({key})", crate::i18n::tr(label)), FontId::proportional(12.0), k.text);
                if hit.clicked() {
                    self.ink.tool = *tool;
                    used = true;
                }
            }
            let r = Rect::from_min_size(pos2(bar.left() + 6.0 + tools.len() as f32 * bw, bar.top() + 4.0), vec2(bw - 4.0, 26.0));
            let hit = ui.interact(r, ui.scope_id().with("ink-clear"), Sense::click());
            if hit.hovered() {
                painter.rect_filled(r, 5.0, k.hover);
            }
            painter.text(r.center(), Align2::CENTER_CENTER, format!("{} (C)", crate::i18n::tr("Leeren")), FontId::proportional(12.0), k.text);
            if hit.clicked() {
                self.ink.strokes.remove(&slide);
                used = true;
            }
        }
        let pointer = ctx.pointer_hover_pos().filter(|p| resp.rect.contains(*p) && !over_bar);
        let down = ctx.input(|i| i.pointer.primary_down());
        let now = ctx.input(|i| i.time);
        match self.ink.tool {
            InkTool::None => {}
            InkTool::Laser => {
                ctx.set_cursor_icon(egui::CursorIcon::None);
                if let Some(p) = pointer {
                    self.ink.trail.push((p, now));
                }
                self.ink.trail.retain(|(_, t)| now - *t < 0.35);
                for w in self.ink.trail.windows(2) {
                    let a = 1.0 - ((now - w[1].1) / 0.35) as f32;
                    painter.line_segment([w[0].0, w[1].0], Stroke::new(5.0 * a, Color32::from_rgba_unmultiplied(230, 30, 30, (160.0 * a) as u8)));
                }
                if let Some(p) = pointer {
                    painter.circle_filled(p, 9.0, Color32::from_rgba_unmultiplied(255, 40, 40, 70));
                    painter.circle_filled(p, 5.0, Color32::from_rgb(235, 25, 25));
                }
                ctx.request_repaint();
                used = true;
            }
            InkTool::Pen | InkTool::Marker => {
                ctx.set_cursor_icon(egui::CursorIcon::Crosshair);
                if let (true, Some(p)) = (down, pointer) {
                    if self.ink.current.last().is_none_or(|q| q.distance(p) > 1.0) {
                        self.ink.current.push(p);
                    }
                } else if !self.ink.current.is_empty() {
                    let pts = std::mem::take(&mut self.ink.current);
                    let (col, w) = if self.ink.tool == InkTool::Pen { (Color32::from_rgb(200, 30, 40), 3.0) } else { (Color32::from_rgba_unmultiplied(255, 210, 0, 110), 18.0) };
                    self.ink.strokes.entry(slide).or_default().push(Stroke2 { pts, col, w });
                }
                used = true;
            }
            InkTool::Eraser => {
                ctx.set_cursor_icon(egui::CursorIcon::Crosshair);
                if let (true, Some(p)) = (down, pointer) {
                    if let Some(v) = self.ink.strokes.get_mut(&slide) {
                        v.retain(|s| !s.pts.iter().any(|q| q.distance(p) < 14.0));
                    }
                }
                if let Some(p) = pointer {
                    painter.circle_stroke(p, 14.0, Stroke::new(1.5, k.dim));
                }
                used = true;
            }
        }
        // gespeicherte Striche dieser Folie und der Strich, der gerade entsteht
        let current = (self.ink.tool == InkTool::Pen).then_some((Color32::from_rgb(200, 30, 40), 3.0)).or((self.ink.tool == InkTool::Marker).then_some((Color32::from_rgba_unmultiplied(255, 210, 0, 110), 18.0)));
        for s in self.ink.strokes.get(&slide).into_iter().flatten() {
            painter.add(egui::Shape::line(s.pts.clone(), Stroke::new(s.w, s.col)));
        }
        if let (Some((col, w)), true) = (current, self.ink.current.len() > 1) {
            painter.add(egui::Shape::line(self.ink.current.clone(), Stroke::new(w, col)));
        }
        used
    }

    /// Zeitnehmer unten links: Dauer seit Beginn der Präsentation.
    fn present_clock(&self, painter: &egui::Painter, area: Rect, k: &Tok) {
        let now = painter.ctx().input(|i| i.time);
        let secs = (now - self.present_t0).max(0.0) as u64;
        let text = if secs >= 3600 { format!("{}:{:02}:{:02}", secs / 3600, secs / 60 % 60, secs % 60) } else { format!("{:02}:{:02}", secs / 60, secs % 60) };
        painter.text(area.left_bottom() + vec2(24.0, -20.0), Align2::LEFT_BOTTOM, format!("⏱ {text}"), FontId::proportional(13.0), k.dim);
        painter.ctx().request_repaint_after(std::time::Duration::from_millis(500));
    }

    /// Präsentation „Ast für Ast“: die ganze Map bleibt an ihrem Platz, jeder Schritt zeigt den nächsten Punkt.
    fn presentation_traverse(&mut self, ui: &mut Ui) {
        let Some(mut step) = self.present else { return };
        let ctx = ui.ctx().clone();
        let root = self.view_root.unwrap_or(self.s.map.root);
        let order = mindfrei_core::slides::traverse(&self.s.map, root);
        let (next, prev, esc, all) = ctx.input_mut(|i| {
            let n = i.consume_key(Modifiers::NONE, Key::ArrowRight) || i.consume_key(Modifiers::NONE, Key::Space) || i.consume_key(Modifiers::NONE, Key::PageDown) || i.consume_key(Modifiers::NONE, Key::Enter) || i.consume_key(Modifiers::NONE, Key::ArrowDown);
            let p = i.consume_key(Modifiers::NONE, Key::ArrowLeft) || i.consume_key(Modifiers::NONE, Key::PageUp) || i.consume_key(Modifiers::NONE, Key::ArrowUp) || i.consume_key(Modifiers::NONE, Key::Backspace);
            let e = i.consume_key(Modifiers::NONE, Key::Escape);
            let a = i.consume_key(Modifiers::NONE, Key::End);
            (n, p, e, a)
        });
        let t = self.theme().clone();
        let (resp, painter) = ui.allocate_painter(ui.available_size(), Sense::click());
        let area = resp.rect;
        painter.rect_filled(area, 0.0, t.background);
        let inking = self.ink.tool != InkTool::None;
        if next || (resp.clicked() && !inking) {
            step += 1;
        }
        if prev || (resp.secondary_clicked() && !inking) {
            step = step.saturating_sub(1);
        }
        if all {
            step = order.len().saturating_sub(1);
        }
        if esc && inking {
            self.ink.tool = InkTool::None;
        } else if esc || step >= order.len() {
            self.present = None;
            self.present_traverse = false;
            self.ink = Ink::default();
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(self.zen));
            return;
        }
        self.present = Some(step);
        let shown: std::collections::HashSet<NodeId> = order[..=step].iter().copied().collect();
        let cur = order[step];
        let (lines, full) = self.cached_layout(&painter, root);
        let layout = full.only(&self.s.map, &|id| shown.contains(&id));
        // ganze Map einpassen, damit nichts springt
        let b = full.bounds;
        let z = ((area.width() - 160.0) / b.w.max(1.0)).min((area.height() - 160.0) / b.h.max(1.0)).clamp(0.2, 2.2);
        let origin = area.center() - vec2(b.x + b.w / 2.0, b.y + b.h / 2.0) * z;
        let empty = Vec::new();
        let lines_fn = |id: NodeId| lines.get(&id).map(|l| (**l).clone()).unwrap_or_else(|| empty.clone());
        let tw = |s: &str, size: f32, bold: bool| painter.layout_no_wrap(s.to_string(), FontId::new(size, family(bold)), Color32::WHITE).size().x;
        let hits = std::collections::HashSet::new();
        Scene {
            map: &self.s.map,
            layout: &layout,
            theme: &t,
            lines: &lines_fn,
            text_w: &tw,
            z,
            origin,
            selected: None,
            multi: &hits,
            images: &self.images,
            clip: None,
            hits: &hits,
            sel_arrow: None,
            hover: None,
            ui: false,
        }
        .draw(&mut draw::EguiImagePen { painter: &painter, images: &self.images });
        let k = Tok::of(&t);
        // der eben gezeigte Punkt ist hervorgehoben
        if let Some(p) = layout.get(cur) {
            let r = Rect::from_min_size(origin + vec2(p.rect.x, p.rect.y) * z, vec2(p.rect.w, p.rect.h) * z).expand(5.0);
            painter.rect_stroke(r, 8.0, Stroke::new(2.5, k.accent), egui::StrokeKind::Outside);
        }
        painter.text(
            area.right_bottom() - vec2(24.0, 20.0),
            Align2::RIGHT_BOTTOM,
            crate::i18n::trf("{} / {}   ·   Pfeiltasten blättern, Ende zeigt alles, Esc beendet", &[&(step + 1), &order.len()]),
            FontId::proportional(13.0),
            k.dim,
        );
        let w = area.width() * (step + 1) as f32 / order.len() as f32;
        painter.rect_filled(Rect::from_min_size(area.left_bottom() - vec2(0.0, 4.0), vec2(w, 4.0)), 0.0, k.accent);
        self.present_clock(&painter, area, &k);
        self.ink(ui, &painter, &resp, step);
    }

    pub(super) fn presentation(&mut self, ui: &mut Ui) {
        if self.present_traverse {
            return self.presentation_traverse(ui);
        }
        let Some(mut slide) = self.present else { return };
        let ctx = ui.ctx().clone();
        let slides = mindfrei_core::slides::shown(&self.s.map);
        let own = !mindfrei_core::slides::slides(&self.s.map).is_empty();
        let (next, prev, esc) = ctx.input_mut(|i| {
            let n = i.consume_key(Modifiers::NONE, Key::ArrowRight)
                || i.consume_key(Modifiers::NONE, Key::Space)
                || i.consume_key(Modifiers::NONE, Key::PageDown)
                || i.consume_key(Modifiers::NONE, Key::Enter)
                || i.consume_key(Modifiers::NONE, Key::ArrowDown);
            let p = i.consume_key(Modifiers::NONE, Key::ArrowLeft) || i.consume_key(Modifiers::NONE, Key::PageUp) || i.consume_key(Modifiers::NONE, Key::ArrowUp) || i.consume_key(Modifiers::NONE, Key::Backspace);
            let e = i.consume_key(Modifiers::NONE, Key::Escape);
            (n, p, e)
        });
        let t = self.theme().clone();
        let (resp, painter) = ui.allocate_painter(ui.available_size(), Sense::click());
        let area = resp.rect;
        painter.rect_filled(area, 0.0, t.background);
        // Zeichnen erst nach der Folie (darüber); ein Werkzeug verbraucht Klicks
        let inking = self.ink.tool != InkTool::None;
        if next || (resp.clicked() && !inking) {
            slide += 1;
        }
        if prev || (resp.secondary_clicked() && !inking) {
            slide = slide.saturating_sub(1);
        }
        if esc && inking {
            // Esc legt zuerst das Werkzeug weg
            self.ink.tool = InkTool::None;
        } else if esc || slide >= slides.len() {
            self.present = None;
            self.ink = Ink::default();
            // aus dem Zen-Modus gestartet: dort bleibt das Vollbild
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(self.zen));
            return;
        }
        self.present = Some(slide);
        let root = slides[slide].node;
        let levels = slides[slide].levels;
        // auf der Folie ausgeklappt zeigen (bis zur Tiefe der Folie); die automatische
        // Übersicht zeigt die Map, wie sie ist
        let saved_view = self.view_root;
        self.view_root = Some(root);
        let saved_fold: Vec<(NodeId, bool)> = if slide > 0 || own {
            let mut v = Vec::new();
            let mut st = vec![(root, 0u32)];
            while let Some((n, d)) = st.pop() {
                v.push((n, self.s.map.nodes[n].folded));
                self.s.map.nodes[n].folded = levels.is_some_and(|l| d >= l) && !self.s.map.nodes[n].children.is_empty();
                if levels.is_none_or(|l| d < l) {
                    st.extend(self.s.map.nodes[n].children.iter().map(|&c| (c, d + 1)));
                }
            }
            v
        } else {
            Vec::new()
        };
        let (lines, layout) = self.cached_layout(&painter, root);
        let b = layout.bounds;
        let z = ((area.width() - 160.0) / b.w.max(1.0)).min((area.height() - 160.0) / b.h.max(1.0)).clamp(0.2, 2.2);
        let origin = area.center() - vec2(b.x + b.w / 2.0, b.y + b.h / 2.0) * z;
        let empty = Vec::new();
        let lines_fn = |id: NodeId| lines.get(&id).map(|l| (**l).clone()).unwrap_or_else(|| empty.clone());
        let tw = |s: &str, size: f32, bold: bool| painter.layout_no_wrap(s.to_string(), FontId::new(size, family(bold)), Color32::WHITE).size().x;
        let hits = std::collections::HashSet::new();
        Scene {
            map: &self.s.map,
            layout: &layout,
            theme: &t,
            lines: &lines_fn,
            text_w: &tw,
            z,
            origin,
            selected: None,
            multi: &hits,
            images: &self.images,
            clip: None,
            hits: &hits,
            sel_arrow: None,
            hover: None,
            ui: false,
        }
        .draw(&mut draw::EguiImagePen { painter: &painter, images: &self.images });
        for (n, f) in saved_fold {
            self.s.map.nodes[n].folded = f;
        }
        self.view_root = saved_view;
        let k = Tok::of(&t);
        // eigener Folientitel oben, wenn er vom Text des Themas abweicht
        let head = &slides[slide].title;
        if own && head.trim() != self.s.map.nodes[root].text.split_whitespace().collect::<Vec<_>>().join(" ") {
            painter.text(area.center_top() + vec2(0.0, 44.0), Align2::CENTER_CENTER, head, FontId::proportional(30.0), k.text);
        }
        painter.text(
            area.right_bottom() - vec2(24.0, 20.0),
            Align2::RIGHT_BOTTOM,
            crate::i18n::trf("{} / {}   ·   Pfeiltasten blättern, Esc beendet", &[&(slide + 1), &slides.len()]),
            FontId::proportional(13.0),
            k.dim,
        );
        // Fortschrittsbalken
        let w = area.width() * (slide + 1) as f32 / slides.len() as f32;
        painter.rect_filled(Rect::from_min_size(area.left_bottom() - vec2(0.0, 4.0), vec2(w, 4.0)), 0.0, k.accent);
        self.present_clock(&painter, area, &k);
        self.ink(ui, &painter, &resp, slide);
    }

    // ---------- Suchen und Ersetzen ----------

    pub(super) fn replace_window(&mut self, ctx: &egui::Context) {
        let Some((mut find, mut rep)) = self.replace.take() else { return };
        use super::dialog::{Dialog, Role};
        // wie in Word nicht modal: die Map bleibt sichtbar und anklickbar
        let r = Dialog::new(crate::i18n::tr("Suchen und Ersetzen"))
            .modeless()
            .width(380.0)
            .button("Ersetzen", Role::Default)
            .button("Alle ersetzen", Role::Plain)
            .button("Schließen", Role::Cancel)
            .show(ctx, |ui| {
                egui::Grid::new("repl").num_columns(2).spacing(vec2(10.0, 8.0)).show(ui, |ui| {
                    ui.label(crate::i18n::tr("Suchen nach:"));
                    ui.add(egui::TextEdit::singleline(&mut find).desired_width(260.0));
                    ui.end_row();
                    ui.label(crate::i18n::tr("Ersetzen durch:"));
                    ui.add(egui::TextEdit::singleline(&mut rep).desired_width(260.0));
                    ui.end_row();
                });
                ui.add_space(4.0);
                ui.checkbox(&mut self.replace_case, crate::i18n::tr("Groß-/Kleinschreibung beachten"));
                ui.checkbox(&mut self.replace_notes, crate::i18n::tr("Auch in Notizen"));
                super::dialog::hint(ui, crate::i18n::tr("„Ersetzen“ wirkt im ausgewählten Punkt."));
            });
        let open = !r.cancel;
        let action = if r.is("Ersetzen") {
            Some(false)
        } else if r.is("Alle ersetzen") {
            Some(true)
        } else {
            None
        };
        if let Some(all) = action {
            if let Some(v) = self.exec("edit.replace", json!({"find": find, "replace": rep, "all": all, "matchCase": self.replace_case, "notes": self.replace_notes})) {
                self.status = format!("{} ersetzt", v["replaced"]);
            }
        }
        if open {
            self.replace = Some((find, rep));
        }
    }
}

/// Werkzeug zum Zeigen und Zeichnen in der Präsentation
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum InkTool {
    #[default]
    None,
    Laser,
    Pen,
    Marker,
    Eraser,
}

/// Ein gezeichneter Strich auf einer Folie
#[derive(Clone)]
pub struct Stroke2 {
    pts: Vec<Pos2>,
    col: Color32,
    w: f32,
}

/// Zeichnungen der laufenden Präsentation (nur für diese Vorführung, nicht in der Datei)
#[derive(Default)]
pub struct Ink {
    tool: InkTool,
    strokes: std::collections::HashMap<usize, Vec<Stroke2>>,
    current: Vec<Pos2>,
    trail: Vec<(Pos2, f64)>,
}

/// Tag-Nummer → (Jahr, Monat, Tag)
/// Relative Helligkeit nach WCAG (0 = schwarz, 1 = weiß).
fn luminance(c: Color32) -> f32 {
    let ch = |v: u8| {
        let v = v as f32 / 255.0;
        if v <= 0.040_45 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * ch(c.r()) + 0.7152 * ch(c.g()) + 0.0722 * ch(c.b())
}

/// Kontrastverhältnis zweier Farben nach WCAG (1 bis 21).
fn contrast(a: Color32, b: Color32) -> f32 {
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

/// Farbe so weit aufhellen bzw. abdunkeln, dass sie sich vom Hintergrund abhebt (Kontrast ≥ 4,5),
/// der Farbton bleibt erkennbar.
fn legible(c: Color32, bg: Color32) -> Color32 {
    let target = if luminance(bg) < 0.18 { Color32::WHITE } else { Color32::BLACK };
    let mut f = 0.0;
    let mut out = c;
    while contrast(out, bg) < 4.5 && f < 1.0 {
        f += 0.05;
        out = draw::mix(c, target, f);
    }
    out
}

fn civil(z: i64) -> (i32, u32, u32) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    ((if m <= 2 { y + 1 } else { y }) as i32, m, d)
}

/// Tage im Monat.
fn month_len(y: i32, m: u32) -> u32 {
    match m {
        4 | 6 | 9 | 11 => 30,
        2 if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 => 29,
        2 => 28,
        _ => 31,
    }
}

fn month_name(m: u32) -> &'static str {
    crate::i18n::tr(["Januar", "Februar", "März", "April", "Mai", "Juni", "Juli", "August", "September", "Oktober", "November", "Dezember"][(m.max(1) - 1) as usize % 12])
}

fn today_days() -> Option<i64> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok()?.as_secs() as i64;
        // Ortszeit Mitteleuropa grob: Winter +1 h, Sommer +2 h (genügt für die Heute-Linie)
        let day = secs / 86400;
        let (_, m, _) = civil(day);
        let off = if (4..=9).contains(&m) { 7200 } else { 3600 };
        Some((secs + off) / 86400)
    }
    #[cfg(target_arch = "wasm32")]
    {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outline_colors_readable_on_dark_ui() {
        // Dunkle Schrift und dunkle Astfarben auf dunkler Oberfläche müssen lesbar werden.
        let bg = super::Tok::palette(true).card;
        for c in [Color32::from_rgb(0x24, 0x24, 0x24), Color32::from_rgb(0x1f, 0x3a, 0x93), Color32::from_rgb(0x00, 0x83, 0x8a)] {
            assert!(contrast(legible(c, bg), bg) >= 4.5);
        }
        let light = super::Tok::palette(false).card;
        assert!(contrast(legible(Color32::from_rgb(0xff, 0xe0, 0x66), light), light) >= 4.5);
        // Gut lesbare Farben bleiben unverändert.
        assert_eq!(legible(Color32::WHITE, bg), Color32::WHITE);
    }

    #[test]
    fn dates_roundtrip() {
        let n = draw::day_number(2026, 12, 15);
        assert_eq!(civil(n), (2026, 12, 15));
        assert_eq!(draw::day_number(1970, 1, 1), 0);
        assert_eq!(draw::parse_date("15.12.2026"), Some((2026, 12, 15)));
    }
}
