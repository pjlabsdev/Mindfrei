//! Rechtsklick beim Schreiben in einem Punkt, wie in Word: Vorschläge für ein falsch geschriebenes
//! Wort, dann die Zwischenablage. Der Text bleibt dabei in Bearbeitung.

use super::syslook::icon_item;
use super::*;
use egui::text::{CCursor, CCursorRange};
use egui::text_edit::TextEditState;
use egui::{Response, Ui};
use std::ops::Range;

/// Zustand des Menüs im Textfeld eines Punkts.
#[derive(Default)]
pub struct EditMenu {
    /// Auswahl im Feld vor diesem Bild: Der Rechtsklick selbst würde sie aufheben.
    before: Option<CCursorRange>,
    /// Auswahl, für die das offene Menü gilt; das Feld selbst vergisst sie beim Klick ins Menü
    sel: Option<CCursorRange>,
    /// falsch geschriebenes Wort unter dem Zeiger (Byte-Lage) mit Vorschlägen
    word: Option<(Range<usize>, String, Vec<String>)>,
    open: bool,
    /// richtig geschriebenes Wort unter dem Zeiger mit Synonymen
    near: Option<synonyms_ui::Near>,
}

impl EditMenu {
    /// Solange das Menü offen ist, gehören ihm Eingabe, Tabulator und Esc.
    pub(super) fn is_open(&self) -> bool {
        self.open
    }
}

fn byte_at(text: &str, chars: usize) -> usize {
    text.char_indices().nth(chars).map_or(text.len(), |(i, _)| i)
}

fn select(ctx: &egui::Context, field: egui::Id, range: CCursorRange) {
    let mut state = TextEditState::load(ctx, field).unwrap_or_default();
    state.cursor.set_char_range(Some(range));
    state.store(ctx, field);
}

impl Mindfrei {
    /// Nach dem Zeichnen des Textfelds. Ergebnis: ob das Menü offen ist oder gerade gewirkt hat;
    /// dann beendet der verlorene Fokus das Schreiben nicht.
    pub(super) fn edit_menu(&mut self, field: &Response) -> bool {
        let ctx = field.ctx.clone();
        let now = TextEditState::load(&ctx, field.id).and_then(|s| s.cursor.char_range());
        let pressed = field.hovered() && ctx.input(|i| i.pointer.button_pressed(egui::PointerButton::Secondary));
        if pressed {
            self.aim(&ctx, field.id, now);
        }
        let was = self.edit_menu.open;
        if let Some(sel) = self.edit_menu.sel.filter(|_| was) {
            select(&ctx, field.id, sel);
        }
        let mut acted = false;
        field.context_menu(|ui| {
            syslook::menu_style(ui);
            acted = self.edit_entries(ui, field.id);
        });
        self.edit_menu.open = field.context_menu_opened();
        let busy = pressed || was || acted || self.edit_menu.open;
        if busy && self.edit.is_some() {
            field.request_focus();
        }
        self.edit_menu.before = TextEditState::load(&ctx, field.id).and_then(|s| s.cursor.char_range());
        busy
    }

    /// Rechte Taste gedrückt: Die Schreibmarke steht schon an der Stelle. Lag sie in der Auswahl,
    /// bleibt diese; sonst gilt das Wort dort.
    fn aim(&mut self, ctx: &egui::Context, field: egui::Id, now: Option<CCursorRange>) {
        (self.edit_menu.word, self.edit_menu.sel, self.edit_menu.near) = (None, now, None);
        let Some(at) = now.map(|r| r.primary.index) else { return };
        if let Some(old) = self.edit_menu.before.filter(|r| !r.is_empty()) {
            let r = old.as_sorted_char_range();
            if (usize::from(r.start)..=usize::from(r.end)).contains(&at.into()) {
                select(ctx, field, old);
                self.edit_menu.sel = Some(old);
            }
        }
        let Some(text) = self.edit.as_ref().map(|e| e.text.as_str()) else { return };
        let byte = byte_at(text, at.into());
        if let Some((lang, ignore)) = self.spell_live() {
            self.edit_menu.word = spell_ui::wrong_word(text, byte, &lang, &ignore);
        }
        if self.edit_menu.word.is_none() {
            self.edit_menu.near = self.near_word(text, byte);
        }
    }

    fn edit_entries(&mut self, ui: &mut Ui, field: egui::Id) -> bool {
        let ctx = ui.ctx().clone();
        let Some(text) = self.edit.as_ref().map(|e| e.text.clone()) else { return false };
        let mut acted = false;
        if let Some((range, word, found)) = self.edit_menu.word.clone().filter(|w| text.get(w.0.clone()) == Some(w.1.as_str())) {
            if found.is_empty() {
                ui.weak(crate::i18n::tr("keine Vorschläge"));
            }
            for s in &found {
                if ui.button(egui::RichText::new(s).strong()).clicked() {
                    self.put_text(&ctx, field, range.clone(), s);
                    acted = true;
                }
            }
            ui.separator();
            if icon_item(ui, icons::Icon::Spelling, "Ignorieren", true).clicked() {
                self.exec("spell.ignore", json!({"word": word}));
                acted = true;
            }
            if icon_item(ui, icons::Icon::Plus, "Zum Wörterbuch hinzufügen", true).clicked() {
                self.exec("spell.learn", json!({"word": word}));
                spell_ui::forget();
                acted = true;
            }
            ui.separator();
        }
        if let Some(near) = self.edit_menu.near.clone() {
            if let Some((range, with)) = self.synonym_menu(ui, &near) {
                self.put_text(&ctx, field, range, &with);
                acted = true;
            }
            ui.separator();
        }
        let sel = self.edit_menu.sel.map(|r| r.as_sorted_char_range()).unwrap_or_default();
        let sel = byte_at(&text, sel.start.into())..byte_at(&text, sel.end.into());
        let marked = || gate(!sel.is_empty(), "Kein Text markiert");
        let cut = icon_item(ui, icons::Icon::Cut, "Ausschneiden", marked()).clicked();
        if cut || icon_item(ui, icons::Icon::Copy, "Kopieren", marked()).clicked() {
            ctx.copy_text(text[sel.clone()].to_string());
            if cut {
                self.put_text(&ctx, field, sel.clone(), "");
            }
            acted = true;
        }
        if icon_item(ui, icons::Icon::Paste, "Einfügen", true).clicked() {
            // die Antwort nimmt das Textfeld selbst an, es behält den Fokus
            ctx.send_viewport_cmd(egui::ViewportCommand::RequestPaste);
            acted = true;
        }
        if acted {
            ui.close();
        }
        acted
    }

    /// Ersetzt einen Teil des Textes in Bearbeitung und stellt die Schreibmarke dahinter.
    fn put_text(&mut self, ctx: &egui::Context, field: egui::Id, range: Range<usize>, with: &str) {
        let Some(e) = &mut self.edit else { return };
        let start = e.text[..range.start].chars().count();
        e.text.replace_range(range, with);
        select(ctx, field, CCursorRange::one(CCursor::new(start + with.chars().count())));
    }
}

#[cfg(test)]
mod tests;
