//! Einstellungen der Gantt-Ansicht: Zeitachse und Sammelbalken. Dieselben Felder stehen auf der Seite
//! „Gantt“ und im Fenster, das ein Doppelklick auf die Zeitachse öffnet.

use super::*;
use crate::app::syslook::{field_label, field_row, SysUi as _};
use crate::app::views::SummaryShape;
use crate::i18n::{tr, trf};

/// Breite der Beschriftungen vor den Auswahlfeldern
const LABEL_W: f32 = 70.0;

/// Seite „Gantt“ der Einstellungen.
pub(super) fn opt_gantt(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    section(ui, k, "Zeitachse");
    axis_fields(app, ui);
    ui.add_space(14.0);
    section(ui, k, "Sammelbalken");
    summary_fields(app, ui);
    hint(ui, k, "Ein Sammelbalken reicht vom ersten Start bis zum letzten Ende aller Aufgaben unter einem Thema.");
    ui.add_space(14.0);
    hint(ui, k, "Gilt auch für Druck und Export. Ein Doppelklick auf die Zeitachse der Gantt-Ansicht öffnet dieselben Einstellungen.");
}

/// Welche Zeilen und Linien die Zeitachse zeigt.
pub(in crate::app) fn axis_fields(app: &mut Mindfrei, ui: &mut Ui) {
    let g = &mut app.gantt;
    ui.sys_checkbox(&mut g.year, tr("Jahr über den Monaten zeigen"));
    ui.sys_checkbox(&mut g.weeks, tr("Kalenderwochen zeigen"));
    ui.add_enabled_ui(g.weeks, |ui| {
        ui.horizontal(|ui| {
            ui.add_space(24.0);
            ui.label(tr("Beschriftung:"));
            ui.sys_radio_value(&mut g.week_label, true, trf("KW {}", &[&52]));
            ui.sys_radio_value(&mut g.week_label, false, "52");
        });
    });
    ui.sys_checkbox(&mut g.today, tr("Linie beim heutigen Tag zeigen"));
}

/// Ob und wie Sammelbalken erscheinen.
pub(in crate::app) fn summary_fields(app: &mut Mindfrei, ui: &mut Ui) {
    let s = &mut app.gantt.summary;
    ui.sys_checkbox(&mut s.show, tr("Sammelbalken über zusammengehörigen Aufgaben zeigen"));
    ui.add_enabled_ui(s.show, |ui| {
        let shapes = [(SummaryShape::Line, "Feine Linie"), (SummaryShape::Slim, "Schmaler Balken"), (SummaryShape::Bold, "Kräftig mit Spitzen")];
        field_row(ui, |ui| {
            field_label(ui, LABEL_W, tr("Form:"));
            let shown = shapes.iter().find(|f| f.0 == s.shape).map_or("", |f| f.1);
            crate::app::syslook::combo("gantt_summary_shape").width(190.0).selected_text(tr(shown)).show_ui(ui, |ui| {
                for (v, l) in shapes {
                    ui.selectable_value(&mut s.shape, v, tr(l));
                }
            });
        });
        field_row(ui, |ui| {
            field_label(ui, LABEL_W, tr("Farbe:"));
            ui.sys_radio_value(&mut s.grey, false, tr("Wie der Ast"));
            ui.sys_radio_value(&mut s.grey, true, tr("Grau"));
        });
        ui.sys_checkbox(&mut s.progress, tr("Fortschritt im Sammelbalken zeigen"));
    });
}
