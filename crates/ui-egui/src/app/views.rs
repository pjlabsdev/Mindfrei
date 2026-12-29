//! Weitere Ansichten: Gliederung, Gantt, Präsentation – und das Fenster „Suchen und Ersetzen“.

use crate::app::syslook::SysUi as _;
use super::draw::{self, Scene};
use super::ribbon::Tok;
use super::*;
use egui::{RichText, Ui};

mod outline;
pub(super) mod outline_drag;
mod gantt;
pub(super) mod presentation;
pub use presentation::*;
pub use gantt::{GanttShow, SummaryBars, SummaryShape};
pub(super) use gantt::{current_day, iso_week, month_len, month_name};
pub(super) use gantt::{GanttDrag, GanttLinks, GanttView, RowMemo, DAY_W, SCALES as GANTT_SCALES};

const NO_FIND: &str = "Zuerst eingeben, wonach gesucht werden soll";

impl Mindfrei {

    // ---------- Suchen und Ersetzen ----------

    pub(super) fn replace_window(&mut self, ctx: &egui::Context) {
        let Some((mut find, mut rep)) = self.replace.take() else { return };
        use super::dialog::{Dialog, Role};
        let wrong = mindfrei_core::matching::check(&find, self.matching()).err();
        let ready = if find.is_empty() { gate(false, NO_FIND) } else { gate(wrong.is_none(), "Das Suchmuster ist nicht vollständig") };
        // wie in Word nicht modal: die Map bleibt sichtbar und anklickbar
        let tr = crate::i18n::tr;
        let mut only = self.replace_find_only;
        // wie in Word sucht die Eingabetaste nur weiter, sie ändert nichts
        let mut d = Dialog::new(tr("Suchen und Ersetzen")).modeless().width(440.0).button_if("Weitersuchen", Role::Default, ready.clone());
        if !only {
            d = d.button_if("Ersetzen", Role::Plain, ready.clone()).button_if("Alle ersetzen", Role::Plain, ready.clone());
        }
        let r = d.button("Schließen", Role::Cancel).show(ctx, |ui| {
            super::dialog::tabs(ui, &mut only, &[(true, tr("Suchen")), (false, tr("Ersetzen"))], |ui, only| {
                let w = super::dialog::label_width(ui, &["Suchen nach:", "Ersetzen durch:"]);
                syslook::field_row(ui, |ui| {
                    syslook::field_label(ui, w, tr("Suchen nach:"));
                    let field = ui.add(egui::TextEdit::singleline(&mut find).desired_width(260.0));
                    super::dialog::first_field(ui, &field);
                });
                if !only {
                    syslook::field_row(ui, |ui| {
                        syslook::field_label(ui, w, tr("Ersetzen durch:"));
                        ui.add(egui::TextEdit::singleline(&mut rep).desired_width(260.0));
                    });
                }
                ui.add_space(4.0);
                ui.sys_checkbox(&mut self.replace_case, tr("Groß-/Kleinschreibung beachten"));
                ui.sys_checkbox(&mut self.replace_word, tr("Nur ganzes Wort suchen"));
                ui.sys_checkbox(&mut self.replace_notes, tr("Auch in Notizen"));
                ui.sys_checkbox(&mut self.replace_pattern, tr("Suchmuster verwenden (reguläre Ausdrücke)"));
                if let Some(why) = &wrong {
                    super::dialog::hint(ui, &crate::i18n::tr_dyn(why));
                } else if self.replace_pattern {
                    super::dialog::hint(ui, tr("\\d+ findet Zahlen, \\w+ Wörter, .* beliebigen Text, ^ und $ Anfang und Ende einer Zeile. $1 setzt ein, was die erste Klammer gefunden hat."));
                }
                if !only {
                    super::dialog::hint(ui, tr("„Ersetzen“ ändert den ausgewählten Punkt und geht zum nächsten Treffer."));
                }
            });
        });
        self.replace_find_only = only;
        let open = !r.cancel;
        if !find.is_empty() {
            self.last_find.clone_from(&find);
        }
        if r.is("Ersetzen") {
            self.replace_here(&find, &rep);
        } else if r.is("Weitersuchen") {
            self.go_to_text(&find);
        } else if r.is("Alle ersetzen") {
            self.replace_text(&find, &rep, true);
        }
        if open {
            self.replace = Some((find, rep));
        }
    }

    fn matching(&self) -> mindfrei_core::matching::Matching {
        mindfrei_core::matching::Matching { case: self.replace_case, word: self.replace_word, pattern: self.replace_pattern }
    }

    /// Umschalt+F4 wie in Word: die letzte Suche ohne Fenster wiederholen.
    pub(super) fn find_again(&mut self) {
        if !self.hits.is_empty() {
            self.next_hit();
        } else if self.last_find.is_empty() {
            self.refuse(Some("Weitersuchen"), NO_FIND);
        } else {
            self.go_to_text(&self.last_find.clone());
        }
    }

    /// Kommt `find` in diesem Punkt vor, so wie das Fenster „Suchen und Ersetzen“ sucht?
    fn holds_text(&self, id: NodeId, find: &str) -> bool {
        let n = &self.s.map.nodes[id];
        let has = |t: &str| !mindfrei_core::matching::ranges(t, find, self.matching()).is_empty();
        has(&n.text) || (self.replace_notes && has(&n.note))
    }

    /// Nächsten Punkt mit `find` auswählen und zeigen, nach dem letzten wieder von vorn.
    fn go_to_text(&mut self, find: &str) {
        self.commit_edit();
        let all = self.s.map.preorder();
        // ohne ausgewählten Punkt beginnt die Suche beim ersten
        let from = if self.no_topic() { 0 } else { all.iter().position(|&i| i == self.s.sel).map_or(0, |i| i + 1) };
        let next = all.iter().cycle().skip(from).take(all.len()).copied().find(|&i| self.holds_text(i, find));
        match next {
            Some(id) => {
                self.reveal(id);
                self.multi.clear();
                self.pick_topic(id);
                self.center_on = Some(id);
            }
            None => self.refuse(Some("Weitersuchen"), "Der gesuchte Text kommt in der Map nicht vor"),
        }
    }

    /// Wie in Word: die Fundstelle im ausgewählten Punkt ersetzen und zur nächsten gehen. Steht dort
    /// keine, geht der erste Klick nur zur nächsten.
    fn replace_here(&mut self, find: &str, rep: &str) {
        self.commit_edit();
        let here = !self.no_topic() && self.holds_text(self.s.sel, find);
        if here && !self.replace_text(find, rep, false) {
            return;
        }
        let again = !self.replace_pattern && !mindfrei_core::matching::ranges(rep, find, self.matching()).is_empty();
        // im selben Punkt weitere Fundstellen: dort bleiben
        if here && !again && self.holds_text(self.s.sel, find) {
            return;
        }
        if !here || self.s.map.preorder().into_iter().any(|i| i != self.s.sel && self.holds_text(i, find)) {
            self.go_to_text(find);
        }
    }

    /// Ersetzen über den Befehl; `true`, wenn er ging.
    fn replace_text(&mut self, find: &str, rep: &str, all: bool) -> bool {
        let Some(v) = self.exec("edit.replace", json!({"find": find, "replace": rep, "all": all, "matchCase": self.replace_case, "wholeWord": self.replace_word, "regex": self.replace_pattern, "notes": self.replace_notes})) else { return false };
        match v["locked"].as_array().map_or(0, Vec::len) {
            0 => self.status = format!("{} ersetzt", v["replaced"]),
            n => self.tell(notice::Kind::Partly, Some("Alle ersetzen"), &crate::i18n::trf("{} ersetzt, {} gesperrte Themen ausgelassen", &[&v["replaced"], &n])),
        }
        true
    }
}

#[cfg(test)]
mod tests;
