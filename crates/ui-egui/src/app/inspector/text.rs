//! Seite „Schrift und Textfüllung“.

use super::*;
use crate::app::colors_ui::{ColorTarget, MenuOpts};
use crate::app::syslook::{pane_toggle_icon, size_box, size_over, SysUi as _, Take};
use crate::i18n::tr;
use egui::Ui;

impl Mindfrei {
    pub(super) fn text_page(&mut self, ui: &mut Ui, id: NodeId) {
        section(ui, "Schrift", Sec::open(), |ui| self.font_rows(ui, id));
        section(ui, "Textfüllung", Sec::open(), |ui| {
            let color = self.shared_node().text_color;
            // alle haben eine eigene Farbe, wenn auch verschiedene
            let owned = if self.cell_cursor().is_some() { self.cell_common(|l| l.color).map(|_| color.is_some()) } else { self.common(|a, i| a.s.map.nodes[i].text_color.is_some()) };
            let shown = color.as_deref().and_then(parse_hex).unwrap_or(self.theme().text);
            for (own, name) in [(false, "Automatisch"), (true, "Einfarbige Füllung")] {
                if ui.sys_radio(owned == Some(own), tr(name)).clicked() && owned != Some(own) {
                    self.exec_sel("node.font", json!({"color": own.then(|| to_hex(shown))}));
                    return;
                }
            }
            ui.add_space(4.0);
            self.color_field(ui, "Farbe", ColorTarget::Sel("node.font", "color"), color.as_deref(), shown, MenuOpts { auto: Some("Automatisch"), ..Default::default() });
        });
    }

    fn font_rows(&mut self, ui: &mut Ui, id: NodeId) {
        let (family, inherited) = self.shown_font();
        let picked = pages::field(ui, tr("Schriftart"), 130.0, |ui| ribbon::font_picker(ui, "pj_pane_font", &family, inherited, true, true));
        if let Some(f) = picked {
            self.exec_sel("node.font", json!({"family": f}));
        } else if let Some(f) = ribbon::font_over() {
            self.offer_sel("node.font", json!({"family": f}));
        }
        let pt = self.shown_size();
        if let Some(pt) = pages::field(ui, tr("Schriftgröße"), 60.0, |ui| size_box(ui, id, pt, Take::Leave)) {
            self.exec_sel("node.font", json!({"size": pt}));
        } else if let Some(pt) = size_over() {
            self.offer_sel("node.font", json!({"size": pt}));
        }
        ui.add_space(2.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for (icon, tip, cmd) in [(Icon::Bold, "Fett", "node.bold"), (Icon::Italic, "Kursiv", "node.italic"), (Icon::Underline, "Unterstrichen", "node.underline"), (Icon::Strike, "Durchgestrichen", "node.strike")] {
                if pane_toggle_icon(ui, self.is_on(cmd), icon).tip_icon(tr(tip)).clicked() {
                    self.run(cmd);
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if pane_toggle_icon(ui, false, Icon::ClearFormat).tip_icon(tr("Größe, Farbe, kursiv und unterstrichen wieder wie im Design")).clicked() {
                    self.exec_sel_or("format.clearChar", "node.font", json!({"color": null, "scale": null, "italic": false, "underline": false, "letterSpacing": null, "caps": null}), gates::PLAIN);
                }
            });
        });
    }
}
