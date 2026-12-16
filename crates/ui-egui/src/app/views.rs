//! Weitere Ansichten: Gliederung, Gantt, Präsentation – und das Fenster „Suchen und Ersetzen“.

use super::draw::{self, Scene};
use super::ribbon::Tok;
use super::*;
use egui::{RichText, Ui};

/// Eine Zeile in der verfügbaren Breite, auch für mehrzeilige Knotentexte.
pub(super) fn fit_line(p: &egui::Painter, text: &str, font: FontId, color: Color32, width: f32) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple_singleline(text.replace(['\r', '\n'], " "), font, color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(width.max(1.0));
    p.layout_job(job)
}

fn indent(depth: usize, step: f32, width: f32) -> f32 {
    (depth as f32 * step).min(width * 0.35)
}

fn visible_days(origin: f32, step: f32, days: i64, clip: Rect) -> std::ops::Range<i64> {
    // Den Monatsanfang vor dem sichtbaren Bereich für die Überschrift mitnehmen.
    let first = ((clip.left() - origin) / step).floor() as i64;
    let end = ((clip.right() - origin) / step).ceil() as i64;
    (first - 31).max(0)..end.min(days)
}

impl Mindfrei {
    // ---------- Gliederung ----------

    /// Thema für Ansichten, die auf der Fläche der Bedienoberfläche liegen (Gliederung, Gantt):
    /// Schrift, Links und Astfarben passend zur hellen oder dunklen Oberfläche, nicht zum Papier.
    fn ui_theme(&self) -> (Theme, Tok) {
        let mut t = self.theme().clone();
        let k = Tok::palette(self.ui_dark());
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
        egui::Frame::NONE.fill(k.card).show(ui, |ui| {
            ui.set_min_size(ui.available_size());
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                ui.add_space(18.0);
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
                    let x0 = row.left() + 36.0 + indent(d, 26.0, row.width());
                    let right = row.right() - 22.0;
                    let prefix_end = x0 + ((right - x0) * 0.32).max(0.0);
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
                            let g = fit_line(p, &num, FontId::new(fs * 0.9, family(false)), k.dim, prefix_end - x0);
                            let w = g.size().x;
                            p.galley(pos2(x, cy - g.size().y / 2.0), g, k.dim);
                            x += w + 8.0;
                        }
                    }
                    for ic in draw::icons_of(&self.s.map, id) {
                        if x + 18.0 > prefix_end {
                            break;
                        }
                        draw::paint_icon(&mut draw::EguiPen { painter: p }, &ic, pos2(x + 8.0, cy), 14.0);
                        x += 18.0;
                    }
                    let editing = self.edit.as_ref().is_some_and(|e| e.id == id);
                    if editing {
                        let r = Rect::from_min_max(pos2(x - 4.0, row.top() + 1.0), pos2(right.max(x + 1.0), row.top() + fs * 1.5));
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
                        // Die Schrift folgt der Oberfläche, die Astfarbe bleibt als Markierung.
                        if d == 1 {
                            p.rect_filled(Rect::from_center_size(pos2(row.left() + 25.0, cy), vec2(3.0, 16.0)), 1.5, col);
                        }
                        let font = FontId::new(fs, family(draw::is_bold(&self.s.map, id, d)));
                        let g = fit_line(p, &n.text, font, k.text, right - x);
                        let mut mx = x + g.size().x + 10.0;
                        let mut details = Vec::new();
                        if g.elided {
                            details.push(n.text.as_str());
                        }
                        p.galley(pos2(x, cy - g.size().y / 2.0), g, k.text);
                        if !n.note.is_empty() {
                            details.push(n.note.as_str());
                            if right - mx > 40.0 {
                                p.text(pos2(mx, cy), Align2::LEFT_CENTER, crate::i18n::tr("Notiz"), FontId::proportional(11.0), k.dim);
                                mx += 40.0;
                            }
                        }
                        if let Some(l) = &n.link {
                            details.push(l);
                            if right - mx > 20.0 {
                                let link = fit_line(p, l, FontId::proportional(11.0), k.accent, right - mx);
                                p.galley(pos2(mx, cy - link.size().y / 2.0), link, k.accent);
                            }
                        }
                        if !details.is_empty() {
                            resp.clone().on_hover_text(details.join("\n"));
                        }
                    }
                    if n.has_task() || !n.tags().is_empty() {
                        let mut parts = n.tags().into_iter().map(|tg| format!("#{tg}")).collect::<Vec<_>>();
                        if let Some(tl) = draw::task_line(&self.s.map, id) {
                            parts.push(tl);
                        }
                        let meta = parts.join("   ");
                        let g = fit_line(p, &meta, FontId::proportional(11.5), k.dim, right - x);
                        if g.elided {
                            resp.clone().on_hover_text(meta);
                        }
                        p.galley(pos2(x, row.top() + fs * 1.45), g, k.dim);
                    }
                    if resp.clicked() {
                        if let Some(pos) = resp.interact_pointer_pos() {
                            if d > 0 && tri.expand(4.0).contains(pos) && !n.children.is_empty() {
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
                rows.push((id, s, e, if p.is_finite() { p / 100.0 } else { 0.0 }));
            }
        }
        let frame = egui::Frame::NONE.fill(k.card).inner_margin(egui::Margin::same(16));
        frame.show(ui, |ui| {
            ui.set_min_size(ui.available_size());
            if rows.is_empty() {
                ui.add_space(40.0);
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new(crate::i18n::tr("Noch keine Aufgaben mit Datum")).size(18.0).color(k.text));
                    ui.label(RichText::new(crate::i18n::tr("Punkt auswählen › Einfügen › Aufgabe › Start und Ende eintragen (z. B. 2026-03-01).")).color(k.dim));
                });
                return;
            }
            let dates = rows.iter().flat_map(|r| [r.1, r.2]).flatten();
            let min = dates.clone().min().unwrap_or(0) - 2;
            let max = dates.max().unwrap_or(min + 30) + 3;
            let days = (max - min).max(7);
            let name_w = (ui.available_width() * 0.42).clamp(128.0, 280.0);
            let avail = ui.available_width() - name_w - 10.0;
            let day_w = (avail / days as f32).clamp(6.0, 40.0);
            let row_h = if rows.iter().any(|r| self.s.map.nodes[r.0].attr(crate::model::TASK_OWNER).is_some()) { 42.0 } else { 30.0 };
            egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
                let total = vec2(name_w + days as f32 * day_w + 10.0, 46.0 + rows.len() as f32 * row_h + 20.0);
                let (area, _) = ui.allocate_exact_size(total, Sense::hover());
                let painter = ui.painter().clone();
                let p = &painter;
                let x0 = area.left() + name_w;
                let top = area.top() + 46.0;
                // Kopf: Monate und Tage
                let mut last_month = 0;
                p.text(pos2(area.left() + 6.0, area.top() + 21.0), Align2::LEFT_CENTER, crate::i18n::tr("Aufgabe"), FontId::new(13.0, family(true)), k.text);
                p.line_segment([pos2(area.left(), top), pos2(area.right(), top)], Stroke::new(1.0, k.border));
                for dd in visible_days(x0, day_w, days, p.clip_rect()) {
                    let day = min + dd;
                    let (y, m, d) = civil(day);
                    let x = x0 + dd as f32 * day_w;
                    let weekend = (day + 3).rem_euclid(7) >= 5; // 1970-01-01 war ein Donnerstag (Montag = 0)
                    if weekend {
                        p.rect_filled(Rect::from_min_size(pos2(x, top), vec2(day_w, rows.len() as f32 * row_h)), 0.0, k.window);
                    }
                    if m != last_month {
                        // Platz bis zum nächsten Monatsanfang (oder Ende der Zeitachse)
                        let left = days - dd;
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
                for (i, (id, s, e, prog)) in rows.iter().enumerate() {
                    let y = top + i as f32 * row_h;
                    let row = Rect::from_min_size(pos2(area.left(), y), vec2(total.x, row_h));
                    if !p.clip_rect().intersects(row) {
                        continue;
                    }
                    let resp = ui.interact(row, ui.scope_id().with(("gantt", *id)), Sense::click());
                    if self.s.sel == *id {
                        p.rect_filled(row, 4.0, k.accent_soft);
                    } else if resp.hovered() {
                        p.rect_filled(row, 4.0, k.hover);
                    }
                    p.line_segment([pos2(area.left(), y + row_h), pos2(area.right(), y + row_h)], Stroke::new(0.5, k.border));
                    let d = self.s.map.depth(*id);
                    let node = &self.s.map.nodes[*id];
                    let offset = indent(d.saturating_sub(1), 14.0, name_w);
                    let width = name_w - 16.0 - offset;
                    let x = area.left() + 6.0 + offset;
                    let owner = node.attr(crate::model::TASK_OWNER).filter(|s| !s.is_empty());
                    let g = fit_line(p, &node.text, FontId::new(13.0, family(d <= 1)), k.text, width);
                    let mid = y + row_h / 2.0;
                    p.galley(pos2(x, mid - g.size().y / 2.0 - if owner.is_some() { 8.0 } else { 0.0 }), g, k.text);
                    if let Some(o) = owner {
                        let g = fit_line(p, o, FontId::proportional(11.5), k.dim, width);
                        p.galley(pos2(x, mid + 1.0), g, k.dim);
                    }
                    let resp = resp.on_hover_ui(|ui| {
                        ui.strong(&node.text);
                        if let Some(owner) = owner {
                            ui.label(owner);
                        }
                        let start = node.attr(crate::model::TASK_START).unwrap_or("–");
                        let end = node.attr(crate::model::TASK_END).unwrap_or("–");
                        ui.label(format!("{start} – {end}"));
                        if let Some(progress) = node.attr(crate::model::TASK_PROGRESS) {
                            ui.label(format!("{} %", progress.trim_end_matches('%')));
                        }
                    });
                    let sd = s.or(*e).unwrap_or(min);
                    let ed = e.or(*s).unwrap_or(sd);
                    let bx = x0 + (sd - min) as f32 * day_w;
                    let bw = ((ed - sd + 1) as f32 * day_w).max(day_w);
                    let bar = Rect::from_min_size(pos2(bx, mid - 8.0), vec2(bw, 16.0));
                    let col = draw::branch_color(&self.s.map, &t, *id);
                    p.rect_filled(bar, 4.0, draw::mix(k.card, col, 0.28));
                    p.rect_filled(Rect::from_min_size(bar.min, vec2(bar.width() * prog.clamp(0.0, 1.0), bar.height())), 4.0, col);
                    p.rect_stroke(bar, 4.0, Stroke::new(1.0, col), StrokeKind::Inside);
                    if resp.clicked() {
                        self.s.sel = *id;
                    }
                    if resp.double_clicked() {
                        self.s.sel = *id;
                        self.run("node.taskEdit");
                    }
                }
                // Heute-Linie auch in der ausgewählten Zeile sichtbar halten
                if let Some(today) = today_days() {
                    if today >= min && today < min + days {
                        let x = x0 + (today - min) as f32 * day_w + day_w / 2.0;
                        p.line_segment([pos2(x, top - 4.0), pos2(x, top + rows.len() as f32 * row_h)], Stroke::new(1.5, Color32::from_rgb(0xE5, 0x48, 0x4D)));
                    }
                }
            });
        });
    }

    // ---------- Präsentation ----------

    pub(super) fn presentation(&mut self, ui: &mut Ui) {
        let Some(mut slide) = self.present else { return };
        let ctx = ui.ctx().clone();
        let slides: Vec<NodeId> = std::iter::once(self.s.map.root).chain(self.s.map.attached_children(self.s.map.root)).collect();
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
        if next || resp.clicked() {
            slide += 1;
        }
        if prev || resp.secondary_clicked() {
            slide = slide.saturating_sub(1);
        }
        if esc || slide >= slides.len() {
            self.present = None;
            // aus dem Zen-Modus gestartet: dort bleibt das Vollbild
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(self.zen));
            return;
        }
        self.present = Some(slide);
        let root = slides[slide];
        // auf der Folie alles ausgeklappt zeigen
        let saved_view = self.view_root;
        self.view_root = Some(root);
        let saved_fold: Vec<(NodeId, bool)> = if slide > 0 {
            let mut v = Vec::new();
            let mut st = vec![root];
            while let Some(n) = st.pop() {
                v.push((n, self.s.map.nodes[n].folded));
                self.s.map.nodes[n].folded = false;
                st.extend(self.s.map.nodes[n].children.iter().copied());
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
        let lines_fn = |id: NodeId| lines.get(&id).cloned().unwrap_or_else(|| empty.clone());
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
    }

    // ---------- Suchen und Ersetzen ----------

    pub(super) fn replace_window(&mut self, ctx: &egui::Context) {
        let Some((mut find, mut rep)) = self.replace.take() else { return };
        let k = Tok::of(self.theme());
        let mut open = true;
        let mut action = None;
        let mut close = false;
        egui::Window::new(crate::i18n::tr("Suchen und Ersetzen"))
            .id(egui::Id::unique("replace_window"))
            .frame(dialog_frame(ctx, &k).inner_margin(16))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_pos(ctx.content_rect().center() - vec2(220.0, 155.0))
            .show(ctx, |ui| {
                ui.set_width(410.0);
                let mut changed = false;
                ui.label(crate::i18n::tr("Suchen"));
                let field = ui.add(egui::TextEdit::singleline(&mut find).desired_width(f32::INFINITY).margin(vec2(7.0, 5.0)));
                if std::mem::take(&mut self.replace_focus) {
                    field.request_focus();
                }
                changed |= field.changed();
                ui.label(crate::i18n::tr("Ersetzen durch"));
                let replacement = ui.add(egui::TextEdit::singleline(&mut rep).desired_width(f32::INFINITY).margin(vec2(7.0, 5.0)));
                changed |= replacement.changed();
                ui.add_space(4.0);
                changed |= ui.checkbox(&mut self.replace_case, crate::i18n::tr("Groß-/Kleinschreibung beachten")).changed();
                changed |= ui.checkbox(&mut self.replace_notes, crate::i18n::tr("Auch in Notizen")).changed();
                if changed {
                    self.replace_result = None;
                }
                if let Some(msg) = &self.replace_result {
                    ui.label(RichText::new(msg).color(k.dim));
                }
                ui.separator();
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    let one = primary_button("Im ausgewählten Punkt", &k);
                    if ui.add_enabled(!find.is_empty(), one).clicked() {
                        action = Some(false);
                    }
                    let all = egui::Button::new(crate::i18n::tr("Alle ersetzen")).min_size(vec2(105.0, 32.0));
                    if ui.add_enabled(!find.is_empty(), all).clicked() {
                        action = Some(true);
                    }
                });
                close = self.palette.is_none() && !self.show_help && !self.show_about && self.edit.is_none()
                    && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
                if close {
                    field.surrender_focus();
                    replacement.surrender_focus();
                }
            });
        if !open || close {
            self.replace_result = None;
            return;
        }
        if let Some(all) = action {
            self.commit_edit();
            if let Some(v) = self.exec("edit.replace", json!({"find": find, "replace": rep, "all": all, "matchCase": self.replace_case, "notes": self.replace_notes})) {
                self.status = crate::i18n::trf("{} ersetzt", &[&v["replaced"]]);
            }
            self.replace_result = Some(crate::i18n::tr_dyn(&self.status));
        }
        self.replace = Some((find, rep));
    }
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
    fn timeline_includes_distant_tasks_without_drawing_every_day() {
        let days = draw::day_number(2200, 12, 31) - draw::day_number(1900, 1, 1);
        let clip = Rect::from_min_size(Pos2::ZERO, vec2(600.0, 300.0));
        let range = visible_days(600.0 - days as f32 * 6.0, 6.0, days, clip);
        assert!(range.contains(&(days - 1)));
        assert!(range.count() <= 132);
        assert_eq!(visible_days(100.0, 20.0, 7, clip), 0..7);
    }

    #[test]
    fn task_names_use_interface_color_and_fit_the_column() {
        let ctx = egui::Context::default();
        let mut app = Mindfrei::with_settings(&ctx, Settings::default());
        let mut map = Map::new("Projekt");
        let mut id = map.root;
        for _ in 0..25 {
            id = map.add_child(id, "Ebene");
        }
        let name = "Testaufgabe mit sehr langem Text ".repeat(5);
        let task = map.add_child(id, &name);
        map.nodes[task].set_attr(crate::model::TASK_START, Some("2028-03-01"));
        app.s = Session::new(map);
        for dark in [false, true] {
            app.ui_mode = if dark { UiMode::Dark } else { UiMode::Light };
            app.canvas_mode = if dark { CanvasMode::Light } else { CanvasMode::Dark };
            for gantt in [false, true] {
                let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(460.0, 1200.0))), ..Default::default() };
                let mut out = ctx.run_ui(input, |ui| {
                    if gantt { app.gantt_view(ui); } else { app.outline_view(ui); }
                });
                out.textures_delta.clear();
                let text = out.shapes.iter().find_map(|s| match &s.shape {
                    egui::Shape::Text(t) if t.galley.text() == name => Some(t),
                    _ => None,
                }).expect("Aufgabe gezeichnet");
                assert!(text.galley.elided);
                assert_eq!(text.galley.job.sections[0].format.color, Tok::palette(dark).text);
                assert!(text.pos.x + text.galley.size().x <= if gantt { 200.0 } else { 460.0 });
            }
        }
    }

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
