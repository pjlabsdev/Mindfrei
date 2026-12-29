//! Abschnitte „Aufgabe“ (mit Erinnerung) und „Tags“.

use super::*;
use crate::app::date_field::TaskDate;
use crate::app::syslook::{pane_button, pane_choice, pane_toggle};
use crate::i18n::{tr, trc};
use egui::{TextEdit, Ui};

impl Mindfrei {
    pub(super) fn task_section(&mut self, ui: &mut Ui, id: NodeId) {
        let focus = std::mem::take(&mut self.focus_task);
        let n = self.s.map.nodes[id].clone();
        let progress = n.attr(crate::model::TASK_PROGRESS).and_then(|v| v.trim_end_matches('%').trim().parse::<f32>().ok());
        let owner = n.attr(crate::model::TASK_OWNER).unwrap_or("").to_string();
        let milestone = crate::more::is_milestone(&n);
        let kind = if milestone { tr("Meilenstein").to_string() } else { String::new() };
        let many = self.targets().len() > 1;
        let hint = if many { String::new() } else { [kind, owner.clone(), progress.map(|p| format!("{p:.0} %")).unwrap_or_default()].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" · ") };
        section(ui, "Aufgabe", Sec { reveal: focus, hint, ..Sec::open() }, |ui| {
            if id != self.s.map.root {
                // auf schmaler Leiste steht die zweite Wahl darunter
                row(ui, tr("Art"), |ui| ui.horizontal_wrapped(|ui| self.task_kind(ui, id)));
            }
            if milestone {
                // ein Meilenstein hat keine Dauer: ein Datum statt Start und Ende
                row(ui, tr("Datum"), |ui| self.task_date_field(ui, id, TaskDate::Milestone, focus));
            } else {
                row(ui, trc("Aufgabe", "Start"), |ui| self.task_date_field(ui, id, TaskDate::Start, focus));
                row(ui, trc("Aufgabe", "Ende"), |ui| self.task_date_field(ui, id, TaskDate::End, false));
            }
            row(ui, trc("Aufgabe", "Verantwortlich"), |ui| {
                if many {
                    return self.shared_owner(ui);
                }
                let mut v = owner;
                let r = ui.add(TextEdit::singleline(&mut v).hint_text(tr("Name")).desired_width(ui.available_width()));
                self.panel_snap(&r);
                if r.changed() {
                    self.s.map.nodes[id].set_attr(crate::model::TASK_OWNER, (!v.is_empty()).then_some(v.as_str()));
                    self.s.rec_typed("node.task", id, json!({"owner": v}));
                    self.s.dirty = true;
                }
            });
            row(ui, tr("Fortschritt"), |ui| {
                if many {
                    return self.shared_progress(ui);
                }
                let mut p = progress.unwrap_or(0.0);
                let had = n.attr(crate::model::TASK_PROGRESS).is_some();
                let (r, set) = parts::progress_slider(ui, &mut p, had);
                self.panel_snap_as(&r, set, "Fortschritt");
                if set {
                    self.s.map.nodes[id].set_attr(crate::model::TASK_PROGRESS, Some(&format!("{p:.0}")));
                    self.s.rec_typed("node.task", id, json!({"progress": p.round()}));
                }
            });
            let remind = n.prop(crate::model::P_REMIND).map(crate::i18n::date);
            row(ui, tr("Erinnerung"), |ui| {
                if pane_button(ui, None, remind.as_deref().unwrap_or(tr("Festlegen …"))).tip(tr("Datum und Uhrzeit der Erinnerung wählen")).clicked() {
                    self.run("node.remindEdit");
                }
            });
            if (n.has_task() || milestone) && pane_button(ui, Icon::Delete, tr("Aufgabe entfernen")).tip(tr("Start, Ende, Verantwortlich und Fortschritt löschen; der Punkt bleibt")).clicked() {
                self.exec_sel("node.task", json!({"start": null, "end": null, "owner": null, "progress": null}));
            }
        });
    }

    /// Umschalter „Aufgabe“ (Balken) oder „Meilenstein“ (Raute).
    fn task_kind(&mut self, ui: &mut Ui, id: NodeId) {
        let now = self.common(|a, i| crate::more::is_milestone(&a.s.map.nodes[i]));
        let kinds = [
            (false, "Aufgabe", "Mit Start und Ende, in der Gantt-Ansicht ein Balken"),
            (true, "Meilenstein", "Ein wichtiger Termin ohne Dauer, in der Gantt-Ansicht eine Raute"),
        ];
        for (on, label, tip) in kinds {
            if pane_choice(ui, now == Some(on), tr(label)).tip(tr(tip)).clicked() && now != Some(on) {
                // ein angefangenes Datum gehört noch zur alten Art
                self.flush_date();
                self.exec_sel("task.milestone", json!({"on": on}));
                let n = &self.s.map.nodes[id];
                // ohne Datum steht er nicht im Zeitplan: gleich danach fragen
                self.focus_task = on && n.attr(crate::model::TASK_START).or(n.attr(crate::model::TASK_END)).is_none();
            }
        }
    }

    pub(super) fn tags_section(&mut self, ui: &mut Ui, id: NodeId) {
        let have = self.common_tags();
        let focus = std::mem::take(&mut self.focus_tags);
        section(ui, "Tags", Sec { reveal: focus, hint: have.join(", "), ..Sec::open() }, |ui| {
            if self.targets().len() > 1 {
                let r = self.shared_tags(ui);
                land(ui, &r, focus, 0.0);
                return self.tag_buttons(ui, &have);
            }
            let mut tags = self.s.map.nodes[id].attr(crate::model::TAGS).unwrap_or("").to_string();
            let r = ui.add(TextEdit::singleline(&mut tags).hint_text(tr("mit Komma trennen")).desired_width(f32::INFINITY));
            land(ui, &r, focus, 0.0);
            self.panel_snap(&r);
            if r.changed() {
                self.s.map.nodes[id].set_attr(crate::model::TAGS, Some(&tags));
                self.s.rec_typed("node.tags", id, json!({"tags": tags}));
                self.s.dirty = true;
            }
            self.tag_buttons(ui, &have);
        });
    }

    /// Feste Tags zum Anklicken; `have` tragen alle ausgewählten Punkte.
    fn tag_buttons(&mut self, ui: &mut Ui, have: &[String]) {
        for (group, tags) in mindfrei_core::content::tag_groups(&self.s.map) {
            ui.label(egui::RichText::new(group).size(12.0).weak());
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                for t in tags {
                    if pane_toggle(ui, have.contains(&t), &t).tip(tr("Tag am Punkt setzen oder entfernen")).clicked() {
                        let ids = self.targets();
                        self.exec("node.tag", json!({"ids": ids, "tag": t, "on": !have.contains(&t)}));
                    }
                }
            });
        }
        if pane_button(ui, Icon::Tag, tr("Tag-Gruppen bearbeiten …")).tip(tr("Feste Auswahl von Tags, z. B. Status oder Priorität.")).clicked() {
            self.run("tags.groupsEdit");
        }
    }
}
