//! „Wasserzeichen“: Text, Größe, Farbe und Lage mit Vorschau auf einem Blatt.

use super::*;
use crate::app::chrome::WATERMARKS;
use crate::app::ribbon::{watermark_thumb, Tok};
use crate::model::MapStyle;
use mindfrei_core::watermark::{Lie, WatermarkLook, SIZE_MAX, SIZE_MIN};

#[derive(Clone, PartialEq, Debug)]
pub(in crate::app) struct WatermarkDraft {
    pub on: bool,
    pub text: String,
    pub look: WatermarkLook,
}

const LABEL_W: f32 = 74.0;
const FIELD_W: f32 = 190.0;

impl WatermarkDraft {
    pub fn of(st: &MapStyle) -> Self {
        WatermarkDraft { on: st.watermark.is_some(), text: st.watermark.clone().unwrap_or_default(), look: st.watermark_look.clone() }
    }

    fn text(&self) -> Option<&str> {
        Some(self.text.trim()).filter(|t| self.on && !t.is_empty())
    }

    /// Parameter für `style.set`; `None`, wenn alles beim Alten bleibt.
    pub fn params(&self, old: &WatermarkDraft) -> Option<Json> {
        match (self.text(), old.text()) {
            (None, None) => None,
            (None, Some(_)) => Some(json!({"watermark": null})),
            (new, before) if new == before && self.look == old.look => None,
            (new, _) => Some(json!({"watermark": new, "watermarkLook": self.look.json()})),
        }
    }

    pub(super) fn ui(&mut self, app: &mut Mindfrei, ui: &mut Ui) {
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(LABEL_W + FIELD_W + 34.0);
                if ui.sys_radio(!self.on, tr("Kein Wasserzeichen")).clicked() {
                    self.on = false;
                }
                if ui.sys_radio(self.on, tr("Textwasserzeichen")).clicked() {
                    self.on = true;
                    if self.text.trim().is_empty() {
                        self.text = tr(WATERMARKS[0]).into();
                    }
                }
                ui.add_space(4.0);
                ui.indent("pj_wm", |ui| self.fields(app, ui));
            });
            ui.vertical(|ui| {
                ui.label(tr("Beispiel:"));
                let (r, _) = ui.allocate_exact_size(vec2(150.0, 212.0), Sense::hover());
                let k = Tok::palette(ui.visuals().dark_mode);
                watermark_thumb(app, ui.painter(), r, self.text().unwrap_or(""), &self.look);
                ui.painter().rect_stroke(r, 0.0, Stroke::new(1.0, k.border), StrokeKind::Outside);
            });
        });
    }

    fn fields(&mut self, app: &mut Mindfrei, ui: &mut Ui) {
        let before = (self.text.clone(), self.look.clone());
        ui.spacing_mut().item_spacing.y = 8.0;
        syslook::field_row(ui, |ui| {
            syslook::field_label(ui, LABEL_W, tr("Text:"));
            ui.add(egui::TextEdit::singleline(&mut self.text).id(egui::Id::unique("pj_wm_text")).desired_width(FIELD_W - 38.0).char_limit(80));
            syslook::combo("pj_wm_list").width(24.0).selected_text("").show_ui(ui, |ui| {
                for w in WATERMARKS {
                    ui.selectable_value(&mut self.text, tr(w).to_string(), tr(w));
                }
            }).response.accessible_name(tr("Vorlagen"));
        });
        syslook::field_row(ui, |ui| {
            syslook::field_label(ui, LABEL_W, tr("Größe:"));
            let mut auto = self.look.size.is_none();
            if ui.sys_checkbox(&mut auto, tr("Automatisch")).changed() {
                self.look.size = (!auto).then_some(72.0);
            }
            if let Some(s) = &mut self.look.size {
                syslook::spin(ui, s, SIZE_MIN..=SIZE_MAX, 4.0, 78.0, |d| d.max_decimals(0).suffix(" pt"));
            }
        });
        syslook::field_row(ui, |ui| {
            syslook::field_label(ui, LABEL_W, tr("Farbe:"));
            color_list(app, ui, &mut self.look.color, "Automatisch", false);
        });
        ui.horizontal(|ui| {
            syslook::field_label(ui, LABEL_W, tr("Layout:"));
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                for l in Lie::ALL {
                    ui.sys_radio_value(&mut self.look.lie, l, tr(l.label()));
                }
            });
        });
        let mut faint = !self.look.solid;
        if ui.sys_checkbox(&mut faint, tr("Halbtransparent")).changed() {
            self.look.solid = !faint;
        }
        // wer etwas einstellt, will ein Wasserzeichen
        if before != (self.text.clone(), self.look.clone()) {
            self.on = true;
        }
    }
}
