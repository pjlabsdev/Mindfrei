//! Objekte im Punkt (Formel, Tabelle, Clipart), Seiten der Datei, Brainstorming und Kanban.
//!
//! Alles läuft über Engine-Befehle (node.formula, node.table, node.clipart, page.*,
//! brainstorm.idea, kanban.move); hier sind nur Fenster und Ansichten.

use super::draw;
use super::ribbon::Tok;
use super::*;
use egui::{RichText, Ui};
use serde_json::Value as Json;

/// Zustand der Brainstorming- und Kanban-Ansicht.
#[derive(Default)]
pub struct Board {
    /// gezogene Karte
    pub drag: Option<NodeId>,
    /// Karte im Bearbeiten: Punkt, Text, Fokus noch setzen
    pub edit: Option<(NodeId, String, bool)>,
    /// Eingabezeile im Brainstorming
    pub idea: String,
    /// Zielgruppe der nächsten Idee (Hauptast)
    pub group: Option<NodeId>,
    /// Name einer neuen Spalte/Gruppe, solange sie eingegeben wird
    pub new_col: Option<String>,
    /// Ende des Brainstorming-Timers (Zeit der Oberfläche in Sekunden)
    pub timer_end: Option<f64>,
    pub timer_min: u32,
    pub focus_idea: bool,
    /// Filter der Kanban-Karten (Text, Tag, Verantwortliche)
    pub filter: String,
}

/// Offenes Tabellenfenster: Tabelle (mit Gestaltung), gewählter Bereich, Einfügetext.
pub struct TableEdit {
    pub id: NodeId,
    pub t: mindfrei_core::table::Table,
    pub paste: String,
    /// Anker (Zeile, Spalte) und Ende (Zeile, Spalte) der Auswahl
    pub sel: (usize, usize, usize, usize),
    pub color: [u8; 3],
    /// gewählte Rechenart (Index in `CALCS`)
    pub calc: usize,
    /// letzte Fehlermeldung
    pub msg: String,
}

impl TableEdit {
    /// Gewählter Bereich (oben, links, unten, rechts), um verbundene Zellen erweitert.
    pub fn range(&self) -> (usize, usize, usize, usize) {
        let (mut r0, mut c0) = (self.sel.0.min(self.sel.2), self.sel.1.min(self.sel.3));
        let (mut r1, mut c1) = (self.sel.0.max(self.sel.2), self.sel.1.max(self.sel.3));
        loop {
            let mut grew = false;
            for m in &self.t.fmt.merges {
                let inter = m.row <= r1 && r0 < m.row + m.rows && m.col <= c1 && c0 < m.col + m.cols;
                if inter && (m.row < r0 || m.col < c0 || m.row + m.rows - 1 > r1 || m.col + m.cols - 1 > c1) {
                    r0 = r0.min(m.row);
                    c0 = c0.min(m.col);
                    r1 = r1.max(m.row + m.rows - 1);
                    c1 = c1.max(m.col + m.cols - 1);
                    grew = true;
                }
            }
            if !grew {
                return (r0, c0, r1, c1);
            }
        }
    }
}

/// Beispiele für das Formelfenster.
const FORMULA_SAMPLES: &[(&str, &str)] = &[
    ("Bruch", "\\frac{a}{b}"),
    ("Wurzel", "\\sqrt{x}"),
    ("Potenz", "x^{2}"),
    ("Index", "x_{i}"),
    ("Summe", "\\sum_{i=1}^{n} i"),
    ("Integral", "\\int_{0}^{1} f(x)\\,dx"),
    ("Pythagoras", "a^2 + b^2 = c^2"),
    ("Mitternacht", "x = \\frac{-b \\pm \\sqrt{b^2 - 4ac}}{2a}"),
    ("Griechisch", "\\alpha + \\beta \\leq \\pi"),
];

impl Mindfrei {
    fn alive(&self, id: NodeId) -> bool {
        id < self.s.map.nodes.len() && self.s.map.nodes[id].alive
    }

    // ---------- Formel ----------

    pub(super) fn open_formula(&mut self) {
        let id = self.s.sel;
        let tex = self.s.map.nodes[id].formula.clone().unwrap_or_default();
        self.formula_edit = Some((id, tex));
        self.obj_focus = true;
    }

    pub(super) fn formula_window(&mut self, ctx: &egui::Context) {
        let Some((id, mut tex)) = self.formula_edit.take() else { return };
        if !self.alive(id) {
            return;
        }
        let k = Tok::of(self.theme());
        let parsed = crate::formula::parse(&tex);
        let mut done: Option<bool> = None;
        let mut open = true;
        let had = self.s.map.nodes[id].formula.is_some();
        let r = super::dialog::Dialog::new(crate::i18n::tr("Formel"))
            .width(440.0)
            .no_enter()
            .button_if("OK", super::dialog::Role::Default, parsed.is_ok())
            .button("Abbrechen", super::dialog::Role::Cancel)
            .button_if("Formel entfernen", super::dialog::Role::Aside, had)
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

    pub(super) fn open_table(&mut self) {
        let id = self.s.sel;
        let t = mindfrei_core::table::Table::of(&self.s.map.nodes[id]).unwrap_or_else(|| mindfrei_core::table::Table { cells: vec![vec![String::new(); 3]; 3], fmt: Default::default() });
        self.table_edit = Some(TableEdit { id, t, paste: String::new(), sel: (0, 0, 0, 0), color: [255, 236, 179], calc: 0, msg: String::new() });
    }

    pub(super) fn table_window(&mut self, ctx: &egui::Context) {
        use mindfrei_core::table::{calc_label, CALCS, MAX_COLS, MAX_ROWS};
        let Some(mut e) = self.table_edit.take() else { return };
        if !self.alive(e.id) || e.t.cells.is_empty() {
            return;
        }
        let k = Tok::of(self.theme());
        let mut done: Option<bool> = None;
        let mut open = true;
        let had = self.s.map.nodes[e.id].table.is_some();
        let r = super::dialog::Dialog::new(crate::i18n::tr("Tabelle"))
            .width(720.0)
            .resizable()
            .no_enter()
            .button("OK", super::dialog::Role::Default)
            .button("Abbrechen", super::dialog::Role::Cancel)
            .button_if("Tabelle entfernen", super::dialog::Role::Aside, had)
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
                    egui::color_picker::color_edit_button_srgb(ui, &mut e.color);
                    if ui.button(crate::i18n::tr("Färben")).clicked() {
                        let hex = format!("#{:02x}{:02x}{:02x}", e.color[0], e.color[1], e.color[2]);
                        result = e.t.set_fill(r0, c0, r1 - r0 + 1, c1 - c0 + 1, Some(&hex));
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
                                if selected {
                                    te = te.background_color(k.accent_soft);
                                } else if let Some(f) = e.t.fmt.fill(r, c).and_then(crate::theme::parse_hex) {
                                    te = te.background_color(f.gamma_multiply(0.55));
                                }
                                let resp = ui.add_sized([w, 22.0], te);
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

    // ---------- Seiten ----------

    /// Seitenreiter in der Statusleiste: Klick wechselt, Doppelklick benennt um, Rechtsklick für mehr.
    pub(super) fn page_tabs(&mut self, ui: &mut Ui, k: &Tok) {
        let titles = self.s.map.page_titles();
        let cur = self.s.map.page_index;
        let mut action: Option<(&str, serde_json::Value)> = None;
        for (i, title) in titles.iter().enumerate() {
            if let Some((ri, name)) = &mut self.page_rename {
                if *ri == i {
                    let r = ui.add(egui::TextEdit::singleline(name).desired_width(110.0).font(FontId::proportional(12.5)));
                    r.request_focus();
                    let enter = ui.input(|inp| inp.key_pressed(Key::Enter));
                    let esc = ui.input(|inp| inp.key_pressed(Key::Escape));
                    if esc {
                        self.page_rename = None;
                    } else if enter || r.lost_focus() {
                        action = Some(("page.rename", json!({"index": i, "title": name.clone()})));
                        self.page_rename = None;
                    }
                    continue;
                }
            }
            let on = i == cur;
            let g = ui.painter().layout_no_wrap(crate::i18n::tr_dyn(title), FontId::proportional(12.5), if on { k.text } else { k.dim });
            let (r, resp) = ui.allocate_exact_size(vec2(g.size().x + 18.0, 20.0), Sense::click());
            if on {
                ui.painter().rect_filled(r, 4.0, k.card);
                ui.painter().rect_stroke(r, 4.0, Stroke::new(1.0, k.border), egui::StrokeKind::Inside);
                ui.painter().line_segment([pos2(r.left() + 5.0, r.bottom() - 1.5), pos2(r.right() - 5.0, r.bottom() - 1.5)], Stroke::new(2.0, k.accent));
            } else if resp.hovered() {
                ui.painter().rect_filled(r, 4.0, k.hover);
            }
            ui.painter().galley(pos2(r.left() + 9.0, r.center().y - g.size().y / 2.0), g, k.text);
            if resp.double_clicked() {
                self.page_rename = Some((i, title.clone()));
            } else if resp.clicked() && !on {
                action = Some(("page.switch", json!({"index": i})));
            }
            resp.on_hover_text(crate::i18n::tr("Klick: Seite zeigen · Doppelklick: umbenennen · Rechtsklick: mehr")).context_menu(|ui| {
                if ui.button(crate::i18n::tr("Umbenennen")).clicked() {
                    self.page_rename = Some((i, title.clone()));
                    ui.close();
                }
                if ui.button(crate::i18n::tr("Seite kopieren")).clicked() {
                    if i != cur {
                        let _ = self.s.execute("page.switch", json!({"index": i}));
                    }
                    action = Some(("page.add", json!({"copy": true, "title": crate::i18n::trf("{} (Kopie)", &[&title])})));
                    ui.close();
                }
                if ui.add_enabled(i == cur && cur > 0, egui::Button::new(crate::i18n::tr("Nach links"))).clicked() {
                    action = Some(("page.move", json!({"to": cur - 1})));
                    ui.close();
                }
                if ui.add_enabled(i == cur && cur + 1 < titles.len(), egui::Button::new(crate::i18n::tr("Nach rechts"))).clicked() {
                    action = Some(("page.move", json!({"to": cur + 1})));
                    ui.close();
                }
                ui.separator();
                if ui.add_enabled(titles.len() > 1, egui::Button::new(crate::i18n::tr("Seite löschen"))).clicked() {
                    action = Some(("page.delete", json!({"index": i})));
                    ui.close();
                }
            });
        }
        let (r, resp) = ui.allocate_exact_size(vec2(20.0, 20.0), Sense::click());
        if resp.hovered() {
            ui.painter().rect_filled(r, 4.0, k.hover);
        }
        ui.painter().text(r.center(), Align2::CENTER_CENTER, "+", FontId::proportional(15.0), k.dim);
        if resp.on_hover_text(crate::i18n::tr("Neue Seite")).clicked() {
            action = Some(("page.add", json!({})));
        }
        if let Some((cmd, p)) = action {
            self.run_page(cmd, p);
        }
    }

    pub(super) fn run_page(&mut self, cmd: &str, p: serde_json::Value) {
        self.commit_edit();
        let before = self.s.map.page_index;
        if self.exec(cmd, p).is_some() && (cmd != "page.rename") && (cmd != "page.move" || before != self.s.map.page_index) {
            let view = self.view;
            self.after_document_change();
            self.view = view;
            self.board = Board::default();
        }
    }

    // ---------- Brainstorming und Kanban ----------

    pub(super) fn brainstorm_view(&mut self, ui: &mut Ui) {
        self.board_view(ui, true);
    }

    pub(super) fn kanban_view(&mut self, ui: &mut Ui) {
        self.board_view(ui, false);
    }

    fn board_view(&mut self, ui: &mut Ui, brainstorm: bool) {
        let t = self.theme().clone();
        let k = Tok::of(&t);
        let root = self.s.map.root;
        if self.board.group.is_some_and(|g| !self.alive(g) || self.s.map.nodes[g].parent != Some(root)) {
            self.board.group = None;
        }
        if self.board.drag.is_some_and(|d| !self.alive(d)) {
            self.board.drag = None;
        }
        if self.board.edit.as_ref().is_some_and(|e| !self.alive(e.0)) {
            self.board.edit = None;
        }
        let cols: Vec<NodeId> = self.s.map.nodes[root].children.clone();
        let mut act: Vec<(&'static str, serde_json::Value)> = Vec::new();
        let mut select: Option<NodeId> = None;
        egui::Frame::NONE.fill(k.window).inner_margin(egui::Margin::same(14)).show(ui, |ui| {
            ui.set_min_size(ui.available_size());
            // Kopf
            ui.horizontal(|ui| {
                ui.label(RichText::new(self.s.map.nodes[root].text.clone()).size(20.0).strong().color(k.text));
                ui.add_space(12.0);
                let hint = if brainstorm { "Ideen sammeln: Text eingeben, Enter. Karten in Gruppen ziehen." } else { "Spalten = Hauptäste, Karten = ihre Unterpunkte. Karten zwischen Spalten ziehen." };
                ui.label(RichText::new(crate::i18n::tr(hint)).size(12.5).color(k.dim));
                if !brainstorm {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.menu_button(crate::i18n::tr("Sortieren"), |ui| {
                            for (by, label) in [("text", "Nach Name"), ("due", "Nach Termin"), ("priority", "Nach Priorität"), ("progress", "Nach Fortschritt")] {
                                if ui.button(crate::i18n::tr(label)).clicked() {
                                    act.push(("kanban.sort", json!({"by": by})));
                                    ui.close();
                                }
                            }
                        });
                        ui.add(egui::TextEdit::singleline(&mut self.board.filter).hint_text(crate::i18n::tr("Karten filtern …")).desired_width(200.0));
                    });
                }
            });
            ui.add_space(8.0);
            if brainstorm {
                ui.horizontal(|ui| {
                    let r = ui.add(egui::TextEdit::singleline(&mut self.board.idea).hint_text(crate::i18n::tr("Neue Idee …")).desired_width(360.0).font(FontId::proportional(16.0)));
                    if self.board.focus_idea {
                        r.request_focus();
                        self.board.focus_idea = false;
                    }
                    let enter = r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                    if (enter || ui.button(crate::i18n::tr("Hinzufügen")).clicked()) && !self.board.idea.trim().is_empty() {
                        let group = self.board.group.map(|g| json!(g)).unwrap_or(Json::Null);
                        act.push(("brainstorm.idea", json!({"text": self.board.idea.trim(), "group": group})));
                        self.board.idea.clear();
                        self.board.focus_idea = true;
                    }
                    ui.label(RichText::new(crate::i18n::tr("in")).color(k.dim));
                    let name = |g: Option<NodeId>| g.map(|g| self.s.map.nodes[g].text.clone()).unwrap_or_else(|| crate::i18n::tr("Ideen").to_string());
                    let mut g = self.board.group;
                    egui::ComboBox::from_id_salt("idea_group").selected_text(name(g)).width(160.0).show_ui(ui, |ui| {
                        ui.selectable_value(&mut g, None, crate::i18n::tr("Ideen"));
                        for &c in &cols {
                            ui.selectable_value(&mut g, Some(c), self.s.map.nodes[c].text.clone());
                        }
                    });
                    self.board.group = g;
                    ui.add_space(18.0);
                    // Timer
                    let now = ui.input(|i| i.time);
                    match self.board.timer_end {
                        Some(end) if end > now => {
                            let left = (end - now).ceil() as u64;
                            ui.label(RichText::new(format!("{}:{:02}", left / 60, left % 60)).size(16.0).color(k.accent).monospace());
                            if ui.button(crate::i18n::tr("Stopp")).clicked() {
                                self.board.timer_end = None;
                            }
                            ui.ctx().request_repaint_after(std::time::Duration::from_millis(250));
                        }
                        Some(_) => {
                            ui.label(RichText::new(crate::i18n::tr("Zeit ist um")).size(15.0).color(Color32::from_rgb(210, 80, 50)));
                            if ui.button(crate::i18n::tr("OK")).clicked() {
                                self.board.timer_end = None;
                            }
                        }
                        None => {
                            if self.board.timer_min == 0 {
                                self.board.timer_min = 10;
                            }
                            ui.add(egui::DragValue::new(&mut self.board.timer_min).range(1..=120).suffix(" min"));
                            if ui.button(crate::i18n::tr("Timer starten")).clicked() {
                                self.board.timer_end = Some(now + self.board.timer_min as f64 * 60.0);
                            }
                        }
                    }
                });
                ui.add_space(10.0);
            }
            // Spalten
            let col_w = if brainstorm { 220.0 } else { 260.0 };
            let pointer = ui.input(|i| i.pointer.interact_pos());
            let released = ui.input(|i| i.pointer.any_released());
            let mut drop_target: Option<(NodeId, usize)> = None;
            egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing = vec2(12.0, 8.0);
                    for &c in &cols {
                        let col = draw::branch_color(&self.s.map, &t, c);
                        let cards: Vec<NodeId> = self.s.map.nodes[c].children.clone();
                        let frame = egui::Frame::new().fill(k.card).stroke(Stroke::new(1.0, k.border)).corner_radius(10).inner_margin(egui::Margin::same(10));
                        let fr = frame.show(ui, |ui| ui.vertical(|ui| {
                            ui.set_width(col_w);
                            ui.set_min_height(120.0);
                            // Spaltenkopf
                            let (hr, hresp) = ui.allocate_exact_size(vec2(col_w, 26.0), Sense::click());
                            ui.painter().rect_filled(Rect::from_min_size(hr.min, vec2(4.0, hr.height())), 2.0, col);
                            let editing_head = self.board.edit.as_ref().is_some_and(|e| e.0 == c);
                            if !editing_head {
                                let title = self.s.map.nodes[c].text.clone();
                                ui.painter().text(pos2(hr.left() + 12.0, hr.center().y), Align2::LEFT_CENTER, &title, FontId::new(15.0, draw::ui_bold()), k.text);
                                ui.painter().text(pos2(hr.right() - 4.0, hr.center().y), Align2::RIGHT_CENTER, cards.len().to_string(), FontId::proportional(12.5), k.dim);
                            }
                            if hresp.clicked() {
                                select = Some(c);
                            }
                            if hresp.double_clicked() {
                                self.board.edit = Some((c, self.s.map.nodes[c].text.clone(), true));
                            }
                            if editing_head {
                                self.card_editor(ui, hr, &mut act);
                            }
                            ui.add_space(4.0);
                            // (Mitte der Karte, Platz in der Spalte) – gefilterte Karten fehlen
                            let mut slots: Vec<(f32, usize)> = Vec::new();
                            let filter = if brainstorm { String::new() } else { self.board.filter.trim().to_lowercase() };
                            for (i, &id) in cards.iter().enumerate() {
                                if !filter.is_empty() && !card_matches(&self.s.map.nodes[id], &filter) {
                                    continue;
                                }
                                let r = self.card(ui, &k, &t, id, col, col_w, brainstorm, &mut act, &mut select);
                                slots.push((r.center().y, i));
                            }
                            // Karte hinzufügen
                            ui.add_space(2.0);
                            if ui.add(egui::Button::new(RichText::new(crate::i18n::tr(if brainstorm { "+ Idee" } else { "+ Karte" })).color(k.dim)).frame(false)).clicked() {
                                act.push(("node.addChild", json!({"id": c, "text": crate::i18n::tr(if brainstorm { "Neue Idee" } else { "Neue Karte" })})));
                                act.push(("@edit-last", Json::Null));
                            }
                            slots
                        }).inner);
                        let rect = fr.response.rect;
                        if let (Some(d), Some(p)) = (self.board.drag, pointer) {
                            if rect.contains(p) && d != c {
                                let slots = &fr.inner;
                                let n = self.s.map.nodes[c].children.len();
                                let idx = slots.iter().find(|s| s.0 >= p.y).map_or(n, |s| s.1);
                                drop_target = Some((c, idx));
                                ui.painter().rect_stroke(rect, 10.0, Stroke::new(2.0, k.accent), egui::StrokeKind::Outside);
                            }
                        }
                    }
                    // neue Spalte
                    ui.vertical(|ui| {
                        ui.set_width(col_w * 0.8);
                        if let Some(name) = &mut self.board.new_col {
                            let r = ui.add(egui::TextEdit::singleline(name).hint_text(crate::i18n::tr("Name")).desired_width(col_w * 0.8));
                            r.request_focus();
                            if ui.input(|i| i.key_pressed(Key::Escape)) {
                                self.board.new_col = None;
                            } else if r.lost_focus() {
                                if !name.trim().is_empty() {
                                    act.push(("node.addMain", json!({"text": name.trim()})));
                                }
                                self.board.new_col = None;
                            }
                        } else if ui.button(crate::i18n::tr(if brainstorm { "+ Gruppe" } else { "+ Spalte" })).clicked() {
                            self.board.new_col = Some(String::new());
                        }
                    });
                });
            });
            // Ziehen beenden
            if let Some(d) = self.board.drag {
                if let Some(p) = pointer {
                    let label = self.s.map.nodes[d].text.clone();
                    let layer = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("board_drag")));
                    let g = layer.layout(label, FontId::proportional(14.0), k.text, col_w - 24.0);
                    let r = Rect::from_min_size(p + vec2(8.0, 8.0), g.size() + vec2(20.0, 16.0));
                    layer.rect_filled(r, 8.0, k.card);
                    layer.rect_stroke(r, 8.0, Stroke::new(1.5, k.accent), egui::StrokeKind::Inside);
                    layer.galley(r.min + vec2(10.0, 8.0), g, k.text);
                }
                if released {
                    if let Some((c, idx)) = drop_target {
                        // Platz in der Zielspalte: ohne die Karte selbst zählen
                        let same = self.s.map.nodes[d].parent == Some(c);
                        let mut i = idx;
                        if same {
                            let pos = self.s.map.nodes[c].children.iter().position(|&x| x == d).unwrap_or(0);
                            if pos < i {
                                i -= 1;
                            }
                        }
                        act.push(("kanban.move", json!({"id": d, "column": c, "index": i})));
                    }
                    self.board.drag = None;
                }
            }
        });
        if let Some(id) = select {
            self.s.sel = id;
            self.multi.clear();
        }
        let mut last: Option<NodeId> = None;
        for (cmd, p) in act {
            if cmd == "@edit-last" {
                if let Some(id) = last {
                    self.board.edit = Some((id, String::new(), true));
                    self.s.sel = id;
                }
                continue;
            }
            if let Some(v) = self.exec(cmd, p) {
                last = v.get("id").and_then(Json::as_u64).map(|x| x as usize);
            }
        }
    }

    /// Eine Karte zeichnen; gibt ihr Rechteck zurück.
    #[allow(clippy::too_many_arguments)]
    fn card(&mut self, ui: &mut Ui, k: &Tok, t: &Theme, id: NodeId, col: Color32, w: f32, sticky: bool, act: &mut Vec<(&'static str, serde_json::Value)>, select: &mut Option<NodeId>) -> Rect {
        let n = self.s.map.nodes[id].clone();
        let inner = w - 20.0;
        let editing = self.board.edit.as_ref().is_some_and(|e| e.0 == id);
        let g = ui.painter().layout(if n.text.is_empty() { " ".into() } else { n.text.clone() }, FontId::proportional(14.0), k.text, inner);
        let progress = n.attr(crate::model::TASK_PROGRESS).and_then(|v| v.trim_end_matches('%').trim().parse::<f32>().ok());
        let owner = n.attr(crate::model::TASK_OWNER).map(str::to_string).filter(|s| !s.is_empty());
        let end = n.attr(crate::model::TASK_END).map(str::to_string).filter(|s| !s.is_empty());
        let tags = n.tags();
        let icons = draw::icons_of(&self.s.map, id);
        let mut h = g.size().y + 18.0;
        let meta = !sticky && (owner.is_some() || end.is_some() || !n.children.is_empty() || !n.note.is_empty() || n.formula.is_some() || n.table.is_some() || n.image.is_some());
        if !icons.is_empty() {
            h += 20.0;
        }
        if meta {
            h += 18.0;
        }
        if !tags.is_empty() && !sticky {
            h += 20.0;
        }
        if progress.is_some() && !sticky {
            h += 10.0;
        }
        if editing {
            h = h.max(64.0);
        }
        let (r, resp) = ui.allocate_exact_size(vec2(w, h), Sense::click_and_drag());
        let p = ui.painter();
        let sel = self.s.sel == id;
        let dragging = self.board.drag == Some(id);
        let fill = if sticky {
            // Haftnotiz in der Farbe der Gruppe, aufgehellt
            let a = if k.dark { 0.30 } else { 0.22 };
            let base = if k.dark { Color32::from_gray(40) } else { Color32::WHITE };
            lerp_color(base, col, a)
        } else if k.dark {
            Color32::from_gray(48)
        } else {
            Color32::WHITE
        };
        if !dragging {
            p.rect_filled(r.translate(vec2(0.0, 1.5)), 8.0, Color32::from_black_alpha(if k.dark { 60 } else { 18 }));
        }
        p.rect_filled(r, 8.0, if dragging { fill.gamma_multiply(0.4) } else { fill });
        p.rect_stroke(r, 8.0, Stroke::new(if sel { 2.0 } else { 1.0 }, if sel { k.accent } else { k.border }), egui::StrokeKind::Inside);
        if !sticky {
            p.rect_filled(Rect::from_min_size(r.min + vec2(0.0, 6.0), vec2(3.0, r.height() - 12.0)), 1.5, col);
        }
        let mut y = r.top() + 9.0;
        if !icons.is_empty() {
            let mut x = r.left() + 18.0;
            for ic in &icons {
                draw::paint_icon(&mut draw::EguiPen { painter: p }, ic, pos2(x, y + 8.0), 15.0);
                x += 19.0;
            }
            y += 20.0;
        }
        let text_rect = Rect::from_min_size(pos2(r.left() + 10.0, y), vec2(inner, g.size().y.max(20.0)));
        if !editing {
            p.galley(text_rect.min, g, k.text);
        }
        y += text_rect.height() + 4.0;
        if !tags.is_empty() && !sticky {
            let mut x = r.left() + 10.0;
            for tag in &tags {
                let tg = p.layout_no_wrap(tag.clone(), FontId::proportional(11.5), k.text);
                let tr = Rect::from_min_size(pos2(x, y), tg.size() + vec2(10.0, 4.0));
                if tr.right() > r.right() - 8.0 {
                    break;
                }
                p.rect_filled(tr, 8.0, k.accent_soft);
                p.galley(tr.min + vec2(5.0, 2.0), tg, k.text);
                x = tr.right() + 4.0;
            }
            y += 20.0;
        }
        if meta {
            let mut parts = Vec::new();
            if let Some(o) = &owner {
                parts.push(o.clone());
            }
            if let Some(e) = &end {
                parts.push(crate::i18n::trf("bis {}", &[e]));
            }
            if !n.children.is_empty() {
                parts.push(crate::i18n::trf("{} Unterpunkte", &[&n.children.len()]));
            }
            if !n.note.is_empty() {
                parts.push(crate::i18n::tr("Notiz").to_string());
            }
            if n.formula.is_some() {
                parts.push(crate::i18n::tr("Formel").to_string());
            }
            if n.table.is_some() {
                parts.push(crate::i18n::tr("Tabelle").to_string());
            }
            if n.image.is_some() {
                parts.push(crate::i18n::tr("Bild").to_string());
            }
            p.text(pos2(r.left() + 10.0, y + 7.0), Align2::LEFT_CENTER, parts.join(" · "), FontId::proportional(11.5), k.dim);
            y += 18.0;
        }
        if let (Some(pr), false) = (progress, sticky) {
            let bar = Rect::from_min_size(pos2(r.left() + 10.0, y + 2.0), vec2(inner, 4.0));
            p.rect_filled(bar, 2.0, k.hover);
            p.rect_filled(Rect::from_min_size(bar.min, vec2(inner * (pr / 100.0).clamp(0.0, 1.0), 4.0)), 2.0, if pr >= 100.0 { Color32::from_rgb(60, 170, 90) } else { k.accent });
        }
        let _ = t;
        if editing {
            self.card_editor(ui, Rect::from_min_size(pos2(r.left() + 6.0, r.top() + 6.0), vec2(w - 12.0, r.height() - 12.0)), act);
        } else {
            if resp.drag_started() && self.board.edit.is_none() {
                self.board.drag = Some(id);
            }
            if resp.double_clicked() {
                self.board.edit = Some((id, n.text.clone(), true));
            } else if resp.clicked() {
                *select = Some(id);
            }
            resp.context_menu(|ui| {
                if ui.button(crate::i18n::tr("Bearbeiten")).clicked() {
                    self.board.edit = Some((id, n.text.clone(), true));
                    ui.close();
                }
                if ui.button(crate::i18n::tr("Auf der Map zeigen")).clicked() {
                    *select = Some(id);
                    self.view = View::Map;
                    self.center_on = Some(id);
                    ui.close();
                }
                ui.separator();
                if ui.button(crate::i18n::tr("Löschen")).clicked() {
                    act.push(("node.delete", json!({"id": id})));
                    ui.close();
                }
            });
        }
        r
    }

    /// Textfeld über einer Karte oder einem Spaltenkopf.
    fn card_editor(&mut self, ui: &mut Ui, r: Rect, act: &mut Vec<(&'static str, serde_json::Value)>) {
        let Some((id, text, focus)) = &mut self.board.edit else { return };
        let enter = ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter));
        let esc = ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
        let out = ui.put(r, egui::TextEdit::multiline(text).desired_width(r.width()).font(FontId::proportional(14.0)));
        if *focus {
            out.request_focus();
            *focus = false;
        }
        if esc {
            self.board.edit = None;
        } else if enter || out.lost_focus() {
            let t = text.trim().to_string();
            let id = *id;
            if !t.is_empty() && t != self.s.map.nodes[id].text {
                act.push(("node.edit", json!({"id": id, "newText": t})));
            }
            self.board.edit = None;
        }
    }
}

fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}

/// Karte passt zum Filter: Text, Notiz, Tags oder Attribute enthalten den Suchtext (klein geschrieben).
fn card_matches(n: &crate::model::Node, filter: &str) -> bool {
    n.text.to_lowercase().contains(filter)
        || n.note.to_lowercase().contains(filter)
        || n.attributes.iter().any(|(k, v)| k.to_lowercase().contains(filter) || v.to_lowercase().contains(filter))
}
