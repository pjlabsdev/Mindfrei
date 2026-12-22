//! Menü „Tabelle“ (Einfügen): Raster zum Aufziehen mit Vorschau in der Map, Dialog, Zeichnen,
//! Text umwandeln und Schnelltabellen – aufgebaut wie in Word.

use super::super::icons::Icon;
use super::super::ribbon::{self, Tok};
use super::*;
use egui::{RichText, Ui};
use mindfrei_core::table::QUICK;

/// Raster wie in Word: 10 Spalten × 8 Zeilen
const GRID: (usize, usize) = (8, 10);
const CELL: f32 = 18.0;
const GAP: f32 = 3.0;

/// Inhalt des Menüs unter der Schaltfläche „Tabelle“.
pub(in crate::app) fn table_menu(app: &mut Mindfrei, ui: &mut Ui) {
    crate::app::syslook::menu_style(ui);
    let k = Tok::of(app.theme());
    ui.set_min_width(GRID.1 as f32 * (CELL + GAP) + 12.0);
    let title_at = ui.allocate_exact_size(vec2(GRID.1 as f32 * (CELL + GAP), 22.0), Sense::hover()).0;
    let size = vec2(GRID.1 as f32 * (CELL + GAP) - GAP, GRID.0 as f32 * (CELL + GAP) - GAP);
    let (r, resp) = ui
        .horizontal(|ui| {
            ui.add_space(6.0);
            ui.allocate_exact_size(size, Sense::click_and_drag())
        })
        .inner;
    // auch mit gedrückter Taste aufziehen, wie in Word
    let over = resp.hover_pos().or(resp.interact_pointer_pos()).map(|p| {
        let v = (p - r.min) / (CELL + GAP);
        ((v.y.max(0.0) as usize + 1).min(GRID.0), (v.x.max(0.0) as usize + 1).min(GRID.1))
    });
    for y in 0..GRID.0 {
        for x in 0..GRID.1 {
            let c = Rect::from_min_size(r.min + vec2(x as f32, y as f32) * (CELL + GAP), vec2(CELL, CELL));
            let on = over.is_some_and(|(a, b)| y < a && x < b);
            ui.painter().rect(c, 1.0, if on { k.accent_soft } else { k.input_bg }, Stroke::new(if on { 1.5 } else { 1.0 }, if on { k.accent } else { k.input_border }), StrokeKind::Inside);
        }
    }
    let title = over.map_or(crate::i18n::tr("Tabelle einfügen").to_string(), |(a, b)| crate::i18n::trf("{}×{}-Tabelle", &[&b, &a]));
    ui.painter().text(title_at.left_center() + vec2(6.0, 0.0), Align2::LEFT_CENTER, title, FontId::new(12.5, draw::ui_bold()), k.text);
    app.tbl.preview = over;
    if resp.clicked() || resp.drag_stopped() {
        if let Some((rows, cols)) = over {
            app.insert_table(json!({"rows": rows, "cols": cols}));
            ui.close();
        }
    }
    ui.add_space(4.0);
    ui.separator();
    let has_text = app.s.map.nodes.get(app.s.sel).is_some_and(|n| n.table.is_none() && !n.text.trim().is_empty());
    for (icon, label, id, ok) in [
        (Icon::Table, "Tabelle einfügen …", "table.insertDialog", true),
        (Icon::Edit, "Tabelle zeichnen", "table.draw", true),
        (Icon::TableText, "Text in Tabelle umwandeln …", "table.fromTextDialog", has_text),
    ] {
        if item(ui, &k, icon, label, ok).clicked() {
            app.run(id);
            ui.close();
        }
    }
    ui.menu_button(RichText::new(format!("       {}", crate::i18n::tr("Schnelltabellen"))), |ui| {
        crate::app::syslook::menu_style(ui);
        egui::Grid::new("pj_quick_tables").spacing(vec2(8.0, 8.0)).show(ui, |ui| {
            for (i, (id, name)) in QUICK.iter().enumerate() {
                if quick_card(ui, &k, id, name).clicked() {
                    app.quick_table(id);
                    ui.close();
                }
                if i % 3 == 2 {
                    ui.end_row();
                }
            }
        });
    });
}

/// Menüeintrag mit Symbol.
pub(super) fn item(ui: &mut Ui, k: &Tok, icon: Icon, label: &str, enabled: bool) -> egui::Response {
    let r = ui.add_enabled(enabled, egui::Button::new(format!("       {}", crate::i18n::tr(label))));
    let (c, a) = if enabled { (k.text, k.accent) } else { (k.disabled, k.disabled) };
    icons::paint(ui.painter(), Rect::from_center_size(pos2(r.rect.left() + 16.0, r.rect.center().y), vec2(16.0, 16.0)), icon, c, a);
    r
}

/// Schnelltabelle mit Vorschau.
fn quick_card(ui: &mut Ui, k: &Tok, id: &str, name: &str) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(vec2(150.0, 104.0), Sense::click());
    ribbon::paint_fill(ui, r, 5.0, &resp, k, false, true);
    let p = ui.painter();
    let paper = Rect::from_min_size(r.min + vec2(5.0, 5.0), vec2(140.0, 76.0));
    p.rect(paper, 3.0, Color32::WHITE, Stroke::new(1.0, k.border), StrokeKind::Inside);
    if let Ok(mut t) = Table::quick(id, &mindfrei_core::table::this_month()) {
        translate(&mut t);
        draw::table_thumb(p, paper.shrink(4.0), &t);
    }
    p.text(pos2(r.center().x, r.bottom() - 11.0), Align2::CENTER_CENTER, crate::i18n::tr(name), FontId::proportional(12.0), k.text);
    resp
}

/// Texte einer Schnelltabelle in der Sprache der Oberfläche.
fn translate(t: &mut Table) {
    for c in t.cells.iter_mut().flatten() {
        let tr = match c.split_once(' ') {
            // Kalenderkopf „Januar 2026“
            Some((month, year)) if year.len() == 4 && year.bytes().all(|b| b.is_ascii_digit()) => format!("{} {year}", crate::i18n::tr(month)),
            _ if c.is_empty() => continue,
            _ => crate::i18n::tr(c).to_string(),
        };
        *c = tr;
    }
}

impl Mindfrei {
    /// Neue Tabelle im ausgewählten Punkt; ohne Auswahl in einem neuen freien Thema. Hat der
    /// Punkt schon eine Tabelle, legt der Befehl einen Unterpunkt an.
    pub(in crate::app) fn insert_table(&mut self, params: Json) -> Option<NodeId> {
        self.new_table("table.create", params, None)
    }

    pub(in crate::app) fn quick_table(&mut self, name: &str) -> Option<NodeId> {
        let month = mindfrei_core::table::this_month();
        let mut t = Table::quick(name, &month).ok()?;
        let before = t.cells.clone();
        translate(&mut t);
        let texts = (t.cells != before).then_some(t);
        self.new_table("table.quick", json!({"name": name, "month": month}), texts)
    }

    fn new_table(&mut self, cmd: &str, mut params: Json, texts: Option<Table>) -> Option<NodeId> {
        self.commit_edit();
        self.leave_table();
        self.tbl.preview = None;
        let mut steps = Vec::new();
        let next = self.s.map.nodes.len();
        let mut id = self.s.sel;
        if self.nothing_selected() {
            steps.push(("node.addFloating", json!({})));
            id = next;
        }
        if let Some(o) = params.as_object_mut() {
            o.insert("id".into(), json!(id));
        }
        if self.s.map.nodes.get(id).is_some_and(|n| n.table.is_some()) {
            id = next;
        }
        steps.push((cmd, params));
        if let Some(t) = texts {
            steps.push(("node.table", json!({"id": id, "cells": t.cells, "format": t.fmt.encode()})));
        }
        if !self.exec_steps(crate::i18n::tr("Tabelle einfügen"), steps) {
            return None;
        }
        self.view = View::Map;
        self.reveal(id);
        self.center_on = Some(id);
        self.enter_cell(id, (0, 0), Caret::Start);
        // wie in Word: nach dem Einfügen stehen die Tabellenwerkzeuge bereit
        self.ribbon_tab = ribbon::TD_TAB;
        Some(id)
    }

    /// Vorschau aus dem Raster für dieses Bild in die Map legen; gibt den Punkt zurück.
    pub(in crate::app) fn show_preview(&mut self) -> Option<NodeId> {
        let (rows, cols) = self.tbl.preview.take()?;
        let id = self.s.sel;
        if self.nothing_selected() {
            return None;
        }
        let n = self.s.map.nodes.get_mut(id).filter(|n| n.alive && n.table.is_none())?;
        n.table = Some(vec![vec![String::new(); cols]; rows]);
        Some(id)
    }

    pub(in crate::app) fn hide_preview(&mut self, shown: Option<NodeId>) {
        if let Some(n) = shown.and_then(|id| self.s.map.nodes.get_mut(id)) {
            n.table = None;
        }
    }

    /// Befehl „Tabelle“: in die vorhandene Tabelle gehen oder den Dialog zum Einfügen öffnen.
    pub(in crate::app) fn open_table(&mut self) {
        match self.table_topic() {
            Some(id) => self.enter_cell(id, (0, 0), Caret::All),
            None => self.run("table.insertDialog"),
        }
    }
}
