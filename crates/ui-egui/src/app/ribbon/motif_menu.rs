//! Motiv eines Punkts wählen: die Bilder des Designs, dazu alle übrigen mit Suchfeld.

use super::*;
use crate::app::shared_look::given;
use mindfrei_core::edraw::things::{self, Thing};

/// Breite einer Zelle und Zahl der Spalten
const CELL: f32 = 42.0;
const COLUMNS: usize = 9;

fn name(t: &Thing) -> &'static str {
    crate::i18n::trc("Motiv", t.name)
}

pub(in crate::app) fn motif_button(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let own = given(app.shared_node().prop(crate::model::P_MOTIF));
    let b = small_menu(ui, k, Icon::Motif, "Motiv", "Bild am Punkt wählen, zum Beispiel ein anderes Tier beim Design „Bauernhof“", own, app.gate("menu.motif"));
    crate::app::syslook::popup(&b).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| motif_library(app, ui, k));
}

pub(in crate::app) fn motif_library(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let id = egui::Id::unique("motif_library_search");
    let mut q: String = ui.data_mut(|d| d.get_temp(id).unwrap_or_default());
    let mut down = false;
    let now = app.shared_node().prop(crate::model::P_MOTIF).map(String::from);
    ui.set_width(CELL * COLUMNS as f32 + 24.0);
    ui.horizontal(|ui| {
        crate::app::syslook::menu_head(ui, crate::i18n::tr("Motiv"));
        ui.add_space(12.0);
        let field = crate::app::syslook::menu_fields(ui, |ui| ui.add(egui::TextEdit::singleline(&mut q).hint_text(crate::i18n::tr("Motiv suchen …")).desired_width(170.0)));
        crate::app::dialog::first_field(ui, &field);
        down = field.has_focus() && ui.input(|i| i.key_pressed(egui::Key::ArrowDown));
    });
    ui.data_mut(|d| d.insert_temp(id, q.clone()));
    let q = q.trim().to_lowercase();
    if q.is_empty() {
        for (label, key) in [("Wie das Design", None), ("Ohne Bild", Some(things::NONE))] {
            if ui.selectable_label(now.as_deref() == key, crate::i18n::tr(label)).clicked() {
                app.set_motif(key);
                ui.close();
            }
        }
        ui.separator();
    }
    let set = app.s.map.style.design.map_or(&[][..], things::of_design);
    let hit = |t: &&'static Thing| q.is_empty() || name(t).to_lowercase().contains(&q) || t.name.to_lowercase().contains(&q);
    let mine: Vec<&'static Thing> = set.iter().copied().filter(hit).collect();
    let rest: Vec<&'static Thing> = things::all().iter().filter(hit).filter(|t| !mine.iter().any(|m| m.key == t.key)).collect();
    if mine.is_empty() && rest.is_empty() {
        crate::app::syslook::menu_body(ui, |ui| ui.label(RichText::new(crate::i18n::tr("Kein Motiv gefunden")).color(k.dim)));
        return;
    }
    egui::ScrollArea::vertical().max_height(430.0).follow(ui, |ui| {
        crate::app::syslook::menu_body(ui, |ui| {
            for (title, list) in [("Passend zum Design", mine), ("Weitere Motive", rest)] {
                if list.is_empty() {
                    continue;
                }
                ui.label(RichText::new(crate::i18n::tr(title)).size(11.5).color(k.dim));
                ui.spacing_mut().item_spacing = vec2(1.0, 1.0);
                for row in list.chunks(COLUMNS) {
                    ui.horizontal(|ui| {
                        for t in row {
                            let cell = motif_cell(app, ui, k, t, now.as_deref() == Some(t.key));
                            if std::mem::take(&mut down) {
                                cell.request_focus();
                            }
                        }
                    });
                }
                ui.add_space(6.0);
            }
        });
    });
}

fn motif_cell(app: &mut Mindfrei, ui: &mut Ui, k: &Tok, t: &'static Thing, on: bool) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(vec2(CELL, CELL), Sense::click());
    paint_fill(ui, r, 5.0, &resp, k, on, true);
    if ui.is_rect_visible(r) {
        draw::draw_thing(&mut draw::EguiPen { painter: ui.painter() }, t, r.center(), CELL * 0.36, Color32::from_rgb(0xf4, 0xb0, 0x52), -1.0);
    }
    let resp = resp.tip_icon(name(t));
    if resp.clicked() {
        app.set_motif(Some(t.key));
        ui.close();
    }
    resp
}

impl Mindfrei {
    /// Motiv aller ausgewählten Punkte; das zentrale Thema trägt das Bild des Designs.
    pub(in crate::app) fn set_motif(&mut self, key: Option<&str>) {
        let root = self.s.map.root;
        let ids: Vec<NodeId> = self.targets().into_iter().filter(|&i| i != root).collect();
        self.exec_for(&ids, "node.motif", serde_json::json!({"motif": key}));
    }
}

#[cfg(test)]
mod tests {
    use crate::app::buttons::Probe;
    use serde_json::json;

    #[test]
    fn a_picture_can_be_searched_and_chosen() {
        let mut p = Probe::new(super::super::PT_TAB);
        p.app.exec("style.design", json!({"name": "Bauernhof"}));
        let root = p.app.s.map.root;
        let id = p.app.s.map.nodes[root].children[0];
        p.app.s.sel = root;
        assert!(!p.app.gate("menu.motif").open());
        p.app.s.sel = id;
        assert!(p.app.gate("menu.motif").open());
        p.app.exec("style.design", json!({"name": "Bauernhof"}));
        p.frames(vec![], 2);
        p.press("Motiv");
        p.frames(vec![], 3);
        assert!(p.shows("Passend zum Design"));
        p.frames(vec![egui::Event::Text("ziege".into())], 2);
        for key in [egui::Key::ArrowDown, egui::Key::Space] {
            p.frames(vec![egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE }], 2);
        }
        assert_eq!(p.app.s.map.nodes[id].prop(crate::model::P_MOTIF), Some("goat"));
        p.app.run("edit.undo");
        assert_eq!(p.app.s.map.nodes[id].prop(crate::model::P_MOTIF), None);
        // Designs ohne Bilder: ausgegraut mit Grund
        p.app.exec("style.design", json!({"name": "Kennzahlen"}));
        assert!(!p.app.gate("menu.motif").open());
    }
}
