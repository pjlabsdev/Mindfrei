//! Befehle der Tabellenwerkzeuge (Menüband, Tasten, Rechtsklick) und das Rechtsklickmenü.

use super::super::icons::Icon;
use super::super::ribbon::Tok;
use super::insert_menu::item;
use super::*;
use egui::Ui;

/// Tatsächliche Spaltenbreiten und Zeilenhöhen, wie zuletzt gezeichnet.
pub(super) fn drawn_sizes(id: NodeId) -> Option<(Vec<f32>, Vec<f32>)> {
    let h = draw::table_hits().into_iter().find(|h| h.id == id)?;
    let sizes = |l: &[f32]| l.windows(2).map(|w| w[1] - w[0]).collect();
    Some((sizes(&h.grid.xs), sizes(&h.grid.ys)))
}

impl Mindfrei {
    /// Befehle `table.*` der Oberfläche; steht die Einfügemarke in einer Tabelle, auch die
    /// Schrift- und Absatzbefehle. `false`: nicht zuständig.
    pub(in crate::app) fn table_run(&mut self, id: &str) -> bool {
        if let Some(cmd) = id.strip_prefix("table.") {
            return self.table_command(cmd);
        }
        if self.cell_cursor().is_none() {
            return false;
        }
        let Some(l) = self.cell_look() else { return false };
        match id {
            "node.bold" => drop(self.exec_cells("table.format", json!({"bold": !l.bold}))),
            "node.italic" => drop(self.exec_cells("table.format", json!({"italic": !l.italic}))),
            "node.underline" => drop(self.exec_cells("table.format", json!({"underline": !l.underline}))),
            "align.left" | "align.center" | "align.right" => drop(self.exec_cells("table.format", json!({"align": &id["align.".len()..]}))),
            "font.bigger" => drop(self.exec_cells("table.fontStep", json!({"delta": 1}))),
            "font.smaller" => drop(self.exec_cells("table.fontStep", json!({"delta": -1}))),
            "font.biggerPt" => drop(self.exec_cells("table.fontStep", json!({"delta": 1, "points": true}))),
            "font.smallerPt" => drop(self.exec_cells("table.fontStep", json!({"delta": -1, "points": true}))),
            "format.clearChar" => drop(self.exec_cells("table.format", json!({"clear": true}))),
            "edit.copy" | "edit.cut" => {
                let Some(t) = self.cells_text() else { return true };
                self.last_copy = t.clone();
                self.pending_copy = Some(t);
                self.s.clipboard = None;
                if id == "edit.cut" {
                    self.exec_cells("table.clear", json!({}));
                }
                self.status = if id == "edit.cut" { "Ausgeschnitten" } else { "Kopiert" }.into();
            }
            "edit.paste" => {
                let t = self.last_copy.clone();
                if !t.is_empty() {
                    self.paste_cells(&t);
                }
            }
            _ => return false,
        }
        true
    }

    /// Formatbefehle für Punkte (Register Start) in einer Tabelle auf die Zellen anwenden.
    pub(in crate::app) fn table_redirect(&mut self, cmd: &str, p: &Json) -> bool {
        if self.cell_cursor().is_none() {
            return false;
        }
        match cmd {
            // die Schriftart gilt für den ganzen Punkt
            "node.font" if p.get("family").is_none() => drop(self.exec_cells("table.format", p.clone())),
            "format.marker" => {
                let c = p.get("color").cloned().unwrap_or_default();
                self.exec_cells("table.fill", json!({"color": c}));
            }
            "node.changeCase" => drop(self.exec_cells("table.case", p.clone())),
            "node.fontStep" => drop(self.exec_cells("table.fontStep", p.clone())),
            "format.clear" => drop(self.exec_cells("table.format", json!({"clear": true}))),
            _ => return false,
        }
        true
    }

    fn table_command(&mut self, cmd: &str) -> bool {
        // ohne Tabelle: nur die Befehle zum Anlegen
        match cmd {
            "insertDialog" => {
                self.commit_edit();
                let (cols, rows) = self.tbl.default_size;
                self.tbl.dlg = Some(TableDlg::Insert { cols, rows, fit: 1, width: 100.0, keep: false });
                return true;
            }
            "draw" | "erase" => {
                self.commit_edit();
                self.view = View::Map;
                let want = if cmd == "draw" { DrawTool::Pen } else { DrawTool::Eraser };
                self.tbl.tool = if self.tbl.tool == want { DrawTool::Off } else { want };
                return true;
            }
            "fromTextDialog" => {
                self.open_text_to_table();
                return true;
            }
            _ => {}
        }
        let Some((id, a)) = self.table_target() else {
            self.status = crate::i18n::tr("Dafür zuerst eine Tabelle auswählen").to_string();
            return true;
        };
        let Some(t) = self.table_of(id) else { return true };
        let (rows, cols) = (t.rows(), t.cols());
        let (nr, nc) = (a.2 - a.0 + 1, a.3 - a.1 + 1);
        match cmd {
            "selectCell" => self.select_cells(id, (a.0, a.1), (a.0, a.1)),
            "selectRow" => self.select_cells(id, (a.0, 0), (a.2, cols - 1)),
            "selectCol" => self.select_cells(id, (0, a.1), (rows - 1, a.3)),
            "selectTable" => self.select_table(id),
            "gridlines" => self.tbl.gridlines = !self.tbl.gridlines,
            "rowAbove" | "rowBelow" => {
                let below = cmd == "rowBelow";
                let n = nr;
                if self.exec("table.insert", json!({"id": id, "row": if below { a.2 } else { a.0 }, "after": below, "count": n})).is_some() {
                    let at = if below { a.2 + 1 } else { a.0 };
                    self.after_insert(id, (at, 0), (at + n - 1, cols - 1));
                }
            }
            "colLeft" | "colRight" => {
                let right = cmd == "colRight";
                let n = nc;
                if self.exec("table.insert", json!({"id": id, "col": if right { a.3 } else { a.1 }, "after": right, "count": n})).is_some() {
                    let at = if right { a.3 + 1 } else { a.1 };
                    self.after_insert(id, (0, at), (rows - 1, at + n - 1));
                }
            }
            "insertCellsDialog" => self.tbl.dlg = Some(TableDlg::InsertCells(1)),
            "deleteCellsDialog" => self.tbl.dlg = Some(TableDlg::DeleteCells(0)),
            "deleteRows" if nr < rows => drop(self.exec("table.delete", json!({"id": id, "row": a.0, "count": nr}))),
            "deleteCols" if nc < cols => drop(self.exec("table.delete", json!({"id": id, "col": a.1, "count": nc}))),
            "deleteTable" | "deleteRows" | "deleteCols" => {
                self.leave_table();
                self.exec("node.table", json!({"id": id, "remove": true}));
            }
            "mergeCells" => {
                if nr * nc > 1 && self.exec_cells("table.merge", json!({})).is_some() {
                    self.select_cells(id, (a.0, a.1), (a.0, a.1));
                }
            }
            "splitDialog" => {
                let several = t.fmt.span(a.0, a.1).is_none_or(|s| s != (nr, nc));
                self.tbl.dlg = Some(TableDlg::Split { cols: if several { nc } else { 2 }, rows: if several { nr } else { 1 }, merge: several, several });
            }
            "splitHere" => {
                if let Some(v) = self.exec("table.splitTable", json!({"id": id, "row": a.0})) {
                    if let Some(new) = v["id"].as_u64() {
                        self.enter_cell(new as usize, (0, a.1), Caret::Start);
                    }
                }
            }
            "fit.content" => drop(self.exec("table.sizes", json!({"id": id, "widths": []}))),
            "fit.window" | "fit.fixed" => {
                if let Some((w, _)) = drawn_sizes(id) {
                    let f = if cmd == "fit.window" { self.window_width() / w.iter().sum::<f32>().max(1.0) } else { 1.0 };
                    self.exec("table.sizes", json!({"id": id, "widths": w.iter().map(|x| x * f).collect::<Vec<_>>()}));
                }
            }
            "distributeRows" | "distributeCols" => {
                let Some((w, h)) = drawn_sizes(id) else { return true };
                let by_rows = cmd == "distributeRows";
                let (sizes, from, to) = if by_rows { (h, a.0, a.2) } else { (w, a.1, a.3) };
                // ohne Markierung mehrerer Zeilen bzw. Spalten gilt der Befehl der ganzen Tabelle
                let (from, to) = if from == to { (0, sizes.len() - 1) } else { (from, to) };
                let Some(part) = sizes.get(from..=to) else { return true };
                let mean = part.iter().sum::<f32>() / part.len() as f32;
                let (cmd, p) = if by_rows { ("table.height", json!({"id": id, "row": from, "rows": to - from + 1, "height": mean})) } else { ("table.width", json!({"id": id, "col": from, "cols": to - from + 1, "width": mean})) };
                self.exec(cmd, p);
            }
            "turn" => {
                let now = t.fmt.look(a.0, a.1, rows, cols).turn;
                let next = match now {
                    0 => 90,
                    90 => 270,
                    _ => 0,
                };
                self.exec_cells("table.format", json!({"turn": next}));
            }
            "props" => self.open_table_props(0),
            "margins" => self.open_table_props(0),
            "sortDialog" => self.open_table_sort(),
            "formulaDialog" => {
                if self.cell_cursor().is_none() {
                    self.enter_cell(id, (rows - 1, cols - 1), Caret::End);
                }
                self.open_cell_formula();
            }
            "toTextDialog" => self.tbl.dlg = Some(TableDlg::ToText { sep: 1, other: "-".into() }),
            "clear" => drop(self.exec_cells("table.clear", json!({}))),
            "recalc" | "transpose" => drop(self.exec(&format!("table.{cmd}"), json!({"id": id}))),
            _ => return false,
        }
        true
    }

    /// Nach dem Einfügen die neuen Zeilen bzw. Spalten markieren (wie in Word).
    fn after_insert(&mut self, id: NodeId, from: (usize, usize), to: (usize, usize)) {
        self.select_cells(id, from, to);
    }

    /// Rechtsklickmenü einer Tabelle.
    pub(super) fn table_context(&mut self, resp: &egui::Response) {
        resp.context_menu(|ui| {
            crate::app::syslook::menu_style(ui);
            self.table_context_items(ui);
        });
    }

    pub(in crate::app) fn table_context_items(&mut self, ui: &mut Ui) {
        let k = Tok::of(self.theme());
        let Some((id, a)) = self.table_target() else { return };
        let Some(t) = self.table_of(id) else { return };
        let one = t.fmt.span(a.0, a.1) == Some((a.2 - a.0 + 1, a.3 - a.1 + 1));
        ui.set_min_width(210.0);
        let mut run = None;
        let mut entry = |ui: &mut Ui, icon: Icon, label: &str, cmd: &'static str, ok: bool| {
            if item(ui, &k, icon, label, ok).clicked() {
                run = Some(cmd);
                ui.close();
            }
        };
        entry(ui, Icon::Cut, "Ausschneiden", "edit.cut", true);
        entry(ui, Icon::Copy, "Kopieren", "edit.copy", true);
        entry(ui, Icon::Paste, "Einfügen", "edit.paste", !self.last_copy.is_empty());
        ui.separator();
        let sub = |s: &str| format!("       {}", crate::i18n::tr(s));
        ui.menu_button(format!("       {}", crate::i18n::trc("Register", "Einfügen")), |ui| {
            crate::app::syslook::menu_style(ui);
            ui.set_min_width(230.0);
            entry(ui, Icon::ColLeft, "Spalten nach links einfügen", "table.colLeft", true);
            entry(ui, Icon::ColRight, "Spalten nach rechts einfügen", "table.colRight", true);
            entry(ui, Icon::RowAbove, "Zeilen oberhalb einfügen", "table.rowAbove", true);
            entry(ui, Icon::RowBelow, "Zeilen unterhalb einfügen", "table.rowBelow", true);
            entry(ui, Icon::CellSplit, "Zellen einfügen …", "table.insertCellsDialog", true);
        });
        ui.menu_button(sub("Löschen"), |ui| {
            crate::app::syslook::menu_style(ui);
            ui.set_min_width(200.0);
            entry(ui, Icon::CellMerge, "Zellen löschen …", "table.deleteCellsDialog", true);
            entry(ui, Icon::ColsEven, "Spalten löschen", "table.deleteCols", true);
            entry(ui, Icon::RowsEven, "Zeilen löschen", "table.deleteRows", true);
            entry(ui, Icon::TableDelete, "Tabelle löschen", "table.deleteTable", true);
        });
        ui.menu_button(sub("Auswählen"), |ui| {
            crate::app::syslook::menu_style(ui);
            ui.set_min_width(200.0);
            entry(ui, Icon::Selection, "Zelle auswählen", "table.selectCell", true);
            entry(ui, Icon::Selection, "Spalte auswählen", "table.selectCol", true);
            entry(ui, Icon::Selection, "Zeile auswählen", "table.selectRow", true);
            entry(ui, Icon::Selection, "Tabelle auswählen", "table.selectTable", true);
        });
        ui.separator();
        if one {
            entry(ui, Icon::CellSplit, "Zellen teilen …", "table.splitDialog", true);
        } else {
            entry(ui, Icon::CellMerge, "Zellen verbinden", "table.mergeCells", true);
        }
        entry(ui, Icon::RowsEven, "Zeilen gleichmäßig verteilen", "table.distributeRows", true);
        entry(ui, Icon::ColsEven, "Spalten gleichmäßig verteilen", "table.distributeCols", true);
        entry(ui, Icon::TextTurn, "Textrichtung", "table.turn", true);
        entry(ui, Icon::Settings, "Tabelleneigenschaften …", "table.props", true);
        if let Some(c) = run {
            self.run(c);
        }
    }
}
