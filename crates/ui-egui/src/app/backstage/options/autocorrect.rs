//! Eigene Einträge und Ausnahmen der AutoKorrektur auf der Seite „Rechtschreibung“.

use super::rows::{hint, Row, FIELD_W};
use super::*;
use crate::app::syslook::Gated as _;
use crate::i18n::tr;
use mindfrei_core::autocorrect::own::{self, Own};

/// Was der Klick tut.
enum Act {
    Add,
    Except,
    Remove(String),
    Allow(String),
}

pub(super) fn entries(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let own = own::load();
    let mut act = None;
    ui.add_space(6.0);
    let [from, to, except] = &mut app.auto_new;
    Row::new("Eigenes Kürzel ersetzen:").info("Beim Schreiben wird das Kürzel durch den Text ersetzt, sobald danach ein Leerzeichen oder Satzzeichen kommt. „Mfg“ am Satzanfang wird auch groß ersetzt. Die Einträge gelten für alle Mindmaps.").show(ui, k, |ui| {
        ui.add(egui::TextEdit::singleline(from).hint_text(tr("mfg")).desired_width(70.0));
        ui.label("→");
        ui.add(egui::TextEdit::singleline(to).hint_text(tr("Mit freundlichen Grüßen")).desired_width(FIELD_W - 100.0));
        let ready = gate(!from.trim().is_empty() && !to.trim().is_empty(), "Zuerst Kürzel und Text eingeben");
        if ui.button_if(ready, tr("Hinzufügen")).clicked() {
            act = Some(Act::Add);
        }
    });
    list(ui, k, "auto_entries", own.entries.iter().map(|e| (e.from.as_str(), e.to.as_str())), &mut |from| act = Some(Act::Remove(from)));
    Row::new("Nie korrigieren:").info("Diese Schreibweise bleibt beim Schreiben stehen, zum Beispiel „ZWei“ oder „(c)“.").show(ui, k, |ui| {
        ui.add(egui::TextEdit::singleline(except).desired_width(FIELD_W - 10.0));
        if ui.button_if(gate(!except.trim().is_empty(), "Zuerst die Schreibweise eingeben"), tr("Hinzufügen")).clicked() {
            act = Some(Act::Except);
        }
    });
    list(ui, k, "auto_exceptions", own.exceptions.iter().map(|e| (e.as_str(), "")), &mut |word| act = Some(Act::Allow(word)));
    if own.entries.is_empty() && own.exceptions.is_empty() {
        hint(ui, k, "Noch keine eigenen Einträge.");
    }
    if let Some(act) = act {
        app.change_autocorrect(act);
    }
}

fn list<'a>(ui: &mut Ui, k: &Tok, id: &str, rows: impl ExactSizeIterator<Item = (&'a str, &'a str)>, remove: &mut dyn FnMut(String)) {
    if rows.len() == 0 {
        return;
    }
    let width = ui.available_width().min(560.0);
    egui::Frame::new().fill(k.input_bg).stroke(Stroke::new(1.0, k.input_border)).inner_margin(8.0).show(ui, |ui| {
        ui.set_width(width - 18.0);
        egui::ScrollArea::vertical().id_salt(id).max_height(170.0).auto_shrink([false, true]).follow(ui, |ui| {
            for (from, to) in rows {
                ui.horizontal(|ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button(tr("Entfernen")).clicked() {
                            remove(from.to_string());
                        }
                        let text = if to.is_empty() { from.to_string() } else { format!("{from}  →  {}", to.replace('\n', " ")) };
                        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| ui.add(egui::Label::new(text).truncate()));
                    });
                });
            }
        });
    });
    ui.add_space(4.0);
}

impl Mindfrei {
    fn change_autocorrect(&mut self, act: Act) {
        let new = self.auto_new.clone();
        let done = own::change(|o: &mut Own| {
            match &act {
                Act::Add => o.add(&new[0], &new[1])?,
                Act::Except => o.except(&new[2])?,
                Act::Remove(from) => drop(o.remove(from)),
                Act::Allow(word) => o.exceptions.retain(|e| e != word),
            }
            Ok(())
        });
        match (done, act) {
            (Err(why), _) => self.failed(&why),
            (Ok(()), Act::Add) => (self.auto_new[0], self.auto_new[1]) = Default::default(),
            (Ok(()), Act::Except) => self.auto_new[2].clear(),
            (Ok(()), _) => {}
        }
    }
}
