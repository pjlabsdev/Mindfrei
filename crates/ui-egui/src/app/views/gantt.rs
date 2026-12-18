//! Gantt-Ansicht und Kalenderhilfen.

use super::*;

impl Mindfrei {
    // ---------- Gantt ----------

    pub(in crate::app) fn gantt_view(&mut self, ui: &mut Ui) {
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
}

pub(super) fn civil(z: i64) -> (i32, u32, u32) {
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
pub(super) fn month_len(y: i32, m: u32) -> u32 {
    match m {
        4 | 6 | 9 | 11 => 30,
        2 if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 => 29,
        2 => 28,
        _ => 31,
    }
}

pub(super) fn month_name(m: u32) -> &'static str {
    crate::i18n::tr(["Januar", "Februar", "März", "April", "Mai", "Juni", "Juli", "August", "September", "Oktober", "November", "Dezember"][(m.max(1) - 1) as usize % 12])
}

pub(super) fn today_days() -> Option<i64> {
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
