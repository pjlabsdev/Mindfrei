//! Fenster für Formeln.

use super::*;

impl Mindfrei {
    pub(in crate::app) fn alive(&self, id: NodeId) -> bool {
        id < self.s.map.nodes.len() && self.s.map.nodes[id].alive
    }

    // ---------- Formel ----------

    pub(in crate::app) fn open_formula(&mut self) {
        let id = self.s.sel;
        let tex = self.s.map.nodes[id].formula.clone().unwrap_or_default();
        self.formula_edit = Some((id, tex));
        self.obj_focus = true;
    }

    pub(in crate::app) fn formula_window(&mut self, ctx: &egui::Context) {
        let Some((id, mut tex)) = self.formula_edit.take() else { return };
        if !self.alive(id) {
            return;
        }
        let k = Tok::of(self.theme());
        let parsed = crate::formula::parse(&tex);
        let mut done: Option<bool> = None;
        let mut open = true;
        let had = self.s.map.nodes[id].formula.is_some();
        let r = super::super::dialog::Dialog::new(crate::i18n::tr("Formel"))
            .width(440.0)
            .no_enter()
            .button_if("OK", super::super::dialog::Role::Default, gate(parsed.is_ok(), "Die Formel hat einen Fehler, die Vorschau zeigt ihn"))
            .button("Abbrechen", super::super::dialog::Role::Cancel)
            .button_if("Formel entfernen", super::super::dialog::Role::Aside, gate(had, "Der Punkt hat noch keine Formel"))
            .show(ctx, |ui| {
                ui.label(RichText::new(crate::i18n::tr("TeX-Schreibweise, z. B. \\frac{a}{b}, x^2, \\sqrt{2}, \\sum_{i=1}^{n}")).color(k.dim).size(12.0));
                ui.add_space(4.0);
                let r = ui.add(egui::TextEdit::multiline(&mut tex).font(egui::TextStyle::Monospace).desired_rows(3).desired_width(440.0));
                if self.obj_focus {
                    r.request_focus();
                    self.obj_focus = false;
                }
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    for (name, s) in FORMULA_SAMPLES {
                        if ui.button(crate::i18n::tr(name)).tip(*s).clicked() {
                            // „\pi“ und „a“ hintereinander wären sonst ein anderer Befehl
                            let at = super::super::dialog::cursor_in(ui.ctx(), r.id, &tex);
                            let gap = |c: Option<char>| if c.is_some_and(char::is_alphanumeric) { " " } else { "" };
                            let s = format!("{}{s}{}", gap(tex[..at.start].chars().last()), gap(tex[at.end..].chars().next()));
                            super::super::dialog::insert_at_cursor(ui.ctx(), r.id, &mut tex, &s);
                        }
                    }
                });
                ui.add_space(8.0);
                // Vorschau
                let (rect, _) = ui.allocate_exact_size(vec2(440.0, 110.0), Sense::hover());
                ui.painter().rect_filled(rect, 6.0, if k.dark { Color32::from_gray(30) } else { Color32::WHITE });
                ui.painter().rect_stroke(rect, 6.0, Stroke::new(1.0, k.border), egui::StrokeKind::Inside);
                match &parsed {
                    Ok(m) if !tex.trim().is_empty() => {
                        let painter = ui.painter().clone();
                        let tw = |s: &str, size: f32, bold: bool| fonts_rt::text_width(&painter, s, size, bold);
                        let fb = crate::formula::layout(m, 22.0, &tw);
                        let z = ((rect.width() - 24.0) / fb.w.max(1.0)).min((rect.height() - 16.0) / (fb.asc + fb.desc).max(1.0)).min(1.0);
                        let fx = rect.center().x - fb.w * z / 2.0;
                        let base = rect.center().y + (fb.asc - fb.desc) * z / 2.0;
                        let col = if k.dark { Color32::from_gray(235) } else { Color32::from_gray(25) };
                        draw::paint_formula(&mut draw::EguiPen { painter: &painter }, &fb, fx, base, z, col);
                    }
                    Ok(_) => {
                        ui.painter().text(rect.center(), Align2::CENTER_CENTER, crate::i18n::tr("Vorschau"), FontId::proportional(13.0), k.dim);
                    }
                    Err(e) => {
                        ui.painter().text(rect.center(), Align2::CENTER_CENTER, crate::i18n::tr_dyn(e), FontId::proportional(13.0), Color32::from_rgb(200, 60, 50));
                    }
                }
            });
        if r.cancel {
            open = false;
        } else if r.is("OK") {
            done = Some(true);
        } else if r.is("Formel entfernen") {
            tex.clear();
            done = Some(true);
        }
        match done {
            Some(true) => {
                let v = if tex.trim().is_empty() { Json::Null } else { json!(tex) };
                self.exec("node.formula", json!({"id": id, "tex": v}));
            }
            Some(false) => {}
            None if open => self.formula_edit = Some((id, tex)),
            None => {}
        }
    }
}
