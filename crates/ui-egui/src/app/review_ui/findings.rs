//! Bereich links für den Vergleich zweier Mindmaps und die Barrierefreiheit: Ein Klick auf einen
//! Eintrag zeigt den Punkt. Beide Listen folgen jeder Änderung.

use super::pane::{card, first_line};
use super::*;
use crate::app::ribbon::Tok;
use crate::app::syslook::pane_title;
use crate::i18n::{tr, trf};
use egui::text::{LayoutJob, TextFormat};
use egui::{RichText, Ui};
use mindfrei_core::access::{self, Issue};
use mindfrei_core::compare::{compare, Change, Kind};
use mindfrei_core::model::Map;

use returning::Stand;

pub enum Findings {
    Compare { name: String, old: Box<Map>, list: Vec<Change>, seen: Option<Stand> },
    Access { list: Vec<(NodeId, Issue)>, others: Vec<(usize, NodeId, usize)>, seen: Option<Stand> },
    /// Änderungen anderer; die Liste steht in `Mindfrei::news`
    Others,
}

pub(in crate::app) const MAX_ROWS: usize = 300;
const GREEN: Color32 = Color32::from_rgb(0x2E, 0x8B, 0x57);
const RED: Color32 = Color32::from_rgb(0xC4, 0x3E, 0x3E);
const AMBER: Color32 = Color32::from_rgb(0xB7, 0x79, 0x1F);

fn kind_look(k: Kind) -> (&'static str, Color32) {
    match k {
        Kind::Added => ("Neu", GREEN),
        Kind::Removed => ("Gelöscht", RED),
        Kind::Changed => ("Geändert", AMBER),
        Kind::Moved => ("Verschoben", AMBER),
    }
}

pub(in crate::app) fn row(k: &Tok, head: Option<(&str, Color32)>, text: &str, below: &str) -> LayoutJob {
    let plain = TextFormat { font_id: FontId::proportional(13.0), color: k.text, ..Default::default() };
    let mut job = LayoutJob::default();
    if let Some((h, c)) = head {
        let color = crate::app::views::presentation::legible(c, k.window);
        job.append(&format!("{h}\n"), 0.0, TextFormat { font_id: FontId::new(11.5, draw::ui_bold()), color, ..Default::default() });
    }
    job.append(text, 0.0, plain);
    if !below.is_empty() {
        job.append(&format!("\n{below}"), 0.0, TextFormat { font_id: FontId::proportional(11.5), color: k.dim, ..Default::default() });
    }
    job
}

/// Zeile unter einem Unterschied: was sich geändert hat, woher, wie viel dazugehört.
fn detail(c: &Change) -> String {
    let mut out = Vec::new();
    match (c.kind, &c.before) {
        (Kind::Changed, Some(b)) => out.push(trf("vorher: {}", &[&first_line(b)])),
        (Kind::Moved, Some(b)) => out.push(trf("vorher unter: {}", &[&first_line(b)])),
        _ => {}
    }
    let fields: Vec<String> = c.fields.iter().filter(|f| **f != "Text").map(|f| tr(f).to_string()).collect();
    if !fields.is_empty() {
        out.push(fields.join(", "));
    }
    if c.below > 0 {
        out.push(crate::i18n::trn(c.below, "mit 1 Unterpunkt", "mit {} Unterpunkten"));
    }
    out.join(" · ")
}

impl Mindfrei {
    pub(super) fn open_access(&mut self) {
        self.commit_edit();
        let open = self.access_open();
        self.review.findings = (!open).then_some(Findings::Access { list: vec![], others: vec![], seen: None });
        self.show_findings();
    }

    /// Was andere geändert haben.
    pub(super) fn open_others(&mut self) {
        self.commit_edit();
        let open = matches!(self.review.findings, Some(Findings::Others));
        self.review.findings = (!open).then_some(Findings::Others);
        self.show_findings();
    }

    /// Die Suche hätte sonst Vorrang im selben Bereich.
    fn show_findings(&mut self) {
        if self.review.findings.is_some() {
            self.data.pane = None;
        }
        if self.review.findings.is_some() && self.results_open() {
            self.review.results_closed = true;
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn open_compare(&mut self) {
        self.commit_edit();
        let Some(p) = native::FileDlg::new().add_filter(tr("Alle Mindmaps"), crate::import::IMPORT_EXT).pick_file() else { return };
        self.compare_with(&p);
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn compare_with(&mut self, p: &std::path::Path) {
        match crate::import::import_file(p) {
            Ok(old) => {
                let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                self.review.findings = Some(Findings::Compare { name, old: Box::new(old), list: vec![], seen: None });
                self.show_findings();
            }
            Err(e) => self.refuse(Some("Mindmaps vergleichen"), &crate::i18n::tr_dyn(&e)),
        }
    }

    pub(super) fn findings_open(&self) -> bool {
        self.review.findings.is_some()
    }

    pub(in crate::app) fn access_open(&self) -> bool {
        matches!(self.review.findings, Some(Findings::Access { .. }))
    }

    /// Nach einer Änderung neu prüfen, aber nicht mitten im Schreiben oder Ziehen.
    fn refresh_findings(&mut self) {
        let now = self.stand();
        let Some(mut f) = self.review.findings.take() else { return };
        let busy = self.edit.is_some() || self.dragging();
        match &mut f {
            // eine andere Datei ist offen: Der Vergleich gilt ihr nicht
            Findings::Compare { seen: Some(s), .. } if s.0 != now.0 => return,
            Findings::Compare { old, list, seen, .. } if *seen != Some(now) && (!busy || seen.is_none()) => {
                *list = compare(old, &self.s.map);
                *seen = Some(now);
            }
            Findings::Access { list, others, seen } if *seen != Some(now) && (!busy || seen.is_none()) => {
                *list = self.access_issues();
                *others = self.on_other_pages(|m| access::check(m).into_iter().map(|i| i.0).collect());
                *seen = Some(now);
            }
            _ => {}
        }
        self.review.findings = Some(f);
    }

    /// Funde der gezeigten Seite; die Farben so, wie Mindmap und Design sie wirklich zeichnen.
    fn access_issues(&mut self) -> Vec<(NodeId, Issue)> {
        let mut out = access::check(&self.s.map);
        #[cfg(not(target_arch = "wasm32"))]
        {
            out.retain(|i| i.1 != Issue::Contrast);
            let (_, seen) = draw::watch_colors(|| self.svg_build(false).ok());
            out.extend(seen.into_iter().filter(|c| !access::readable(c.text, c.ground, c.pt, c.bold)).map(|c| (c.id, Issue::Contrast)));
        }
        let order: std::collections::HashMap<NodeId, usize> = self.s.map.preorder().into_iter().enumerate().map(|(i, id)| (id, i)).collect();
        out.sort_by_key(|(id, i)| (Issue::ALL.iter().position(|x| x == i), order.get(id).copied()));
        out.dedup();
        out
    }

    pub(super) fn findings_list(&mut self, ui: &mut Ui, k: &Tok) {
        self.refresh_findings();
        let Some(f) = self.review.findings.take() else { return };
        let (title, n, close) = match &f {
            Findings::Compare { list, .. } => ("Vergleich", list.len(), "Vergleich schließen"),
            Findings::Access { list, .. } => ("Barrierefreiheit", list.len(), "Prüfung schließen"),
            Findings::Others => {
                self.news.unseen = 0;
                ("Änderungen anderer", self.news.list.iter().map(|s| s.changes.len()).sum(), "Liste schließen")
            }
        };
        let closed = pane_title(ui, title, (n > 0).then_some(n), close, |_, _| {});
        ui.add_space(6.0);
        let pick = match &f {
            Findings::Compare { name, list, .. } => self.compare_rows(ui, k, name, list),
            Findings::Access { list, others, .. } => pane::elsewhere(ui, others).or(self.access_rows(ui, k, list, others.is_empty())),
            Findings::Others => self.others_rows(ui, k),
        };
        if !closed {
            self.review.findings = Some(f);
        }
        if let Some((page, id)) = pick {
            // inzwischen gelöscht: dann bleibt die Auswahl, wo sie ist
            self.go_to_page(page, id);
        }
    }

    fn others_rows(&self, ui: &mut Ui, k: &Tok) -> Option<(usize, NodeId)> {
        if self.author.trim().is_empty() {
            ui.label(RichText::new(tr("Tragen Sie unter Datei › Einstellungen › Allgemein Ihren Namen ein. Dann sehen die anderen, was von Ihnen kommt.")).size(12.0).color(k.dim));
            ui.add_space(6.0);
        }
        if self.news.list.is_empty() {
            ui.label(RichText::new(tr("Noch nichts. Liegt die Mindmap in einem gemeinsamen Ordner, steht hier, was andere daran ändern.")).color(k.dim));
            return None;
        }
        let mut pick = None;
        egui::ScrollArea::vertical().auto_shrink([false, false]).follow(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            for s in &self.news.list {
                ui.add_space(6.0);
                ui.label(RichText::new(&s.title).strong());
                ui.push_id(ui.next_auto_id(), |ui| pick = self.change_rows(ui, k, &s.changes).or(pick));
                more(ui, k, s.changes.len());
            }
        });
        pick
    }

    fn change_rows(&self, ui: &mut Ui, k: &Tok, list: &[Change]) -> Option<(usize, NodeId)> {
        let (mut pick, titles, mut page) = (None, self.s.map.page_titles(), None);
        for c in list.iter().take(MAX_ROWS) {
            if titles.len() > 1 && page != Some(c.page) {
                page = Some(c.page);
                ui.add_space(4.0);
                ui.label(RichText::new(titles.get(c.page).cloned().unwrap_or_default()).strong());
            }
            let job = row(k, Some(kind_look(c.kind)).map(|(n, c)| (tr(n), c)), &first_line(&c.text), &detail(c));
            let on = c.page == self.s.map.page_index && c.id == self.s.sel && !self.no_topic();
            if card(ui, k, on, job).clicked() {
                pick = Some((c.page, c.id));
            }
        }
        pick
    }

    fn compare_rows(&self, ui: &mut Ui, k: &Tok, name: &str, list: &[Change]) -> Option<(usize, NodeId)> {
        ui.label(RichText::new(trf("Diese Mindmap gegenüber „{}“", &[&name])).size(12.0).color(k.dim));
        ui.add_space(6.0);
        if list.is_empty() {
            ui.label(RichText::new(tr("Keine Unterschiede.")).color(k.dim));
            return None;
        }
        let mut pick = None;
        egui::ScrollArea::vertical().auto_shrink([false, false]).follow(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            pick = self.change_rows(ui, k, list);
            more(ui, k, list.len());
        });
        pick
    }

    fn access_rows(&mut self, ui: &mut Ui, k: &Tok, list: &[(NodeId, Issue)], whole: bool) -> Option<(usize, NodeId)> {
        if list.is_empty() {
            let good = if whole { "Keine Probleme gefunden. Die Mindmap ist gut lesbar, auch mit einem Vorleseprogramm." } else { "Auf dieser Seite gibt es keine Probleme." };
            ui.label(RichText::new(tr(good)).color(k.dim));
            return None;
        }
        let page = self.s.map.page_index;
        let (mut pick, mut last) = (None, None);
        egui::ScrollArea::vertical().auto_shrink([false, false]).follow(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            for &(id, issue) in list.iter().take(MAX_ROWS) {
                if last.replace(issue) != Some(issue) {
                    ui.add_space(6.0);
                    let count = list.iter().filter(|i| i.1 == issue).count();
                    ui.label(RichText::new(format!("{} ({count})", tr(issue.name()))).strong());
                    ui.label(RichText::new(tr(issue.help())).size(11.5).color(k.dim));
                }
                let Some(n) = self.s.map.nodes.get(id).filter(|n| n.alive) else { continue };
                let text = if n.text.trim().is_empty() { tr("(ohne Text)").to_string() } else { first_line(&n.text) };
                if card(ui, k, id == self.s.sel && !self.no_topic(), row(k, None, &text, "")).clicked() {
                    pick = Some((page, id));
                }
            }
            more(ui, k, list.len());
        });
        pick
    }
}

pub(in crate::app) fn more(ui: &mut Ui, k: &Tok, n: usize) {
    if n > MAX_ROWS {
        ui.label(RichText::new(crate::i18n::trn(n - MAX_ROWS, "1 weiterer Eintrag", "{} weitere Einträge")).color(k.dim));
    }
}

#[cfg(test)]
impl Mindfrei {
    /// Als hätte Anna etwas geändert.
    pub(in crate::app) fn others_sample(&mut self) {
        let before = self.s.map.clone();
        self.exec("node.addChild", json!({"id": self.s.map.root, "text": "Ganz neu"}));
        self.exec("node.edit", json!({"id": 1, "newText": "Geändert"}));
        self.note_news("Anna", &before);
        self.run("review.others");
    }

    /// Vergleich mit einem früheren Stand für die Bilder und Klicktests.
    pub(in crate::app) fn compare_sample(&mut self) {
        let old = Box::new(self.s.map.clone());
        self.exec("node.addChild", json!({"id": self.s.map.root, "text": "Ganz neu"}));
        self.exec("node.edit", json!({"id": 1, "newText": "Geändert"}));
        let gone = self.s.map.nodes[1].children.first().copied();
        self.exec("node.delete", json!({"id": gone}));
        self.review.findings = Some(Findings::Compare { name: "Projekt alt.mm".into(), old, list: vec![], seen: None });
        self.show_findings();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_comparison_lists_and_shows_the_topics() {
        let mut p = surfaces::start(|_| {});
        let file = std::env::temp_dir().join(format!("mindfrei-vergleich-{}.mm", std::process::id()));
        std::fs::write(&file, mindfrei_core::mm::write(&p.app.s.map)).unwrap();
        p.app.compare_with(&file);
        std::fs::remove_file(&file).unwrap();
        p.frames(vec![], 3);
        assert!(p.shows("Keine Unterschiede."));
        let new = p.app.exec("node.addChild", json!({"id": p.app.s.map.root, "text": "Ganz neu"})).unwrap();
        p.app.s.sel = p.app.s.map.root;
        p.frames(vec![], 3);
        let Some(Findings::Compare { list, .. }) = &p.app.review.findings else { panic!("Bereich zu") };
        assert_eq!((list.len(), list[0].kind, list[0].text.as_str()), (1, Kind::Added, "Ganz neu"));
        assert_eq!(new["id"].as_u64(), Some(list[0].id as u64));
    }

    #[test]
    fn faint_text_shows_up_with_the_colors_of_the_design() {
        let mut p = surfaces::start(|_| {});
        let id = p.app.s.map.nodes[p.app.s.map.root].children[0];
        p.app.run("review.access");
        p.frames(vec![], 3);
        let faint = |p: &buttons::Probe| matches!(&p.app.review.findings, Some(Findings::Access { list, .. }) if list.contains(&(id, Issue::Contrast)));
        assert!(!faint(&p));
        p.app.exec("node.set", json!({"id": id, "background": "#ffffff"}));
        p.app.exec("node.font", json!({"id": id, "color": "#eeeeee"}));
        p.frames(vec![], 3);
        assert!(faint(&p));
        // auch in einer Tabelle
        p.app.exec("node.font", json!({"id": id, "color": "#222222"}));
        p.frames(vec![], 3);
        assert!(!faint(&p));
        p.app.exec("node.table", json!({"id": id, "cells": [["blass"]]}));
        p.frames(vec![], 3);
        assert!(!faint(&p));
        let mut f = mindfrei_core::table::TableFmt::default();
        f.cells.insert((0, 0), mindfrei_core::table::CellFmt { color: Some("#fafafa".into()), ..Default::default() });
        p.app.exec("node.table", json!({"id": id, "cells": [["blass"]], "format": f.encode()}));
        p.frames(vec![], 3);
        assert!(faint(&p));
        p.app.run("review.access");
        assert!(!p.app.findings_open());
    }
}
