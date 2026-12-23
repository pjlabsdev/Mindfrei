//! Weitere Ansichten: Gliederung, Gantt, Präsentation – und das Fenster „Suchen und Ersetzen“.

use crate::app::syslook::SysUi as _;
use super::draw::{self, Scene};
use super::ribbon::Tok;
use super::*;
use egui::{RichText, Ui};

mod outline;
mod gantt;
mod presentation;
pub use presentation::*;
pub use gantt::{GanttShow, SummaryBars, SummaryShape};
pub(super) use gantt::{current_day, iso_week, month_len, month_name};
pub(super) use gantt::{GanttDrag, GanttLinks, GanttView, DAY_W, SCALES as GANTT_SCALES};

impl Mindfrei {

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
                ui.sys_checkbox(&mut self.replace_case, crate::i18n::tr("Groß-/Kleinschreibung beachten"));
                ui.sys_checkbox(&mut self.replace_notes, crate::i18n::tr("Auch in Notizen"));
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
                let locked = v["locked"].as_array().map_or(0, Vec::len);
                self.status = if locked > 0 {
                    crate::i18n::trf("{} ersetzt, {} gesperrte Themen ausgelassen", &[&v["replaced"].to_string(), &locked.to_string()])
                } else {
                    format!("{} ersetzt", v["replaced"])
                };
            }
        }
        if open {
            self.replace = Some((find, rep));
        }
    }
}

#[cfg(test)]
mod tests;
