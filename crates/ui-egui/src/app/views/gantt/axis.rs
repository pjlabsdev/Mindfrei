//! Zeitachse der Gantt-Ansicht: Kopfzeilen (Jahr, Monat, Kalenderwoche, Tag), Wochenenden, Trennlinien
//! und Heute-Linie. Kopf und Namensspalte bleiben beim Rollen stehen.

use super::*;

/// Rot der Heute-Linie.
const TODAY: Color32 = Color32::from_rgb(0xE5, 0x48, 0x4D);
const MONTH_H: f32 = 20.0;
const DAY_H: f32 = 18.0;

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
    /// „KW“ vor der Wochenzahl
    pub week_label: bool,
    /// kritischen Pfad hervorheben
    pub critical: bool,
    /// Basisplan (ursprüngliche Termine) unter den Balken zeigen
    pub baseline: bool,
    /// überfällige Aufgaben rot zeigen
    pub overdue: bool,
    /// Balken über zusammengehörigen Aufgaben
    pub summary: SummaryBars,
    /// Breite eines Tages in Punkten; 0 = der ganze Plan passt in die Breite
    pub day_w: f32,
}

impl Default for GanttShow {
    fn default() -> Self {
        GanttShow { today: true, year: true, weeks: true, week_label: true, critical: false, baseline: true, overdue: true, summary: SummaryBars::default(), day_w: 0.0 }
    }
}

impl GanttShow {
    /// Beim Export ausdrücklich verlangte Darstellung übernehmen; der Rest bleibt wie eingestellt.
    pub(in crate::app) fn with(mut self, look: &mindfrei_core::export::GanttLook) -> Self {
        use mindfrei_core::export::{GanttScale, GanttSummary};
        if let Some(s) = look.scale {
            let id = match s {
                GanttScale::Fit => "view.ganttScaleFit",
                GanttScale::Days => "view.ganttScaleDays",
                GanttScale::Weeks => "view.ganttScaleWeeks",
                GanttScale::Months => "view.ganttScaleMonths",
            };
            self.day_w = SCALES.iter().find(|s| s.0 == id).map_or(0.0, |s| s.2);
        }
        if let Some(s) = look.summary {
            self.summary.show = s != GanttSummary::None;
            match s {
                GanttSummary::None => {}
                GanttSummary::Line => self.summary.shape = SummaryShape::Line,
                GanttSummary::Slim => self.summary.shape = SummaryShape::Slim,
                GanttSummary::Bold => self.summary.shape = SummaryShape::Bold,
            }
        }
        for (slot, v) in [
            (&mut self.week_label, look.week_label),
            (&mut self.critical, look.critical),
            (&mut self.baseline, look.baseline),
            (&mut self.overdue, look.overdue),
            (&mut self.summary.grey, look.summary_grey),
            (&mut self.summary.progress, look.summary_progress),
        ] {
            *slot = v.unwrap_or(*slot);
        }
        self
    }

    fn year_h(&self) -> f32 {
        if self.year { 18.0 } else { 0.0 }
    }

    fn week_h(&self) -> f32 {
        if self.weeks { 18.0 } else { 0.0 }
    }

    /// Höhe aller Kopfzeilen
    pub(super) fn head(&self) -> f32 {
        self.year_h() + MONTH_H + self.week_h() + DAY_H + 6.0
    }
}

/// Lage der Zeitachse im aktuellen Bild.
#[derive(Clone, Copy)]
pub(super) struct Axis {
    /// Bildschirmlage des Tages `min`
    pub x0: f32,
    pub min: i64,
    pub max: i64,
    pub day_w: f32,
}

impl Axis {
    pub fn x(&self, day: i64) -> f32 {
        self.x0 + (day - self.min) as f32 * self.day_w
    }

    /// Kopf ab `head_y` (Maler `head`) und Raster der Zeilen von `top` bis `bottom` (Maler `chart`).
    pub fn draw(&self, head: &egui::Painter, chart: &egui::Painter, k: &Tok, show: GanttShow, head_y: f32, (top, bottom): (f32, f32)) {
        let (min, max, day_w) = (self.min, self.max, self.day_w);
        let view = head.clip_rect();
        let year_y = head_y + 2.0;
        let month_y = year_y + show.year_h();
        let week_y = month_y + MONTH_H;
        let day_y = week_y + show.week_h();
        let head_end = head_y + show.head();
        let today = if show.today { today_days().filter(|t| (min..=max).contains(t)) } else { None };
        let font = FontId::proportional(12.5);
        let small = FontId::proportional(10.5);
        // Beschriftung eines Abschnitts: bleibt am linken Rand stehen, solange der Abschnitt sichtbar
        // ist; es gilt die erste aus `labels`, die hineinpasst
        let label = |labels: &[String], f: &FontId, from: i64, to: i64, y: f32, pad: f32, color: Color32| {
            let x = self.x(from).max(view.left()) + pad;
            let room = self.x(to.min(max)) - x - pad;
            if room <= 0.0 || x > view.right() {
                return;
            }
            if let Some(g) = labels.iter().map(|t| head.layout_no_wrap(t.clone(), f.clone(), color)).find(|g| g.size().x <= room) {
                head.galley(pos2(x, y), g, color);
            }
        };
        // Trennlinie von Jahr/Monat: läuft nicht durch die Zeile der Kalenderwochen, die hat eigene
        // Striche an jedem Montag
        let divider = |x: f32, from: f32, stroke: Stroke| {
            if show.weeks {
                head.line_segment([pos2(x, from), pos2(x, week_y)], stroke);
                head.line_segment([pos2(x, day_y), pos2(x, head_end)], stroke);
            } else {
                head.line_segment([pos2(x, from), pos2(x, head_end)], stroke);
            }
            chart.line_segment([pos2(x, top), pos2(x, bottom)], stroke);
        };
        // eine Schreibweise für alle Wochen, sonst stehen „KW 51“ und „52“ nebeneinander
        let long_weeks = show.week_label && head.layout_no_wrap(crate::i18n::trf("KW {}", &[&46]), small.clone(), k.dim).size().x <= 7.0 * day_w - 4.0;
        for day in min..=max {
            let first = day == min;
            let inside = day < max;
            let (y, m, d) = civil(day);
            let x = self.x(day);
            if x > view.right() {
                break;
            }
            let weekday = (day + 3).rem_euclid(7); // 1970-01-01 war ein Donnerstag (Montag = 0)
            // sehr schmale Tage: Wochenenden wären nur noch Flimmern
            if weekday >= 5 && inside && day_w >= 3.0 && x + day_w >= view.left() {
                chart.rect_filled(Rect::from_min_max(pos2(x, top), pos2(x + day_w, bottom)), 0.0, k.window);
            }
            // Jahr: am Anfang der Zeitachse und an jedem 1. Januar
            if show.year && inside && (first || (m == 1 && d == 1)) {
                label(&[y.to_string(), format!("{:02}", y % 100)], &font, day, draw::day_number(y + 1, 1, 1), year_y, 3.0, k.text);
                if !first {
                    divider(x, year_y, Stroke::new(1.5, k.dim));
                }
            }
            if first || d == 1 {
                let name = month_name(m);
                let abbr = &name[..name.char_indices().nth(3).map_or(name.len(), |(i, _)| i)];
                // mit Jahreszeile reicht der Monatsname, sonst steht das Jahr dabei
                let labels = if show.year { [name.to_string(), abbr.to_string()] } else { [format!("{name} {y}"), format!("{abbr} {:02}", y % 100)] };
                if inside {
                    label(&labels, &font, day, day + i64::from(month_len(y, m)) - i64::from(d) + 1, month_y + 2.0, 3.0, k.text);
                }
                divider(x, month_y, Stroke::new(1.0, k.border));
            }
            // Kalenderwoche (ISO 8601): an jedem Montag und am Anfang der Zeitachse
            if show.weeks && inside && (first || weekday == 0) {
                let w = iso_week(day);
                let name = if long_weeks { crate::i18n::trf("KW {}", &[&w]) } else { w.to_string() };
                label(&[name], &small, day, day + 7 - weekday, week_y + 3.0, 2.0, k.dim);
                if day_w >= 1.0 {
                    head.line_segment([pos2(x, week_y + 2.0), pos2(x, week_y + show.week_h())], Stroke::new(1.0, k.border));
                }
            }
            // der 29. entfällt, wo er in den nächsten Ersten liefe
            let seventh = d % 7 == 1 && (d < 29 || (month_len(y, m) - d + 1) as f32 * day_w >= 16.0);
            let numbered = day_w >= 16.0 || (day_w >= 3.0 && seventh) || Some(day) == today;
            if inside && numbered {
                let c = pos2(x + day_w / 2.0, day_y + 2.0);
                if Some(day) == today {
                    // heutiger Tag rot hinterlegt, wie die Heute-Linie
                    let g = head.layout_no_wrap(d.to_string(), small.clone(), Color32::WHITE);
                    let r = Rect::from_center_size(c + vec2(0.0, g.size().y / 2.0), g.size() + vec2(8.0, 2.0));
                    head.rect_filled(r, 7.0, TODAY);
                    head.galley(pos2(c.x - g.size().x / 2.0, c.y), g, Color32::WHITE);
                } else {
                    head.text(c, Align2::CENTER_TOP, d.to_string(), small.clone(), k.dim);
                }
            }
        }
        if let Some(today) = today {
            let x = self.x(today) + day_w / 2.0;
            head.line_segment([pos2(x, head_end - 4.0), pos2(x, head_end)], Stroke::new(1.5, TODAY));
            chart.line_segment([pos2(x, top), pos2(x, bottom)], Stroke::new(1.5, TODAY));
        }
    }
}

impl Mindfrei {
    /// Doppelklick auf den Kopf der Zeitachse öffnet ihre Einstellungen.
    pub(super) fn gantt_axis_input(&mut self, ui: &Ui, head: Rect) {
        if self.paper.is_some() {
            return;
        }
        let resp = ui.interact(head.intersect(ui.clip_rect()), ui.scope_id().with("gantt-axis"), Sense::click());
        if resp.tip(crate::i18n::tr("Doppelklicken, um Zeitachse und Sammelbalken einzustellen")).means(|| crate::i18n::tr("Zeitachse").into()).double_clicked() {
            self.run("dialog.gantt");
        }
    }
}
