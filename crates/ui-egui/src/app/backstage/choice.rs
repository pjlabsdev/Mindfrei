//! „Was exportieren“ bzw. „Was drucken“: Ansicht, Umfang, Seiten, Ebenen und Bestandteile.

use super::*;
use crate::app::output::{PagePick, IN_EXCEL};
use crate::app::syslook::{Check, SysUi as _};
use crate::export::{Part, Timeline, View as Shown};

/// Gemeinsamer Block der Seiten Exportieren und Drucken. `drawn`: Das Ziel wird gezeichnet (PDF, Bild,
/// Druck); bei Textformaten beschränkt „Gantt-Diagramm“ den Inhalt auf Aufgaben mit Datum.
pub(super) fn content_choice(app: &mut Mindfrei, ui: &mut Ui, k: &Tok, title: &str, drawn: bool) {
    use crate::i18n::{tr, tr_dyn, trf};
    // Excel hat eigene Blätter für Gantt-Diagramm und Tafeln
    let excel = !drawn && app.export_doc == "xlsx";
    let offered = |v: Shown| drawn || if excel { IN_EXCEL.contains(&v) } else { matches!(v, Shown::All | Shown::Map | Shown::Gantt) };
    let mut c = app.export_choice.clone();
    let view = c.view.unwrap_or_else(|| app.shown_view());
    let branches = app.chosen_branches();
    // die Auswahl kann inzwischen weg sein
    c.only_selected &= !branches.is_empty();
    section(ui, k, title);
    egui::Grid::new("pj_export_what").num_columns(2).spacing(vec2(12.0, 9.0)).show(ui, |ui| {
        ui.label(tr("Inhalt"));
        let name = |v: Shown| match v {
            Shown::Map if !drawn => tr("Alle Punkte"),
            Shown::Gantt if !drawn && !excel => tr("Nur Aufgaben mit Datum"),
            Shown::All if !drawn && !excel => tr("Alles (alle Seiten)"),
            v => tr(v.name()),
        };
        crate::app::syslook::combo("pj_export_view").width(230.0).selected_text(name(if offered(view) { view } else { Shown::Map })).show_ui(ui, |ui| {
            for (v, ..) in Shown::ALL.into_iter().filter(|v| offered(v.0)) {
                if ui.selectable_label(view == v, name(v)).clicked() {
                    c.pick(v);
                }
            }
        });
        ui.end_row();

        if drawn && view == Shown::All {
            ui.label(tr("Ansichten"));
            egui::Grid::new("pj_export_views").num_columns(2).spacing(vec2(14.0, 5.0)).show(ui, |ui| {
                for (i, v) in Shown::SINGLE.into_iter().enumerate() {
                    let mut on = !c.skip.contains(&v);
                    if ui.sys_checkbox(&mut on, tr(v.name())).changed() {
                        c.skip.retain(|x| *x != v);
                        if !on {
                            c.skip.push(v);
                        }
                    }
                    if i % 2 == 1 {
                        ui.end_row();
                    }
                }
            });
            ui.end_row();
            ui.label("");
            ui.label(RichText::new(tr("Ansichten ohne Inhalt fallen weg.")).size(12.0).color(k.dim));
            ui.end_row();
        }

        ui.label(tr("Umfang"));
        crate::app::syslook::field_row(ui, |ui| {
            ui.sys_radio_value(&mut c.only_selected, false, tr("Alles"));
            let label = if branches.len() > 1 { trf("Ausgewählte Äste ({})", &[&branches.len()]) } else { tr("Ausgewählter Ast").to_string() };
            ui.gated(gate(!branches.is_empty(), "Dafür zuerst auf der Arbeitsfläche einen Punkt auswählen"), "Ausgewählter Ast", |ui| {
                ui.sys_radio_value(&mut c.only_selected, true, label).on_hover_text(tr("Nur die auf der Arbeitsfläche ausgewählten Punkte mit ihren Unterpunkten"));
            });
        });
        ui.end_row();

        if app.s.map.page_count() > 1 {
            ui.label(tr("Seiten"));
            ui.gated(gate(!c.only_selected, "Die ausgewählten Äste stehen alle auf der gezeigten Seite. Für andere Seiten „Alles“ wählen."), "Seiten", |ui| pages(app, ui, &mut c.pages));
            ui.end_row();
        }

        ui.label(tr("Ebenen"));
        crate::app::syslook::field_row(ui, |ui| {
            let text = |n: Option<usize>| n.map_or(tr("Alle Ebenen").to_string(), |n| trf("Bis Ebene {}", &[&n]));
            crate::app::syslook::combo("pj_export_levels").width(120.0).selected_text(text(c.levels)).show_ui(ui, |ui| {
                ui.selectable_value(&mut c.levels, None, text(None));
                for n in 1..=app.s.map.max_depth().clamp(1, 9) {
                    ui.selectable_value(&mut c.levels, Some(n), text(Some(n)));
                }
            });
            // Textformate und das Gantt-Diagramm zeigen eingeklappte Punkte immer
            if drawn && matches!(view, Shown::All | Shown::Map | Shown::Outline | Shown::Details) {
                ui.sys_checkbox(&mut c.unfold, tr("Eingeklappte Äste aufklappen"));
            }
        });
        ui.end_row();

        if view == Shown::Gantt || ((drawn || excel) && view == Shown::All && !c.skip.contains(&Shown::Gantt)) {
            ui.label(tr("Zeitraum"));
            crate::app::syslook::field_row(ui, |ui| {
                let start = c.from.clone();
                let from = crate::model::complete_range(&start, "", crate::model::today_day()).ok().and_then(|r| r.0);
                for (t, hint) in [(&mut c.from, "Beginn"), (&mut c.to, "Ende")] {
                    // ohne Jahr: der Beginn um heute herum, das Ende ab dem Beginn
                    let full = |t: &str| {
                        let (a, b) = if hint == "Beginn" { (t, "") } else { (start.as_str(), t) };
                        let today = crate::model::today_day();
                        let (from, to) = crate::model::complete_range(a, b, today).or_else(|_| crate::model::complete_range("", b, today)).ok()?;
                        if hint == "Beginn" { from } else { to }
                    };
                    let bad = !t.trim().is_empty() && full(t).is_none();
                    let mut e = egui::TextEdit::singleline(t).hint_text(tr(hint)).desired_width(96.0);
                    if bad {
                        e = e.text_color(ui.visuals().error_fg_color);
                    }
                    crate::app::date_field::date_edit(ui, e, full).on_hover_text(tr("Datum wie 30.12.2026 oder nur 30.12; leer = alles"));
                    let day = full(t);
                    let first = if hint == "Ende" { from.as_deref() } else { None };
                    use crate::app::date_picker::{DatePicker, Picked};
                    match (DatePicker { day: day.as_deref(), near: first, min: first, clear: true, ..Default::default() }).show(ui) {
                        Some(Picked::Day(d)) => *t = crate::i18n::date(&d),
                        Some(Picked::Clear) => t.clear(),
                        None => {}
                    }
                    if hint == "Beginn" {
                        ui.label(tr("bis"));
                    }
                }
            });
            ui.end_row();
            if drawn || excel {
                ui.label(tr("Zeitachse"));
                let mut t = c.timeline.unwrap_or(Timeline { today: app.gantt.today, year: app.gantt.year, weeks: app.gantt.weeks });
                let before = t;
                crate::app::syslook::field_row(ui, |ui| {
                    ui.sys_checkbox(&mut t.today, tr("Heute-Linie"));
                    ui.sys_checkbox(&mut t.year, tr("Jahr"));
                    ui.sys_checkbox(&mut t.weeks, tr("Kalenderwochen"));
                });
                if t != before {
                    c.timeline = Some(t);
                }
                ui.end_row();
            }
        }
    });
    // Bestandteile; das Gantt-Diagramm zeigt nur Name, Balken und Verantwortliche
    if !(drawn && view == Shown::Gantt) {
        ui.add_space(8.0);
        ui.label(RichText::new(tr("Mit ausgeben")).color(k.text));
        ui.add_space(2.0);
        egui::Grid::new("pj_export_parts").num_columns(3).spacing(vec2(14.0, 5.0)).show(ui, |ui| {
            let used = Part::ALL.into_iter().filter(|(p, ..)| !(*p == Part::Tasks && view == Shown::Gantt));
            for (i, (p, _, label)) in used.enumerate() {
                let mut on = !c.omit.contains(&p);
                // „Links“ sind hier Verweise, nicht die Richtung
                if ui.add(Check::new(&mut on, crate::i18n::trc("Info", label))).changed() {
                    c.omit.retain(|x| *x != p);
                    if !on {
                        c.omit.push(p);
                    }
                }
                if i % 3 == 2 {
                    ui.end_row();
                }
            }
        });
        // nur die gezeichnete Mindmap kennt Markierungen
        if drawn && matches!(view, Shown::Map | Shown::All) && app.s.map.any_changes() {
            ui.add_space(5.0);
            let mut on = !c.no_markup;
            ui.add(Check::new(&mut on, tr("Markup der Änderungen"))).on_hover_text(tr("Nachverfolgte Änderungen so drucken und exportieren, wie die Mindmap sie gerade zeigt"));
            c.no_markup = !on;
        }
    }
    if let Err(e) = app.export_selection() {
        ui.add_space(4.0);
        ui.colored_label(ui.visuals().error_fg_color, tr_dyn(&e));
    }
    app.export_choice = c;
}

/// Seiten einer Datei: aktuelle, alle oder einzeln angekreuzt.
fn pages(app: &Mindfrei, ui: &mut Ui, pick: &mut PagePick) {
    use crate::i18n::{tr, tr_dyn};
    ui.vertical(|ui| {
        ui.horizontal(|ui| {
            ui.sys_radio_value(pick, PagePick::Current, tr("Aktuelle"));
            ui.sys_radio_value(pick, PagePick::All, tr("Alle"));
            let listed = matches!(pick, PagePick::Some(_));
            if ui.sys_radio(listed, tr("Auswahl")).clicked() && !listed {
                *pick = PagePick::Some(vec![app.s.map.page_index.min(app.s.map.pages.len())]);
            }
        });
        if let PagePick::Some(v) = pick {
            for (i, title) in app.s.map.page_titles().iter().enumerate() {
                let mut on = v.contains(&i);
                if ui.sys_checkbox(&mut on, tr_dyn(title)).changed() {
                    v.retain(|&x| x != i);
                    if on {
                        v.push(i);
                        v.sort_unstable();
                    }
                }
            }
        }
    });
}
