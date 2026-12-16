//! Oberfläche für Inhalte am Punkt: Anhänge, Erinnerungen, Klebezettel und Formen,
//! Tag-Gruppen, Suche nach Tags und beidseitige Links.

use super::*;
use egui::Ui;

pub(super) const KIND_LABELS: [(&str, &str); 6] = [("note", "Klebezettel"), ("rect", "Rechteck"), ("ellipse", "Ellipse"), ("diamond", "Raute"), ("hexagon", "Sechseck"), ("cloud", "Wolke")];

/// Jetzt in Ortszeit als JJJJ-MM-TT HH:MM.
pub(super) fn local_now() -> String {
    #[cfg(not(target_arch = "wasm32"))]
    {
        chrono::Local::now().format("%Y-%m-%d %H:%M").to_string()
    }
    #[cfg(target_arch = "wasm32")]
    {
        "1970-01-01 00:00".to_string()
    }
}

/// Vorschlag für eine neue Erinnerung: morgen 9 Uhr.
fn tomorrow_nine() -> String {
    #[cfg(not(target_arch = "wasm32"))]
    {
        (chrono::Local::now() + chrono::Duration::days(1)).format("%Y-%m-%d 09:00").to_string()
    }
    #[cfg(target_arch = "wasm32")]
    {
        local_now()
    }
}

impl Mindfrei {
    /// Befehle der Oberfläche zu Inhalten; `true`, wenn `id` hierher gehört.
    pub(super) fn run_content(&mut self, id: &str) -> bool {
        if let Some(kind) = id.strip_prefix("sticky.") {
            self.commit_edit();
            self.exec("node.addSticky", json!({"kind": kind}));
            let id = self.s.sel;
            self.start_edit(id, true, None);
            return true;
        }
        if let Some(kind) = id.strip_prefix("kind.") {
            let ids = self.targets();
            self.exec("node.kind", json!({"ids": ids, "kind": kind}));
            return true;
        }
        match id {
            "node.attachPick" => {
                #[cfg(not(target_arch = "wasm32"))]
                if let Some(files) = rfd::FileDialog::new().pick_files() {
                    for f in files {
                        self.exec("node.attachFile", json!({"file": f.to_string_lossy()}));
                    }
                    self.show_panel = true;
                }
            }
            "node.remindEdit" => {
                let cur = self.s.map.nodes[self.s.sel].prop(crate::model::P_REMIND).map(String::from);
                self.remind_edit = Some(cur.unwrap_or_else(tomorrow_nine));
            }
            "node.linkMutualPick" => {
                self.view = View::Map;
                self.link_pick = Some(self.s.sel);
                self.link_mutual = true;
            }
            "tags.groupsEdit" => {
                let g = mindfrei_core::content::tag_groups(&self.s.map);
                self.tag_groups_edit = Some(g.into_iter().map(|(n, t)| (n, t.join(", "))).collect());
            }
            _ => return false,
        }
        true
    }

    /// Fällige Erinnerungen höchstens alle 20 Sekunden prüfen und melden.
    pub(super) fn poll_reminders(&mut self, ctx: &egui::Context) {
        let now_t = ctx.input(|i| i.time);
        if now_t - self.remind_checked < 20.0 && self.remind_checked > 0.0 {
            return;
        }
        self.remind_checked = now_t;
        ctx.request_repaint_after(std::time::Duration::from_secs(20));
        let now = local_now();
        let after = self.remind_seen.clone().unwrap_or_else(|| now.clone());
        if let Ok(serde_json::Value::Array(due)) = self.s.execute("reminders.due", json!({"now": now, "after": after})) {
            for d in due {
                let text = d["text"].as_str().unwrap_or("").lines().next().unwrap_or("").to_string();
                self.reminder_alerts.push((d["id"].as_u64().unwrap_or(0) as NodeId, text, d["at"].as_str().unwrap_or("").to_string()));
            }
        }
        self.remind_seen = Some(now);
    }

    /// Fenster für Erinnerung, Tag-Gruppen und fällige Erinnerungen.
    pub(super) fn content_windows(&mut self, ctx: &egui::Context) {
        let tr = crate::i18n::tr;
        if let Some(mut at) = self.remind_edit.take() {
            let mut open = true;
            let mut done = false;
            egui::Window::new(tr("Erinnerung")).collapsible(false).resizable(false).open(&mut open).anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0)).show(ctx, |ui| {
                ui.label(tr("Wann soll Mindfrei an diesen Punkt erinnern?"));
                let r = ui.add(egui::TextEdit::singleline(&mut at).hint_text("JJJJ-MM-TT HH:MM").desired_width(180.0));
                let valid = mindfrei_core::content::parse_when(&at).is_some();
                if !valid {
                    ui.colored_label(ui.visuals().warn_fg_color, tr("Bitte als JJJJ-MM-TT HH:MM eingeben"));
                }
                ui.small(tr("Die Erinnerung erscheint, solange Mindfrei geöffnet ist, und kommt in den Kalender-Export (.ics)."));
                ui.horizontal(|ui| {
                    let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    if (ui.add_enabled(valid, egui::Button::new(tr("Übernehmen"))).clicked() || (enter && valid)) && valid {
                        let ids = self.targets();
                        self.exec("node.remind", json!({"ids": ids, "at": at}));
                        done = true;
                    }
                    if ui.button(tr("Erinnerung löschen")).clicked() {
                        let ids = self.targets();
                        self.exec("node.remind", json!({"ids": ids, "at": null}));
                        done = true;
                    }
                });
            });
            if open && !done {
                self.remind_edit = Some(at);
            }
        }
        if let Some(mut groups) = self.tag_groups_edit.take() {
            let mut open = true;
            let mut done = false;
            egui::Window::new(tr("Tag-Gruppen")).collapsible(false).open(&mut open).anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0)).show(ctx, |ui| {
                ui.label(tr("Aus jeder Gruppe trägt ein Punkt höchstens ein Tag, z. B. Status: offen, in Arbeit, erledigt."));
                let mut remove = None;
                egui::Grid::new("tag_groups").num_columns(3).spacing(vec2(6.0, 4.0)).show(ui, |ui| {
                    for (i, (name, tags)) in groups.iter_mut().enumerate() {
                        ui.add(egui::TextEdit::singleline(name).hint_text(tr("Gruppe")).desired_width(110.0));
                        ui.add(egui::TextEdit::singleline(tags).hint_text(tr("Tags, mit Komma trennen")).desired_width(240.0));
                        if ui.small_button("✕").on_hover_text(tr("Löschen")).clicked() {
                            remove = Some(i);
                        }
                        ui.end_row();
                    }
                });
                if let Some(i) = remove {
                    groups.remove(i);
                }
                if ui.button(tr("Gruppe hinzufügen")).clicked() {
                    groups.push((String::new(), String::new()));
                }
                ui.separator();
                if ui.button(tr("Übernehmen")).clicked() {
                    let v: Vec<serde_json::Value> = groups
                        .iter()
                        .filter(|(n, _)| !n.trim().is_empty())
                        .map(|(n, t)| json!({"name": n, "tags": t.split(',').map(str::trim).filter(|x| !x.is_empty()).collect::<Vec<_>>()}))
                        .collect();
                    self.exec("tags.groups", json!({"groups": v}));
                    done = true;
                }
            });
            if open && !done {
                self.tag_groups_edit = Some(groups);
            }
        }
        if !self.reminder_alerts.is_empty() {
            let mut close = false;
            let mut go = None;
            egui::Window::new(tr("Erinnerung")).id(egui::Id::unique("pj_reminder_alerts")).collapsible(false).resizable(false).anchor(egui::Align2::RIGHT_BOTTOM, vec2(-16.0, -40.0)).show(ctx, |ui| {
                for (id, text, at) in &self.reminder_alerts {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(at).small());
                        if ui.link(text).clicked() {
                            go = Some(*id);
                        }
                    });
                }
                if ui.button(tr("Schließen")).clicked() {
                    close = true;
                }
            });
            if let Some(id) = go.filter(|&i| i < self.s.map.nodes.len() && self.s.map.nodes[i].alive) {
                self.reveal(id);
                self.s.sel = id;
                self.center_on = Some(id);
                close = true;
            }
            if close {
                self.reminder_alerts.clear();
            }
        }
    }

    /// Inspektor: Form, Anhänge, Erinnerung, Tags aus Tag-Gruppen.
    pub(super) fn inspector_content(&mut self, ui: &mut Ui, id: NodeId) {
        let tr = crate::i18n::tr;
        let head = |ui: &mut Ui, t: &str| {
            ui.add_space(8.0);
            ui.separator();
            ui.label(egui::RichText::new(tr(t)).strong());
        };
        let n = self.s.map.nodes[id].clone();
        // Tags aus Tag-Gruppen zum Anklicken
        let groups = mindfrei_core::content::tag_groups(&self.s.map);
        if !groups.is_empty() {
            head(ui, "Tag-Gruppen");
            let have = n.tags();
            for (g, tags) in groups {
                ui.horizontal_wrapped(|ui| {
                    ui.label(egui::RichText::new(&g).small());
                    for t in tags {
                        if ui.selectable_label(have.contains(&t), &t).clicked() {
                            let ids = self.targets();
                            self.exec("node.tag", json!({"ids": ids, "tag": t}));
                        }
                    }
                });
            }
        }
        if ui.small_button(tr("Tag-Gruppen bearbeiten …")).clicked() {
            self.run("tags.groupsEdit");
        }

        head(ui, "Form");
        let cur = n.prop(crate::model::P_KIND).unwrap_or("none").to_string();
        ui.horizontal_wrapped(|ui| {
            if ui.selectable_label(cur == "none", tr("Standard")).clicked() {
                self.run("kind.none");
            }
            for (k, label) in KIND_LABELS {
                if ui.selectable_label(cur == k, tr(label)).clicked() {
                    self.run(&format!("kind.{k}"));
                }
            }
        });

        head(ui, "Anhänge");
        let list = mindfrei_core::content::attachments(&n);
        let mut action: Option<(&str, usize)> = None;
        for (i, (name, b64)) in list.iter().enumerate() {
            ui.horizontal(|ui| {
                ui.label(format!("📎 {name}"));
                ui.small(format!("{} kB", (b64.len() / 4 * 3).div_ceil(1024)));
                if ui.small_button(tr("Öffnen")).clicked() {
                    action = Some(("open", i));
                }
                if ui.small_button(tr("Speichern …")).clicked() {
                    action = Some(("save", i));
                }
                if ui.small_button("✕").on_hover_text(tr("Entfernen")).clicked() {
                    action = Some(("remove", i));
                }
            });
        }
        if ui.button(tr("Datei anhängen …")).clicked() {
            self.run("node.attachPick");
        }
        if let Some((what, i)) = action {
            match what {
                "remove" => {
                    self.exec("node.attachRemove", json!({"id": id, "index": i}));
                }
                #[cfg(not(target_arch = "wasm32"))]
                "save" => {
                    if let Some(to) = rfd::FileDialog::new().set_file_name(&list[i].0).save_file() {
                        self.exec("node.attachSave", json!({"id": id, "index": i, "to": to.to_string_lossy()}));
                    }
                }
                #[cfg(not(target_arch = "wasm32"))]
                "open" => {
                    // in einen eigenen Ordner im Temp-Verzeichnis legen und mit dem System öffnen
                    let dir = std::env::temp_dir().join("mindfrei-anhaenge");
                    let _ = std::fs::create_dir_all(&dir);
                    let safe: String = list[i].0.chars().map(|c| if c.is_alphanumeric() || ".-_ ".contains(c) { c } else { '_' }).collect();
                    let to = dir.join(if safe.is_empty() { "anhang".into() } else { safe });
                    if self.exec("node.attachSave", json!({"id": id, "index": i, "to": to.to_string_lossy()})).is_some() {
                        ui.ctx().open_url(egui::OpenUrl::new_tab(format!("file://{}", to.to_string_lossy())));
                    }
                }
                _ => {}
            }
        }

        head(ui, "Erinnerung");
        ui.horizontal(|ui| {
            match n.prop(crate::model::P_REMIND) {
                Some(at) => {
                    ui.label(format!("🔔 {at}"));
                }
                None => {
                    ui.small(tr("keine"));
                }
            }
            if ui.small_button(tr("Festlegen …")).clicked() {
                self.run("node.remindEdit");
            }
        });
    }

    /// Untermenü „Nach Tag“: alle Tags der Map, Klick wählt die Punkte aus.
    pub(super) fn select_by_tag_menu(&mut self, ui: &mut Ui) {
        let tags = mindfrei_core::content::all_tags(&self.s.map);
        if tags.is_empty() {
            ui.label(crate::i18n::tr("Die Map hat keine Tags."));
            return;
        }
        for (t, n) in tags {
            if ui.add_enabled(n > 0, egui::Button::new(format!("{t}  ({n})"))).clicked() {
                if let Some(v) = self.exec("select.tag", json!({"tag": t})) {
                    let ids: Vec<NodeId> = v["ids"].as_array().map(|a| a.iter().filter_map(|x| x.as_u64()).map(|x| x as NodeId).collect()).unwrap_or_default();
                    if let Some(&first) = ids.first() {
                        for &i in &ids {
                            self.reveal(i);
                        }
                        self.s.sel = first;
                        self.multi = ids.into_iter().collect();
                        self.center_on = Some(first);
                    }
                }
                ui.close();
            }
        }
    }
}
