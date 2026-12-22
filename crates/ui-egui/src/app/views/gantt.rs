//! Gantt-Ansicht und Kalenderhilfen.

use super::*;

mod drag;
pub(in crate::app) use drag::GanttDrag;
use drag::Axis;
#[cfg(test)]
mod tests;

impl Mindfrei {
    // ---------- Gantt ----------

    pub(in crate::app) fn gantt_view(&mut self, ui: &mut Ui) {
        let (t, k) = self.ui_theme();
        self.gantt_drag_cancel(ui);
        let drag = self.gantt_drag;
        let map = &self.s.map;
        // Aufgaben mit Datum
        let mut rows: Vec<(NodeId, Option<i64>, Option<i64>, f32)> = Vec::new();
        for id in map.preorder() {
            let n = &map.nodes[id];
            let s = n.attr(crate::model::TASK_START).and_then(draw::parse_date).map(|(y, m, d)| draw::day_number(y, m, d));
            let e = n.attr(crate::model::TASK_END).and_then(draw::parse_date).map(|(y, m, d)| draw::day_number(y, m, d));
            // gezogener Balken: schon mit den neuen Daten zeigen
            let (s, e) = drag.filter(|d| d.id == id).map_or((s, e), |d| d.dates());
            if s.is_some() || e.is_some() {
                let p = n.attr(crate::model::TASK_PROGRESS).and_then(|v| v.trim_end_matches('%').trim().parse::<f32>().ok()).unwrap_or(0.0);
                rows.push((id, s, e, p / 100.0));
            }
        }
        let paper = self.paper.clone();
        if let Some(pv) = &paper {
            // nur Aufgaben, die in den gewählten Zeitraum reichen
            rows.retain(|r| r.2.or(r.1).zip(pv.from).is_none_or(|(e, f)| e >= f) && r.1.or(r.2).zip(pv.to).is_none_or(|(s, t)| s <= t));
        }
        let frame = egui::Frame::NONE.fill(k.card).inner_margin(egui::Margin::same(16));
        let mut tool: Option<&'static str> = None;
        frame.show(ui, |ui| {
            ui.set_min_size(ui.available_size());
            if paper.is_none() {
                ui.horizontal(|ui| {
                    if crate::app::syslook::pane_button(ui, None, crate::i18n::tr("Meilenstein")).tip(crate::i18n::tr("Ausgewählte Aufgabe als Meilenstein (Raute) markieren")).clicked() {
                        tool = Some("task.milestone");
                    }
                    #[cfg(not(target_arch = "wasm32"))]
                    if crate::app::syslook::pane_button(ui, super::super::icons::Icon::Export, crate::i18n::tr("Als Tabelle exportieren …")).tip(crate::i18n::tr("Aufgaben mit Arbeitstagen als CSV für Tabellenprogramme")).clicked() {
                        tool = Some("file.exportTasks");
                    }
                    #[cfg(not(target_arch = "wasm32"))]
                    if crate::app::syslook::pane_button(ui, super::super::icons::Icon::Export, crate::i18n::tr("Diagramm exportieren …")).tip(crate::i18n::tr("Gantt-Diagramm als PDF oder Bild, Zeitraum und Inhalt wählbar")).clicked() {
                        tool = Some("file.exportPage");
                    }
                    ui.label(RichText::new(crate::i18n::tr("AT = Arbeitstage (Montag bis Freitag)")).size(11.5).color(k.dim));
                });
                ui.add_space(6.0);
            }
            if rows.is_empty() {
                ui.add_space(40.0);
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new(crate::i18n::tr("Noch keine Aufgaben mit Datum")).size(18.0).color(k.text));
                    ui.label(RichText::new(crate::i18n::tr("Punkt auswählen › Einfügen › Aufgabe › Start und Ende eintragen (z. B. 2026-03-01).")).color(k.dim));
                });
                return;
            }
            let min = rows.iter().filter_map(|r| r.1.or(r.2)).min().unwrap_or(0) - 2;
            // auf Papier gilt der gewählte Zeitraum genau (außer er beginnt Jahre vor der ersten Aufgabe)
            let min = paper.as_ref().and_then(|p| p.from).filter(|&f| f > min - 3000).unwrap_or(min);
            let last = rows.iter().filter_map(|r| r.2.or(r.1)).max().unwrap_or(min + 30) + 3;
            // höchstens zehn Jahre ab dem gezeigten Anfang
            let max = paper.as_ref().and_then(|p| p.to).map_or(last, |t| t + 1).min(min + 3650).max(min + 1);
            // beim Ziehen bleibt die Zeitachse stehen und wächst nur nach rechts
            let (min, max) = drag.map_or((min, max), |d| (d.min, max.max(d.max).min(d.min + 3650)));
            let days = if paper.as_ref().is_some_and(|p| p.from.is_some() && p.to.is_some()) { max - min } else { (max - min).max(7) } as f32;
            // auf Papier lässt sich kein Name durch Zeigen lesen: Spalte so breit wie der längste
            let name_w = if paper.is_some() {
                let w = |r: &(NodeId, Option<i64>, Option<i64>, f32)| {
                    let d = self.s.map.depth(r.0);
                    ui.painter().layout_no_wrap(self.s.map.nodes[r.0].text.replace('\n', " "), FontId::new(13.0, family(draw::is_bold(&self.s.map, r.0, d))), t.text).size().x + d as f32 * 14.0
                };
                (rows.iter().map(w).fold(0.0, f32::max) + 64.0).clamp(160.0, 460.0)
            } else {
                280.0
            };
            let avail = ui.available_width() - name_w - 10.0;
            // lange Zeiträume auf Papier zusammenschieben statt über das Blatt hinaus zu zeichnen
            let day_w = drag.map_or((avail / days).clamp(if paper.is_some() { 1.2 } else { 6.0 }, 40.0), |d| d.day_w);
            let row_h = 30.0;
            let show = self.gantt;
            // Kopfzeilen von oben: Jahr, Monat, Kalenderwoche, Tag (Jahr und KW abschaltbar)
            let year_h = if show.year { 18.0 } else { 0.0 };
            let week_h = if show.weeks { 18.0 } else { 0.0 };
            let (month_h, day_h) = (20.0, 18.0);
            let head = year_h + month_h + week_h + day_h + 6.0;
            egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
                let total = vec2(name_w + days * day_w + 20.0, head + rows.len() as f32 * row_h + 20.0);
                let (area, _) = ui.allocate_exact_size(total, Sense::hover());
                let painter = ui.painter().clone();
                let p = &painter;
                let x0 = area.left() + name_w;
                // Balken laufen beim Ziehen nicht über die Namensspalte
                let chart = painter.with_clip_rect(painter.clip_rect().intersect(Rect::everything_right_of(x0)));
                let top = area.top() + head;
                let bottom = top + rows.len() as f32 * row_h;
                let span = Rect::from_min_max(pos2(x0, top), pos2(x0 + days * day_w, bottom));
                if let Some(pv) = &mut self.paper {
                    pv.area = Some(Rect::from_min_max(area.min, pos2(area.right(), bottom)));
                    pv.head = Some(top);
                    pv.breaks = (0..rows.len()).map(|i| top + i as f32 * row_h).collect();
                }
                let year_y = area.top() + 2.0;
                let month_y = year_y + year_h;
                let week_y = month_y + month_h;
                let day_y = week_y + week_h;
                let today = if show.today { today_days().filter(|t| (min..=max).contains(t)) } else { None };
                let font = FontId::proportional(12.5);
                let small = FontId::proportional(10.5);
                // erste Beschriftung aus `labels`, die in `room` Punkte passt
                let fitting = |labels: Vec<String>, f: &FontId, room: f32| labels.into_iter().find(|t| p.layout_no_wrap(t.clone(), f.clone(), k.text).size().x <= room);
                // Trennlinie von Jahr/Monat: läuft nicht durch die Zeile der Kalenderwochen, die hat
                // eigene Striche an jedem Montag (wie die Zeitskala in Project)
                let divider = |x: f32, from: f32, stroke: Stroke| {
                    if show.weeks && from < week_y {
                        p.line_segment([pos2(x, from), pos2(x, week_y)], stroke);
                        p.line_segment([pos2(x, day_y), pos2(x, bottom)], stroke);
                    } else {
                        p.line_segment([pos2(x, from), pos2(x, bottom)], stroke);
                    }
                };
                let n = days as i64;
                // eine Schreibweise für alle Wochen, sonst stehen „KW 51“ und „52“ nebeneinander
                let long_weeks = fitting(vec![crate::i18n::trf("KW {}", &[&46])], &small, 7.0 * day_w - 3.0).is_some();
                let mut last_month = 0;
                for dd in 0..=n {
                    let day = min + dd;
                    let (y, m, d) = civil(day);
                    let x = x0 + dd as f32 * day_w;
                    let weekday = (day + 3).rem_euclid(7); // 1970-01-01 war ein Donnerstag (Montag = 0)
                    if weekday >= 5 && dd < n {
                        p.rect_filled(Rect::from_min_size(pos2(x, top), vec2(day_w, rows.len() as f32 * row_h)), 0.0, k.window);
                    }
                    // Jahr: am Anfang der Zeitachse und an jedem 1. Januar
                    if show.year && dd < n && (dd == 0 || (m == 1 && d == 1)) {
                        let left = n - dd;
                        let in_year = (draw::day_number(y + 1, 1, 1) - day).min(left.max(1));
                        if let Some(label) = fitting(vec![y.to_string(), format!("{:02}", y % 100)], &font, in_year as f32 * day_w - 6.0) {
                            p.text(pos2(x + 3.0, year_y), Align2::LEFT_TOP, label, FontId::proportional(12.5), k.text);
                        }
                        if dd > 0 {
                            divider(x, year_y, Stroke::new(1.5, k.dim));
                        }
                    }
                    if m != last_month {
                        // Platz bis zum nächsten Monatsanfang (oder Ende der Zeitachse)
                        let left = n - dd;
                        let in_month = (month_len(y, m) as i64 - d as i64 + 1).min(left.max(1));
                        let room = in_month as f32 * day_w - 6.0;
                        let name = month_name(m);
                        let abbr = &name[..name.char_indices().nth(3).map_or(name.len(), |(i, _)| i)];
                        // mit Jahreszeile reicht der Monatsname, sonst steht das Jahr dabei
                        let labels = if show.year { vec![name.to_string(), abbr.to_string()] } else { vec![format!("{name} {y}"), format!("{abbr} {:02}", y % 100)] };
                        if dd < n {
                            if let Some(label) = fitting(labels, &font, room) {
                                p.text(pos2(x + 3.0, month_y + 2.0), Align2::LEFT_TOP, label, font.clone(), k.text);
                            }
                        }
                        divider(x, month_y, Stroke::new(1.0, k.border));
                        last_month = m;
                    }
                    // Kalenderwoche (ISO 8601): an jedem Montag und am Anfang der Zeitachse
                    if show.weeks && dd < n && (dd == 0 || weekday == 0) {
                        let left = n - dd;
                        let in_week = (7 - weekday).min(left.max(1));
                        let room = in_week as f32 * day_w - 3.0;
                        let w = iso_week(day);
                        let label = if long_weeks { crate::i18n::trf("KW {}", &[&w]) } else { w.to_string() };
                        if let Some(label) = if in_week == 7 { Some(label) } else { fitting(vec![label], &small, room) } {
                            p.text(pos2(x + 2.0, week_y + 3.0), Align2::LEFT_TOP, label, small.clone(), k.dim);
                        }
                        p.line_segment([pos2(x, week_y + 2.0), pos2(x, week_y + week_h)], Stroke::new(1.0, k.border));
                    }
                    // der 29. entfällt, wo er in den nächsten Ersten liefe
                    let seventh = d % 7 == 1 && (d < 29 || (month_len(y, m) as i64 - d as i64 + 1) as f32 * day_w >= 16.0);
                    if dd < n && (day_w >= 16.0 || d == 1 || seventh || Some(day) == today) {
                        let c = pos2(x + day_w / 2.0, day_y + 2.0);
                        if Some(day) == today {
                            // heutiger Tag rot hinterlegt, wie die Heute-Linie
                            let g = p.layout_no_wrap(d.to_string(), small.clone(), Color32::WHITE);
                            let r = Rect::from_center_size(c + vec2(0.0, g.size().y / 2.0), g.size() + vec2(8.0, 2.0));
                            p.rect_filled(r, 7.0, TODAY);
                            p.galley(pos2(c.x - g.size().x / 2.0, c.y), g, Color32::WHITE);
                        } else {
                            p.text(c, Align2::CENTER_TOP, d.to_string(), small.clone(), k.dim);
                        }
                    }
                }
                // Heute-Linie
                if let Some(today) = today {
                    let x = x0 + (today - min) as f32 * day_w + day_w / 2.0;
                    p.line_segment([pos2(x, top - 4.0), pos2(x, bottom)], Stroke::new(1.5, TODAY));
                }
                for (i, (id, s, e, prog)) in rows.iter().enumerate() {
                    let y = top + i as f32 * row_h;
                    let row = Rect::from_min_size(pos2(area.left(), y), vec2(total.x, row_h));
                    let resp = ui.interact(row, ui.scope_id().with(("gantt", *id)), Sense::click());
                    if self.s.sel == *id && paper.is_none() {
                        p.rect_filled(row, 4.0, k.accent_soft);
                    } else if resp.contains_pointer() {
                        p.rect_filled(row, 4.0, k.hover);
                    }
                    p.line_segment([pos2(area.left(), y + row_h), pos2(area.right(), y + row_h)], Stroke::new(0.5, k.border));
                    let d = self.s.map.depth(*id);
                    let name = self.s.map.nodes[*id].text.replace('\n', " ");
                    let mut job = egui::text::LayoutJob::simple_singleline(name, FontId::new(13.0, family(draw::is_bold(&self.s.map, *id, d))), t.text);
                    job.wrap = egui::text::TextWrapping::truncate_at_width(name_w - if paper.is_some() { 60.0 } else { 20.0 } - d as f32 * 14.0);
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
                        let c = pos2(x0 + (ed.clamp(min, max) - min) as f32 * day_w + day_w / 2.0, y + row_h / 2.0);
                        let h = (row_h - 12.0) / 2.0;
                        chart.add(egui::Shape::convex_polygon(vec![c - vec2(0.0, h), c + vec2(h, 0.0), c + vec2(0.0, h), c - vec2(h, 0.0)], col, Stroke::NONE));
                        bar = Rect::from_center_size(c, vec2(2.0 * h, 2.0 * h));
                    } else {
                        // Balken, die über den gewählten Zeitraum hinausreichen, enden an seinem Rand
                        let done = Rect::from_min_size(bar.min, vec2(bar.width() * prog.clamp(0.0, 1.0), bar.height())).intersect(span);
                        bar = bar.intersect(span);
                        chart.rect_filled(bar, 4.0, draw::mix(t.background, col, 0.45));
                        if done.is_positive() {
                            chart.rect_filled(done, 4.0, col);
                        }
                    }
                    // Arbeitstage rechts in der Namensspalte
                    if let (Some(a), Some(b)) = (s, e) {
                        p.text(pos2(x0 - 8.0, y + row_h / 2.0), Align2::RIGHT_CENTER, crate::i18n::trf("{} AT", &[&crate::more::workdays(*a, *b)]), FontId::proportional(10.5), k.dim);
                    }
                    if let Some(o) = self.s.map.nodes[*id].attr(crate::model::TASK_OWNER) {
                        let r = chart.text(pos2(bar.right() + 6.0, bar.center().y), Align2::LEFT_CENTER, o, FontId::proportional(11.5), k.dim);
                        if let Some(a) = self.paper.as_mut().and_then(|pv| pv.area.as_mut()) {
                            a.max.x = a.max.x.max(r.right() + 6.0);
                        }
                    }
                    if paper.is_none() {
                        self.gantt_bar_input(ui, bar, *id, (*s, *e), Axis { x0, min, max, day_w });
                    }
                    if resp.clicked() {
                        self.pick_topic(*id);
                    }
                    if resp.double_clicked() {
                        self.pick_topic(*id);
                        self.run("node.taskEdit");
                    }
                }
            });
        });
        // Ansicht gewechselt oder Punkt gelöscht, während gezogen wurde
        if !ui.input(|i| i.pointer.any_down()) {
            self.gantt_drag = None;
        }
        if let Some(cmd) = tool {
            self.run(cmd);
        }
    }
}

/// Rot der Heute-Linie.
const TODAY: Color32 = Color32::from_rgb(0xE5, 0x48, 0x4D);

/// Was die Zeitachse der Gantt-Ansicht zeigt (Ansicht › Zeitachse), wie die Kontrollkästchen
/// im Register Ansicht von Word.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GanttShow {
    /// senkrechte Linie am heutigen Tag
    pub today: bool,
    /// Zeile mit dem Jahr über den Monaten
    pub year: bool,
    /// Zeile mit den Kalenderwochen
    pub weeks: bool,
}

impl Default for GanttShow {
    fn default() -> Self {
        GanttShow { today: true, year: true, weeks: true }
    }
}

/// Kalenderwoche nach ISO 8601 (Woche mit dem ersten Donnerstag ist KW 1) für eine Tagnummer.
pub(super) fn iso_week(day: i64) -> u32 {
    let weekday = (day + 3).rem_euclid(7);
    let thursday = day - weekday + 3;
    let (y, _, _) = civil(thursday);
    ((thursday - draw::day_number(y, 1, 1)) / 7 + 1) as u32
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
