//! Register „Daten“ in der Oberfläche: links Filter, Regeln, doppelte Punkte, Verweise und Quellen,
//! dazu die Fenster für Summen, Werte, Reihen, Ansichten und Dokumenteigenschaften.

use super::*;
use crate::i18n::{tr, trf};
use mindfrei_core::condition::Condition;
use mindfrei_core::{filter, rollup, rules, views as saved};
use std::cell::RefCell;
use std::collections::HashMap;

mod condition;
mod dialogs;
mod filtering;
mod lists;
mod rule_list;
mod sources;
#[cfg(test)]
mod tests;

/// Was der Filter zurücktreten lässt, und wofür es berechnet ist.
struct Faded {
    nodes: crate::model::Nodes,
    when: Condition,
    day: i64,
    dim: Rc<HashMap<NodeId, f32>>,
    hits: usize,
}

/// Bereich links neben der Arbeitsfläche.
pub(super) enum Pane {
    Filter,
    Rules(Box<rule_list::Editor>),
    Duplicates(lists::Duplicates),
    Backlinks,
    Sources(String),
}

#[derive(Default)]
pub(super) struct Data {
    pub(super) pane: Option<Pane>,
    dlg: Option<dialogs::Dlg>,
    /// Farbe aus dem Farbmenü für die offene Regel: Feld und Farbe
    pub(super) rule_color: Option<(&'static str, Option<String>)>,
    faded: RefCell<Option<Faded>>,
}

impl Data {
    pub(super) fn dialog_open(&self) -> bool {
        self.dlg.is_some()
    }

    /// Punkte, die es nicht mehr gibt, fallen aus dem offenen Fenster; ohne einen geht es zu.
    pub(super) fn forget_topics(&mut self, there: impl Fn(NodeId) -> bool) {
        if let Some(dialogs::Dlg::Value { ids, .. } | dialogs::Dlg::Series { ids, .. }) = &mut self.dlg {
            ids.retain(|&id| there(id));
            if ids.is_empty() {
                self.dlg = None;
            }
        }
    }

    /// Geblättert: Diese Fenster zeigen Angaben der bisherigen Seite.
    pub(super) fn leave_page(&mut self) {
        use dialogs::Dlg::{Series, Sums, Value};
        self.dlg.take_if(|d| matches!(d, Value { .. } | Series { .. } | Sums(_)));
    }

    /// Eine andere Mindmap oder Seite ist offen: Entwürfe und Fenster gehörten zur alten.
    pub(super) fn forget(&mut self) {
        self.dlg = None;
        self.rule_color = None;
        if let Some(Pane::Rules(e)) = &mut self.pane {
            **e = Default::default();
        }
    }
}

const NO_FILTER: &str = "Es ist kein Filter gesetzt";
const NO_SUMS: &str = "Es wird noch nichts hochgerechnet";
const NO_ROW: &str = "Das zentrale Thema hat keine Reihe. Zuerst einen anderen Punkt auswählen.";

impl Mindfrei {
    /// Punkte, die der Filter zurücktreten lässt; `None` ohne Filter.
    pub(super) fn faded(&self) -> Option<Rc<HashMap<NodeId, f32>>> {
        let map = &self.s.map;
        let Some(when) = filter::of(map) else {
            self.data.faded.take();
            return None;
        };
        let day = crate::model::today_day();
        let mut memo = self.data.faded.borrow_mut();
        if !memo.as_ref().is_some_and(|f| f.day == day && f.when == when && f.nodes == map.nodes) {
            let dim = filter::faded(map, &when, day);
            let hits = filter::matches(map, &when, day).len();
            *memo = Some(Faded { nodes: map.nodes.clone(), when, day, dim: Rc::new(dim), hits });
        }
        memo.as_ref().map(|f| f.dim.clone())
    }

    /// So viele Punkte zeigt der Filter; `None` ohne Filter.
    pub(super) fn filter_hits(&self) -> Option<usize> {
        self.faded()?;
        self.data.faded.borrow().as_ref().map(|f| f.hits)
    }

    pub(super) fn data_gate(&self, id: &str) -> Option<Gate> {
        let m = &self.s.map;
        Some(match id {
            "filter.clear" | "filter.select" => gate(filter::of(m).is_some(), NO_FILTER),
            "sums.clear" => gate(!rollup::of(m).is_empty(), NO_SUMS),
            "rules.clear" => gate(!rules::of(m).is_empty(), "Es gibt noch keine Regeln"),
            "source.bibliography" => gate(!mindfrei_core::sources::Library::of(m).list.is_empty(), "Es gibt noch keine Quellen"),
            "file.protectChanges" => gate(!self.s.read_only, "Die Datei ist schreibgeschützt geöffnet. Zuerst das Ändern erlauben."),
            "file.unlock" => gate(self.s.read_only, "Die Datei ist nicht schreibgeschützt geöffnet"),
            "edit.series" => gate(self.s.sel != m.root, NO_ROW),
            _ => return None,
        })
    }

    /// Einen Bereich links öffnen; ist er schon offen, schließt er sich.
    fn toggle_pane(&mut self, open: Pane) {
        self.commit_edit();
        let same = self.data.pane.as_ref().is_some_and(|p| std::mem::discriminant(p) == std::mem::discriminant(&open));
        self.data.pane = (!same).then_some(open);
    }

    pub(super) fn pane_on(&self, id: &str) -> bool {
        matches!((id, &self.data.pane), ("view.filter", Some(Pane::Filter)) | ("view.rules", Some(Pane::Rules(_))) | ("review.duplicates", Some(Pane::Duplicates(_))) | ("review.backlinks", Some(Pane::Backlinks)) | ("view.sources", Some(Pane::Sources(_))))
    }

    /// Befehle dieses Registers; `true`, wenn `id` hierher gehört.
    pub(super) fn run_data(&mut self, id: &str) -> bool {
        match id {
            "view.filter" => self.toggle_pane(Pane::Filter),
            "view.rules" => self.toggle_pane(Pane::Rules(Default::default())),
            "review.duplicates" => self.toggle_pane(Pane::Duplicates(Default::default())),
            "review.backlinks" => self.toggle_pane(Pane::Backlinks),
            "view.sources" => self.toggle_pane(Pane::Sources(String::new())),
            "source.add" => self.open_source(None),
            "source.import" => self.import_sources(),
            "source.zotero" => self.open_zotero(),
            "source.bibliography" => {
                self.commit_edit();
                if let Some(at) = self.exec(id, json!({})).and_then(|v| v["id"].as_u64()) {
                    self.go_to(at as usize);
                }
            }
            "file.properties" => drop(self.open_data_dialog("properties")),
            "file.protectChanges" => drop(self.open_data_dialog("modifyPassword")),
            "file.unlock" => drop(self.open_data_dialog("unlock")),
            "template.save" => drop(self.open_data_dialog("template")),
            #[cfg(not(target_arch = "wasm32"))]
            screenshot::ID => self.start_screenshot(),
            paste_button::ID => self.paste_menu_due = true,
            "filter.select" => self.select_filtered(),
            "filter.clear" | "sums.clear" | "rules.clear" => {
                self.commit_edit();
                self.exec(id, json!({}));
            }
            "dialog.sums" => self.open_sums(),
            "node.valueEdit" => self.open_value(),
            "edit.series" => self.open_series(),
            "view.save" => self.open_view_name(None),
            _ => return false,
        }
        true
    }

    /// Genau die passenden Punkte auswählen.
    fn select_filtered(&mut self) {
        let Some(when) = filter::of(&self.s.map) else { return };
        self.commit_edit();
        let hits = filter::matches(&self.s.map, &when, crate::model::today_day());
        if hits.is_empty() {
            return self.refuse(None, "Der Filter passt auf keinen Punkt");
        }
        self.select_seen("filter.select", hits);
    }

    pub(super) fn data_pane(&mut self, ui: &mut egui::Ui, k: &ribbon::Tok) {
        let Some(mut pane) = self.data.pane.take() else { return };
        let closed = match &mut pane {
            Pane::Filter => self.filter_pane(ui, k),
            Pane::Rules(e) => self.rules_pane(ui, k, e),
            Pane::Duplicates(d) => self.duplicates_pane(ui, k, d),
            Pane::Backlinks => self.backlinks_pane(ui, k),
            Pane::Sources(q) => self.sources_pane(ui, k, q),
        };
        // ein Klick darin kann schon einen anderen Bereich geöffnet haben
        if !closed && self.data.pane.is_none() {
            self.data.pane = Some(pane);
        }
    }

    /// Eine gespeicherte Ansicht zeigen.
    pub(super) fn show_view(&mut self, name: &str) {
        self.commit_edit();
        let Some(r) = self.exec("view.apply", json!({"name": name})) else { return };
        self.view = View::Map;
        self.view_root = r["focus"].as_u64().map(|i| i as usize);
        let zoom = r["zoom"].as_f64().map(|z| z as f32);
        let center = r["center"].as_array().and_then(|c| Some(vec2(c.first()?.as_f64()? as f32, c.get(1)?.as_f64()? as f32)));
        self.glide.want();
        if let Some(z) = zoom {
            self.zoom = z;
        }
        match center {
            Some(c) => self.pan = -c * self.zoom,
            None => self.fit_next = true,
        }
        self.s.fix_selection();
        self.multi.clear();
        self.reveal_not(self.s.sel);
        // außerhalb des Fokus ausgewählt wäre er gleich wieder zu Ende
        if let Some(r) = self.view_root.filter(|&r| r != self.s.sel && !self.s.map.is_ancestor(r, self.s.sel)) {
            self.s.sel = r;
        }
        self.status = trf("Ansicht „{}“", &[&name]);
    }

    /// Steckt die Auswahl in einem eingeklappten Ast, gilt der sichtbare Punkt darüber.
    fn reveal_not(&mut self, id: NodeId) {
        let mut at = self.s.map.nodes[id].parent;
        while let Some(p) = at {
            if self.s.map.nodes[p].folded {
                self.s.sel = p;
            }
            at = self.s.map.nodes[p].parent;
        }
    }

    /// Menü der gespeicherten Ansichten.
    pub(super) fn views_menu(&mut self, ui: &mut egui::Ui, k: &ribbon::Tok) {
        use sheet_ui::office::{menu_row, Lead};
        ui.set_width(260.0);
        if menu_row(ui, k, Lead::Icon(icons::Icon::Plus), tr("Aktuelle Ansicht speichern …"), "", false, true).clicked() {
            self.run("view.save");
        }
        let all = saved::of(&self.s.map);
        if all.is_empty() {
            return;
        }
        ui.separator();
        egui::ScrollArea::vertical().max_height(360.0).follow(ui, |ui| {
            for v in &all {
                if menu_row(ui, k, Lead::None, &v.name, "", false, true).clicked() {
                    self.show_view(&v.name);
                }
            }
        });
        ui.separator();
        if menu_row(ui, k, Lead::Icon(icons::Icon::Edit), tr("Ansichten verwalten …"), "", false, true).clicked() {
            self.data.dlg = Some(dialogs::Dlg::Views { renamed: None });
        }
    }
}
