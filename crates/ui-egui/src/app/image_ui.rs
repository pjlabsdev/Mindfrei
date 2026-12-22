//! Bildwerkzeuge im Menüband (Einfügen › Bild, Register Bildformat) und Fenster „Bild zuschneiden“.

use super::*;
use crate::app::{icons::Icon, syslook::icon_item};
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
            "image.rotateRight" => self.exec_sel("image.transform", json!({"rotate": 90})),
            "image.rotateLeft" => self.exec_sel("image.transform", json!({"rotate": 270})),
            "image.flipH" => self.exec_sel("image.transform", json!({"flipH": true})),
            "image.flipV" => self.exec_sel("image.transform", json!({"flipV": true})),
            "image.shadow" => {
                let on = mindfrei_core::imaging::Frame::of(&self.s.map.nodes[self.s.sel]).shadow;
                self.exec_sel("image.frame", json!({"shadow": !on}));
            }
            "image.reset" => self.exec_sel("image.reset", json!({})),
            "image.compress" => self.compress_picture(1200),
            "image.remove" => self.exec_sel("node.image", json!({"file": null})),
            "image.embed" => {
                let key = self.s.map.nodes[self.s.sel].image.clone();
                self.exec("node.image", json!({"id": self.s.sel, "file": key}));
            }
            "image.copy" => self.copy_picture(),
            "image.saveAs" => self.save_picture(),
            "image.tab" => {
                if self.im_tab_shown() {
                    self.open_picture_tab();
                } else {
                    self.status = crate::i18n::tr("Zuerst einen Punkt mit Bild auswählen").into();
                }
            }
            _ => return false,
        }
        true
    }

    /// Änderung aus einem Regler oder Textfeld: aufeinanderfolgende Schritte derselben Bewegung
    /// ergeben einen einzigen Eintrag im Verlauf.
    pub(super) fn exec_picture(&mut self, ui: &Ui, cmd: &str, params: serde_json::Value) {
        let now = ui.input(|i| i.time);
        // Befehl, Parameter und Punkt gehören zusammen: ein anderer Regler beginnt einen neuen Schritt
        let name = params.as_object().and_then(|o| o.keys().next().cloned()).unwrap_or_default();
        let key = |app: &Self| format!("{cmd}/{name}/{}/{}/{}", app.s.sel, app.s.undo.len(), app.s.undo.last().map_or("", |u| u.0.as_str()));
        let going = self.img_live.as_ref().is_some_and(|(k, t)| *k == key(self) && now - t < 1.0);
        self.s.quiet = going;
        if going && !self.multi.is_empty() {
            // `execute_many` legt immer einen Schritt an, daher einzeln
            for id in self.targets() {
                let mut p = params.clone();
                p["id"] = json!(id);
                if let Err(e) = self.s.execute(cmd, p) {
                    self.status = e;
                }
            }
        } else {
            self.exec_sel(cmd, params);
        }
        self.s.quiet = false;
        self.img_live = Some((key(self), now));
    }

    /// Bilder der Auswahl verkleinern und melden, wie viel das spart.
    pub(super) fn compress_picture(&mut self, edge: u32) {
        let size = |app: &Self| app.targets().iter().filter_map(|&i| app.s.map.nodes[i].image.as_ref()).map(String::len).sum::<usize>();
        let (before, steps) = (size(self), self.s.undo.len());
        self.status.clear();
        self.exec_sel("image.compress", json!({"edge": edge}));
        // im Speicher steht Base64: vier Zeichen für drei Bytes
        let kb = before.saturating_sub(size(self)) * 3 / 4 / 1024;
        if self.s.undo.len() != steps && kb > 0 {
            self.status = crate::i18n::trf("Bild um {} KB verkleinert", &[&kb]);
        } else if self.status.is_empty() || self.multi.len() > 1 {
            self.status = crate::i18n::tr("Das Bild ist schon klein genug").into();
        }
    }

    /// Bild mit Korrekturen und Form als PNG-Daten.
    #[cfg(not(target_arch = "wasm32"))]
    fn picture_bytes(&self) -> Option<Vec<u8>> {
        let n = &self.s.map.nodes[self.s.sel];
        let key = n.image.as_deref().filter(|k| !k.starts_with("clip:"))?;
        self.images.bytes(&mindfrei_core::imaging::Fx::of(n).key(key)).map(|b| b.0)
    }

    fn copy_picture(&mut self) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let img = self.picture_bytes().and_then(|b| image::load_from_memory(&b).ok()).map(|i| i.to_rgba8());
            self.status = match (img, &self.ctx) {
                (Some(img), Some(ctx)) => {
                    ctx.copy_image(egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw()));
                    crate::i18n::tr("Bild kopiert").into()
                }
                _ => crate::i18n::tr("Zuerst einen Punkt mit Bild auswählen").into(),
            };
        }
    }

    fn save_picture(&mut self) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let n = &self.s.map.nodes[self.s.sel];
            if !n.image.as_deref().is_some_and(|k| !k.starts_with("clip:")) {
                self.status = crate::i18n::tr("Zuerst einen Punkt mit Bild auswählen").into();
                return;
            }
            let name = sanitize(if n.text.trim().is_empty() { crate::i18n::tr("Bild") } else { &n.text });
            let Some(mut p) = native::FileDlg::new().add_filter("PNG", &["png"]).add_filter("JPEG", &["jpg", "jpeg"]).set_file_name(format!("{name}.png")).save_file() else { return };
            // ohne Endung angehängt wäre das Ziel nicht bestätigt: dann einen freien Namen nehmen
            let confirmed = p.extension().is_some();
            if !confirmed {
                p.set_extension("png");
            }
            if let Some(v) = self.exec("image.save", json!({"id": self.s.sel, "file": p.to_string_lossy(), "overwrite": confirmed})) {
                self.status = format!("{} {}", crate::i18n::tr("Exportiert:"), v["file"].as_str().unwrap_or_default());
            }
        }
    }

    /// Menü am Knopf „Bild“, wenn der Punkt schon ein Bild hat.
    pub(super) fn image_menu(&mut self, ui: &mut Ui) {
        let tr = crate::i18n::tr;
        let n = self.s.map.nodes[self.s.sel].clone();
        let clip = n.image.as_deref().is_some_and(|k| k.starts_with("clip:"));
        let embedded = n.image.as_deref().is_some_and(|k| k.starts_with("data:"));
        if icon_item(ui, Icon::Image, "Bild ändern …", true).clicked() {
            self.run("node.imagePick");
            ui.close();
        }
        ui.separator();
        ui.add_enabled_ui(embedded, |ui| {
            for (icon, label, p) in [
                (Icon::RotateRight, "Rechts drehen", json!({"rotate": 90})),
                (Icon::RotateLeft, "Links drehen", json!({"rotate": 270})),
                (Icon::Flip, "Waagrecht spiegeln", json!({"flipH": true})),
                (Icon::Flip, "Senkrecht spiegeln", json!({"flipV": true})),
            ] {
                if icon_item(ui, icon, label, embedded).clicked() {
                    self.exec_sel("image.transform", p);
                }
            }
            if icon_item(ui, Icon::Crop, "Zuschneiden …", embedded).clicked() {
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
        crate::app::syslook::menu_head(ui, tr("Lage zum Text"));
        let cur = mindfrei_core::imaging::position(&n);
        ui.horizontal(|ui| {
            for (at, label) in [("top", "Oben"), ("bottom", "Unten"), ("left", "Links"), ("right", "Rechts")] {
                if ui.selectable_label(cur == at, crate::i18n::trc("Bildposition", label)).clicked() {
                    self.exec_sel("image.position", json!({"at": at}));
                }
            }
        });
        ui.separator();
        if icon_item(ui, Icon::Delete, "Bild entfernen", true).clicked() {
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
            let (rect, drag) = ui.allocate_exact_size(vec2(iw * s, ih * s), Sense::drag());
            drag_crop(ui, &drag, rect, &mut m);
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
            for h in [keep.left_top(), keep.center_top(), keep.right_top(), keep.right_center(), keep.right_bottom(), keep.center_bottom(), keep.left_bottom(), keep.left_center()] {
                let h = Rect::from_center_size(rect.shrink(4.0).clamp(h), vec2(8.0, 8.0));
                p.rect(h, 1.0, Color32::WHITE, Stroke::new(1.0, Color32::from_gray(60)), egui::StrokeKind::Inside);
            }
            ui.add_space(6.0);
            ui.label(tr("Seitenverhältnis"));
            ui.horizontal(|ui| {
                for (label, a) in [("Original", 0.0f32), ("1:1", 1.0), ("4:3", 4.0 / 3.0), ("3:2", 1.5), ("16:9", 16.0 / 9.0), ("3:4", 0.75), ("9:16", 9.0 / 16.0)] {
                    let want = aspect_margins(iw / ih.max(1.0), a);
                    let on = want.iter().zip(&m).all(|(x, y)| (x - y).abs() < 0.002);
                    if ui.selectable_label(on, tr(label)).clicked() {
                        m = want;
                    }
                }
            });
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

/// Ränder (links, oben, rechts, unten) für den größten mittigen Ausschnitt mit Seitenverhältnis `a`; 0 = ganzes Bild.
fn aspect_margins(cur: f32, a: f32) -> [f32; 4] {
    if a <= 0.0 || cur <= 0.0 {
        [0.0; 4]
    } else if cur > a {
        let x = (1.0 - a / cur) / 2.0;
        [x, 0.0, x, 0.0]
    } else {
        let y = (1.0 - cur / a) / 2.0;
        [0.0, y, 0.0, y]
    }
}

/// Ausschnitt mit der Maus: Ecken und Kanten ziehen, innen den ganzen Ausschnitt verschieben.
fn drag_crop(ui: &Ui, resp: &egui::Response, rect: Rect, m: &mut [f32; 4]) {
    const NEAR: f32 = 12.0;
    // gegriffene Seiten: links, oben, rechts, unten; alle vier = verschieben
    let grip = |at: Pos2, m: &[f32; 4]| -> [bool; 4] {
        let keep = Rect::from_min_max(pos2(rect.left() + m[0] * rect.width(), rect.top() + m[1] * rect.height()), pos2(rect.right() - m[2] * rect.width(), rect.bottom() - m[3] * rect.height()));
        let (l, r) = ((at.x - keep.left()).abs(), (at.x - keep.right()).abs());
        let (t, b) = ((at.y - keep.top()).abs(), (at.y - keep.bottom()).abs());
        let g = [l < NEAR && l <= r, t < NEAR && t <= b, r < NEAR && r < l, b < NEAR && b < t];
        if g.iter().any(|x| *x) { g } else { [keep.contains(at); 4] }
    };
    let id = resp.id.with("grip");
    if resp.drag_started() {
        let at = ui.input(|i| i.pointer.press_origin()).unwrap_or(rect.center());
        ui.data_mut(|d| d.insert_temp(id, grip(at, m)));
    }
    let g = if resp.dragged() { ui.data(|d| d.get_temp::<[bool; 4]>(id)).unwrap_or_default() } else { resp.hover_pos().map_or([false; 4], |p| grip(p, m)) };
    let cursor = match g {
        [true, true, true, true] => egui::CursorIcon::Move,
        [true, true, ..] | [_, _, true, true] => egui::CursorIcon::ResizeNwSe,
        [_, true, true, _] | [true, _, _, true] => egui::CursorIcon::ResizeNeSw,
        [true, ..] | [_, _, true, _] => egui::CursorIcon::ResizeHorizontal,
        [_, true, ..] | [.., true] => egui::CursorIcon::ResizeVertical,
        _ => egui::CursorIcon::Default,
    };
    if resp.hovered() || resp.dragged() {
        ui.set_cursor_icon(cursor);
    }
    if !resp.dragged() {
        return;
    }
    let d = resp.drag_delta() / rect.size();
    if g == [true; 4] {
        let dx = d.x.clamp(-m[0], m[2]);
        let dy = d.y.clamp(-m[1], m[3]);
        *m = [m[0] + dx, m[1] + dy, m[2] - dx, m[3] - dy];
        return;
    }
    // mindestens ein Zehntel bleibt stehen
    for (i, by) in [d.x, d.y, -d.x, -d.y].into_iter().enumerate() {
        if g[i] {
            m[i] = (m[i] + by).clamp(0.0, (0.9 - m[(i + 2) % 4]).max(0.0));
        }
    }
}

/// Kurze Bezeichnung eines Bilds: Dateiname, Clipart oder „eingebettet“ mit Art und Größe.
/// Ein eingebettetes Bild ist kein Pfad, sein Schlüssel sind die Bilddaten selbst.
pub(super) fn image_label(key: &str) -> String {
    if let Some(name) = key.strip_prefix("clip:") {
        return crate::media::CLIPARTS.iter().find(|(c, _)| *c == name).map_or(name.to_string(), |(_, l)| crate::i18n::tr(l).to_string());
    }
    if mindfrei_core::media::is_embedded(key) {
        let kind = key.strip_prefix("data:image/").and_then(|k| k.split([';', ',']).next()).unwrap_or_default().to_uppercase();
        // Base64: vier Zeichen für drei Bytes
        return crate::i18n::trf("eingebettet ({}, {} KB)", &[&kind, &(key.len() * 3 / 4 / 1024).max(1)]);
    }
    std::path::Path::new(key).file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or_default()
}
