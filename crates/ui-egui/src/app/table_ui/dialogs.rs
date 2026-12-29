//! Dialoge für Tabellen: einfügen, Zellen einfügen, löschen und teilen, Eigenschaften.

use super::super::dialog::{heading, label_width, lead, section, tabs, Dialog, Role};
use super::super::syslook::SysUi as _;
use super::*;
use crate::i18n::tr;
use egui::Ui;
use mindfrei_core::table::{HAlign, VAlign, HEIGHT_RANGE, MAX_COLS, MAX_ROWS, WIDTH_RANGE};

/// Offener Dialog mit seinen Eingaben.
pub(in crate::app) enum TableDlg {
    /// Spalten, Zeilen, Art der Breite, feste Breite, merken
    Insert { cols: usize, rows: usize, fit: usize, width: f32, keep: bool },
    InsertCells(usize),
    DeleteCells(usize),
    Split { cols: usize, rows: usize, merge: bool, several: bool },
    Props(Props),
    Sort(super::dialogs_text::Sort),
    Formula { text: String, number: String, focus: bool },
    /// Trennzeichen (Index) und eigenes Zeichen
    ToText { sep: usize, other: String },
    FromText { cols: usize, sep: usize, other: String },
}

#[cfg(test)]
impl TableDlg {
    /// Jeder Dialog einmal (Übersetzungsprüfung); die Eigenschaften kommen über `open_table_props`.
    pub(in crate::app) fn samples() -> Vec<TableDlg> {
        vec![
            TableDlg::Insert { cols: 5, rows: 2, fit: 1, width: 100.0, keep: false },
            TableDlg::InsertCells(0),
            TableDlg::DeleteCells(0),
            TableDlg::Split { cols: 2, rows: 1, merge: true, several: true },
            TableDlg::Sort(super::dialogs_text::Sort { keys: [(Some(0), 0, false), (None, 0, false), (None, 0, false)], header: false }),
            TableDlg::Formula { text: "=SUM(LEFT)".into(), number: String::new(), focus: true },
            TableDlg::ToText { sep: 1, other: String::new() },
            TableDlg::FromText { cols: 2, sep: 1, other: String::new() },
        ]
    }
}

/// Eingaben im Dialog „Tabelleneigenschaften“.
#[derive(Clone, PartialEq)]
pub(in crate::app) struct Props {
    page: usize,
    now: Values,
    /// Stand beim Öffnen: OK ändert nur, was davon abweicht, egal auf welchem Reiter
    start: Values,
    /// gezeichnete Spaltenbreite und Zeilenhöhe: Vorgabe, wenn jemand das Kästchen einschaltet
    drawn: (f32, f32),
}

/// Werte der Reiter. Breite, Höhe und Ausrichtung sind außen `None`, wenn sich die markierten
/// Zellen unterscheiden: Das Fenster lässt sie offen, und OK lässt sie, wie sie sind.
#[derive(Clone, PartialEq)]
struct Values {
    align: Option<HAlign>,
    margin: Option<(f32, f32)>,
    /// innen `None` = automatisch
    width: Option<Option<f32>>,
    height: Option<Option<f32>>,
    valign: Option<VAlign>,
}

/// Der gemeinsame Wert; `None`, wenn sie sich unterscheiden.
fn same<T: PartialEq>(mut all: impl Iterator<Item = T>) -> Option<T> {
    let first = all.next()?;
    all.all(|v| v == first).then_some(first)
}

/// Beschriftungen vor [`number`]: gleich breit, damit die Felder untereinander stehen.
const NUMBERS: [&str; 2] = ["Spaltenanzahl:", "Zeilenanzahl:"];

/// Zahlenfeld mit Beschriftung links.
pub(super) fn number(ui: &mut Ui, label: &str, v: &mut usize, max: usize) -> egui::Response {
    crate::app::syslook::field_row(ui, |ui| {
        let w = label_width(ui, &NUMBERS);
        crate::app::syslook::field_label(ui, w, tr(label));
        crate::app::syslook::spin(ui, v, 1..=max, 1.0, 70.0, |d| d)
    })
    .inner
}

fn size_field(ui: &mut Ui, label: &str, v: &mut Option<Option<f32>>, range: (f32, f32), default: f32) {
    crate::app::syslook::field_row(ui, |ui| {
        let mut on = v.flatten().is_some();
        if ui.add(crate::app::syslook::Check::new(&mut on, tr(label)).mixed(v.is_none())).changed() {
            *v = Some(on.then_some(default.clamp(range.0, range.1)));
        }
        // verschieden: leeres Feld
        let mut x = v.map_or(f32::NAN, |v| v.unwrap_or(default));
        if ui.gated(gate(on, "Zuerst das Kästchen davor einschalten"), label, |ui| crate::app::syslook::cm_field(ui, &mut x, range.0..=range.1)).inner.changed() {
            *v = Some(Some(x));
        }
    });
}

impl Mindfrei {
    pub(in crate::app) fn table_dialogs(&mut self, ctx: &egui::Context) {
        let Some(d) = self.tbl.dlg.take() else { return };
        self.tbl.dlg = match d {
            TableDlg::Insert { cols, rows, fit, width, keep } => self.insert_dialog(ctx, (cols, rows), fit, width, keep),
            TableDlg::InsertCells(i) => {
                let labels = ["Zellen nach rechts verschieben", "Zellen nach unten verschieben", "Ganze Zeile einfügen", "Ganze Spalte einfügen"];
                self.choice_dialog(ctx, "Zellen einfügen", labels, i).map(TableDlg::InsertCells)
            }
            TableDlg::DeleteCells(i) => {
                let labels = ["Zellen nach links verschieben", "Zellen nach oben verschieben", "Ganze Zeile löschen", "Ganze Spalte löschen"];
                self.choice_dialog(ctx, "Zellen löschen", labels, i).map(TableDlg::DeleteCells)
            }
            TableDlg::Split { cols, rows, merge, several } => self.split_dialog(ctx, (cols, rows), merge, several),
            TableDlg::Props(p) => self.props_dialog(ctx, p),
            TableDlg::Sort(s) => self.sort_dialog(ctx, s),
            TableDlg::Formula { text, number, focus } => self.formula_dialog(ctx, text, number, focus),
            TableDlg::ToText { sep, other } => self.text_target_dialog(ctx, sep, other),
            TableDlg::FromText { cols, sep, other } => self.text_source_dialog(ctx, cols, sep, other),
        };
    }

    fn insert_dialog(&mut self, ctx: &egui::Context, size: (usize, usize), mut fit: usize, mut width: f32, mut keep: bool) -> Option<TableDlg> {
        let (mut cols, mut rows) = size;
        let r = Dialog::new(tr("Tabelle einfügen")).width(300.0).button("OK", Role::Default).button("Abbrechen", Role::Cancel).show(ctx, |ui| {
            heading(ui, "Tabellengröße");
            let first = number(ui, "Spaltenanzahl:", &mut cols, MAX_COLS);
            crate::app::dialog::first_field(ui, &first);
            number(ui, "Zeilenanzahl:", &mut rows, MAX_ROWS);
            heading(ui, "Einstellung für optimale Breite");
            crate::app::syslook::field_row(ui, |ui| {
                ui.sys_radio_value(&mut fit, 0, tr("Feste Spaltenbreite:"));
                ui.gated(gate(fit == 0, "Zuerst „Feste Spaltenbreite“ wählen"), "Feste Spaltenbreite:", |ui| crate::app::syslook::cm_field(ui, &mut width, WIDTH_RANGE.0..=WIDTH_RANGE.1));
            });
            ui.sys_radio_value(&mut fit, 1, tr("Optimale Breite: Inhalt"));
            ui.sys_radio_value(&mut fit, 2, tr("Optimale Breite: Fenster"));
            ui.add_space(6.0);
            ui.sys_checkbox(&mut keep, tr("Abmessungen für neue Tabellen speichern"));
        });
        if r.is("OK") {
            if keep {
                self.tbl.default_size = (cols, rows);
            }
            let mut p = json!({"rows": rows, "cols": cols});
            match fit {
                0 => p["colWidth"] = json!(width),
                2 => p["width"] = json!(self.window_width()),
                _ => {}
            }
            self.insert_table(p);
            return None;
        }
        (!r.cancel).then_some(TableDlg::Insert { cols, rows, fit, width, keep })
    }

    /// Breite „wie das Fenster“ in Pixeln der Map: der sichtbare Teil der Arbeitsfläche.
    pub(super) fn window_width(&self) -> f32 {
        self.canvas_rect.map_or(800.0, |r| ((r.width() - 80.0) / self.zoom).clamp(200.0, 1600.0))
    }

    fn choice_dialog(&mut self, ctx: &egui::Context, title: &'static str, labels: [&str; 4], mut pick: usize) -> Option<usize> {
        let r = Dialog::new(tr(title)).width(270.0).button("OK", Role::Default).button("Abbrechen", Role::Cancel).show(ctx, |ui| {
            for (i, l) in labels.iter().enumerate() {
                ui.sys_radio_value(&mut pick, i, tr(l));
            }
        });
        if !r.is("OK") {
            return (!r.cancel).then_some(pick);
        }
        let insert = title == "Zellen einfügen";
        match (insert, pick) {
            (true, 0) => drop(self.exec_cells("table.insertCells", json!({"shift": "right"}))),
            (true, 1) => drop(self.exec_cells("table.insertCells", json!({"shift": "down"}))),
            (true, 2) => self.run("table.rowAbove"),
            (true, _) => self.run("table.colLeft"),
            (_, 0) => drop(self.exec_cells("table.deleteCells", json!({"shift": "left"}))),
            (_, 1) => drop(self.exec_cells("table.deleteCells", json!({"shift": "up"}))),
            (_, 2) => self.run("table.deleteRows"),
            (_, _) => self.run("table.deleteCols"),
        }
        None
    }

    fn split_dialog(&mut self, ctx: &egui::Context, size: (usize, usize), mut merge: bool, several: bool) -> Option<TableDlg> {
        let (mut cols, mut rows) = size;
        let r = Dialog::new(tr("Zellen teilen")).width(270.0).button("OK", Role::Default).button("Abbrechen", Role::Cancel).show(ctx, |ui| {
            let first = number(ui, "Spaltenanzahl:", &mut cols, MAX_COLS);
            crate::app::dialog::first_field(ui, &first);
            number(ui, "Zeilenanzahl:", &mut rows, MAX_ROWS);
            ui.add_space(4.0);
            ui.gated(gate(several, "Dafür mehrere Zellen markieren"), "Zellen vor dem Teilen zusammenführen", |ui| ui.sys_checkbox(&mut merge, tr("Zellen vor dem Teilen zusammenführen")));
        });
        if r.is("OK") {
            if let Some((id, a)) = self.table_target() {
                self.exec("table.splitCells", json!({"id": id, "row": a.0, "col": a.1, "rows": rows, "cols": cols, "mergeRows": a.2 - a.0 + 1, "mergeCols": a.3 - a.1 + 1, "each": several && !merge}));
            }
            return None;
        }
        (!r.cancel).then_some(TableDlg::Split { cols, rows, merge, several })
    }

    pub(in crate::app) fn open_table_props(&mut self, page: usize) {
        let Some((id, a)) = self.table_target() else { return };
        let Some(t) = self.table_of(id) else { return };
        let start = Values {
            align: t.fmt.align,
            margin: t.fmt.margins,
            width: same((a.1..=a.3).map(|c| t.fmt.width(c))),
            height: same((a.0..=a.2).map(|r| t.fmt.height(r))),
            valign: self.cell_common(|l| l.v),
        };
        let (w, h) = super::menu::drawn_sizes(id).unwrap_or_default();
        let drawn = (w.get(a.1).copied().unwrap_or(100.0), h.get(a.0).copied().unwrap_or(24.0));
        self.tbl.dlg = Some(TableDlg::Props(Props { page, now: start.clone(), start, drawn }));
    }

    fn props_dialog(&mut self, ctx: &egui::Context, mut p: Props) -> Option<TableDlg> {
        let (id, a) = self.table_target()?;
        let r = Dialog::new(tr("Tabelleneigenschaften")).width(400.0).button("OK", Role::Default).button("Abbrechen", Role::Cancel).show(ctx, |ui| {
            let names = [tr("Tabelle"), tr("Zeile"), tr("Spalte"), tr("Zelle")];
            let (mut page, drawn) = (p.page, p.drawn);
            let v = &mut p.now;
            tabs(ui, &mut page, &[(0, names[0]), (1, names[1]), (2, names[2]), (3, names[3])], |ui, page| {
                ui.set_min_height(170.0);
                match page {
                    0 => {
                        heading(ui, "Ausrichtung im Thema");
                        ui.horizontal(|ui| {
                            for (l, at) in [("Automatisch", None), ("Links", Some(HAlign::Left)), ("Zentriert", Some(HAlign::Center)), ("Rechts", Some(HAlign::Right))] {
                                if super::align_tile::show(ui, v.align == at, at, tr(l)).clicked() {
                                    v.align = at;
                                }
                            }
                        });
                        section(ui, "Standardmäßige Zellenbegrenzungen");
                        let mut own = v.margin.is_some();
                        if ui.sys_checkbox(&mut own, tr("Eigene Abstände")).changed() {
                            v.margin = own.then_some((7.0, 2.4));
                        }
                        let mut m = v.margin.unwrap_or((7.0, 2.4));
                        ui.gated(gate(own, gates::UNDER), "Eigene Abstände", |ui| {
                            for (l, v) in [("Links und rechts:", &mut m.0), ("Oben und unten:", &mut m.1)] {
                                crate::app::syslook::field_row(ui, |ui| {
                                    let w = label_width(ui, &["Links und rechts:", "Oben und unten:"]);
                                    crate::app::syslook::field_label(ui, w, tr(l));
                                    crate::app::syslook::cm_field(ui, v, 0.0..=60.0);
                                });
                            }
                        });
                        v.margin = own.then_some(m);
                    }
                    1 => {
                        let head = if a.0 == a.2 { crate::i18n::trf("Zeile {}", &[&(a.0 + 1)]) } else { crate::i18n::trf("Zeilen {} bis {}", &[&(a.0 + 1), &(a.2 + 1)]) };
                        ui.label(lead(ui, head));
                        size_field(ui, "Mindesthöhe festlegen:", &mut v.height, HEIGHT_RANGE, drawn.1);
                    }
                    2 => {
                        let head = if a.1 == a.3 { crate::i18n::trf("Spalte {}", &[&(a.1 + 1)]) } else { crate::i18n::trf("Spalten {} bis {}", &[&(a.1 + 1), &(a.3 + 1)]) };
                        ui.label(lead(ui, head));
                        size_field(ui, "Bevorzugte Breite:", &mut v.width, WIDTH_RANGE, drawn.0);
                    }
                    _ => {
                        heading(ui, "Vertikale Ausrichtung");
                        for (l, at) in [("Oben", VAlign::Top), ("Mitte", VAlign::Middle), ("Unten", VAlign::Bottom)] {
                            ui.sys_radio_value(&mut v.valign, Some(at), tr(l));
                        }
                    }
                }
            });
            p.page = page;
        });
        if !r.is("OK") {
            return (!r.cancel).then_some(TableDlg::Props(p));
        }
        let (now, start) = (p.now, p.start);
        let mut steps = Vec::new();
        if (now.align, now.margin) != (start.align, start.margin) {
            let mut x = json!({"id": id, "align": now.align.map(HAlign::id)});
            match now.margin {
                Some((h, v)) => {
                    x["marginX"] = json!(h);
                    x["marginY"] = json!(v);
                }
                None => x["margins"] = Json::Null,
            }
            steps.push(("table.layout", x));
        }
        if let Some(height) = now.height.filter(|_| now.height != start.height) {
            steps.push(("table.height", json!({"id": id, "row": a.0, "rows": a.2 - a.0 + 1, "height": height})));
        }
        if let Some(width) = now.width.filter(|_| now.width != start.width) {
            steps.push(("table.width", json!({"id": id, "col": a.1, "cols": a.3 - a.1 + 1, "width": width})));
        }
        if let Some(valign) = now.valign.filter(|_| now.valign != start.valign) {
            steps.push(("table.format", json!({"id": id, "row": a.0, "col": a.1, "rows": a.2 - a.0 + 1, "cols": a.3 - a.1 + 1, "valign": valign.id()})));
        }
        self.exec_steps(tr("Tabelleneigenschaften"), steps);
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::{buttons::Probe, surfaces};

    /// Drei Zeilen: 40, 60, automatisch; die ersten beiden sind markiert.
    fn table() -> (Probe, NodeId) {
        let mut p = surfaces::start(|_| {});
        let id = p.app.s.sel;
        p.app.s.execute("node.table", json!({"id": id, "cells": [["a", "b"], ["c", "d"], ["e", "f"]]})).unwrap();
        for (row, h, v) in [(0, 40, "top"), (1, 60, "bottom")] {
            p.app.s.execute("table.height", json!({"id": id, "row": row, "height": h})).unwrap();
            p.app.s.execute("table.format", json!({"id": id, "row": row, "col": 0, "rows": 1, "cols": 2, "valign": v})).unwrap();
        }
        p.app.select_cells(id, (0, 0), (1, 1));
        p.frames(vec![], 3);
        (p, id)
    }

    fn heights(p: &Probe, id: NodeId) -> [Option<f32>; 3] {
        let t = p.app.table_of(id).unwrap();
        [0, 1, 2].map(|r| t.fmt.height(r))
    }

    /// „OK“ ohne Änderung lässt verschieden hohe Zeilen und verschieden ausgerichtete Zellen, wie sie sind.
    #[test]
    fn ok_keeps_what_differs() {
        for page in 0..4 {
            let (mut p, id) = table();
            let steps = p.app.s.undo.len();
            p.app.open_table_props(page);
            p.frames(vec![], 3);
            p.press("OK");
            assert!(p.app.tbl.dlg.is_none());
            assert_eq!((heights(&p, id), p.app.s.undo.len()), ([Some(40.0), Some(60.0), None], steps), "Reiter {page}");
        }
    }

    /// Eine Änderung gilt auch, wenn danach ein anderer Reiter offen ist.
    #[test]
    fn a_change_survives_another_tab() {
        let (mut p, id) = table();
        let steps = p.app.s.undo.len();
        p.app.open_table_props(3);
        p.frames(vec![], 3);
        p.press("Mitte");
        p.press("Spalte");
        p.press("OK");
        assert_eq!(p.app.cell_common(|l| l.v), Some(VAlign::Middle));
        assert_eq!((heights(&p, id), p.app.s.undo.len()), ([Some(40.0), Some(60.0), None], steps + 1));
    }
}
