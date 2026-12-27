//! Einfügemarke und Markierung: betreten, bewegen, Text in den Verlauf übernehmen.

use super::*;

/// Kennung des Eingabefelds in der Zelle.
pub(in crate::app) fn cell_field() -> egui::Id {
    egui::Id::unique("pj_table_cell")
}

impl Mindfrei {
    /// Text der Zelle, in der gerade geschrieben wird, ist noch nicht im Verlauf.
    pub(in crate::app) fn writing_cell(&self) -> bool {
        self.tbl.cur.as_ref().and_then(|c| c.edit.as_ref()).is_some_and(|e| e.text != e.original)
    }

    fn live_cell(&mut self, id: NodeId, at: (usize, usize)) -> Option<&mut String> {
        self.s.map.nodes.get_mut(id).filter(|n| n.alive)?.table.as_mut()?.get_mut(at.0)?.get_mut(at.1)
    }

    /// Geschriebenen Text als einen Schritt in den Verlauf übernehmen; die Einfügemarke bleibt.
    pub(in crate::app) fn flush_cell(&mut self) {
        let Some(c) = &mut self.tbl.cur else { return };
        let (id, at) = (c.id, c.anchor);
        let Some(e) = c.edit.as_mut().filter(|e| e.text != e.original) else { return };
        let text = e.text.clone();
        let original = std::mem::replace(&mut e.original, text.clone());
        let Some(live) = self.live_cell(id, at) else { return };
        // der Verlauf soll den Stand vor dem Schreiben kennen
        *live = original;
        if let Err(m) = self.s.execute("table.cell", json!({"id": id, "row": at.0, "col": at.1, "text": text})) {
            self.failed(&m);
        }
        self.run_search();
    }

    /// Getippten Text sofort in der Map zeigen.
    pub(super) fn show_live(&mut self) {
        let Some(c) = &self.tbl.cur else { return };
        let (id, at) = (c.id, c.anchor);
        let Some(text) = c.edit.as_ref().map(|e| e.text.clone()) else { return };
        if let Some(live) = self.live_cell(id, at) {
            if *live != text {
                *live = text;
            }
        }
    }

    /// Nach einem Befehl: Einfügemarke in die Tabelle zurückholen und ihren Text neu lesen.
    pub(in crate::app) fn sync_cell(&mut self) {
        let Some(c) = &self.tbl.cur else { return };
        let Some(t) = self.table_of(c.id).filter(|t| t.rows() > 0 && t.cols() > 0) else {
            self.tbl.cur = None;
            self.tbl.drag = None;
            return;
        };
        let clamp = |p: (usize, usize)| (p.0.min(t.rows() - 1), p.1.min(t.cols() - 1));
        let Some(c) = &mut self.tbl.cur else { return };
        (c.anchor, c.head) = (clamp(c.anchor), clamp(c.head));
        if let Some(e) = &mut c.edit {
            c.anchor = t.fmt.anchor(c.anchor.0, c.anchor.1);
            c.head = c.anchor;
            let text = &t.cells[c.anchor.0][c.anchor.1];
            if *text != e.text {
                e.text = text.clone();
                e.caret = Caret::End;
            }
            e.original = e.text.clone();
        }
    }

    /// In die Tabelle eines gesperrten Punkts lässt sich nichts schreiben: beim Versuch sagen, warum.
    pub(super) fn explain_locked(&mut self, id: NodeId) {
        if self.s.map.nodes[id].locked() {
            self.refuse(Some("Text ändern"), gates::LOCKED);
        }
    }

    /// Einfügemarke in eine Zelle setzen. Ein gesperrter Punkt lässt sich nur markieren.
    pub(in crate::app) fn enter_cell(&mut self, id: NodeId, at: (usize, usize), caret: Caret) {
        if self.edit.is_some() {
            self.commit_edit();
        }
        self.flush_cell();
        let Some(t) = self.table_of(id) else { return };
        let at = t.fmt.anchor(at.0.min(t.rows() - 1), at.1.min(t.cols() - 1));
        let locked = self.s.map.nodes[id].locked();
        if locked {
            self.status = gates::LOCKED.to_string();
        }
        let text = t.cells[at.0][at.1].clone();
        let edit = (!locked).then(|| CellEdit { original: text.clone(), text, caret, at: CaretAt::default() });
        self.pick_table(id);
        self.tbl.cur = Some(Cursor { id, anchor: at, head: at, edit });
    }

    /// Zellen markieren (ohne Einfügemarke).
    pub(in crate::app) fn select_cells(&mut self, id: NodeId, anchor: (usize, usize), head: (usize, usize)) {
        self.flush_cell();
        self.pick_table(id);
        self.tbl.cur = Some(Cursor { id, anchor, head, edit: None });
    }

    pub(in crate::app) fn select_table(&mut self, id: NodeId) {
        if let Some(t) = self.table_of(id) {
            self.select_cells(id, (0, 0), (t.rows() - 1, t.cols() - 1));
        }
    }

    fn pick_table(&mut self, id: NodeId) {
        self.s.sel = id;
        self.multi.clear();
        self.sel_arrow = None;
        self.deselected = None;
        self.mini_hidden_for = None;
    }

    pub(in crate::app) fn leave_table(&mut self) {
        self.flush_cell();
        self.tbl.cur = None;
        self.tbl.drag = None;
    }

    /// Einfügemarke fallen lassen, sobald etwas anderes ausgewählt ist.
    pub(super) fn check_cursor(&mut self) {
        if self.tbl.cur.is_some() && self.cell_cursor().is_none() {
            self.leave_table();
        }
        if !self.table_tabs_shown() && self.tbl.tool == DrawTool::Eraser {
            self.tbl.tool = DrawTool::Off;
        }
    }

    /// Tab bzw. Umschalt+Tab: nächste bzw. vorige Zelle; hinter der letzten kommt eine neue Zeile.
    pub(super) fn tab_cell(&mut self, back: bool) {
        let Some((id, a)) = self.cell_range() else { return };
        self.flush_cell();
        let Some(t) = self.table_of(id) else { return };
        let (rows, cols) = (t.rows(), t.cols());
        let here = if back { a.0 * cols + a.1 } else { t.fmt.anchor(a.2, a.3).0 * cols + t.fmt.anchor(a.2, a.3).1 };
        let open = |i: &usize| t.fmt.span(i / cols, i % cols).is_some();
        let next = if back { (0..here).rev().find(open) } else { (here + 1..rows * cols).find(open) };
        match next {
            Some(i) => self.enter_cell(id, (i / cols, i % cols), Caret::All),
            None if back => {}
            None => {
                if self.exec("table.insert", json!({"id": id, "row": rows - 1, "after": true})).is_some() {
                    self.enter_cell(id, (rows, 0), Caret::All);
                }
            }
        }
    }

    /// Nachbarzelle in eine Richtung (über verbundene Zellen hinweg).
    fn neighbour(&self, id: NodeId, at: (usize, usize), d: (isize, isize)) -> Option<(usize, usize)> {
        let t = self.table_of(id)?;
        let a = t.fmt.anchor(at.0, at.1);
        let (rs, cs) = t.fmt.span(a.0, a.1).unwrap_or((1, 1));
        let step = |p: usize, size: usize, d: isize, max: usize| match d {
            0 => Some(p),
            1 => Some(p + size).filter(|x| *x < max),
            _ => p.checked_sub(1),
        };
        // quer zur Bewegung die Zeile bzw. Spalte behalten, aus der man kommt
        let (r, c) = if d.0 == 0 { (at.0, a.1) } else { (a.0, at.1) };
        Some((step(r, rs, d.0, t.rows())?, step(c, cs, d.1, t.cols())?))
    }

    /// Pfeiltaste: mit Umschalt die Markierung erweitern, sonst in die Nachbarzelle gehen.
    pub(super) fn arrow_cell(&mut self, d: (isize, isize), extend: bool) {
        let Some(c) = &self.tbl.cur else { return };
        let (id, anchor, head, writing) = (c.id, c.anchor, c.head, c.edit.is_some());
        let next = self.neighbour(id, head, d);
        if extend {
            let head = next.unwrap_or(head);
            self.select_cells(id, anchor, head);
            return;
        }
        match next {
            // aus einer Markierung heraus: Einfügemarke an deren Ende
            _ if !writing => self.enter_cell(id, head, Caret::End),
            // links/rechts am Zeilenrand geht es in der vorigen bzw. nächsten Zeile weiter
            None if d == (0, 1) => {
                if let Some(t) = self.table_of(id).filter(|t| anchor.0 + 1 < t.rows()) {
                    let row = anchor.0 + t.fmt.span(anchor.0, anchor.1).map_or(1, |s| s.0);
                    if row < t.rows() {
                        self.enter_cell(id, (row, 0), Caret::Start);
                    }
                }
            }
            None if d == (0, -1) => {
                if let Some(t) = self.table_of(id).filter(|_| anchor.0 > 0) {
                    self.enter_cell(id, (anchor.0 - 1, t.cols() - 1), Caret::End);
                }
            }
            Some(at) => self.enter_cell(id, at, if d == (0, 1) || d == (1, 0) { Caret::Start } else { Caret::End }),
            None => {}
        }
    }

    /// Zellen im Bereich als Text (Tab zwischen Zellen, Zeilenumbruch zwischen Zeilen).
    pub(super) fn cells_text(&self) -> Option<String> {
        let (id, a) = self.cell_range()?;
        let t = self.table_of(id)?;
        let quote = |s: &String| if s.contains(['\n', '\t', '"']) { format!("\"{}\"", s.replace('"', "\"\"")) } else { s.clone() };
        Some(t.cells[a.0..=a.2].iter().map(|r| r[a.1..=a.3].iter().map(quote).collect::<Vec<_>>().join("\t")).collect::<Vec<_>>().join("\n"))
    }

    /// Kopierte Zellen ab der linken oberen Zelle einfügen; die Tabelle wächst bei Bedarf.
    pub(in crate::app) fn paste_cells(&mut self, text: &str) {
        let Some((id, a)) = self.cell_range() else { return };
        let cells = split_cells(text);
        let size = (cells.len(), cells.iter().map(Vec::len).max().unwrap_or(0));
        if size.1 > 0 && self.exec("table.paste", json!({"id": id, "row": a.0, "col": a.1, "cells": cells})).is_some() && size != (1, 1) {
            self.select_cells(id, (a.0, a.1), (a.0 + size.0 - 1, a.1 + size.1 - 1));
        }
    }

    /// Rücktaste mit markierten Zellen: ganze Tabelle, Zeilen oder Spalten löschen, sonst nachfragen.
    pub(super) fn remove_cells(&mut self) {
        let Some((id, a)) = self.cell_range() else { return };
        let Some(t) = self.table_of(id) else { return };
        let (all_rows, all_cols) = (a.0 == 0 && a.2 + 1 == t.rows(), a.1 == 0 && a.3 + 1 == t.cols());
        match (all_rows, all_cols) {
            (true, true) => self.run("table.deleteTable"),
            (_, true) => self.run("table.deleteRows"),
            (true, _) => self.run("table.deleteCols"),
            _ => self.run("table.deleteCellsDialog"),
        }
    }
}

/// Zelle in Anführungszeichen am Anfang von `rest`: ihr Text und wo sie endet. Tabellenprogramme
/// setzen die Zeichen nur um Umbrüche und Tabulatoren; ein einzelnes `"` am Anfang ist Text.
fn quoted_cell(rest: &str) -> Option<(String, usize)> {
    let body = rest.strip_prefix('"')?;
    let mut out = String::new();
    let mut at = 0;
    while let Some(i) = body[at..].find('"') {
        out.push_str(&body[at..at + i]);
        at += i + 1;
        if !body[at..].starts_with('"') {
            return (body.len() == at || body[at..].starts_with(['\t', '\n'])).then_some((out, at + 1));
        }
        out.push('"');
        at += 1;
    }
    None
}

/// Text aus der Zwischenablage in Zellen zerlegen (Tab, Zeilenumbruch, Anführungszeichen).
pub(super) fn split_cells(text: &str) -> Vec<Vec<String>> {
    let text = text.replace('\r', "");
    let mut rest = text.trim_end_matches('\n');
    let mut rows = vec![Vec::new()];
    loop {
        let (cell, end) = quoted_cell(rest).unwrap_or_else(|| {
            let end = rest.find(['\t', '\n']).unwrap_or(rest.len());
            (rest[..end].to_string(), end)
        });
        if let Some(row) = rows.last_mut() {
            row.push(cell);
        }
        let mut left = rest[end..].chars();
        match left.next() {
            Some('\n') => rows.push(Vec::new()),
            Some(_) => {}
            None => return rows,
        }
        rest = left.as_str();
    }
}
