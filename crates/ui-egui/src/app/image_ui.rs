//! Bildwerkzeuge im Menüband (Einfügen › Bild) und Fenster „Bild zuschneiden“.

use super::*;
use draw::Images;
use egui::Ui;

impl Mindfrei {
    /// Befehle der Oberfläche zu Bildern; `true`, wenn `id` hierher gehört.
    pub(super) fn run_image(&mut self, id: &str) -> bool {
        match id {
            "image.cropEdit" => {
                let n = &self.s.map.nodes[self.s.sel];
                if n.image.as_deref().is_some_and(|k| k.starts_with("data:")) {
                    self.img_crop = Some((self.s.sel, [0.0, 0.0, 0.0, 0.0]));
                } else {
                    self.status = crate::i18n::tr("Nur eingebettete Bilder lassen sich zuschneiden (Einfügen › Bilder einbetten)").into();
                }
            }
            _ => return false,
        }
        true
    }

    /// Menü am Knopf „Bild“, wenn der Punkt schon ein Bild hat.
    pub(super) fn image_menu(&mut self, ui: &mut Ui) {
        let tr = crate::i18n::tr;
        let n = self.s.map.nodes[self.s.sel].clone();
        let clip = n.image.as_deref().is_some_and(|k| k.starts_with("clip:"));
        let embedded = n.image.as_deref().is_some_and(|k| k.starts_with("data:"));
        if ui.button(tr("Bild ändern …")).clicked() {
            self.run("node.imagePick");
            ui.close();
        }
        ui.separator();
        ui.add_enabled_ui(embedded, |ui| {
            for (label, p) in [
                ("Rechts drehen", json!({"rotate": 90})),
                ("Links drehen", json!({"rotate": 270})),
                ("Waagrecht spiegeln", json!({"flipH": true})),
                ("Senkrecht spiegeln", json!({"flipV": true})),
            ] {
                if ui.button(tr(label)).clicked() {
                    self.exec_sel("image.transform", p);
                }
            }
            if ui.button(tr("Zuschneiden …")).clicked() {
                self.run("image.cropEdit");
                ui.close();
            }
        });
        if !embedded && !clip {
            super::dialog::hint(ui, tr("Drehen, Spiegeln und Zuschneiden gehen bei eingebetteten Bildern."));
        }
        ui.separator();
        ui.horizontal(|ui| {
            if ui.button(tr("Größer")).clicked() {
                self.exec_sel("image.scale", json!({"by": 1.25}));
            }
            if ui.button(tr("Kleiner")).clicked() {
                self.exec_sel("image.scale", json!({"by": 0.8}));
            }
            if ui.button(tr("Standardgröße")).clicked() {
                self.exec_sel("image.scale", json!({"value": null}));
            }
        });
        ui.label(egui::RichText::new(tr("Lage zum Text")).small().weak());
        let cur = mindfrei_core::imaging::position(&n);
        ui.horizontal(|ui| {
            for (at, label) in [("top", "Oben"), ("bottom", "Unten"), ("left", "Links"), ("right", "Rechts")] {
                if ui.selectable_label(cur == at, crate::i18n::trc("Bildposition", label)).clicked() {
                    self.exec_sel("image.position", json!({"at": at}));
                }
            }
        });
        ui.separator();
        if ui.button(tr("Bild entfernen")).clicked() {
            self.exec_sel("node.image", json!({"file": null}));
            ui.close();
        }
    }

    /// Fenster „Bild zuschneiden“: Ränder in Prozent mit Vorschau.
    pub(super) fn crop_window(&mut self, ctx: &egui::Context) {
        use super::dialog::{Dialog, Role};
        let tr = crate::i18n::tr;
        let Some((id, mut m)) = self.img_crop else { return };
        let Some(key) = self.s.map.nodes.get(id).and_then(|n| n.image.clone()) else {
            self.img_crop = None;
            return;
        };
        let (iw, ih) = self.images.size(&key).unwrap_or((120.0, 80.0));
        let tex = self.images.texture(&key);
        let ok = m[0] + m[2] < 0.95 && m[1] + m[3] < 0.95;
        let r = Dialog::new(tr("Bild zuschneiden")).width(380.0).button_if("OK", Role::Default, ok).button("Abbrechen", Role::Cancel).show(ctx, |ui| {
            let s = (340.0 / iw.max(1.0)).min(240.0 / ih.max(1.0));
            let (rect, _) = ui.allocate_exact_size(vec2(iw * s, ih * s), Sense::hover());
            let p = ui.painter();
            if let Some(t) = tex {
                p.image(t, rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
            }
            // weggeschnittene Ränder abgedunkelt
            let keep = Rect::from_min_max(pos2(rect.left() + m[0] * rect.width(), rect.top() + m[1] * rect.height()), pos2(rect.right() - m[2] * rect.width(), rect.bottom() - m[3] * rect.height()));
            let shade = Color32::from_black_alpha(150);
            p.rect_filled(Rect::from_min_max(rect.min, pos2(rect.right(), keep.top())), 0.0, shade);
            p.rect_filled(Rect::from_min_max(pos2(rect.left(), keep.bottom()), rect.max), 0.0, shade);
            p.rect_filled(Rect::from_min_max(pos2(rect.left(), keep.top()), pos2(keep.left(), keep.bottom())), 0.0, shade);
            p.rect_filled(Rect::from_min_max(pos2(keep.right(), keep.top()), pos2(rect.right(), keep.bottom())), 0.0, shade);
            p.rect_stroke(keep, 0.0, Stroke::new(1.5, Color32::WHITE), egui::StrokeKind::Inside);
            ui.add_space(6.0);
            egui::Grid::new("crop_grid").num_columns(2).show(ui, |ui| {
                for (i, label) in ["Links", "Oben", "Rechts", "Unten"].iter().enumerate() {
                    ui.label(crate::i18n::trc("Bildposition", label));
                    let mut pct = m[i] * 100.0;
                    if ui.add(crate::app::syslook::Slider::new(&mut pct, 0.0..=90.0).suffix(" %").fixed_decimals(0)).changed() {
                        m[i] = pct / 100.0;
                    }
                    ui.end_row();
                }
            });
            if !ok {
                ui.colored_label(ui.visuals().warn_fg_color, tr("Der Ausschnitt ist zu klein."));
            }
        });
        if r.cancel {
            self.img_crop = None;
        } else if r.is("OK") {
            self.img_crop = None;
            if m.iter().any(|x| *x > 0.0) {
                self.exec("image.transform", json!({"ids": [id], "crop": [m[0], m[1], 1.0 - m[0] - m[2], 1.0 - m[1] - m[3]]}));
            }
        } else {
            self.img_crop = Some((id, m));
        }
    }
}
