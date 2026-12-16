//! Menüs zur Gestaltung: Thema (Schatten, Füllung, Rahmen, Ast, Zeilenabstand, hoch/tief),
//! Beziehungslinien, Hintergrundmuster und -bild, handgezeichneter Stil und eigene Designs.

use super::*;
use egui::Ui;
use mindfrei_core::look::{ArrowLook, Dash, LineShape, NodeLook};

const DASHES: [(&str, &str); 3] = [("solid", "Durchgehend"), ("dash", "Gestrichelt"), ("dot", "Gepunktet")];

fn dash_id(d: Dash) -> &'static str {
    d.id()
}

impl Mindfrei {
    /// Gestaltung des ausgewählten Punkts bzw. aller ausgewählten Punkte.
    fn style_sel(&mut self, params: serde_json::Value) {
        let ids: Vec<NodeId> = self.targets();
        let mut p = params;
        p["ids"] = json!(ids);
        self.exec("node.style", p);
    }

    pub(super) fn node_look_menu(&mut self, ui: &mut Ui) {
        let tr = crate::i18n::tr;
        let n = &self.s.map.nodes[self.s.sel];
        let look = NodeLook::of(n);
        let border = n.prop(crate::model::P_BORDER).map(String::from);
        let is_root = self.s.sel == self.s.map.root;
        ui.set_min_width(230.0);
        if ui.checkbox(&mut look.shadow.clone(), tr("Schatten")).clicked() {
            self.style_sel(json!({"shadow": !look.shadow}));
        }
        ui.label(egui::RichText::new(tr("Füllung")).small());
        ui.horizontal(|ui| {
            for (i, (id, label)) in [("solid", "Einfarbig"), ("gradient", "Verlauf"), ("pattern", "Muster")].into_iter().enumerate() {
                if ui.radio(look.fill as usize == i, tr(label)).clicked() {
                    self.style_sel(json!({"fill": id}));
                }
            }
        });
        ui.separator();
        ui.label(egui::RichText::new(tr("Rahmen")).small());
        ui.horizontal(|ui| {
            for c in ["#d0453b", "#e08a1e", "#2f9e5a", "#2f6fbf", "#7b4fc1", "#444444"] {
                let col = crate::theme::parse_hex(c).unwrap_or(Color32::GRAY);
                let on = border.as_deref() == Some(c);
                let (r, resp) = ui.allocate_exact_size(vec2(18.0, 18.0), egui::Sense::click());
                ui.painter().rect_filled(r.shrink(2.0), 3.0, col);
                if on {
                    ui.painter().rect_stroke(r, 3.0, egui::Stroke::new(1.5, ui.visuals().strong_text_color()), egui::StrokeKind::Inside);
                }
                if resp.on_hover_text(c).clicked() {
                    self.style_sel(json!({"border": c}));
                }
            }
            if ui.small_button(tr("Keiner")).clicked() {
                self.style_sel(json!({"border": null}));
            }
        });
        ui.horizontal(|ui| {
            for (id, label) in DASHES {
                if ui.radio(dash_id(look.border_dash) == id, tr(label)).clicked() {
                    self.style_sel(json!({"borderDash": id}));
                }
            }
        });
        ui.separator();
        ui.add_enabled_ui(!is_root, |ui| {
            ui.label(egui::RichText::new(tr("Ast zum Elternthema")).small());
            ui.horizontal(|ui| {
                for (id, label) in DASHES {
                    if ui.radio(dash_id(look.edge_dash) == id, tr(label)).clicked() {
                        self.style_sel(json!({"edgeDash": id}));
                    }
                }
            });
            ui.horizontal(|ui| {
                ui.label(tr("Stärke"));
                if ui.selectable_label(look.edge_width.is_none(), tr("Automatisch")).clicked() {
                    self.style_sel(json!({"edgeWidth": null}));
                }
                for w in [1.0f32, 2.0, 4.0, 6.0, 8.0] {
                    if ui.selectable_label(look.edge_width == Some(w), format!("{w}")).clicked() {
                        self.style_sel(json!({"edgeWidth": w}));
                    }
                }
            });
            if ui.checkbox(&mut look.edge_arrow.clone(), tr("Pfeil am Ende")).clicked() {
                self.style_sel(json!({"edgeArrow": !look.edge_arrow}));
            }
        });
        ui.separator();
        ui.horizontal(|ui| {
            ui.label(tr("Zeilenabstand"));
            for v in [1.0f32, 1.15, 1.5, 2.0] {
                if ui.selectable_label((look.line_spacing - v).abs() < 0.01, format!("{v}")).clicked() {
                    self.style_sel(json!({"lineSpacing": v}));
                }
            }
        });
        ui.horizontal(|ui| {
            for (v, id, label) in [(0i8, "none", "Normal"), (1, "sup", "Hochgestellt"), (-1, "sub", "Tiefgestellt")] {
                if ui.radio(look.script == v, tr(label)).clicked() {
                    self.style_sel(json!({"script": id}));
                }
            }
        });
    }

    /// Linie der ausgewählten Beziehung(en); ohne Auswahl alle.
    pub(super) fn arrow_look_menu(&mut self, ui: &mut Ui) {
        let tr = crate::i18n::tr;
        let mut idx: Vec<usize> = self.multi_arrows.iter().copied().collect();
        idx.extend(self.sel_arrow);
        idx.sort_unstable();
        idx.dedup();
        let Some(&first) = idx.first().or(if self.s.map.arrows.is_empty() { None } else { Some(&0) }) else {
            ui.label(tr("Die Map hat keine Beziehungen."));
            return;
        };
        let all = idx.is_empty();
        if all {
            ui.label(egui::RichText::new(tr("Gilt für alle Beziehungen")).small());
        }
        let lk = ArrowLook::of(&self.s.map.arrows[first]);
        let apply = |app: &mut Mindfrei, mut p: serde_json::Value| {
            if !all {
                p["indices"] = json!(idx);
            }
            app.exec("arrow.style", p);
        };
        ui.set_min_width(220.0);
        ui.label(egui::RichText::new(tr("Form")).small());
        ui.horizontal(|ui| {
            for (s, id, label) in [(LineShape::Curve, "curve", "Gebogen"), (LineShape::Straight, "straight", "Gerade"), (LineShape::Elbow, "elbow", "Gewinkelt")] {
                if ui.radio(lk.shape == s, tr(label)).clicked() {
                    apply(self, json!({"shape": id}));
                }
            }
        });
        ui.horizontal(|ui| {
            for (id, label) in DASHES {
                if ui.radio(lk.dash.id() == id, tr(label)).clicked() {
                    apply(self, json!({"dash": id}));
                }
            }
        });
        ui.horizontal(|ui| {
            if ui.checkbox(&mut lk.start.clone(), tr("Pfeil am Anfang")).clicked() {
                apply(self, json!({"start": !lk.start}));
            }
            if ui.checkbox(&mut lk.end.clone(), tr("Pfeil am Ende")).clicked() {
                apply(self, json!({"end": !lk.end}));
            }
        });
        ui.horizontal(|ui| {
            ui.label(tr("Stärke"));
            for w in [1.0f32, 1.6, 2.5, 4.0] {
                if ui.selectable_label((lk.width - w).abs() < 0.05, format!("{w}")).clicked() {
                    apply(self, json!({"width": w}));
                }
            }
        });
        if ui.button(tr("Standard")).clicked() {
            apply(self, json!({"reset": true}));
        }
    }

    /// Hintergrundmuster, Hintergrundbild und handgezeichneter Stil.
    pub(super) fn canvas_menu(&mut self, ui: &mut Ui) {
        let tr = crate::i18n::tr;
        let st = self.s.map.style.clone();
        ui.set_min_width(200.0);
        if ui.checkbox(&mut st.hand_drawn.clone(), tr("Handgezeichnet")).clicked() {
            self.exec("style.canvas", json!({"handDrawn": !st.hand_drawn}));
        }
        ui.separator();
        ui.label(egui::RichText::new(tr("Muster")).small());
        for (id, label) in [("none", "Keines"), ("dots", "Punkte"), ("lines", "Linien"), ("grid", "Kästchen"), ("paper", "Papier"), ("linen", "Leinen"), ("diagonal", "Schräg")] {
            let on = st.texture.as_deref().unwrap_or("none") == id;
            if ui.radio(on, tr(label)).clicked() {
                self.exec("style.canvas", json!({"texture": id}));
            }
        }
        ui.separator();
        let has_img = self.s.map.nodes[self.s.map.root].prop(crate::model::P_BG_IMAGE).is_some();
        if ui.button(tr("Hintergrundbild …")).clicked() {
            ui.close();
            self.run("style.bgImage");
        }
        if ui.add_enabled(has_img, egui::Button::new(tr("Hintergrundbild entfernen"))).clicked() {
            self.exec("style.canvas", json!({"image": null}));
        }
    }

    /// Eigene Designs speichern, anwenden und löschen.
    pub(super) fn custom_design_menu(&mut self, ui: &mut Ui) {
        let tr = crate::i18n::tr;
        ui.set_min_width(240.0);
        let id = ui.make_persistent_id("pj_custom_design_name");
        let mut name: String = ui.data_mut(|d| d.get_temp(id)).unwrap_or_default();
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut name).hint_text(tr("Name des Designs")).desired_width(150.0));
            if ui.add_enabled(!name.trim().is_empty(), egui::Button::new(tr("Speichern"))).clicked() {
                let enc = self.s.map.style.encode();
                let n = name.trim().to_string();
                self.custom_designs.retain(|(x, _)| *x != n);
                self.custom_designs.push((n, enc));
                name.clear();
            }
        });
        ui.data_mut(|d| d.insert_temp(id, name));
        if self.custom_designs.is_empty() {
            ui.label(egui::RichText::new(tr("Noch keine eigenen Designs. Gestalte die Map und speichere ihr Aussehen hier.")).small());
            return;
        }
        ui.separator();
        let mut remove = None;
        let list = self.custom_designs.clone();
        for (i, (n, enc)) in list.iter().enumerate() {
            ui.horizontal(|ui| {
                if ui.button(n).on_hover_text(tr("Anwenden")).clicked() {
                    self.exec("style.custom", json!({"style": enc}));
                }
                if ui.small_button("✕").on_hover_text(tr("Löschen")).clicked() {
                    remove = Some(i);
                }
            });
        }
        if let Some(i) = remove {
            self.custom_designs.remove(i);
        }
    }

    /// Hintergrundbild aus einer Datei wählen.
    pub(super) fn pick_background_image(&mut self) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            if let Some(f) = rfd::FileDialog::new().add_filter(crate::i18n::tr("Bilder"), &["png", "jpg", "jpeg", "gif", "bmp", "webp"]).pick_file() {
                self.exec("style.canvas", json!({"image": f.to_string_lossy()}));
            }
        }
    }
}
