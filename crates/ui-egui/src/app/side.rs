//! Seitenbereiche links und rechts der Arbeitsfläche. Ihre Breite ändert nur, wer am Rand zieht:
//! Der Inhalt bekommt genau den Platz, den der Bereich hat, und meldet ihm nie einen größeren zurück.
//! Neue Bereiche immer hierüber anlegen, nie mit `egui::Panel` allein, denn dort wächst der Bereich
//! mit jedem Bild, sobald eine Zeile übersteht.

use super::*;
use crate::app::ribbon::Tok;
use egui::{Margin, Panel, Ui, UiBuilder};

pub(super) struct Side {
    panel: Panel,
    outer: Margin,
    inner: Margin,
}

impl Side {
    pub fn left(id: &str, width: f32) -> Self {
        Self::new(Panel::left(("pj_side", id)), width, Margin { left: 8, right: 6, top: 0, bottom: 4 })
    }

    pub fn right(id: &str, width: f32) -> Self {
        Self::new(Panel::right(("pj_side", id)), width, Margin { left: 6, right: 8, top: 0, bottom: 4 })
    }

    fn new(panel: Panel, width: f32, outer: Margin) -> Self {
        Side { panel: panel.drag_to_open(false).default_size(width).show_separator_line(false), outer, inner: Margin::same(12) }
    }

    /// Kleinste und größte Breite, auf die sich der Bereich ziehen lässt
    pub fn range(mut self, min: f32, max: f32) -> Self {
        self.panel = self.panel.size_range(min..=max.max(min));
        self
    }

    /// Abstand des Inhalts vom Rand der Karte
    pub fn padding(mut self, inner: Margin) -> Self {
        self.inner = inner;
        self
    }

    /// Schiebt den Bereich herein und hinaus und zeichnet `add` auf seine Karte.
    pub fn show(self, root: &mut Ui, open: bool, k: &Tok, add: impl FnOnce(&mut Ui)) {
        let Side { panel, outer, inner } = self;
        let frame = egui::Frame::new().fill(k.window).inner_margin(outer);
        panel.frame(frame).show_collapsible(root, &mut open.clone(), |ui| {
            let card = ui.max_rect();
            ui.painter().rect(card, 10.0, k.card, Stroke::new(1.0, k.border), egui::StrokeKind::Inside);
            fixed(ui, card.shrink(1.0) - inner, add);
            ui.advance_cursor_after_rect(card);
        });
    }
}

/// Zeichnet `add` in `room`, ohne dass übergroßer Inhalt den umgebenden Bereich dehnt.
fn fixed(ui: &mut Ui, room: Rect, add: impl FnOnce(&mut Ui)) {
    let mut child = ui.new_child(UiBuilder::new().max_rect(room).layout(egui::Layout::top_down(egui::Align::Min)));
    add(&mut child);
    #[cfg(test)]
    tests::note_overflow(child.min_rect().right() - room.right());
}

#[cfg(test)]
mod tests;
