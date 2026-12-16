//! Objekte im Punkt (Formel, Tabelle, Clipart), Seiten der Datei, Brainstorming und Kanban.
//!
//! Alles läuft über Engine-Befehle (node.formula, node.table, node.clipart, page.*,
//! brainstorm.idea, kanban.move); hier sind nur Fenster und Ansichten.

use super::draw;
use super::views::fit_line;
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

/// Nur explizites Abbrechen oder Esc verwirft den Entwurf. Die Aktionen
/// bleiben außerhalb des scrollbaren Inhalts auch im kleinen Fenster sichtbar.
fn object_dialog(ctx: &egui::Context, k: &Tok, title: &str, width: f32, error: Option<&str>,
    body: impl FnOnce(&mut Ui) -> bool, remove: Option<&str>) -> Option<Decision> {
    if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
        return Some(Decision::Cancel);
    }
    let screen = ctx.content_rect();
    let mut choice = None;
    egui::Modal::new(egui::Id::unique(("object_editor", title))).frame(dialog_frame(ctx, k)).show(ctx, |ui| {
        ui.set_width((screen.width() - 80.0).clamp(240.0, width));
        ui.label(RichText::new(crate::i18n::tr(title)).font(FontId::new(20.0, family(true))).color(k.text));
        ui.separator();
        ui.spacing_mut().scroll = egui::style::ScrollStyle::solid();
        let height = (screen.height() - if error.is_some() { 222.0 } else { 180.0 }).max(64.0);
        let valid = egui::ScrollArea::vertical().max_height(height).auto_shrink([false, true]).show(ui, body).inner;
        if let Some(message) = error {
            let color = if k.dark { Color32::from_rgb(255, 153, 153) } else { Color32::from_rgb(164, 38, 44) };
            ui.add(egui::Label::new(RichText::new(message).color(color)).truncate()).on_hover_text(message);
        }
        ui.separator();
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            if ui.add_enabled(valid, primary_button("Übernehmen", k)).clicked() {
                choice = Some(Decision::Accept);
            }
            if ui.add(egui::Button::new(crate::i18n::tr("Abbrechen")).min_size(vec2(112.0, 32.0))).clicked() {
                choice = Some(Decision::Cancel);
            }
            if let Some(label) = remove {
                if ui.button(crate::i18n::tr(label)).clicked() {
                    choice = Some(Decision::Discard);
                }
            }
        });
    });
    choice
}

impl Mindfrei {
    fn alive(&self, id: NodeId) -> bool {
        id < self.s.map.nodes.len() && self.s.map.nodes[id].alive
    }

    // ---------- Formel ----------

    pub(super) fn open_formula(&mut self) {
        let id = self.s.sel;
        let tex = self.s.map.nodes[id].formula.clone().unwrap_or_default();
        self.dialog_error = None;
        self.formula_edit = Some((id, tex));
        self.obj_focus = true;
    }

    pub(super) fn formula_window(&mut self, ctx: &egui::Context) {
        let Some((id, mut tex)) = self.formula_edit.take() else { return };
        if !self.alive(id) {
            self.dialog_error = None;
            return;
        }
        let k = Tok::of(self.theme());
        let remove = self.s.map.nodes[id].formula.is_some().then_some("Formel entfernen");
        let done = object_dialog(
            ctx, &k, "Formel", 500.0, self.dialog_error.as_deref(), |ui| {
                ui.label(RichText::new(crate::i18n::tr("TeX-Schreibweise, z. B. \\frac{a}{b}, x^2, \\sqrt{2}, \\sum_{i=1}^{n}")).color(k.dim).size(12.0));
                ui.add_space(4.0);
                let r = egui::ScrollArea::vertical().id_salt("formula_source").max_height(90.0).show(ui, |ui| {
                    ui.add(egui::TextEdit::multiline(&mut tex).font(egui::TextStyle::Monospace).desired_rows(3).desired_width(f32::INFINITY))
                }).inner;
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
                let parsed = crate::formula::parse(&tex);
                let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 110.0), Sense::hover());
                ui.painter().rect_filled(rect, 6.0, if k.dark { Color32::from_gray(30) } else { Color32::WHITE });
                ui.painter().rect_stroke(rect, 6.0, Stroke::new(1.0, k.border), egui::StrokeKind::Inside);
                match &parsed {
                    Ok(m) if !tex.trim().is_empty() => {
                        let painter = ui.painter().with_clip_rect(rect);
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
                        let color = if k.dark { Color32::from_rgb(255, 153, 153) } else { Color32::from_rgb(164, 38, 44) };
                        let msg = ui.painter().layout(crate::i18n::tr_dyn(e), FontId::proportional(13.0), color, rect.width() - 16.0);
                        ui.painter().with_clip_rect(rect).galley(rect.center() - msg.size() / 2.0, msg, color);
                    }
                }
                parsed.is_ok()
            }, remove,
        );
        match done {
            Some(Decision::Accept | Decision::Discard) => {
                let v = if done == Some(Decision::Discard) || tex.trim().is_empty() { Json::Null } else { json!(tex) };
                if self.exec("node.formula", json!({"id": id, "tex": v})).is_none() {
                    self.dialog_error = Some(crate::i18n::tr_dyn(&self.status));
                    self.formula_edit = Some((id, tex));
                    return;
                }
            }
            Some(Decision::Cancel) => {}
            None => {
                self.formula_edit = Some((id, tex));
                return;
            }
        }
        self.dialog_error = None;
    }

    // ---------- Tabelle ----------

    pub(super) fn open_table(&mut self) {
        let id = self.s.sel;
        let t = self.s.map.nodes[id].table.clone().unwrap_or_else(|| vec![vec![String::new(); 3]; 3]);
        self.dialog_error = None;
        self.table_edit = Some((id, t, String::new()));
    }

    pub(super) fn table_window(&mut self, ctx: &egui::Context) {
        let Some((id, mut t, mut paste)) = self.table_edit.take() else { return };
        if !self.alive(id) || t.is_empty() {
            self.dialog_error = None;
            return;
        }
        let k = Tok::of(self.theme());
        let remove = self.s.map.nodes[id].table.is_some().then_some("Tabelle entfernen");
        let error = self.dialog_error.clone();
        let done = object_dialog(
            ctx, &k, "Tabelle", 620.0, error.as_deref(), |ui| {
                ui.label(RichText::new(crate::i18n::tr("Die erste Zeile ist die Kopfzeile. Text aus einer Tabellenkalkulation lässt sich einfügen.")).color(k.dim).size(12.0));
                ui.add_space(6.0);
                let cols = t[0].len();
                let mut del_row = None;
                let mut del_col = None;
                egui::ScrollArea::both().id_salt("cells").max_height((ctx.content_rect().height() - 300.0).clamp(85.0, 360.0)).show(ui, |ui| {
                    egui::Grid::new("table_grid").spacing(vec2(4.0, 4.0)).show(ui, |ui| {
                        ui.label("");
                        for c in 0..cols {
                            if ui.add_enabled(cols > 1, egui::Button::new("×").small()).on_hover_text(crate::i18n::tr("Spalte löschen")).clicked() {
                                del_col = Some(c);
                            }
                        }
                        ui.end_row();
                        let can_delete = t.len() > 1;
                        for (r, row) in t.iter_mut().enumerate() {
                            if ui.add_enabled(can_delete, egui::Button::new("×").small()).on_hover_text(crate::i18n::tr("Zeile löschen")).clicked() {
                                del_row = Some(r);
                            }
                            for cell in row.iter_mut() {
                                let mut te = egui::TextEdit::singleline(cell).desired_width(110.0);
                                if r == 0 {
                                    te = te.font(FontId::new(14.0, family(true)));
                                }
                                ui.add_sized([110.0, 22.0], te);
                            }
                            ui.end_row();
                        }
                    });
                });
                if let Some(r) = del_row {
                    if t.len() > 1 {
                        t.remove(r);
                    }
                }
                if let Some(c) = del_col {
                    for row in &mut t {
                        if c < row.len() {
                            row.remove(c);
                        }
                    }
                }
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ui.add_enabled(t.len() < 50, egui::Button::new(crate::i18n::tr("+ Zeile"))).clicked() {
                        let n = t[0].len();
                        t.push(vec![String::new(); n]);
                    }
                    if ui.add_enabled(t[0].len() < 20, egui::Button::new(crate::i18n::tr("+ Spalte"))).clicked() {
                        for row in &mut t {
                            row.push(String::new());
                        }
                    }
                });
                egui::CollapsingHeader::new(crate::i18n::tr("Aus Tabellenkalkulation einfügen"))
                    .open((!paste.trim().is_empty()).then_some(true)).show(ui, |ui| {
                    ui.label(RichText::new(crate::i18n::tr("Zellen hier einfügen (getrennt durch Tab, Semikolon oder Komma) – ersetzt die Tabelle.")).color(k.dim).size(12.0));
                    egui::ScrollArea::vertical().id_salt("paste_source").max_height(86.0).show(ui, |ui| {
                        if ui.add(egui::TextEdit::multiline(&mut paste).desired_rows(3).desired_width(f32::INFINITY).font(egui::TextStyle::Monospace)).changed() {
                            self.dialog_error = None;
                        }
                    });
                    if ui.add_enabled(!paste.trim().is_empty(), egui::Button::new(crate::i18n::tr("Übernehmen in Tabelle"))).clicked() {
                        match crate::model::parse_table(&paste) {
                            Ok(rows) => {
                                t = rows;
                                paste.clear();
                                self.dialog_error = None;
                            }
                            Err(e) => self.dialog_error = Some(crate::i18n::tr(&e).into()),
                        }
                    }
                });
                paste.trim().is_empty()
            }, remove,
        );
        match done {
            Some(Decision::Accept | Decision::Discard) => {
                let params = if done == Some(Decision::Discard) { json!({"id": id, "remove": true}) } else { json!({"id": id, "cells": t}) };
                if self.exec("node.table", params).is_none() {
                    self.dialog_error = Some(crate::i18n::tr_dyn(&self.status));
                    self.table_edit = Some((id, t, paste));
                    return;
                }
            }
            Some(Decision::Cancel) => {}
            None => {
                self.table_edit = Some((id, t, paste));
                return;
            }
        }
        self.dialog_error = None;
    }

    // ---------- Seiten ----------

    /// Seitenreiter in der Statusleiste: Klick wechselt, Doppelklick benennt um, Rechtsklick für mehr.
    pub(super) fn page_tabs(&mut self, ui: &mut Ui, k: &Tok) {
        let titles = self.s.map.page_titles();
        let cur = self.s.map.page_index;
        let mut action: Option<(&str, serde_json::Value)> = None;
        let mut start_rename = None;
        let mut finish = false;
        for (i, title) in titles.iter().enumerate() {
            if let Some((ri, name)) = &mut self.page_rename {
                if *ri == i {
                    let mut out = egui::TextEdit::singleline(name)
                        .id(ui.make_persistent_id(("page_name", i)))
                        .desired_width(140.0).margin(vec2(5.0, 2.0))
                        .font(FontId::proportional(12.5)).show(ui);
                    let r = out.response;
                    if std::mem::take(&mut self.focus_page_name) {
                        r.request_focus();
                        r.scroll_to_me_animation(Some(egui::Align::Center), egui::style::ScrollAnimation::none());
                        out.state.cursor.set_char_range(Some(egui::text::CCursorRange::two(
                            egui::text::CCursor::new(0), egui::text::CCursor::new(name.chars().count()),
                        )));
                        out.state.store(ui.ctx(), r.id);
                    }
                    if ui.input_mut(|inp| inp.consume_key(Modifiers::NONE, Key::Escape)) {
                        r.surrender_focus();
                        self.page_rename = None;
                    } else if r.lost_focus() || ui.input_mut(|inp| inp.consume_key(Modifiers::NONE, Key::Enter)) {
                        r.surrender_focus();
                        finish = true;
                    }
                    continue;
                }
            }
            let on = i == cur;
            // Eigene Seitennamen sind Dokumentinhalt, auch wenn sie wie ein Befehl heißen.
            let shown = if title == &format!("Seite {}", i + 1) { crate::i18n::tr_dyn(title) } else { title.clone() };
            let mut job = egui::text::LayoutJob::simple_singleline(shown, FontId::proportional(12.5), if on { k.text } else { k.dim });
            job.wrap = egui::text::TextWrapping::truncate_at_width(150.0);
            let g = ui.painter().layout_job(job);
            let (r, resp) = ui.allocate_exact_size(vec2(g.size().x + 18.0, 20.0), Sense::click());
            resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, on, title));
            if on {
                let key = ui.scope_id().with("last_active_page");
                let geometry = (cur, r.width().round() as i32, ui.clip_rect().width().round() as i32, titles.len());
                if ui.data(|d| d.get_temp(key)) != Some(geometry) {
                    resp.scroll_to_me_animation(Some(egui::Align::Center), egui::style::ScrollAnimation::none());
                    ui.data_mut(|d| d.insert_temp(key, geometry));
                }
                ui.painter().rect_filled(r, 4.0, k.card);
                ui.painter().rect_stroke(r, 4.0, Stroke::new(1.0, k.border), egui::StrokeKind::Inside);
                ui.painter().line_segment([pos2(r.left() + 5.0, r.bottom() - 1.5), pos2(r.right() - 5.0, r.bottom() - 1.5)], Stroke::new(2.0, k.accent));
            } else if resp.hovered() || resp.has_focus() {
                ui.painter().rect_filled(r, 4.0, k.hover);
            }
            ui.painter().galley(pos2(r.left() + 9.0, r.center().y - g.size().y / 2.0), g, k.text);
            if resp.has_focus() {
                ui.painter().rect_stroke(r, 4.0, Stroke::new(1.0, k.accent), StrokeKind::Inside);
            }
            if resp.double_clicked() || (resp.has_focus() && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::F2))) {
                start_rename = Some(i);
            } else if resp.clicked() && !on {
                action = Some(("page.switch", json!({"index": i})));
            }
            resp.on_hover_text(format!("{title}\n{}", crate::i18n::tr("Klick: Seite zeigen · Doppelklick: umbenennen · Rechtsklick: mehr"))).context_menu(|ui| {
                if ui.button(crate::i18n::tr("Umbenennen")).clicked() {
                    start_rename = Some(i);
                    ui.close();
                }
                if ui.add_enabled(titles.len() < 100, egui::Button::new(crate::i18n::tr("Seite kopieren"))).clicked() {
                    action = Some(("page.add", json!({"copy": true, "source": i, "title": crate::i18n::trf("{} (Kopie)", &[&title])})));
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
        if finish && !self.commit_page_name() {
            return;
        }
        if let Some(i) = start_rename {
            self.page_rename = Some((i, titles[i].clone()));
            self.focus_page_name = true;
            ui.ctx().request_repaint();
        }
        if let Some((cmd, p)) = action {
            self.run_page(cmd, p);
        }
    }

    pub(super) fn run_page(&mut self, cmd: &str, p: serde_json::Value) {
        if !self.commit_document_edits() {
            return;
        }
        let before = self.s.map.page_index;
        if self.exec(cmd, p).is_some() && !matches!(cmd, "page.rename" | "page.move")
            && (cmd != "page.switch" || before != self.s.map.page_index) {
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
                let title = &self.s.map.nodes[root].text;
                let width = ui.available_width();
                let g = fit_line(ui.painter(), title, FontId::new(20.0, family(true)), k.text, if width < 720.0 { width } else { width * 0.47 });
                let (r, resp) = ui.allocate_exact_size(g.size(), Sense::hover());
                ui.painter().galley(r.min, g, k.text);
                ui.add_space(12.0);
                let hint = if brainstorm { "Ideen sammeln: Text eingeben, Enter. Karten in Gruppen ziehen." } else { "Spalten = Hauptäste, Karten = ihre Unterpunkte. Karten zwischen Spalten ziehen." };
                let hint = crate::i18n::tr(hint);
                resp.on_hover_text(format!("{title}\n{hint}"));
                if width >= 720.0 {
                    ui.add(egui::Label::new(RichText::new(hint).size(12.5).color(k.dim)).truncate());
                }
            });
            ui.add_space(8.0);
            if brainstorm {
                ui.horizontal_wrapped(|ui| {
                    let input_w = (ui.available_width() - 130.0).clamp(100.0, 360.0);
                    let r = ui.add(egui::TextEdit::singleline(&mut self.board.idea).hint_text(crate::i18n::tr("Neue Idee …")).desired_width(input_w).font(FontId::proportional(16.0)));
                    if self.board.focus_idea {
                        r.request_focus();
                        self.board.focus_idea = false;
                    }
                    let enter = r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                    let add = ui.button(crate::i18n::tr("Hinzufügen")).clicked();
                    if (enter || add) && !self.board.idea.trim().is_empty() {
                        let group = self.board.group.map(|g| json!(g)).unwrap_or(Json::Null);
                        act.push(("brainstorm.idea", json!({"text": self.board.idea.trim(), "group": group})));
                        self.board.idea.clear();
                        self.board.focus_idea = true;
                    }
                    // Präposition und Zielgruppe beim Zeilenumbruch zusammenhalten.
                    ui.allocate_ui_with_layout(vec2(190.0, 24.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        ui.label(RichText::new(crate::i18n::tr("in")).color(k.dim));
                        let name = |g: Option<NodeId>| g.map(|g| self.s.map.nodes[g].text.clone()).unwrap_or_else(|| crate::i18n::tr("Ideen").to_string());
                        let mut g = self.board.group;
                        egui::ComboBox::from_id_salt("idea_group").selected_text(name(g)).width(160.0).truncate().show_ui(ui, |ui| {
                            ui.selectable_value(&mut g, None, crate::i18n::tr("Ideen"));
                            for &c in &cols {
                                ui.selectable_value(&mut g, Some(c), self.s.map.nodes[c].text.clone());
                            }
                        });
                        self.board.group = g;
                    });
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
                                let title = &self.s.map.nodes[c].text;
                                let count = ui.painter().layout_no_wrap(cards.len().to_string(), FontId::proportional(12.5), k.text);
                                let badge_w = (count.size().x + 12.0).max(22.0);
                                let badge = Rect::from_center_size(hr.right_center() - vec2(badge_w / 2.0, 0.0), vec2(badge_w, 21.0));
                                ui.painter().rect_filled(badge, 10.0, k.accent_soft);
                                ui.painter().galley(badge.center() - count.size() / 2.0, count, k.text);
                                let g = fit_line(ui.painter(), title, FontId::new(15.0, family(true)), k.text, col_w - badge_w - 20.0);
                                if g.elided {
                                    hresp.clone().on_hover_text(title);
                                }
                                ui.painter().galley(pos2(hr.left() + 12.0, hr.center().y - g.size().y / 2.0), g, k.text);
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
                            let mut slots: Vec<f32> = Vec::new();
                            for &id in &cards {
                                let r = self.card(ui, &k, id, col, col_w, brainstorm, &mut act, &mut select);
                                slots.push(r.center().y);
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
                                let idx = slots.iter().filter(|&&y| y < p.y).count();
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
    fn card(&mut self, ui: &mut Ui, k: &Tok, id: NodeId, col: Color32, w: f32, sticky: bool, act: &mut Vec<(&'static str, serde_json::Value)>, select: &mut Option<NodeId>) -> Rect {
        let n = self.s.map.nodes[id].clone();
        let inner = w - 20.0;
        let editing = self.board.edit.as_ref().is_some_and(|e| e.0 == id);
        let g = ui.painter().layout(if n.text.is_empty() { " ".into() } else { n.text.clone() }, FontId::proportional(14.0), k.text, inner);
        let progress = n.attr(crate::model::TASK_PROGRESS).and_then(|v| v.trim_end_matches('%').trim().parse::<f32>().ok());
        let owner = n.attr(crate::model::TASK_OWNER).map(str::to_string).filter(|s| !s.is_empty());
        let end = n.attr(crate::model::TASK_END).map(str::to_string).filter(|s| !s.is_empty());
        let tags = n.tags();
        let icons = draw::icons_of(&self.s.map, id);
        let mut h = g.size().y.max(20.0) + 18.0;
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
                if x + 8.0 > r.right() - 8.0 {
                    break;
                }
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
                let room = r.right() - x - 18.0;
                if room < 24.0 {
                    resp.clone().on_hover_text(tags.join(", "));
                    break;
                }
                let tg = fit_line(p, tag, FontId::proportional(11.5), k.text, room);
                if tg.elided {
                    resp.clone().on_hover_text(tags.join(", "));
                }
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
            // Das Fälligkeitsdatum muss auch bei langen Namen vollständig sichtbar bleiben.
            if let Some(e) = &end {
                parts.push(crate::i18n::trf("bis {}", &[e]));
            }
            if let Some(o) = &owner {
                parts.push(o.clone());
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
            let meta = parts.join(" · ");
            let info = fit_line(p, &meta, FontId::proportional(11.5), k.dim, inner);
            if info.elided {
                resp.clone().on_hover_text(meta);
            }
            p.galley(pos2(r.left() + 10.0, y + 7.0 - info.size().y / 2.0), info, k.dim);
            y += 18.0;
        }
        if let (Some(pr), false) = (progress, sticky) {
            let bar = Rect::from_min_size(pos2(r.left() + 10.0, y + 2.0), vec2(inner, 4.0));
            p.rect_filled(bar, 2.0, k.hover);
            p.rect_filled(Rect::from_min_size(bar.min, vec2(inner * (pr / 100.0).clamp(0.0, 1.0), 4.0)), 2.0, if pr >= 100.0 { Color32::from_rgb(60, 170, 90) } else { k.accent });
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_titles_leave_room_for_count_and_due_date() {
        let ctx = egui::Context::default();
        let mut app = Mindfrei::with_settings(&ctx, Settings::default());
        let mut m = Map::new("Plan");
        let title = "Sehr langer Spaltentitel ".repeat(8);
        let col = m.add_child(m.root, &title);
        let card = m.add_child(col, "Aufgabe");
        m.nodes[card].set_attr(crate::model::TASK_END, Some("2030-12-24"));
        m.nodes[card].set_attr(crate::model::TASK_OWNER, Some(&"Team ".repeat(20)));
        app.s = Session::new(m);
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(475.0, 300.0))), ..Default::default() };
        let mut out = ctx.run_ui(input, |ui| app.kanban_view(ui));
        out.textures_delta.clear();
        let find = |prefix: &str| out.shapes.iter().find_map(|s| match &s.shape {
            egui::Shape::Text(t) if t.galley.text().starts_with(prefix) => Some(t),
            _ => None,
        }).expect("Text gezeichnet");
        let header = find(&title);
        assert!(header.galley.elided);
        assert!(header.pos.x + header.galley.size().x < find("1").pos.x);
        let meta = find("bis 2030-12-24");
        assert!(meta.galley.elided);
        assert!(meta.galley.size().x <= 241.0);
    }
}
