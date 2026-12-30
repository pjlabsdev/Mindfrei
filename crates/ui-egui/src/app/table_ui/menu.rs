//! Befehle der Tabellenwerkzeuge (Menüband, Tasten, Rechtsklick) und das Rechtsklickmenü.

use super::super::icons::Icon;
use super::super::ribbon::Tok;
use super::super::syslook::icon_sub;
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
        match id {
            "align.left" | "align.center" | "align.right" => drop(self.exec_cells("table.format", json!({"align": &id["align.".len()..]}))),
            "font.bigger" => self.cells_or(id, "table.fontStep", json!({"delta": 1}), gates::BIGGEST),
            "font.smaller" => self.cells_or(id, "table.fontStep", json!({"delta": -1}), gates::SMALLEST),
            "font.biggerPt" => self.cells_or(id, "table.fontStep", json!({"delta": 1, "points": true}), gates::BIGGEST),
            "font.smallerPt" => self.cells_or(id, "table.fontStep", json!({"delta": -1, "points": true}), gates::SMALLEST),
            "format.clearChar" => self.cells_or(id, "table.format", json!({"clear": true}), gates::PLAIN),
            "edit.copy" | "edit.cut" => {
                if !self.copy_cells() {
                    return true;
                }
                // geht das Leeren nicht (gesperrt), sagt der Hinweis es; kopiert ist trotzdem
                if id == "edit.copy" || self.exec_cells("table.clear", json!({})).is_some() {
                    self.status = if id == "edit.cut" { "Ausgeschnitten" } else { "Kopiert" }.into();
                }
            }
            _ => return false,
        }
        true
    }

    /// Wie `exec_cells`; bleibt dabei alles, wie es ist, sagt ein Hinweis, warum. `name`: Befehl der
    /// Oberfläche.
    pub(in crate::app) fn cells_or(&mut self, name: &str, cmd: &str, extra: Json, why: &str) {
        let before = self.s.revision();
        if self.exec_cells(cmd, extra).is_some() && self.s.revision() == before {
            self.no_change(gates::name_of(name), why);
        }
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
            self.refuse(gates::name_of(&format!("table.{cmd}")), gates::NO_TABLE);
            return true;
        };
        let Some(t) = self.table_of(id) else { return true };
        let (rows, cols) = (t.rows(), t.cols());
        let (nr, nc) = (a.2 - a.0 + 1, a.3 - a.1 + 1);
        match cmd {
            "selectCell" | "selectRow" | "selectCol" | "selectTable" => {
                let marked = |s: &Self| s.tbl.cur.as_ref().map(|c| (c.id, c.anchor, c.head, c.edit.is_some()));
                let before = marked(self);
                match cmd {
                    "selectCell" => self.select_cells(id, (a.0, a.1), (a.0, a.1)),
                    "selectRow" => self.select_cells(id, (a.0, 0), (a.2, cols - 1)),
                    "selectCol" => self.select_cells(id, (0, a.1), (rows - 1, a.3)),
                    _ => self.select_table(id),
                }
                if marked(self) == before {
                    self.no_change(gates::name_of(&format!("table.{cmd}")), "Das ist schon markiert");
                }
            }
            "gridlines" => self.tbl.gridlines = !self.tbl.gridlines,
            "rowAbove" | "rowBelow" => {
                let below = cmd == "rowBelow";
                let n = nr;
                if self.exec("table.insert", json!({"id": id, "row": if below { a.2 } else { a.0 }, "after": below, "count": n})).is_some() {
                    let at = if below { a.2 + 1 } else { a.0 };
                    self.after_insert(id, (at, 0), (at + n - 1, cols - 1));
                }
            }
            "rowUp" | "rowDown" => {
                let up = cmd == "rowUp";
                self.flush_cell();
                let written = self.tbl.cur.as_ref().and_then(|c| c.edit.as_ref()).map(|e| e.text.clone());
                let Some(v) = self.exec("table.moveRows", json!({"id": id, "row": a.0, "rows": nr, "up": up})) else { return true };
                let to = v["row"].as_u64().unwrap_or(0) as usize;
                if to == a.0 {
                    self.no_change(Some("Zeilen verschieben"), if up { "Das ist schon die erste Zeile" } else { "Das ist schon die letzte Zeile" });
                } else if let Some(c) = &mut self.tbl.cur {
                    // Einfügemarke und Markierung wandern mit
                    for p in [&mut c.anchor, &mut c.head] {
                        p.0 = (p.0 + to).saturating_sub(a.0);
                    }
                    // derselbe Text, also bleibt auch die Stelle darin
                    if let (Some(e), Some(text)) = (&mut c.edit, written) {
                        (e.text, e.caret) = (text, Caret::Keep);
                    }
                    self.sync_cell();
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
            "fit.content" => self.exec_or("table.fit.content", "table.sizes", json!({"id": id, "widths": []}), "Die Spalten richten sich schon nach ihrem Inhalt"),
            "fit.window" | "fit.fixed" => {
                if let Some((w, _)) = drawn_sizes(id) {
                    let f = if cmd == "fit.window" { self.window_width() / w.iter().sum::<f32>().max(1.0) } else { 1.0 };
                    let why = if cmd == "fit.window" { "Die Tabelle füllt das Fenster schon aus" } else { "Die Spalten haben schon feste Breiten" };
                    self.exec_or(&format!("table.{cmd}"), "table.sizes", json!({"id": id, "widths": w.iter().map(|x| x * f).collect::<Vec<_>>()}), why);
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
                if by_rows {
                    self.exec_or("table.distributeRows", "table.height", json!({"id": id, "row": from, "rows": to - from + 1, "height": mean}), "Die Zeilen sind schon gleich hoch");
                } else {
                    self.exec_or("table.distributeCols", "table.width", json!({"id": id, "col": from, "cols": to - from + 1, "width": mean}), "Die Spalten sind schon gleich breit");
                }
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
            "clear" => self.cells_or("table.clear", "table.clear", json!({}), "Die Zellen sind schon leer"),
            "recalc" => {
                let before = self.s.revision();
                let failed = self.exec("table.recalc", json!({"id": id})).map(|v| v["failed"].as_u64().unwrap_or(0));
                let name = gates::name_of("table.recalc");
                match failed {
                    Some(0) if self.s.revision() == before => self.no_change(name, "Alle Ergebnisse stimmen schon"),
                    Some(1) => self.tell(notice::Kind::Partly, name, "Eine Formel lässt sich nicht ausrechnen"),
                    Some(n) if n > 1 => self.tell(notice::Kind::Partly, name, &crate::i18n::trf("{} Formeln lassen sich nicht ausrechnen", &[&n])),
                    _ => {}
                }
            }
            "transpose" => self.exec_or("table.transpose", "table.transpose", json!({"id": id}), "Vertauscht sieht die Tabelle genauso aus"),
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
        // im Feld der Zelle liegt das Menü auf dem Feld, sonst auf der Tabelle
        let writing = self.tbl.cur.as_ref().is_some_and(|c| c.edit.is_some());
        let mut menu = egui::Popup::context_menu(resp);
        if writing == (resp.id == super::cells::cell_field()) && std::mem::take(&mut self.tbl.menu_key) {
            self.tbl.menu_at = self.cell_corner();
            self.aim_word(&resp.ctx, writing);
            menu = menu.open_memory(Some(egui::SetOpenCommand::Bool(true)));
            // die Pfeiltasten gehören dem Menü, danach geht das Schreiben weiter
            resp.ctx.memory_mut(|m| m.surrender_focus(super::cells::cell_field()));
            crate::app::edit_menu::ignore_resting_pointer(&resp.ctx);
        } else if resp.ctx.input(|i| i.pointer.button_pressed(egui::PointerButton::Secondary)) {
            self.tbl.menu_at = None;
            self.aim_word(&resp.ctx, writing && resp.id == super::cells::cell_field());
        }
        if let Some(at) = self.tbl.menu_at {
            menu = menu.at_position(at);
        }
        menu.show(|ui| {
            crate::app::syslook::menu_style(ui);
            self.table_context_items(ui);
        });
        if writing && self.tbl.menu_at.is_some() && !egui::Popup::is_any_open(&resp.ctx) {
            self.tbl.menu_at = None;
            if self.tbl.cur.as_ref().is_some_and(|c| c.edit.is_some()) && !self.review.dialog_open() {
                resp.ctx.memory_mut(|m| m.request_focus(super::cells::cell_field()));
            }
        }
    }

    /// Merkt sich das falsch geschriebene Wort an der Schreibmarke für das Menü.
    fn aim_word(&mut self, ctx: &egui::Context, writing: bool) {
        (self.tbl.menu_word, self.tbl.menu_near) = (None, None);
        let Some(text) = self.tbl.cur.as_ref().and_then(|c| c.edit.as_ref()).filter(|_| writing).map(|e| e.text.clone()) else { return };
        let caret = egui::text_edit::TextEditState::load(ctx, super::cells::cell_field()).and_then(|s| s.cursor.char_range());
        let Some(at) = caret else { return };
        let byte = crate::app::edit_menu::byte_at(&text, at.primary.index.into());
        if let Some((lang, ignore)) = self.spell_live() {
            self.tbl.menu_word = crate::app::spell_ui::wrong_word(&text, byte, &lang, &ignore);
        }
        if self.tbl.menu_word.is_none() {
            self.tbl.menu_near = self.near_word(&text, byte);
        }
    }

    /// Ersetzt `word` an der Stelle `range` der Zelle, in der man schreibt; die Schreibmarke steht dahinter.
    fn put_word(&mut self, ctx: &egui::Context, range: std::ops::Range<usize>, word: &str, with: &str) {
        let Some(e) = self.tbl.cur.as_mut().and_then(|c| c.edit.as_mut()) else { return };
        if e.text.get(range.clone()) == Some(word) {
            let end = egui::text::CCursor::new(e.text[..range.start].chars().count() + with.chars().count());
            e.text.replace_range(range, with);
            crate::app::edit_menu::select(ctx, super::cells::cell_field(), egui::text::CCursorRange::one(end));
            self.show_live();
        }
    }

    /// Untere linke Ecke der Zelle, in der man steht, auf dem Bildschirm.
    fn cell_corner(&self) -> Option<egui::Pos2> {
        let (id, a) = self.cell_range()?;
        let h = draw::table_hits().into_iter().find(|h| h.id == id)?;
        Some(h.grid.cell_rect(h.origin, h.z, a.0, a.1).left_bottom() + egui::vec2(4.0, 2.0))
    }

    pub(in crate::app) fn table_context_items(&mut self, ui: &mut Ui) {
        let k = Tok::of(self.theme());
        let Some((id, a)) = self.table_target() else { return };
        let Some(t) = self.table_of(id) else { return };
        if let Some((range, word, found)) = self.tbl.menu_word.clone() {
            let (acted, with) = self.word_entries(ui, &word, &found);
            if let Some(with) = with {
                self.put_word(ui.ctx(), range, &word, &with);
            }
            if acted {
                // die Vorschläge bleiben bis zum Schließen stehen: rückten die Einträge darunter auf,
                // träfe dieselbe Eingabetaste im selben Bild noch einen zweiten
                return ui.close();
            }
        }
        if let Some(near) = self.tbl.menu_near.clone() {
            if let Some((range, with)) = self.synonym_menu(ui, &near) {
                self.put_word(ui.ctx(), range, &near.word, &with);
                return ui.close();
            }
            ui.separator();
        }
        let one = t.fmt.span(a.0, a.1) == Some((a.2 - a.0 + 1, a.3 - a.1 + 1));
        ui.set_min_width(210.0);
        let mut run = None;
        let mut entry = |ui: &mut Ui, icon: Icon, label: &str, cmd: &'static str| {
            if item(ui, &k, icon, label, self.gate(cmd)).clicked() {
                run = Some(cmd);
                ui.close();
            }
        };
        entry(ui, Icon::Cut, "Ausschneiden", "edit.cut");
        entry(ui, Icon::Copy, "Kopieren", "edit.copy");
        entry(ui, Icon::Paste, "Einfügen", "edit.paste");
        ui.separator();
        icon_sub(ui, Some(Icon::CellsInsert), crate::i18n::trc("Register", "Einfügen"), |ui| {
            ui.set_min_width(230.0);
            entry(ui, Icon::ColLeft, "Spalten nach links einfügen", "table.colLeft");
            entry(ui, Icon::ColRight, "Spalten nach rechts einfügen", "table.colRight");
            entry(ui, Icon::RowAbove, "Zeilen oberhalb einfügen", "table.rowAbove");
            entry(ui, Icon::RowBelow, "Zeilen unterhalb einfügen", "table.rowBelow");
            entry(ui, Icon::CellsInsert, "Zellen einfügen …", "table.insertCellsDialog");
        });
        icon_sub(ui, Some(Icon::TableDelete), "Löschen", |ui| {
            ui.set_min_width(200.0);
            entry(ui, Icon::CellsDelete, "Zellen löschen …", "table.deleteCellsDialog");
            entry(ui, Icon::ColsDelete, "Spalten löschen", "table.deleteCols");
            entry(ui, Icon::RowsDelete, "Zeilen löschen", "table.deleteRows");
            entry(ui, Icon::TableDelete, "Tabelle löschen", "table.deleteTable");
        });
        icon_sub(ui, Some(Icon::Selection), "Auswählen", |ui| {
            ui.set_min_width(200.0);
            entry(ui, Icon::Selection, "Zelle auswählen", "table.selectCell");
            entry(ui, Icon::Selection, "Spalte auswählen", "table.selectCol");
            entry(ui, Icon::Selection, "Zeile auswählen", "table.selectRow");
            entry(ui, Icon::Selection, "Tabelle auswählen", "table.selectTable");
        });
        ui.separator();
        if one {
            entry(ui, Icon::CellSplit, "Zellen teilen …", "table.splitDialog");
        } else {
            entry(ui, Icon::CellMerge, "Zellen verbinden", "table.mergeCells");
        }
        entry(ui, Icon::RowsEven, "Zeilen gleichmäßig verteilen", "table.distributeRows");
        entry(ui, Icon::ColsEven, "Spalten gleichmäßig verteilen", "table.distributeCols");
        entry(ui, Icon::TextTurn, "Textrichtung", "table.turn");
        entry(ui, Icon::TableProps, "Tabelleneigenschaften …", "table.props");
        ui.separator();
        entry(ui, Icon::Link, "Link …", "node.link");
        entry(ui, Icon::Comment, "Neuer Kommentar", "node.commentEdit");
        if let Some(c) = run {
            if matches!(c, "node.link" | "node.commentEdit") {
                // die Schreibmarke geht ins Feld nebenan, nicht zurück in die Zelle
                self.tbl.menu_at = None;
            }
            self.run(c);
        }
    }
}
