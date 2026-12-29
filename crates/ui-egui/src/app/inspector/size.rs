//! Seiten „Größe und Eigenschaften“, „Bild“ und „Textfeld“.

use super::pages::SPIN;
use super::*;
use crate::app::shared_look::MIXED;
use crate::app::syslook::{cm_field, pane_toggle_icon, Check};
use crate::i18n::tr;
use crate::model::{P_HEIGHT, P_PADDING, P_SHAPE, P_WIDTH};
use egui::Ui;

impl Mindfrei {
    pub(super) fn size_page(&mut self, ui: &mut Ui, id: NodeId) {
        section(ui, "Größe", Sec::open(), |ui| {
            self.length_row(ui, "Textbreite", ("width", P_WIDTH), 160.0, 20.0..=2000.0);
            self.length_row(ui, "Mindesthöhe", ("height", P_HEIGHT), 40.0, 8.0..=2000.0);
        });
        section(ui, "Eigenschaften", Sec::open(), |ui| {
            let n = self.shared_node();
            let now = match n.prop(P_SHAPE).unwrap_or("auto") {
                MIXED => MIXED,
                now => ribbon::SHAPES.iter().find(|s| s.1 == now).map_or("auto", |s| s.1),
            };
            if let Some(s) = self.list(ui, "Form", now, &ribbon::SHAPES) {
                self.run(&format!("node.shape.{s}"));
            }
            if self.s.map.depth(id) == 1 && self.s.map.style.layout.two_sided() {
                self.side_row(ui, id);
            }
            let mut locked = self.is_on("node.lock");
            let mixed = self.common(|a, i| a.s.map.nodes[i].locked()).is_none();
            if ui.add(Check::new(&mut locked, tr("Gesperrt")).mixed(mixed)).changed() {
                self.run("node.lock");
            }
        });
    }

    /// Länge in Zentimetern mit Kästchen davor: aus = automatisch.
    fn length_row(&mut self, ui: &mut Ui, label: &str, (key, prop): (&'static str, &str), start: f32, range: std::ops::RangeInclusive<f32>) {
        let n = self.shared_node();
        let mixed = n.prop(prop) == Some(MIXED);
        let now = if mixed { Some(f32::NAN) } else { n.prop_f32(prop) };
        let mut on = now.is_some();
        crate::app::syslook::field_row(ui, |ui| {
            if ui.add(Check::new(&mut on, tr(label)).mixed(mixed)).changed() {
                self.exec_sel("node.size", json!({key: on.then_some(start)}));
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| match now {
                Some(mut v) => {
                    if cm_field(ui, &mut v, range).changed() {
                        self.exec_picture(ui, "node.size", json!({key: v}));
                    }
                }
                None => caption(ui, "Automatisch"),
            });
        });
    }

    pub(super) fn picture_page(&mut self, ui: &mut Ui, id: NodeId) {
        let fx = ribbon::Picture::of(self).fx;
        section(ui, "Bildkorrekturen", Sec::open(), |ui| {
            for (label, key, v, lo) in [("Helligkeit", "brightness", fx.brightness, -100.0), ("Kontrast", "contrast", fx.contrast, -100.0), ("Sättigung", "saturation", fx.saturation, -100.0), ("Transparenz", "transparency", fx.transparency, 0.0)] {
                self.slide(ui, label, ("image.adjust", key), v, lo..=100.0, " %");
            }
            if crate::app::syslook::pane_button_if(ui, self.gate("image.reset"), None, tr("Zurücksetzen"), tr("Korrekturen, Farbe, Effekte, Form, Rahmen, Schatten und Größe zurücksetzen")).clicked() {
                self.run("image.reset");
            }
        });
        self.picture_section(ui, id);
    }

    pub(super) fn text_box_page(&mut self, ui: &mut Ui) {
        section(ui, "Textfeld", Sec::open(), |ui| {
            pages::field(ui, tr("Ausrichtung"), 86.0, |ui| {
                ui.spacing_mut().item_spacing.x = 1.0;
                for (icon, cmd, tip) in [(Icon::AlignLeft, "align.left", "Linksbündig"), (Icon::AlignCenter, "align.center", "Zentriert"), (Icon::AlignRight, "align.right", "Rechtsbündig")] {
                    if pane_toggle_icon(ui, self.is_on(cmd), icon).tip_icon(tr(tip)).clicked() {
                        self.run(cmd);
                    }
                }
            });
            let mut spacing = self.shared_spacing();
            if pages::field(ui, tr("Zeilenabstand"), SPIN, |ui| crate::app::syslook::spin(ui, &mut spacing, 0.8..=3.0, 0.05, SPIN, |d| d.max_decimals(2))).changed() {
                self.exec_picture(ui, "node.lineSpacing", json!({"value": spacing}));
            }
            self.length_row(ui, "Innenrand", ("padding", P_PADDING), 10.0, 0.0..=80.0);
        });
    }
}
