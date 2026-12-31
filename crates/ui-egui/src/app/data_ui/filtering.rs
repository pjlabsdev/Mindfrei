//! Bereich „Filter“: Was nicht passt, tritt auf der Arbeitsfläche zurück.

use super::*;
use crate::app::ribbon::Tok;
use crate::app::syslook::{pane_button_if, pane_title};
use egui::{RichText, Ui};

impl Mindfrei {
    pub(super) fn filter_pane(&mut self, ui: &mut Ui, k: &Tok) -> bool {
        let closed = pane_title(ui, "Filter", self.filter_hits(), "Filter schließen", |_, _| {});
        ui.add_space(6.0);
        let text = match self.filter_hits() {
            Some(n) => trf("{} von {} Punkten passen, der Rest tritt zurück.", &[&n, &self.s.map.count()]),
            None => tr("Zeigt nur Punkte, die zu allem Angekreuzten passen. Der Rest tritt zurück.").into(),
        };
        ui.label(RichText::new(text).size(12.0).color(k.dim));
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            if pane_button_if(ui, self.gate("filter.clear"), None, tr("Aufheben"), tr("Wieder alles zeigen")).clicked() {
                self.run("filter.clear");
            }
            if pane_button_if(ui, self.gate("filter.select"), None, tr("Treffer auswählen"), tr("Alle passenden Punkte auswählen")).clicked() {
                self.run("filter.select");
            }
        });
        ui.add_space(6.0);
        let mut c = filter::of(&self.s.map).unwrap_or_default();
        let ch = filter::choices(&self.s.map);
        let changed = egui::ScrollArea::vertical().auto_shrink([false, false]).follow(ui, |ui| condition::editor(ui, k, "filter", &mut c, &ch)).inner;
        if changed {
            self.commit_edit();
            if c.is_empty() {
                self.exec("filter.clear", json!({}));
            } else {
                self.exec("filter.set", json!(c));
            }
        }
        closed
    }
}
