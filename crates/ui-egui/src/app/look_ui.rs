//! Gestaltung der Arbeitsfläche: Hintergrundmuster, Hintergrundbild und handgezeichneter Stil.

use super::*;
use egui::Ui;

impl Mindfrei {
    /// Hintergrundmuster, Hintergrundbild und handgezeichneter Stil (im Menü „Hintergrund“).
    pub(super) fn canvas_menu(&mut self, ui: &mut Ui) {
        let tr = crate::i18n::tr;
        let st = self.s.map.style.clone();
        if ui.selectable_label(st.hand_drawn, tr("Handgezeichnet")).tip(tr("Linien und Formen wie von Hand gezeichnet")).clicked() {
            self.exec("style.canvas", json!({"handDrawn": !st.hand_drawn}));
        }
        if st.hand_drawn {
            crate::app::syslook::menu_head(ui, tr("Füllung von Hand"));
            ui.horizontal_wrapped(|ui| {
                for (id, label) in [("solid", "Voll"), ("hachure", "Schraffur"), ("crosshatch", "Kreuzschraffur"), ("zigzag", "Zickzack"), ("dots", "Punkte")] {
                    let on = st.sketch_fill.as_deref().unwrap_or("solid") == id;
                    if ui.selectable_label(on, tr(label)).clicked() {
                        self.exec("style.canvas", json!({"fill": id}));
                    }
                }
            });
        }
        crate::app::syslook::menu_head(ui, tr("Verlauf"));
        ui.horizontal_wrapped(|ui| {
            for (c, label) in [(None, "Keiner"), (Some("#dbe7f5"), "Himmel"), (Some("#f5e6d3"), "Sand"), (Some("#dcefe0"), "Minze"), (Some("#eadcf2"), "Flieder"), (Some("#2a3140"), "Nacht")] {
                let on = st.gradient.as_deref() == c;
                if ui.selectable_label(on, tr(label)).clicked() {
                    self.exec("style.canvas", json!({"gradient": c}));
                }
            }
            let named = ["#dbe7f5", "#f5e6d3", "#dcefe0", "#eadcf2", "#2a3140"];
            self.color_wheel_window(ui, colors_ui::ColorTarget::Exec("style.canvas", "gradient", json!({})), st.gradient.as_deref(), &named);
        });
        crate::app::syslook::menu_head(ui, tr("Muster"));
        ui.horizontal_wrapped(|ui| {
            for (id, label) in [("none", "Keines"), ("design", "Vom Design"), ("dots", "Punkte"), ("lines", "Linien"), ("grid", "Kästchen"), ("paper", "Papier"), ("linen", "Leinen"), ("diagonal", "Schräg"), ("waves", "Wellen"), ("herringbone", "Fischgrät"), ("triangles", "Dreiecke"), ("crosses", "Kreuze")] {
                // „Vom Design“ gibt es nur, wenn das Design einen eigenen Hintergrund hat
                if id == "design" && !st.design.is_some_and(mindfrei_core::edraw::own::backdrop) {
                    continue;
                }
                let on = st.texture.as_deref().unwrap_or("none") == id;
                if ui.selectable_label(on, tr(label)).clicked() {
                    self.exec("style.canvas", json!({"texture": id}));
                }
            }
        });
        let has_img = self.s.map.nodes[self.s.map.root].prop(crate::model::P_BG_IMAGE).is_some();
        ui.horizontal(|ui| {
            if ui.button(tr("Hintergrundbild …")).clicked() {
                ui.close();
                self.run("style.bgImage");
            }
            if ui.button_if(gate(has_img, "Die Map hat kein Hintergrundbild"), "Bild entfernen").clicked() {
                self.exec("style.canvas", json!({"image": null}));
            }
        });
    }

    /// Hintergrundbild aus einer Datei wählen.
    pub(super) fn pick_background_image(&mut self) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            if let Some(f) = native::FileDlg::new().add_filter(crate::i18n::tr("Bilder"), &["png", "jpg", "jpeg", "gif", "bmp", "webp"]).pick_file() {
                self.exec("style.canvas", json!({"image": f.to_string_lossy()}));
            }
        }
    }
}
