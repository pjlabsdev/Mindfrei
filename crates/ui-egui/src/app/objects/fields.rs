//! Eingabefelder der Seitenregister und der Tafeln: Was darin steht, gilt, sobald ein Klick daneben
//! sie verlässt.

use super::*;

pub(super) fn rename_field() -> egui::Id {
    egui::Id::unique("pj_page_rename")
}

pub(super) fn new_col_field() -> egui::Id {
    egui::Id::unique("pj_new_col")
}

pub(super) fn card_field() -> egui::Id {
    egui::Id::unique("pj_card_text")
}

fn bars_id() -> egui::Id {
    egui::Id::unique("pj_bars_end")
}

/// Titelleiste und Menüband sind gezeichnet: merken, wo sie enden.
pub(in crate::app) fn bars_end(ui: &Ui) {
    let y = ui.available_rect_before_wrap().top();
    ui.ctx().data_mut(|d| d.insert_temp(bars_id(), y));
}

/// Unterkante von Titelleiste und Menüband im letzten Bild.
pub(in crate::app) fn bars_bottom(ctx: &egui::Context) -> f32 {
    ctx.data(|d| d.get_temp::<f32>(bars_id())).unwrap_or_default()
}

impl Mindfrei {
    /// Ein Klick ins Menüband oder in die Titelleiste übernimmt den Text vor dem Befehl, der dort
    /// angeklickt ist. Das Menüband wird vor den Feldern gezeichnet: Sonst nähme „Rückgängig“ den
    /// Schritt davor zurück, und der neue Name verdrängte danach „Wiederholen“.
    pub(in crate::app) fn leave_fields(&mut self, ctx: &egui::Context) {
        let Some(at) = ctx.input(|i| if i.pointer.any_click() { i.pointer.interact_pos() } else { None }) else { return };
        let bars = bars_bottom(ctx);
        // Klicks neben den Feldern auf derselben Höhe oder darunter behandeln die Flächen selbst
        let above = |id| ctx.read_response(id).is_some_and(|r| at.y < bars.min(r.rect.top()));
        if self.page_rename.is_some() && above(rename_field()) {
            self.commit_page_rename();
        }
        if self.board.new_col.is_some() && above(new_col_field()) {
            self.commit_new_col();
        }
        if self.board.edit.is_some() && above(card_field()) {
            self.finish_card(true);
        }
    }

    /// Name der neuen Spalte oder Gruppe übernehmen.
    pub(in crate::app) fn commit_new_col(&mut self) {
        if let Some(name) = self.board.new_col.take().filter(|n| !n.trim().is_empty()) {
            self.exec("node.addMain", json!({"text": name.trim()}));
        }
    }

    /// Getippten Seitennamen übernehmen; `false`, wenn das nicht ging. Ein leerer oder
    /// unveränderter Name ändert nichts.
    pub(in crate::app) fn commit_page_rename(&mut self) -> bool {
        let Some((index, title)) = self.page_rename.take() else { return true };
        let title = title.trim();
        title.is_empty()
            || self.s.map.page_titles().get(index).is_none_or(|old| old == title)
            || self.exec("page.rename", json!({"index": index, "title": title})).is_some()
    }
}
