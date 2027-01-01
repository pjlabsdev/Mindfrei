//! Einstellungen der Gantt-Ansicht: Zeitachse, Balken der Aufgaben und Sammelbalken. Dieselben Felder stehen auf der Seite
//! „Gantt“ und im Fenster, das die kleinen Pfeile im Register Gantt öffnen.

use super::options::{find, rows::{band, hint}};
use super::*;
use crate::app::syslook::{field_label, field_row, SysUi as _};
use crate::app::views::SummaryShape;
use crate::i18n::{tr, trf};

/// Breite der Beschriftungen im Fenster samt Einzug; auf der Seite stehen die Felder in der Spalte
/// aller Einstellungen.
pub(in crate::app) const DIALOG_LABEL_W: f32 = 110.0;
/// Einzug unter einem Kästchen
const INDENT: f32 = 24.0;

/// Seite „Gantt“ der Einstellungen.
pub(super) fn opt_gantt(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    band(ui, k, "Zeitachse");
    let label_w = super::options::rows::label_width(ui) + 8.0;
    axis_fields(app, ui, label_w);
    band(ui, k, "Aufgaben");
    plan_fields(app, ui);
    band(ui, k, "Sammelbalken");
    summary_fields(app, ui, label_w);
    hint(ui, k, "Ein Sammelbalken reicht vom ersten Start bis zum letzten Ende aller Aufgaben unter einem Thema.");
    ui.add_space(8.0);
    hint(ui, k, "Gilt auch für Druck und Export. Ein Doppelklick auf die Zeitachse der Gantt-Ansicht öffnet dieselben Einstellungen.");
}

/// Kästchen, das auch die Suche der Einstellungen kennt.
fn tick(ui: &mut Ui, on: &mut bool, text: &str) {
    let r = ui.sys_checkbox(on, tr(text));
    find::at_row(ui, text, None, r.rect);
}

/// Zeile unter einem Kästchen: eingerückte Beschriftung, das Feld beginnt nach `label_w`.
fn indented(ui: &mut Ui, label_w: f32, label: &str, add: impl FnOnce(&mut Ui)) {
    let top = ui.cursor().top();
    field_row(ui, |ui| {
        let gap = std::mem::take(&mut ui.spacing_mut().item_spacing.x);
        ui.add_space(INDENT);
        // rechtsbündig braucht die Beschriftung Abstand zum Feld
        let air = if crate::app::dialog::mac_style(ui) { 8.0 } else { 0.0 };
        field_label(ui, label_w - INDENT - air, tr(label));
        ui.add_space(air);
        ui.spacing_mut().item_spacing.x = gap;
        add(ui);
    });
    let all = ui.min_rect();
    find::at_row(ui, label, None, Rect::from_min_max(pos2(all.left(), top), all.max));
}

/// Welche Zeilen und Linien die Zeitachse zeigt.
pub(in crate::app) fn axis_fields(app: &mut Mindfrei, ui: &mut Ui, label_w: f32) {
    let g = &mut app.gantt;
    tick(ui, &mut g.year, "Jahr über den Monaten zeigen");
    tick(ui, &mut g.weeks, "Kalenderwochen zeigen");
    ui.gated(gate(g.weeks, gates::UNDER), "Beschriftung", |ui| {
        indented(ui, label_w, "Beschriftung:", |ui| {
            ui.sys_radio_value(&mut g.week_label, true, trf("KW {}", &[&52]));
            ui.sys_radio_value(&mut g.week_label, false, "52");
        });
    });
    tick(ui, &mut g.today, "Linie beim heutigen Tag zeigen");
}

/// Was die Balken der Aufgaben zeigen.
pub(in crate::app) fn plan_fields(app: &mut Mindfrei, ui: &mut Ui) {
    tick(ui, &mut app.gantt.critical, "Kritischen Pfad hervorheben");
    tick(ui, &mut app.gantt.baseline, "Basisplan zeigen");
    tick(ui, &mut app.gantt.overdue, "Überfälliges rot zeigen");
}

/// Ob und wie Sammelbalken erscheinen.
pub(in crate::app) fn summary_fields(app: &mut Mindfrei, ui: &mut Ui, label_w: f32) {
    let s = &mut app.gantt.summary;
    tick(ui, &mut s.show, "Sammelbalken über zusammengehörigen Aufgaben zeigen");
    ui.gated(gate(s.show, gates::UNDER), "Sammelbalken", |ui| {
        let shapes = [(SummaryShape::Line, "Feine Linie"), (SummaryShape::Slim, "Schmaler Balken"), (SummaryShape::Bold, "Kräftig mit Spitzen")];
        indented(ui, label_w, "Form:", |ui| {
            let shown = shapes.iter().find(|f| f.0 == s.shape).map_or("", |f| f.1);
            crate::app::syslook::combo("gantt_summary_shape").width(190.0).selected_text(tr(shown)).show_ui(ui, |ui| {
                for (v, l) in shapes {
                    ui.selectable_value(&mut s.shape, v, tr(l));
                }
            });
        });
        indented(ui, label_w, "Farbe:", |ui| {
            ui.sys_radio_value(&mut s.grey, false, tr("Wie der Ast"));
            ui.sys_radio_value(&mut s.grey, true, tr("Grau"));
        });
        ui.horizontal(|ui| {
            ui.add_space(INDENT);
            tick(ui, &mut s.progress, "Fortschritt im Sammelbalken zeigen");
        });
    });
}
