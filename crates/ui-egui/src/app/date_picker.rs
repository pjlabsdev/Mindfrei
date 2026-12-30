//! Kalender neben Datumsfeldern: Knopf, darunter klappt ein Monat auf. Blättern mit den Pfeilen oder
//! dem Mausrad, ein Klick auf einen Tag wählt ihn.

use super::ribbon::{button_fill, Tok};
use super::syslook::{gate, popup, Gated as _, Tips as _};
use super::views::{iso_week, month_len, month_name};
use crate::i18n::{tr, trf};
use crate::more::day_number;
use crate::plan::day_iso;
use egui::{pos2, vec2, Align2, Color32, FontId, Painter, Rect, Response, Sense, Stroke, StrokeKind, Ui};

/// Breite des Knopfs samt Abstand zum Feld davor.
pub(super) const BUTTON_W: f32 = 30.0;
const CELL: egui::Vec2 = vec2(32.0, 27.0);
/// Spalte der Kalenderwochen
const WEEK_W: f32 = 26.0;
const YEARS: std::ops::RangeInclusive<i32> = 1900..=2200;

/// Was im Kalender gewählt wurde.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Picked {
    /// JJJJ-MM-TT
    Day(String),
    Clear,
}

/// Knopf mit Kalender zu einem Datumsfeld.
#[derive(Default)]
pub(super) struct DatePicker<'a> {
    /// Datum im Feld (JJJJ-MM-TT)
    pub day: Option<&'a str>,
    /// leeres Feld: der Kalender beginnt in diesem Monat statt im heutigen
    pub near: Option<&'a str>,
    /// frühester und spätester wählbarer Tag
    pub min: Option<&'a str>,
    pub max: Option<&'a str>,
    /// „Leeren“ anbieten
    pub clear: bool,
}

impl DatePicker<'_> {
    pub fn show(self, ui: &mut Ui) -> Option<Picked> {
        let button = calendar_button(ui).tip_icon(tr("Datum im Kalender wählen"));
        let key = button.id.with("pj_month");
        let today = super::content_ui::local_now().get(..10).and_then(day_number).unwrap_or(0);
        if button.clicked() {
            // beim Öffnen immer den Monat des Datums zeigen
            let start = self.day.or(self.near).and_then(day_number).unwrap_or(today);
            ui.data_mut(|d| d.insert_temp(key, year_month(start)));
        }
        popup(&button)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| {
                let mut shown = ui.data(|d| d.get_temp(key)).unwrap_or_else(|| year_month(today));
                let picked = self.month(ui, &mut shown, today);
                ui.data_mut(|d| d.insert_temp(key, shown));
                if picked.is_some() {
                    ui.close();
                }
                picked
            })
            .and_then(|r| r.inner)
    }

    fn month(&self, ui: &mut Ui, shown: &mut (i32, u32), today: i64) -> Option<Picked> {
        let k = Tok::palette(ui.visuals().dark_mode);
        let width = WEEK_W + 7.0 * CELL.x;
        ui.set_width(width);
        ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
        let mut picked = None;

        // Kopf: Jahr und Monat zurück, Name, Monat und Jahr vor
        let (head, _) = ui.allocate_exact_size(vec2(width, 32.0), Sense::hover());
        let at = |x: f32| Rect::from_center_size(pos2(x, head.center().y), vec2(28.0, 26.0));
        for (x, months, arrows, tip) in [
            (head.left() + 16.0, -12, -2, "Voriges Jahr"),
            (head.left() + 44.0, -1, -1, "Voriger Monat"),
            (head.right() - 44.0, 1, 1, "Nächster Monat"),
            (head.right() - 16.0, 12, 2, "Nächstes Jahr"),
        ] {
            let r = ui.interact(at(x), ui.scope_id().with(("pj_nav", months)), Sense::CLICK).tip_icon(tr(tip));
            r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tr(tip)));
            ui.painter().rect_filled(r.rect, 4.0, button_fill(ui, &r, &k, false, true));
            arrow(ui.painter(), r.rect, arrows, k.text);
            if r.clicked() {
                *shown = turn(*shown, months);
            }
        }
        let title = format!("{} {}", month_name(shown.1), shown.0);
        ui.painter().text(head.center(), Align2::CENTER_CENTER, title, FontId::proportional(14.0), k.text);

        // Wochentage
        let small = FontId::proportional(11.5);
        let (days, _) = ui.allocate_exact_size(vec2(width, 22.0), Sense::hover());
        for (i, d) in ["Mo", "Di", "Mi", "Do", "Fr", "Sa", "So"].into_iter().enumerate() {
            let x = days.left() + WEEK_W + (i as f32 + 0.5) * CELL.x;
            ui.painter().text(pos2(x, days.center().y), Align2::CENTER_CENTER, tr(d), small.clone(), k.dim);
        }

        // immer sechs Wochen, damit das Fenster beim Blättern gleich groß bleibt
        let (grid, area) = ui.allocate_exact_size(vec2(width, 6.0 * CELL.y), Sense::hover());
        let (y, m) = *shown;
        let first = day_number(&format!("{y:04}-{m:02}-01")).unwrap_or(0);
        let start = first - (first + 3).rem_euclid(7);
        let last = first + i64::from(month_len(y, m)) - 1;
        let chosen = self.day.and_then(day_number);
        let (min, max) = (self.min.and_then(day_number), self.max.and_then(day_number));
        for row in 0..6 {
            let monday = start + 7 * row;
            let top = grid.top() + row as f32 * CELL.y;
            let week = pos2(grid.left() + WEEK_W / 2.0, top + CELL.y / 2.0);
            ui.painter().text(week, Align2::CENTER_CENTER, iso_week(monday).to_string(), small.clone(), k.dim);
            for col in 0..7 {
                let day = monday + col;
                let cell = Rect::from_min_size(pos2(grid.left() + WEEK_W + col as f32 * CELL.x, top), CELL).shrink(1.0);
                let iso = day_iso(day);
                let free = min.is_none_or(|a| day >= a) && max.is_none_or(|b| day <= b) && crate::model::normalize_date(&iso).is_some();
                let r = ui.interact(cell, ui.scope_id().with(("pj_day", row, col)), if free { Sense::CLICK } else { Sense::hover() });
                r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, free, chosen == Some(day), crate::i18n::date(&iso)));
                let p = ui.painter();
                let on = chosen == Some(day);
                p.rect_filled(cell, 4.0, if on { k.accent } else { button_fill(ui, &r, &k, false, free) });
                if day == today && !on {
                    p.rect_stroke(cell, 4.0, Stroke::new(1.0, k.accent), StrokeKind::Inside);
                }
                let color = if on {
                    k.on_accent
                } else if !free {
                    k.disabled
                } else if (first..=last).contains(&day) {
                    k.text
                } else {
                    k.dim
                };
                let number = iso.rsplit('-').next().unwrap_or("").trim_start_matches('0').to_string();
                p.text(cell.center(), Align2::CENTER_CENTER, number, FontId::proportional(13.0), color);
                if r.clicked() {
                    picked = Some(Picked::Day(iso));
                }
            }
        }
        if area.contains_pointer() {
            // eine Raste des Mausrads ist ein Monat
            let turns = ui.input_mut(|i| {
                let mut n = 0;
                i.events.retain(|e| match e {
                    egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Line, delta, .. } if delta.y != 0.0 => {
                        n -= delta.y.signum() as i32;
                        false
                    }
                    _ => true,
                });
                n
            });
            *shown = turn(*shown, turns);
        }

        // Fuß: heute wählen, Feld leeren
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let free = min.is_none_or(|a| today >= a) && max.is_none_or(|b| today <= b);
            if ui.button_if(gate(free, "Der heutige Tag passt nicht zum anderen Datum"), "Heute").tip(trf("Heute: {}", &[&crate::i18n::date(&day_iso(today))])).clicked() {
                picked = Some(Picked::Day(day_iso(today)));
            }
            if self.clear {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button_if(gate(self.day.is_some(), "Es ist noch kein Datum eingetragen"), "Leeren").tip(tr("Datum entfernen")).clicked() {
                        picked = Some(Picked::Clear);
                    }
                });
            }
        });
        picked
    }
}

fn year_month(day: i64) -> (i32, u32) {
    let iso = day_iso(day);
    let mut p = iso.split('-');
    let y = p.next().and_then(|t| t.parse().ok()).unwrap_or(2000);
    let m = p.next().and_then(|t| t.parse().ok()).unwrap_or(1);
    (y, m)
}

/// Um `n` Monate weiter, begrenzt auf die Jahre, die ein Datum haben darf.
fn turn((y, m): (i32, u32), n: i32) -> (i32, u32) {
    let all = y * 12 + m as i32 - 1 + n;
    let all = all.clamp(YEARS.start() * 12, YEARS.end() * 12 + 11);
    (all.div_euclid(12), all.rem_euclid(12) as u32 + 1)
}

/// Knopf wie in der Seitenleiste. Ohne Tastaturfokus: Tab springt vom Start direkt zum Ende.
fn calendar_button(ui: &mut Ui) -> Response {
    let k = Tok::palette(ui.visuals().dark_mode);
    let enabled = ui.is_enabled();
    let (rect, resp) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::CLICK);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, tr("Datum im Kalender wählen")));
    let p = ui.painter();
    p.rect_filled(rect, 4.0, k.card);
    p.rect_filled(rect, 4.0, button_fill(ui, &resp, &k, false, enabled));
    p.rect_stroke(rect, 4.0, Stroke::new(1.0, k.input_border), StrokeKind::Inside);
    // Kalenderblatt: Rahmen, Kopfzeile, zwei Ringe, Tage
    let line = Stroke::new(1.0, if enabled { k.text } else { k.disabled });
    let sheet = Rect::from_center_size(rect.center() + vec2(0.0, 1.0), vec2(14.0, 12.0));
    p.rect_stroke(sheet, 2.0, line, StrokeKind::Inside);
    p.hline(sheet.x_range(), sheet.top() + 3.5, line);
    for x in [-3.5, 3.5] {
        p.vline(sheet.center().x + x, sheet.top() - 2.0..=sheet.top() + 1.0, line);
    }
    for (x, y) in [(-3.5, 6.0), (0.0, 6.0), (3.5, 6.0), (-3.5, 9.0), (0.0, 9.0)] {
        p.rect_filled(Rect::from_center_size(pos2(sheet.center().x + x, sheet.top() + y), vec2(1.8, 1.8)), 0.0, k.accent);
    }
    resp
}

/// Ein oder zwei Winkel nach links (negativ) oder rechts.
fn arrow(p: &Painter, r: Rect, n: i32, color: Color32) {
    let dir = n.signum() as f32;
    for i in 0..n.abs() {
        let c = r.center() + vec2((i as f32 - (n.abs() - 1) as f32 / 2.0) * 5.0, 0.0);
        p.line(vec![c + vec2(-1.75 * dir, -3.5), c + vec2(1.75 * dir, 0.0), c + vec2(-1.75 * dir, 3.5)], Stroke::new(1.2, color));
    }
}
