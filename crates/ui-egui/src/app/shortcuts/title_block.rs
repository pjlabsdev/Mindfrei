//! Tasten für ein angeklicktes Feld des Schriftkopfs. Sie gelten wie bei einer Zelle dem Feld und nicht
//! dem Punkt, der in der Map noch ausgewählt ist: „Entf“ löschte ihn sonst ungesehen.

use super::*;

impl Mindfrei {
    pub(super) fn title_block_keys(&mut self, ctx: &egui::Context) {
        let Some(field) = self.tb_sel.filter(|_| self.tb_tools && self.view == View::Map && self.edit.is_none()) else { return };
        let mut fields: Vec<usize> = self.tb_cells.iter().map(|c| c.1).collect();
        fields.sort_unstable();
        fields.dedup();
        let Some(at) = fields.iter().position(|&f| f == field) else { return };
        let plain = |k| ctx.input_mut(|i| exact::take(i, Modifiers::NONE, k));
        let back = ctx.input_mut(|i| exact::take(i, Modifiers::SHIFT, Key::Tab)) | plain(Key::ArrowLeft) | plain(Key::ArrowUp);
        let on = plain(Key::Tab) | plain(Key::ArrowRight) | plain(Key::ArrowDown);
        if back || on {
            // Tab setzte sonst zugleich den Tastaturfokus auf ein Feld der Oberfläche
            ctx.memory_mut(|m| m.move_focus(egui::FocusDirection::None));
            self.tb_sel = Some(fields[(at + if back { fields.len() - 1 } else { 1 }) % fields.len()]);
            return;
        }
        if plain(Key::Enter) || plain(Key::F2) {
            return self.start_tb_edit(field);
        }
        if plain(Key::Delete) || plain(Key::Backspace) {
            if self.page_setup().title_block.fields.get(field).is_some_and(|f| !f.1.is_empty()) {
                self.exec("style.paper", json!({"titleBlock": {"set": {"index": field, "value": ""}}}));
            }
            return;
        }
        // Leertaste klappt sonst den Punkt ein
        plain(Key::Space);
        if let Some(t) = typed(ctx) {
            self.start_tb_edit(field);
            if let Some(e) = &mut self.tb_edit {
                (e.value, e.typed) = (t, true);
            }
        }
    }
}

#[cfg(test)]
mod tests;
