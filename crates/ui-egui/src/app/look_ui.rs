//! Gestaltung von Beziehungslinien und der Arbeitsfläche: Form, Strichart, Pfeile, Stärke;
//! Hintergrundmuster, Hintergrundbild und handgezeichneter Stil.

use super::*;
use super::syslook::{pane_button, pane_toggle};
use egui::Ui;
use mindfrei_core::look::{ArrowLook, LineShape};

const DASHES: [(&str, &str); 3] = [("solid", "Durchgezogen"), ("dash", "Gestrichelt"), ("dot", "Gepunktet")];

impl Mindfrei {
    /// Linie der Beziehung `i`.
    pub(super) fn arrow_look_ui(&mut self, ui: &mut Ui, i: usize) {
        let tr = crate::i18n::tr;
        let lk = ArrowLook::of(&self.s.map.arrows[i]);
        let apply = |app: &mut Mindfrei, mut p: serde_json::Value| {
            p["index"] = json!(i);
            app.exec("arrow.style", p);
        };
        ui.horizontal_wrapped(|ui| {
            for (s, id, label) in [(LineShape::Curve, "curve", "Gebogen"), (LineShape::Straight, "straight", "Gerade"), (LineShape::Elbow, "elbow", "Gewinkelt")] {
                if pane_toggle(ui, lk.shape == s, tr(label)).tip(tr("Verlauf der Beziehungslinie")).clicked() {
                    apply(self, json!({"shape": id}));
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            for (id, label) in DASHES {
                if pane_toggle(ui, lk.dash.id() == id, tr(label)).tip(tr("Strichart der Beziehungslinie")).clicked() {
                    apply(self, json!({"dash": id}));
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            if pane_toggle(ui, lk.start, tr("Pfeil am Anfang")).tip(tr("Pfeilspitze ein- oder ausschalten")).clicked() {
                apply(self, json!({"start": !lk.start}));
            }
            if pane_toggle(ui, lk.end, tr("Pfeil am Ende")).tip(tr("Pfeilspitze ein- oder ausschalten")).clicked() {
                apply(self, json!({"end": !lk.end}));
            }
        });
        ui.horizontal(|ui| {
            ui.label(tr("Farbe"));
            let cur = self.s.map.arrows[i].color.clone();
            self.color_wheel(ui, colors_ui::ColorTarget::Exec("arrow.set", "color", json!({"index": i})), cur.as_deref(), &[], colors_ui::MenuOpts { auto: Some("Automatisch"), none: false });
        });
        ui.horizontal_wrapped(|ui| {
            ui.label(tr("Stärke"));
            for w in [1.0f32, 1.6, 2.5, 4.0] {
                if pane_toggle(ui, (lk.width - w).abs() < 0.05, &format!("{w}")).tip(tr("Linienstärke in Punkt")).clicked() {
                    apply(self, json!({"width": w}));
                }
            }
            if pane_button(ui, None, tr("Zurücksetzen")).tip(tr("Beziehung wieder wie im Design zeichnen")).clicked() {
                apply(self, json!({"reset": true}));
            }
        });
    }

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
                if id == "design" && st.design.and_then(mindfrei_core::edraw::own::motif).is_none() {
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
            if ui.add_enabled(has_img, egui::Button::new(tr("Bild entfernen"))).clicked() {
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
