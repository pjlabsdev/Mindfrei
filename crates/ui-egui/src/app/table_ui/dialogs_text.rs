//! Dialoge für Inhalte: Sortieren, Formel, Tabelle in Text und Text in Tabelle.

use super::super::dialog::{heading, hint, section, Dialog, Role};
use super::super::syslook::SysUi as _;
use super::dialogs::number;
use super::*;
use crate::i18n::tr;
use egui::Ui;
use mindfrei_core::table::{cell_name, formula_sample, separator, FORMULA_FUNCTIONS, MAX_COLS};

/// Eingaben im Dialog „Sortieren“: bis zu drei Schlüssel (Spalte, Typ, absteigend).
#[derive(Clone)]
pub(in crate::app) struct Sort {
    pub keys: [(Option<usize>, usize, bool); 3],
    pub header: bool,
}

const KINDS: [(&str, &str); 3] = [("text", "Text"), ("number", "Zahl"), ("date", "Datum")];
const NUMBERS: [&str; 6] = ["", "0", "0,00", "#.##0", "#.##0,00", "0 %"];
/// Trennzeichen in der Reihenfolge des Dialogs; das letzte ist frei wählbar
const SEPARATORS: [(&str, &str); 5] = [("paragraph", "Absatzmarken"), ("tab", "Tabstopps"), ("semicolon", "Semikolons"), ("comma", "Kommas"), ("", "Andere:")];

fn separator_choice(ui: &mut Ui, sep: &mut usize, other: &mut String) {
    for (i, (_, l)) in SEPARATORS.iter().enumerate() {
        if i + 1 < SEPARATORS.len() {
            ui.sys_radio_value(sep, i, tr(l));
            continue;
        }
        crate::app::syslook::field_row(ui, |ui| {
            ui.sys_radio_value(sep, i, tr(l));
            if ui.add(egui::TextEdit::singleline(other).desired_width(30.0).char_limit(1)).accessible_name(tr(l)).has_focus() {
                *sep = i;
            }
        });
    }
}

const NO_SEPARATOR: &str = "Zuerst ein Trennzeichen eingeben";

fn separator_id(sep: usize, other: &str) -> String {
    match SEPARATORS.get(sep) {
        Some((id, _)) if !id.is_empty() => id.to_string(),
        _ => other.to_string(),
    }
}

/// Typ einer Spalte aus ihrem Inhalt (Index in [`KINDS`]), wie ihn Word vorschlägt.
fn kind_of(t: &Table, c: usize, header: bool) -> usize {
    let col: Vec<&str> = t.cells.iter().skip(usize::from(header)).map(|r| r[c].trim()).filter(|x| !x.is_empty()).collect();
    let is = |f: &dyn Fn(&str) -> bool| !col.is_empty() && col.iter().all(|x| f(x));
    let date = |x: &str| x.len() >= 6 && x.split(['.', '-', '/']).filter(|p| !p.is_empty()).count() == 3 && x.chars().all(|c| c.is_ascii_digit() || ".-/".contains(c));
    if is(&date) { 2 } else if is(&|x| mindfrei_core::table::parse_number(x).is_some()) { 1 } else { 0 }
}

impl Mindfrei {
    pub(super) fn sort_dialog(&mut self, ctx: &egui::Context, mut s: Sort) -> Option<TableDlg> {
        let (id, _) = self.table_target()?;
        let t = self.table_of(id)?;
        let name = |c: usize, header: bool| {
            let head = t.cells[0].get(c).map(|x| x.replace('\n', " ")).filter(|x| header && !x.trim().is_empty());
            head.unwrap_or_else(|| crate::i18n::trf("Spalte {}", &[&(c + 1)]))
        };
        let r = Dialog::new(tr("Sortieren")).width(470.0).button_if("OK", Role::Default, gate(s.keys[0].0.is_some(), "Zuerst eine Spalte wählen")).button("Abbrechen", Role::Cancel).show(ctx, |ui| {
            for i in 0..3 {
                if i > 0 && s.keys[i - 1].0.is_none() {
                    s.keys[i].0 = None;
                }
                heading(ui, if i == 0 { "Sortieren nach" } else { "Anschließend nach" });
                ui.gated(gate(i == 0 || s.keys[i - 1].0.is_some(), "Zuerst darüber eine Spalte wählen"), "Anschließend nach", |ui| {
                    ui.horizontal(|ui| {
                        let (col, kind, desc) = &mut s.keys[i];
                        let was = *col;
                        let shown = col.map_or(tr("(ohne)").to_string(), |c| name(c, s.header));
                        crate::app::syslook::combo(("pj_sort_col", i)).width(150.0).selected_text(shown).show_ui(ui, |ui| {
                            if i > 0 {
                                ui.selectable_value(col, None, tr("(ohne)"));
                            }
                            for c in 0..t.cols() {
                                ui.selectable_value(col, Some(c), name(c, s.header));
                            }
                        });
                        if let Some(c) = col.filter(|_| *col != was) {
                            *kind = kind_of(&t, c, s.header);
                        }
                        ui.add_space(4.0);
                        ui.label(tr("Typ:"));
                        crate::app::syslook::combo(("pj_sort_kind", i)).width(80.0).selected_text(tr(KINDS[*kind].1)).show_ui(ui, |ui| {
                            for (k, (_, l)) in KINDS.iter().enumerate() {
                                ui.selectable_value(kind, k, tr(l));
                            }
                        }).response.accessible_name(tr("Art"));
                        ui.add_space(8.0);
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 2.0;
                            ui.sys_radio_value(desc, false, tr("Aufsteigend"));
                            ui.sys_radio_value(desc, true, tr("Absteigend"));
                        });
                    });
                });
            }
            section(ui, "Liste enthält");
            ui.horizontal(|ui| {
                let was = s.header;
                ui.sys_radio_value(&mut s.header, true, crate::i18n::trc("Sortieren", "Überschrift"));
                ui.sys_radio_value(&mut s.header, false, tr("Keine Überschrift"));
                if s.header != was {
                    for (col, kind, _) in &mut s.keys {
                        *kind = col.map_or(0, |c| kind_of(&t, c, s.header));
                    }
                }
            });
        });
        if r.is("OK") {
            let keys: Vec<Json> = s.keys.iter().filter_map(|(c, k, d)| c.map(|c| json!({"col": c, "type": KINDS[*k].0, "desc": d}))).collect();
            self.exec_or("table.sortDialog", "table.sort", json!({"id": id, "keys": keys, "header": s.header}), "Die Zeilen stehen schon in dieser Reihenfolge");
            return None;
        }
        (!r.cancel).then_some(TableDlg::Sort(s))
    }

    /// Sortierdialog mit Vorschlag: markierte Spalte, Typ aus ihrem Inhalt.
    pub(in crate::app) fn open_table_sort(&mut self) {
        let Some((id, a)) = self.table_target() else { return };
        let Some(t) = self.table_of(id) else { return };
        let header = t.fmt.options.header && t.rows() > 1;
        self.tbl.dlg = Some(TableDlg::Sort(Sort { keys: [(Some(a.1), kind_of(&t, a.1, header), false), (None, 0, false), (None, 0, false)], header }));
    }

    pub(in crate::app) fn open_cell_formula(&mut self) {
        let Some((id, a)) = self.cell_range() else { return };
        let Some(t) = self.table_of(id) else { return };
        let f = t.fmt.cells.get(&(a.0, a.1));
        // Vorschlag wie in Word: Zahlen darüber zusammenzählen, sonst die links
        let above = (0..a.0).any(|r| mindfrei_core::table::parse_number(&t.cells[r][a.1]).is_some());
        let text = f.and_then(|f| f.formula.clone()).unwrap_or_else(|| if above || a.1 == 0 { "=SUM(ABOVE)" } else { "=SUM(LEFT)" }.into());
        let number = f.and_then(|f| f.number.clone()).unwrap_or_default();
        self.tbl.dlg = Some(TableDlg::Formula { text, number, focus: true });
    }

    pub(super) fn formula_dialog(&mut self, ctx: &egui::Context, mut text: String, mut number: String, mut focus: bool) -> Option<TableDlg> {
        let (id, a) = self.cell_range()?;
        let t = self.table_of(id)?;
        let had = t.fmt.cells.get(&(a.0, a.1)).is_some_and(|f| f.formula.is_some());
        let result = mindfrei_core::table::eval_formula(&t, (a.0, a.1), &text);
        let r = Dialog::new(tr("Formel in Zelle"))
            .width(380.0)
            .button_if("OK", Role::Default, result.as_ref().map_or_else(|e| Gate::closed(e.clone()), |_| Gate::OPEN))
            .button("Abbrechen", Role::Cancel)
            .button_if("Formel entfernen", Role::Aside, gate(had, "Die Zelle hat noch keine Formel"))
            .show(ctx, |ui| {
                ui.label(crate::i18n::trf("Formel für Zelle {}:", &[&cell_name(a.0, a.1)]));
                let r = ui.add(egui::TextEdit::singleline(&mut text).desired_width(370.0).font(egui::TextStyle::Monospace));
                if std::mem::take(&mut focus) {
                    r.request_focus();
                }
                ui.add_space(6.0);
                crate::app::syslook::field_row(ui, |ui| {
                    ui.label(tr("Zahlenformat:"));
                    crate::app::syslook::combo("pj_formula_number").width(110.0).selected_text(if number.is_empty() { tr("Automatisch") } else { &number }).show_ui(ui, |ui| {
                        for n in NUMBERS {
                            ui.selectable_value(&mut number, n.to_string(), if n.is_empty() { tr("Automatisch") } else { n });
                        }
                    });
                    ui.add_space(8.0);
                    ui.label(tr("Funktion:"));
                    crate::app::syslook::combo("pj_formula_fn").width(110.0).selected_text(tr("Funktion einfügen")).show_ui(ui, |ui| {
                        for (f, what) in FORMULA_FUNCTIONS {
                            if ui.selectable_label(false, f).tip(tr(what)).clicked() {
                                if text.trim().is_empty() {
                                    text = "=".into();
                                }
                                text.push_str(&formula_sample(f));
                            }
                        }
                    });
                });
                ui.add_space(6.0);
                match &result {
                    Ok((v, de)) => ui.label(crate::i18n::trf("Ergebnis: {}", &[&mindfrei_core::table::format_as(*v, &number, *de)])),
                    Err(e) => ui.colored_label(Color32::from_rgb(200, 60, 50), crate::i18n::tr_dyn(e)),
                };
                hint(ui, tr("Zellen heißen wie in einer Tabellenkalkulation A1, B2:B5; ABOVE, BELOW, LEFT und RIGHT meinen die Zellen daneben. F9 rechnet neu."));
            });
        if r.is("OK") || r.is("Formel entfernen") {
            let f = if r.is("OK") { json!(text) } else { Json::Null };
            self.exec("table.formula", json!({"id": id, "row": a.0, "col": a.1, "formula": f, "number": if number.is_empty() { Json::Null } else { json!(number) }}));
            return None;
        }
        (!r.cancel).then_some(TableDlg::Formula { text, number, focus })
    }

    pub(super) fn text_target_dialog(&mut self, ctx: &egui::Context, mut sep: usize, mut other: String) -> Option<TableDlg> {
        let id = self.table_topic()?;
        let ok = separator(&separator_id(sep, &other)).is_some();
        let r = Dialog::new(tr("Tabelle in Text umwandeln")).width(280.0).button_if("OK", Role::Default, gate(ok, NO_SEPARATOR)).button("Abbrechen", Role::Cancel).show(ctx, |ui| {
            heading(ui, "Text trennen durch");
            separator_choice(ui, &mut sep, &mut other);
        });
        if r.is("OK") {
            self.leave_table();
            self.exec("table.toText", json!({"id": id, "separator": separator_id(sep, &other)}));
            return None;
        }
        (!r.cancel).then_some(TableDlg::ToText { sep, other })
    }

    /// Trennzeichen vorschlagen, das im Text am häufigsten vorkommt.
    pub(in crate::app) fn open_text_to_table(&mut self) {
        self.commit_edit();
        let Some(text) = self.s.map.nodes.get(self.s.sel).map(|n| n.text.clone()) else { return };
        let sep = if text.contains('\t') { 1 } else if text.contains(';') { 2 } else if text.contains(',') { 3 } else { 0 };
        self.tbl.dlg = Some(TableDlg::FromText { cols: guess_cols(&text, sep, ""), sep, other: "-".into() });
    }

    pub(super) fn text_source_dialog(&mut self, ctx: &egui::Context, mut cols: usize, mut sep: usize, mut other: String) -> Option<TableDlg> {
        let id = self.s.sel;
        let text = self.s.map.nodes.get(id)?.text.clone();
        let before = (sep, other.clone());
        let ok = separator(&separator_id(sep, &other)).is_some();
        let r = Dialog::new(tr("Text in Tabelle umwandeln")).width(280.0).button_if("OK", Role::Default, gate(ok, NO_SEPARATOR)).button("Abbrechen", Role::Cancel).show(ctx, |ui| {
            heading(ui, "Tabellengröße");
            let first = number(ui, "Spaltenanzahl:", &mut cols, MAX_COLS);
            crate::app::dialog::first_field(ui, &first);
            heading(ui, "Text trennen bei");
            separator_choice(ui, &mut sep, &mut other);
        });
        if before != (sep, other.clone()) {
            cols = guess_cols(&text, sep, &other);
        }
        if r.is("OK") {
            if self.exec("table.fromText", json!({"id": id, "separator": separator_id(sep, &other), "cols": cols})).is_some() {
                self.enter_cell(id, (0, 0), Caret::Start);
                self.ribbon_tab = ribbon::TD_TAB;
            }
            return None;
        }
        (!r.cancel).then_some(TableDlg::FromText { cols, sep, other })
    }
}

fn guess_cols(text: &str, sep: usize, other: &str) -> usize {
    match separator(&separator_id(sep, other)) {
        Some(s) if s != "\n" => text.lines().map(|l| l.split(&s).count()).max().unwrap_or(1).clamp(1, MAX_COLS),
        _ => 1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::surfaces;

    /// Der Typ folgt der gewählten Spalte und der Überschrift: „9“ kommt vor „10“.
    #[test]
    fn the_type_follows_the_column_and_the_heading() {
        let mut p = surfaces::start(|_| {});
        let id = p.app.s.sel;
        p.app.s.execute("node.table", json!({"id": id, "cells": [["Name", "Preis"], ["b", "10"], ["a", "9"]]})).unwrap();
        p.app.select_cells(id, (0, 1), (0, 1));
        p.frames(vec![], 3);
        p.app.open_table_sort();
        p.frames(vec![], 3);
        let kind = |p: &crate::app::buttons::Probe| match &p.app.tbl.dlg {
            Some(TableDlg::Sort(s)) => (s.header, s.keys[0].1),
            _ => panic!("Fenster zu"),
        };
        if kind(&p).0 {
            p.press("Keine Überschrift");
        }
        assert_eq!(kind(&p), (false, 0));
        p.press("Überschrift");
        assert_eq!(kind(&p), (true, 1));
        p.press("OK");
        let t = p.app.table_of(id).unwrap();
        assert_eq!((t.cells[0][1].as_str(), t.cells[1][1].as_str(), t.cells[2][1].as_str()), ("Preis", "9", "10"));
    }
}
