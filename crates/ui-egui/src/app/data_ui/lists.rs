//! Bereiche „Doppelte Punkte“ und „Verweise hierher“.

use super::*;
use crate::app::review_ui::{card, first_line, list_row, more, MAX_ROWS};
use crate::app::ribbon::Tok;
use crate::app::syslook::{pane_button_if, pane_title, SysUi as _};
use egui::{RichText, Ui};
use mindfrei_core::duplicates::{self, Backlink};

/// Gefundene Gruppen und der Stand, für den sie gelten.
#[derive(Default)]
pub(in crate::app) struct Duplicates {
    siblings: bool,
    list: Vec<Vec<NodeId>>,
    seen: Option<(u32, (u64, u64), usize, bool)>,
}

impl Mindfrei {
    pub(super) fn duplicates_pane(&mut self, ui: &mut Ui, k: &Tok, d: &mut Duplicates) -> bool {
        let now = Some((self.document, self.s.revision(), self.s.map.page_index, d.siblings));
        if d.seen != now && self.edit.is_none() && !self.dragging() {
            d.list = duplicates::find(&self.s.map, d.siblings);
            d.seen = now;
        }
        let n = d.list.len();
        let closed = pane_title(ui, "Doppelte Punkte", (n > 0).then_some(n), "Doppelte Punkte schließen", |_, _| {});
        ui.add_space(6.0);
        ui.sys_checkbox(&mut d.siblings, tr("Nur unter demselben Punkt"));
        ui.add_space(4.0);
        if n == 0 {
            ui.label(RichText::new(tr("Kein Text kommt zweimal vor.")).color(k.dim));
            return closed;
        }
        if pane_button_if(ui, true, None, tr("Alle zusammenführen"), tr("Der erste Punkt jeder Gruppe bleibt und bekommt Unterpunkte, Tags, Notizen und Links der anderen")).clicked() {
            self.commit_edit();
            if let Some(r) = self.exec("node.mergeDuplicates", json!({"siblings": d.siblings})) {
                self.status = trf("{} Punkte zusammengeführt", &[&r["merged"]]);
            }
        }
        ui.add_space(4.0);
        let (mut pick, mut merge, mut delete) = (None, None, None);
        let alive = |id: &NodeId| self.s.map.nodes.get(*id).is_some_and(|n| n.alive);
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            for (i, g) in d.list.iter().take(MAX_ROWS).enumerate() {
                let ids: Vec<NodeId> = g.iter().copied().filter(alive).collect();
                let Some(&first) = ids.first() else { continue };
                ui.push_id(i, |ui| {
                    ui.add_space(6.0);
                    ui.label(RichText::new(format!("{} ({})", first_line(&self.s.map.nodes[first].text), ids.len())).strong());
                    for &id in &ids {
                        let above = self.s.map.nodes[id].parent.map(|p| first_line(&self.s.map.nodes[p].text)).unwrap_or_default();
                        let kids = self.s.map.nodes[id].children.len();
                        let below = if kids > 0 { trf("mit {} Unterpunkten", &[&kids]) } else { String::new() };
                        let on = id == self.s.sel && !self.no_topic();
                        if card(ui, k, on, list_row(k, None, &trf("unter „{}“", &[&above]), &below)).clicked() {
                            pick = Some(id);
                        }
                    }
                    ui.horizontal_wrapped(|ui| {
                        if ui.small_button(tr("Zusammenführen")).clicked() {
                            merge = Some(ids.clone());
                        }
                        if ui.small_button(tr("Übrige löschen")).tip(tr("Nur der erste Punkt bleibt, die anderen verschwinden samt Unterpunkten")).clicked() {
                            delete = Some(ids[1..].to_vec());
                        }
                    });
                });
            }
            more(ui, k, n);
        });
        if let Some(id) = pick {
            self.go_to(id);
        }
        if let Some(ids) = merge {
            self.commit_edit();
            self.exec("node.mergeDuplicates", json!({"ids": ids}));
            self.multi.clear();
        }
        if let Some(ids) = delete {
            self.commit_edit();
            self.exec_for(&ids, "node.delete", json!({}));
            self.multi.clear();
            self.s.fix_selection();
        }
        closed
    }

    pub(super) fn backlinks_pane(&mut self, ui: &mut Ui, k: &Tok) -> bool {
        let id = self.s.sel;
        let list: Vec<Backlink> = if self.no_topic() { Vec::new() } else { duplicates::backlinks(&self.s.map, id) };
        let closed = pane_title(ui, "Verweise hierher", (!list.is_empty()).then_some(list.len()), "Verweise schließen", |_, _| {});
        ui.add_space(6.0);
        if self.no_topic() {
            ui.label(RichText::new(tr(self.why_no_topic())).color(k.dim));
            return closed;
        }
        ui.label(RichText::new(trf("Alles, was auf „{}“ zeigt", &[&first_line(&self.s.map.nodes[id].text)])).size(12.0).color(k.dim));
        ui.add_space(6.0);
        if list.is_empty() {
            ui.label(RichText::new(tr("Kein Link und keine Beziehung führt zu diesem Punkt.")).color(k.dim));
            return closed;
        }
        let (mut pick, titles) = (None, self.s.map.page_titles());
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            for b in list.iter().take(MAX_ROWS) {
                let page = self.page_at(b.page);
                let text = page.nodes.get(b.id).map(|n| first_line(&n.text)).unwrap_or_default();
                let mut below = Vec::new();
                if !b.label.is_empty() {
                    below.push(first_line(&b.label));
                }
                if b.page != self.s.map.page_index {
                    below.push(trf("Seite „{}“", &[titles.get(b.page).unwrap_or(&String::new())]));
                }
                if card(ui, k, false, list_row(k, Some((tr(b.kind.name()), k.accent)), &text, &below.join(" · "))).clicked() {
                    pick = Some((b.page, b.id));
                }
            }
            more(ui, k, list.len());
        });
        if let Some((page, id)) = pick {
            self.leave_for_link();
            if page != self.s.map.page_index {
                self.exec("page.switch", json!({"index": page}));
            }
            self.go_to(id);
        }
        closed
    }

    /// Eine Seite der Datei, auch die gerade offene.
    fn page_at(&self, i: usize) -> &Map {
        let (m, at) = (&self.s.map, self.s.map.page_index);
        let other = if i < at { m.pages.get(i) } else { m.pages.get(i.wrapping_sub(1)) };
        if i == at { m } else { other.map_or(m, |p| &p.map) }
    }
}
