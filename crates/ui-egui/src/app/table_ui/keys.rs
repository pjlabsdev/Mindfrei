//! Tasten in Tabellen: wie in Word, solange die Einfügemarke oder eine Markierung darin steht.

use super::cells::cell_field;
use crate::app::shortcuts::word::{next_case, OUTLINE};
use super::*;

/// Befehle des Registers Start, die in einer Tabelle für die Zellen gelten.
const LETTERS: [(Key, &str); 7] = [
    (Key::B, "node.bold"),
    (Key::I, "node.italic"),
    (Key::U, "node.underline"),
    (Key::L, "align.left"),
    (Key::E, "align.center"),
    (Key::R, "align.right"),
    (Key::CloseBracket, "font.biggerPt"),
];

impl Mindfrei {
    /// Tasten für die Tabelle verarbeiten; gehört der Fokus einem anderen Feld, geschieht nichts.
    pub(in crate::app) fn table_keys(&mut self, ctx: &egui::Context) {
        // Esc legt erst Stift bzw. Radierer weg, dann verlässt es die Tabelle
        if self.tbl.tool != DrawTool::Off && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            self.tbl.tool = DrawTool::Off;
            self.tbl.tool_from = None;
            return;
        }
        if self.cell_cursor().is_none() || egui::Popup::is_any_open(ctx) {
            return;
        }
        let focus = ctx.memory(|m| m.focused());
        if focus.is_some_and(|f| f != cell_field()) {
            return;
        }
        let consume = |m: Modifiers, k: Key| ctx.input_mut(|i| exact::take(i, m, k));
        let cmd = Modifiers::COMMAND;
        let shift_cmd = cmd | Modifiers::SHIFT;
        if consume(shift_cmd, Key::Z) {
            return self.redo();
        }
        // wie in Word: gibt es nichts wiederherzustellen, noch einmal der letzte Schritt
        let again = consume(cmd, Key::Y);
        if again && !(self.s.redo.is_empty() && self.s.last_step().is_some()) {
            return self.redo();
        }
        if again || consume(Modifiers::NONE, Key::F4) {
            return self.run("edit.repeat");
        }
        if consume(cmd, Key::Z) {
            return self.undo();
        }
        for (k, id) in LETTERS {
            if consume(cmd, k) {
                return self.run(id);
            }
        }
        for (m, k, id) in [
            (cmd, Key::OpenBracket, "font.smallerPt"),
            (shift_cmd, Key::Period, "font.bigger"),
            (shift_cmd, Key::Comma, "font.smaller"),
            (shift_cmd, Key::Enter, "table.splitHere"),
            (OUTLINE, Key::ArrowUp, "table.rowUp"),
            (OUTLINE, Key::ArrowDown, "table.rowDown"),
            (shift_cmd, Key::W, group::WORDS_ONLY),
            (cmd, Key::K, "node.link"),
            (shift_cmd, Key::E, "track.set"),
            (Modifiers::NONE, Key::F9, "table.recalc"),
            (Modifiers::CTRL, Key::Space, "format.clearChar"),
        ] {
            if consume(m, k) {
                return self.run(id);
            }
        }
        // AltGr meldet Windows als Strg+Alt: AltGr+M schreibt auf deutschen Tastaturen ein µ
        let types = ctx.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Text(_))));
        if (cfg!(target_os = "macos") || !types) && crate::app::writing::comment_key(ctx) {
            return self.run("node.commentEdit");
        }
        if ctx.input_mut(crate::app::edit_menu::menu_key) {
            self.tbl.menu_key = true;
            return;
        }
        if consume(Modifiers::SHIFT, Key::F3) {
            let Some(text) = self.cells_text() else { return };
            return self.run(&format!("node.case.{}", next_case(&text)));
        }
        let tab = consume(Modifiers::NONE, Key::Tab);
        if tab || consume(Modifiers::SHIFT, Key::Tab) {
            // egui würde mit Tab zugleich zum nächsten Feld springen
            ctx.memory_mut(|m| m.move_focus(egui::FocusDirection::None));
            return self.tab_cell(!tab);
        }
        if consume(Modifiers::NONE, Key::Escape) {
            ctx.memory_mut(|m| m.surrender_focus(cell_field()));
            return self.leave_table();
        }
        if self.jump_keys(&consume) {
            return;
        }
        let edit = self.tbl.cur.as_ref().and_then(|c| c.edit.as_ref()).map(|e| (e.at, e.caret));
        match edit {
            Some((at, _)) => self.keys_in_text(ctx, at, &consume),
            None => self.keys_on_range(ctx, &consume),
        }
    }

    /// Alt+Pos1/Ende/Bild: Anfang und Ende von Zeile und Spalte; mit Umschalt bis dorthin markieren
    /// (Bild auf und ab auch ohne Alt).
    fn jump_keys(&mut self, consume: &dyn Fn(Modifiers, Key) -> bool) -> bool {
        let Some((id, a)) = self.cell_range() else { return false };
        let Some(t) = self.table_of(id) else { return false };
        let Some((anchor, head)) = self.tbl.cur.as_ref().map(|c| (c.anchor, c.head)) else { return false };
        let shift_alt = Modifiers::ALT | Modifiers::SHIFT;
        for (k, to) in [(Key::Home, (head.0, 0)), (Key::End, (head.0, t.cols() - 1)), (Key::PageUp, (0, head.1)), (Key::PageDown, (t.rows() - 1, head.1))] {
            if consume(shift_alt, k) || (matches!(k, Key::PageUp | Key::PageDown) && consume(Modifiers::SHIFT, k)) {
                self.select_cells(id, anchor, to);
                return true;
            }
        }
        for (k, at) in [(Key::Home, (a.0, 0)), (Key::End, (a.0, t.cols() - 1)), (Key::PageUp, (0, a.1)), (Key::PageDown, (t.rows() - 1, a.1))] {
            if consume(Modifiers::ALT, k) {
                self.enter_cell(id, at, Caret::All);
                return true;
            }
        }
        false
    }

    fn keys_in_text(&mut self, ctx: &egui::Context, at: CaretAt, consume: &dyn Fn(Modifiers, Key) -> bool) {
        for (k, d, edge) in [
            (Key::ArrowUp, (-1, 0), at.first_line),
            (Key::ArrowDown, (1, 0), at.last_line),
            (Key::ArrowLeft, (0, -1), at.start),
            (Key::ArrowRight, (0, 1), at.end),
        ] {
            if edge && !at.all && consume(Modifiers::NONE, k) {
                return self.arrow_cell(d, false);
            }
            if edge && consume(Modifiers::SHIFT, k) {
                return self.arrow_cell(d, true);
            }
        }
        // zweites Mal „Alles auswählen“: vom Text der Zelle auf die ganze Tabelle
        if at.all && consume(Modifiers::COMMAND, Key::A) {
            return self.run("table.selectTable");
        }
        // mehrere Zellen aus einer anderen Tabelle oder Tabellenkalkulation
        let cells = ctx.input_mut(|i| {
            let at = i.events.iter().position(|e| matches!(e, egui::Event::Paste(t) if t.contains('\t')))?;
            match i.events.remove(at) {
                egui::Event::Paste(t) => Some(t),
                _ => None,
            }
        });
        if let Some(t) = cells {
            self.paste_cells(&t);
        }
    }

    fn keys_on_range(&mut self, ctx: &egui::Context, consume: &dyn Fn(Modifiers, Key) -> bool) {
        for (k, d) in [(Key::ArrowUp, (-1, 0)), (Key::ArrowDown, (1, 0)), (Key::ArrowLeft, (0, -1)), (Key::ArrowRight, (0, 1))] {
            for (m, extend) in [(Modifiers::NONE, false), (Modifiers::SHIFT, true)] {
                if consume(m, k) {
                    return self.arrow_cell(d, extend);
                }
            }
        }
        if consume(Modifiers::COMMAND, Key::A) {
            return self.run("table.selectTable");
        }
        if consume(Modifiers::NONE, Key::Delete) {
            return self.run("table.clear");
        }
        if consume(Modifiers::NONE, Key::Backspace) {
            return self.remove_cells();
        }
        let Some((id, a)) = self.cell_range() else { return };
        if consume(Modifiers::NONE, Key::F2) || consume(Modifiers::NONE, Key::Enter) {
            self.enter_cell(id, (a.0, a.1), Caret::End);
            return self.explain_locked(id);
        }
        let mut clip = None;
        ctx.input_mut(|i| {
            i.events.retain(|e| match e {
                egui::Event::Copy | egui::Event::Cut | egui::Event::Paste(_) | egui::Event::Text(_) if clip.is_none() => {
                    clip = Some(e.clone());
                    false
                }
                _ => true,
            })
        });
        match clip {
            Some(egui::Event::Copy) => self.run("edit.copy"),
            Some(egui::Event::Cut) => self.run("edit.cut"),
            Some(egui::Event::Paste(t)) => self.paste_cells(&t),
            // Lostippen ersetzt den Inhalt der ersten Zelle
            Some(egui::Event::Text(t)) if !t.is_empty() => {
                self.enter_cell(id, (a.0, a.1), Caret::End);
                if let Some(e) = self.tbl.cur.as_mut().and_then(|c| c.edit.as_mut()) {
                    e.text = t;
                }
                self.show_live();
                self.explain_locked(id);
            }
            _ => {}
        }
        // was egui::Context::copy_text braucht, erledigt `pending_copy` im nächsten Bild
        if let Some(t) = self.pending_copy.take() {
            ctx.copy_text(t);
        }
    }
}
