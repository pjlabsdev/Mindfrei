//! Felder für mehrere ausgewählte Punkte: Sie zeigen nur, was alle gemeinsam haben, und eine
//! Eingabe gilt für alle, in einem Schritt, sobald das Feld verlassen wird.

use super::*;
use crate::i18n::tr;
use crate::model::{TASK_OWNER, TASK_PROGRESS};
use egui::{Response, TextEdit, Ui};

#[derive(Clone, PartialEq)]
pub(in crate::app) enum Shared {
    Owner,
    Progress,
    /// Tags, die alle schon hatten; die übrigen eines Punkts bleiben ihm
    Tags(Vec<String>),
}

/// Eingabe für mehrere Punkte, die noch nicht übernommen ist.
pub(in crate::app) struct SharedDraft {
    ids: Vec<NodeId>,
    what: Shared,
    text: String,
    /// Element mit dem Fokus bei der letzten Änderung
    focus: Option<egui::Id>,
}

impl Mindfrei {
    /// Angefangene Eingabe für genau diese Auswahl
    fn shared_draft(&self, tags: bool, progress: bool) -> Option<&SharedDraft> {
        self.shared_draft.as_ref().filter(|d| matches!(d.what, Shared::Tags(_)) == tags && (d.what == Shared::Progress) == progress && d.ids == self.targets())
    }

    fn keep_draft(&mut self, ui: &Ui, what: Shared, text: String) {
        let ids = self.targets();
        self.shared_draft = Some(SharedDraft { ids, what, text, focus: ui.memory(|m| m.focused()) });
    }

    pub(super) fn shared_owner(&mut self, ui: &mut Ui) {
        let common = self.common(|a, i| a.s.map.nodes[i].attr(TASK_OWNER).unwrap_or("").to_string());
        let hint = tr(if common.is_some() { "Name" } else { "verschieden" });
        let mut v = self.shared_draft(false, false).map(|d| d.text.clone()).or(common).unwrap_or_default();
        let r = ui.add(TextEdit::singleline(&mut v).hint_text(hint).desired_width(ui.available_width()));
        if r.changed() {
            self.keep_draft(ui, Shared::Owner, v);
        }
        if r.lost_focus() {
            self.flush_shared();
        }
    }

    pub(super) fn shared_progress(&mut self, ui: &mut Ui) {
        let common = self.common(|a, i| a.s.map.nodes[i].attr(TASK_PROGRESS).map(|v| v.trim_end_matches('%').trim().to_string()));
        let typed = self.shared_draft(false, true).map(|d| d.text.clone());
        let differs = common.is_none() && typed.is_none();
        let had = matches!(common, Some(Some(_)));
        let mut p = typed.or(common.flatten()).and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.0);
        ui.vertical(|ui| {
            let (r, set) = parts::progress_slider(ui, &mut p, had);
            if set {
                self.keep_draft(ui, Shared::Progress, format!("{p:.0}"));
            }
            if r.lost_focus() || r.drag_stopped() || r.clicked() || (set && !r.has_focus() && !r.dragged()) {
                self.flush_shared();
            }
            if differs {
                ui.label(egui::RichText::new(tr("verschieden")).size(12.0).weak());
            }
        });
    }

    /// Feld mit den Tags, die alle ausgewählten Punkte haben.
    pub(super) fn shared_tags(&mut self, ui: &mut Ui) -> Response {
        let have = self.common_tags();
        let mut v = self.shared_draft(true, false).map_or_else(|| have.join(", "), |d| d.text.clone());
        let r = ui.add(TextEdit::singleline(&mut v).hint_text(tr("Gemeinsame Tags, mit Komma trennen")).desired_width(f32::INFINITY));
        if r.changed() {
            self.keep_draft(ui, Shared::Tags(have), v);
        }
        if r.lost_focus() {
            self.flush_shared();
        }
        r
    }

    /// Tags, die jeder ausgewählte Punkt hat
    pub(super) fn common_tags(&self) -> Vec<String> {
        let mut ids = self.targets().into_iter();
        let mut have = ids.next().map(|i| self.s.map.nodes[i].tags()).unwrap_or_default();
        for i in ids {
            let other = self.s.map.nodes[i].tags();
            have.retain(|t| other.contains(t));
        }
        have
    }

    /// Gezogener Fortschritt für mehrere Punkte, der noch nicht gilt: verwerfen. `true`: Es gab ihn.
    pub(in crate::app) fn drop_pulled(&mut self) -> bool {
        self.shared_draft.take_if(|d| matches!(d.what, Shared::Progress)).is_some()
    }

    /// Eingabe für mehrere Punkte übernehmen.
    pub(in crate::app) fn flush_shared(&mut self) {
        let Some(d) = self.shared_draft.take() else { return };
        let ids: Vec<NodeId> = d.ids.into_iter().filter(|&i| self.s.map.nodes.get(i).is_some_and(|n| n.alive)).collect();
        if ids.is_empty() {
            return;
        }
        let text = d.text.trim();
        match d.what {
            Shared::Owner => drop(self.exec_for(&ids, "node.task", json!({"owner": text}))),
            Shared::Progress => drop(self.exec_for(&ids, "node.task", json!({"progress": text.parse::<f32>().unwrap_or(0.0)}))),
            Shared::Tags(before) => {
                let mut now: Vec<String> = Vec::new();
                for t in text.split(',').map(str::trim).filter(|t| !t.is_empty()) {
                    if !now.iter().any(|n| n == t) {
                        now.push(t.into());
                    }
                }
                let gone = before.iter().filter(|t| !now.contains(t)).map(|t| (t, false));
                let new = now.iter().filter(|t| !before.contains(t)).map(|t| (t, true));
                let steps: Vec<_> = gone.chain(new).map(|(t, on)| ("node.tag", json!({"ids": ids, "tag": t, "on": on}))).collect();
                self.exec_steps("Tags", steps);
            }
        }
    }

    /// Ist das Feld nicht mehr aktiv (andere Auswahl, Seitenleiste zu), gilt das Eingegebene.
    pub(in crate::app) fn flush_left_shared(&mut self, ctx: &egui::Context) {
        let left = |d: &SharedDraft| !ctx.input(|i| i.pointer.any_down()) && (d.focus.is_none() || ctx.memory(|m| m.focused()) != d.focus);
        if self.shared_draft.as_ref().is_some_and(left) {
            self.flush_shared();
        }
    }
}
