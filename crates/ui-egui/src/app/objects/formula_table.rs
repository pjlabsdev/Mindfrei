//! Fenster für Formeln und Tabellen.

use super::*;

impl Mindfrei {
    pub(super) fn alive(&self, id: NodeId) -> bool {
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
            .button_if("OK", super::super::dialog::Role::Default, parsed.is_ok())
            .button("Abbrechen", super::super::dialog::Role::Cancel)
            .button_if("Formel entfernen", super::super::dialog::Role::Aside, had)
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
                        if ui.small_button(crate::i18n::tr(name)).on_hover_text(*s).clicked() {
                            if !tex.trim().is_empty() {
                                tex.push(' ');
                            }
                            tex.push_str(s);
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
                        let tw = |s: &str, size: f32, bold: bool| painter.layout_no_wrap(s.to_string(), FontId::new(size, family(bold)), Color32::WHITE).size().x;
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
                        ui.painter().text(rect.center(), Align2::CENTER_CENTER, e, FontId::proportional(13.0), Color32::from_rgb(200, 60, 50));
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

    // ---------- Tabelle ----------

    pub(in crate::app) fn open_table(&mut self) {
        let id = self.s.sel;
        let t = mindfrei_core::table::Table::of(&self.s.map.nodes[id]).unwrap_or_else(|| mindfrei_core::table::Table { cells: vec![vec![String::new(); 3]; 3], fmt: Default::default() });
        self.table_edit = Some(TableEdit { id, t, paste: String::new(), sel: (0, 0, 0, 0), color: "#ffecb3".into(), calc: 0, msg: String::new() });
    }

    pub(in crate::app) fn table_window(&mut self, ctx: &egui::Context) {
        use mindfrei_core::table::{calc_label, CALCS, MAX_COLS, MAX_ROWS};
        let Some(mut e) = self.table_edit.take() else { return };
        if !self.alive(e.id) || e.t.cells.is_empty() {
            return;
        }
        let k = Tok::of(self.theme());
        let mut done: Option<bool> = None;
        let mut open = true;
        let had = self.s.map.nodes[e.id].table.is_some();
        let mut picked: Option<colors_ui::Pick> = None;
        let r = super::super::dialog::Dialog::new(crate::i18n::tr("Tabelle"))
            .width(720.0)
            .resizable()
            .no_enter()
            // Esc schließt erst das Farbmenü bzw. das Fenster „Farben“, nicht gleich die Tabelle
            .passive(self.color_dlg.is_some() || egui::Popup::is_any_open(ctx))
            .button("OK", super::super::dialog::Role::Default)
            .button("Abbrechen", super::super::dialog::Role::Cancel)
            .button_if("Tabelle entfernen", super::super::dialog::Role::Aside, had)
            .show(ctx, |ui| {
                ui.label(RichText::new(crate::i18n::tr("Die erste Zeile ist die Kopfzeile. Klick wählt eine Zelle, Umschalt+Klick einen Bereich.")).color(k.dim).size(12.0));
                ui.add_space(4.0);
                let (r0, c0, r1, c1) = e.range();
                let mut result: Result<(), String> = Ok(());
                // Zeilen und Spalten
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(crate::i18n::tr("Zeilen und Spalten")).strong().size(12.0));
                    let rows_ok = e.t.rows() < MAX_ROWS;
                    let cols_ok = e.t.cols() < MAX_COLS;
                    if ui.add_enabled(rows_ok, egui::Button::new(crate::i18n::tr("Zeile darüber"))).clicked() {
                        result = e.t.insert_row(r0);
                        e.sel = (r0, c0, r0, c0);
                    }
                    if ui.add_enabled(rows_ok, egui::Button::new(crate::i18n::tr("Zeile darunter"))).clicked() {
                        result = e.t.insert_row(r1 + 1);
                        e.sel = (r1 + 1, c0, r1 + 1, c0);
                    }
                    if ui.add_enabled(cols_ok, egui::Button::new(crate::i18n::tr("Spalte links"))).clicked() {
                        result = e.t.insert_col(c0);
                        e.sel = (r0, c0, r0, c0);
                    }
                    if ui.add_enabled(cols_ok, egui::Button::new(crate::i18n::tr("Spalte rechts"))).clicked() {
                        result = e.t.insert_col(c1 + 1);
                        e.sel = (r0, c1 + 1, r0, c1 + 1);
                    }
                    if ui.add_enabled(e.t.rows() > 1, egui::Button::new(crate::i18n::tr("Zeile löschen"))).clicked() {
                        result = e.t.delete_row(r0);
                        e.sel = (r0.min(e.t.rows() - 1), c0, r0.min(e.t.rows() - 1), c0);
                    }
                    if ui.add_enabled(e.t.cols() > 1, egui::Button::new(crate::i18n::tr("Spalte löschen"))).clicked() {
                        result = e.t.delete_col(c0);
                        e.sel = (r0, c0.min(e.t.cols() - 1), r0, c0.min(e.t.cols() - 1));
                    }
                });
                // Zellen
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(crate::i18n::tr("Zellen")).strong().size(12.0));
                    let several = r1 > r0 || c1 > c0;
                    if ui.add_enabled(several, egui::Button::new(crate::i18n::tr("Verbinden"))).on_hover_text(crate::i18n::tr("Gewählte Zellen zu einer verbinden; die Texte kommen in die erste Zelle")).clicked() {
                        result = e.t.merge(r0, c0, r1 - r0 + 1, c1 - c0 + 1);
                        e.sel = (r0, c0, r0, c0);
                    }
                    let merged = e.t.fmt.merge_at(r0, c0).is_some();
                    if ui.add_enabled(merged, egui::Button::new(crate::i18n::tr("Teilen"))).on_hover_text(crate::i18n::tr("Verbundene Zelle wieder in einzelne Zellen teilen")).clicked() {
                        result = e.t.split(r0, c0);
                    }
                    if ui.add_enabled(e.t.cols() <= MAX_ROWS && e.t.rows() <= MAX_COLS, egui::Button::new(crate::i18n::tr("Zeilen ↔ Spalten"))).on_hover_text(crate::i18n::tr("Tabelle transponieren: Zeilen werden Spalten")).clicked() {
                        result = e.t.transpose();
                        e.sel = (c0, r0, c1, r1);
                    }
                    ui.separator();
                    ui.label(crate::i18n::tr("Zellfarbe"));
                    let cell = e.t.fmt.fill(r0, c0).map(String::from);
                    let w = colors_ui::wheel(ui, Some(crate::theme::parse_hex(cell.as_deref().unwrap_or(&e.color)).unwrap_or(Color32::GRAY)));
                    egui::Popup::menu(&w).show(|ui| {
                        if let Some(p) = self.color_grid(ui, cell.as_deref(), Default::default()) {
                            picked = Some(p);
                            ui.close();
                        }
                    });
                    if ui.button(crate::i18n::tr("Färben")).clicked() {
                        result = e.t.set_fill(r0, c0, r1 - r0 + 1, c1 - c0 + 1, Some(&e.color));
                    }
                    if ui.button(crate::i18n::tr("Keine Farbe")).clicked() {
                        result = e.t.set_fill(r0, c0, r1 - r0 + 1, c1 - c0 + 1, None);
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(crate::i18n::tr("Spaltenbreite")).strong().size(12.0));
                    let mut w = e.t.fmt.width(c0).unwrap_or(0.0);
                    let auto = w == 0.0;
                    let resp = ui.add(egui::DragValue::new(&mut w).range(0.0..=600.0).custom_formatter(|v, _| if v < 20.0 { crate::i18n::tr("automatisch").to_string() } else { format!("{v:.0} px") }));
                    if resp.changed() {
                        result = e.t.set_width(c0, (w >= 20.0).then_some(w));
                    }
                    if ui.add_enabled(!auto, egui::Button::new(crate::i18n::tr("Automatisch"))).clicked() {
                        result = e.t.set_width(c0, None);
                    }
                    ui.separator();
                    ui.label(RichText::new(crate::i18n::tr("Rechnen")).strong().size(12.0));
                    egui::ComboBox::from_id_salt("table_calc").selected_text(crate::i18n::tr(calc_label(CALCS[e.calc]))).show_ui(ui, |ui| {
                        for (i, f) in CALCS.iter().enumerate() {
                            ui.selectable_value(&mut e.calc, i, crate::i18n::tr(calc_label(f)));
                        }
                    });
                    let f = CALCS[e.calc];
                    let label = crate::i18n::tr(calc_label(f)).to_string();
                    if ui.button(crate::i18n::tr("Für Spalte")).on_hover_text(crate::i18n::tr("Ergebnis der gewählten Spalte in einer Zeile unten")).clicked() {
                        result = e.t.calc_into(f, Some(c0), None, None, &label).map(|(r, c, _)| e.sel = (r, c, r, c));
                    }
                    if ui.button(crate::i18n::tr("Für Zeile")).on_hover_text(crate::i18n::tr("Ergebnis der gewählten Zeile in einer Spalte rechts")).clicked() {
                        result = e.t.calc_into(f, None, Some(r0), None, &label).map(|(r, c, _)| e.sel = (r, c, r, c));
                    }
                });
                if let Err(m) = result {
                    e.msg = m;
                } else if ui.ctx().input(|i| i.pointer.any_click()) {
                    e.msg.clear();
                }
                if !e.msg.is_empty() {
                    ui.label(RichText::new(&e.msg).color(Color32::from_rgb(200, 60, 50)).size(12.0));
                }
                let rows = e.t.rows();
                let cols = e.t.cols();
                e.sel = (e.sel.0.min(rows - 1), e.sel.1.min(cols - 1), e.sel.2.min(rows - 1), e.sel.3.min(cols - 1));
                let (r0, c0, r1, c1) = e.range();
                ui.add_space(6.0);
                let shift = ui.ctx().input(|i| i.modifiers.shift);
                egui::ScrollArea::both().max_height(340.0).show(ui, |ui| {
                    // Zeilen von Hand statt Grid, damit verbundene Zellen über mehrere Spalten reichen
                    let gap = 4.0;
                    let widths: Vec<f32> = (0..cols).map(|c| e.t.fmt.width(c).map_or(110.0, |w| w.clamp(40.0, 260.0))).collect();
                    ui.spacing_mut().item_spacing = vec2(gap, gap);
                    for r in 0..rows {
                        ui.with_layout(egui::Layout::left_to_right(egui::Align::Min), |ui| {
                            for c in 0..cols {
                                let Some((rs, cs)) = e.t.fmt.span(r, c) else {
                                    // verdeckt: in derselben Zeile nimmt die verbundene Zelle den Platz, darunter ein Platzhalter
                                    if let Some(m) = e.t.fmt.merge_at(r, c).filter(|m| m.row != r && m.col == c) {
                                        let w: f32 = widths[c..(c + m.cols).min(cols)].iter().sum::<f32>() + gap * (m.cols.saturating_sub(1)) as f32;
                                        ui.add_sized([w, 22.0], egui::Label::new(RichText::new("↑").color(k.dim)));
                                    }
                                    continue;
                                };
                                let cs = cs.min(cols - c);
                                let w: f32 = widths[c..c + cs].iter().sum::<f32>() + gap * (cs - 1) as f32;
                                let selected = r >= r0 && r <= r1 && c >= c0 && c <= c1;
                                let mut te = egui::TextEdit::singleline(&mut e.t.cells[r][c]).desired_width(w);
                                if r == 0 {
                                    te = te.font(FontId::new(14.0, draw::ui_bold()));
                                }
                                // Zellfarbe auch bei gewählten Zellen zeigen, sonst sieht man „Färben“ erst
                                // nach einem Klick woanders; die Auswahl zeigt ein Rahmen
                                if let Some(f) = e.t.fmt.fill(r, c).and_then(crate::theme::parse_hex) {
                                    te = te.background_color(f.gamma_multiply(0.55));
                                } else if selected {
                                    te = te.background_color(k.accent_soft);
                                }
                                let resp = ui.add_sized([w, 22.0], te);
                                if selected {
                                    ui.painter().rect_stroke(resp.rect.expand(1.0), 3.0, egui::Stroke::new(2.0, k.accent), egui::StrokeKind::Outside);
                                }
                                if rs > 1 || cs > 1 {
                                    resp.clone().on_hover_text(crate::i18n::trf("Verbunden: {} × {} Zellen", &[&rs, &cs]));
                                }
                                if resp.gained_focus() || resp.clicked() {
                                    if shift {
                                        e.sel.2 = r;
                                        e.sel.3 = c;
                                    } else {
                                        e.sel = (r, c, r, c);
                                    }
                                }
                            }
                        });
                    }
                });
                ui.collapsing(crate::i18n::tr("Aus Tabellenkalkulation einfügen"), |ui| {
                    ui.label(RichText::new(crate::i18n::tr("Zellen hier einfügen (getrennt durch Tab, Semikolon oder Komma) – ersetzt die Tabelle.")).color(k.dim).size(12.0));
                    ui.add(egui::TextEdit::multiline(&mut e.paste).desired_rows(4).desired_width(600.0).font(egui::TextStyle::Monospace));
                    if ui.add_enabled(!e.paste.trim().is_empty(), egui::Button::new(crate::i18n::tr("Übernehmen in Tabelle"))).clicked() {
                        let sep = if e.paste.contains('\t') { '\t' } else if e.paste.contains(';') { ';' } else { ',' };
                        let rows: Vec<Vec<String>> = e.paste.lines().filter(|l| !l.trim().is_empty()).take(MAX_ROWS).map(|l| l.split(sep).take(MAX_COLS).map(|c| c.trim().trim_matches('"').to_string()).collect()).collect();
                        if let Some(norm) = crate::model::decode_table(&crate::model::encode_table(&rows)) {
                            e.t = mindfrei_core::table::Table { cells: norm, fmt: Default::default() };
                            e.sel = (0, 0, 0, 0);
                            e.paste.clear();
                        }
                    }
                });
            });
        match picked {
            Some(colors_ui::Pick::Color(c)) => e.fill(Some(&c)),
            Some(p) => {
                let start = e.t.fmt.fill(e.range().0, e.range().1).unwrap_or(&e.color).to_string();
                self.apply_pick(colors_ui::ColorTarget::Cells, Some(&start), p);
            }
            None => {}
        }
        if r.cancel {
            open = false;
        } else if r.is("OK") {
            done = Some(true);
        } else if r.is("Tabelle entfernen") {
            self.exec("node.table", json!({"id": e.id, "remove": true}));
            done = Some(false);
        }
        match done {
            Some(true) => {
                let (rows, cols) = (e.t.rows(), e.t.cols());
                e.t.fmt.fit(rows, cols);
                self.exec("node.table", json!({"id": e.id, "cells": e.t.cells, "format": e.t.fmt.encode()}));
            }
            Some(false) => {}
            None if open => self.table_edit = Some(e),
            None => {}
        }
    }
}
