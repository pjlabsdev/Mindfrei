//! Oberfläche für Erinnerungen, Tag-Gruppen und die Suche nach Tags.

use super::*;
use super::icons::Icon;
use super::syslook::{pane_button, pane_toggle};
use egui::Ui;

/// Zustand der Fenster zu Erinnerungen und Tag-Gruppen.
#[derive(Default)]
pub struct Content {
    /// Zeitpunkt (egui) der letzten Prüfung auf fällige Erinnerungen
    checked: f64,
    /// Bis wann Erinnerungen schon gemeldet sind (JJJJ-MM-TT HH:MM)
    seen: Option<String>,
    /// Fällige Erinnerungen: (Punkt, Text, Zeitpunkt)
    alerts: Vec<(NodeId, String, String)>,
    /// Offenes Fenster „Erinnerung“ mit dem eingegebenen Zeitpunkt
    pub(super) edit: Option<String>,
    /// Offenes Fenster „Tag-Gruppen“: (Name, Tags mit Komma)
    groups: Option<Vec<(String, String)>>,
}

impl Content {
    /// Fenster „Erinnerung“ oder „Tag-Gruppen“ ist offen.
    pub fn dialog_open(&self) -> bool {
        self.edit.is_some() || self.groups.is_some()
    }
}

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
        match id {
            "node.remindEdit" => {
                let cur = self.s.map.nodes[self.s.sel].prop(crate::model::P_REMIND).map(String::from);
                self.content.edit = Some(crate::i18n::date(&cur.unwrap_or_else(tomorrow_nine)));
            }
            "tags.groupsEdit" => {
                let g = mindfrei_core::content::tag_groups(&self.s.map);
                let mut rows: Vec<(String, String)> = g.into_iter().map(|(n, t)| (n, t.join(", "))).collect();
                if rows.is_empty() {
                    rows.push((crate::i18n::tr("Status").to_string(), crate::i18n::tr("offen, in Arbeit, erledigt").to_string()));
                }
                self.content.groups = Some(rows);
            }
            "style.bgImage" => self.pick_background_image(),
            _ => return false,
        }
        true
    }

    /// Prüft alle 20 Sekunden auf fällige Erinnerungen.
    pub(super) fn poll_reminders(&mut self, ctx: &egui::Context) {
        let t = ctx.input(|i| i.time);
        if self.content.checked > 0.0 && t - self.content.checked < 20.0 {
            return;
        }
        self.content.checked = t;
        ctx.request_repaint_after(std::time::Duration::from_secs(20));
        let now = local_now();
        let after = self.content.seen.clone().unwrap_or_else(|| now.clone());
        if let Ok(serde_json::Value::Array(due)) = self.s.execute("reminders.due", json!({"now": now, "after": after})) {
            for d in due {
                let text = d["text"].as_str().unwrap_or("").lines().next().unwrap_or("").to_string();
                super::notify::send(crate::i18n::tr("Erinnerung").to_string(), text.clone());
                self.content.alerts.push((d["id"].as_u64().unwrap_or(0) as NodeId, text, d["at"].as_str().unwrap_or("").to_string()));
            }
        }
        self.content.seen = Some(now);
    }

    /// Fenster für Erinnerung, Tag-Gruppen und fällige Erinnerungen.
    pub(super) fn content_windows(&mut self, ctx: &egui::Context) {
        let tr = crate::i18n::tr;
        use super::dialog::{Dialog, Role};
        if let Some(mut at) = self.content.edit.take() {
            let when = |at: &str| mindfrei_core::content::parse_when_after(at, &local_now());
            let valid = when(&at).is_some();
            let r = Dialog::new(tr("Erinnerung"))
                .width(320.0)
                .button_if("OK", Role::Default, valid)
                .button("Abbrechen", Role::Cancel)
                .button("Erinnerung löschen", Role::Aside)
                .show(ctx, |ui| {
                    ui.label(tr("Wann soll Mindfrei an diesen Punkt erinnern?"));
                    ui.horizontal(|ui| {
                        ui.add(egui::TextEdit::singleline(&mut at).hint_text(tr("TT.MM.JJJJ HH:MM")).desired_width(180.0));
                        // der Kalender ändert nur den Tag, die Uhrzeit bleibt
                        let set = when(&at);
                        let (day, time) = set.as_deref().and_then(|t| t.split_once(' ')).map_or((None, "09:00"), |(d, t)| (Some(d), t));
                        if let Some(super::date_picker::Picked::Day(d)) = (super::date_picker::DatePicker { day, min: local_now().get(..10), ..Default::default() }).show(ui) {
                            at = crate::i18n::date(&format!("{d} {time}"));
                        }
                    });
                    match when(&at) {
                        None => {
                            ui.colored_label(ui.visuals().warn_fg_color, tr("Bitte als TT.MM.JJJJ HH:MM eingeben"));
                        }
                        // Jahr oder Uhrzeit ergänzt: zeigen, was gilt
                        Some(t) if t != at.trim() && crate::i18n::date(&t) != at.trim() => {
                            ui.weak(crate::i18n::date(&t));
                        }
                        _ => {}
                    }
                    super::dialog::hint(ui, tr("Die Erinnerung erscheint, solange Mindfrei geöffnet ist, und kommt in den Kalender-Export (.ics)."));
                });
            let mut done = r.cancel;
            if let Some(t) = when(&at).filter(|_| r.is("OK")) {
                let ids = self.targets();
                self.exec("node.remind", json!({"ids": ids, "at": t}));
                done = true;
            }
            if r.is("Erinnerung löschen") {
                let ids = self.targets();
                self.exec("node.remind", json!({"ids": ids, "at": null}));
                done = true;
            }
            if !done {
                self.content.edit = Some(at);
            }
        }
        if let Some(mut groups) = self.content.groups.take() {
            let r = Dialog::new(tr("Tag-Gruppen")).width(420.0).button("OK", Role::Default).button("Abbrechen", Role::Cancel).show(ctx, |ui| {
                super::dialog::hint(ui, tr("Aus jeder Gruppe trägt ein Punkt höchstens ein Tag, z. B. Status: offen, in Arbeit, erledigt."));
                ui.add_space(4.0);
                let mut remove = None;
                egui::Grid::new("tag_groups").num_columns(3).spacing(vec2(6.0, 4.0)).show(ui, |ui| {
                    for (i, (name, tags)) in groups.iter_mut().enumerate() {
                        ui.add(egui::TextEdit::singleline(name).hint_text(tr("Gruppe")).desired_width(110.0));
                        ui.add(egui::TextEdit::singleline(tags).hint_text(tr("Tags, mit Komma trennen")).desired_width(240.0));
                        if pane_button(ui, Icon::Close, "").tip_icon(tr("Löschen")).clicked() {
                            remove = Some(i);
                        }
                        ui.end_row();
                    }
                });
                if let Some(i) = remove {
                    groups.remove(i);
                }
                if pane_button(ui, Icon::Plus, tr("Gruppe hinzufügen")).tip(tr("Neue Zeile für eine Tag-Gruppe")).clicked() {
                    groups.push((String::new(), String::new()));
                }
            });
            let mut done = r.cancel;
            if r.is("OK") {
                let v: Vec<serde_json::Value> = groups
                    .iter()
                    .filter(|(n, _)| !n.trim().is_empty())
                    .map(|(n, t)| json!({"name": n.trim(), "tags": t.split(',').map(str::trim).filter(|x| !x.is_empty()).collect::<Vec<_>>()}))
                    .collect();
                self.exec("tags.groups", json!({"groups": v}));
                done = true;
            }
            if !done {
                self.content.groups = Some(groups);
            }
        }
        if !self.content.alerts.is_empty() {
            let mut go = None;
            // wie die Erinnerungen in Outlook: nicht modal, rechts unten
            let r = Dialog::new(tr("Fällige Erinnerungen")).modeless().width(300.0).corner(egui::Align2::RIGHT_BOTTOM, vec2(-16.0, -40.0)).button("Schließen", Role::Cancel).show(ctx, |ui| {
                for (id, text, at) in &self.content.alerts {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(crate::i18n::date(at)).small());
                        if ui.link(text).clicked() {
                            go = Some(*id);
                        }
                    });
                }
            });
            let mut close = r.cancel;
            if let Some(id) = go.filter(|&i| i < self.s.map.nodes.len() && self.s.map.nodes[i].alive) {
                self.reveal(id);
                self.s.sel = id;
                self.deselected = None;
                self.center_on = Some(id);
                close = true;
            }
            if close {
                self.content.alerts.clear();
            }
        }
    }

    /// Inspektor: Tags aus Tag-Gruppen zum Anklicken und Erinnerung.
    pub(super) fn inspector_content(&mut self, ui: &mut Ui, id: NodeId) {
        let tr = crate::i18n::tr;
        let head = |ui: &mut Ui, t: &str| {
            ui.add_space(8.0);
            ui.separator();
            ui.label(egui::RichText::new(tr(t)).strong());
        };
        let n = self.s.map.nodes[id].clone();
        let groups = mindfrei_core::content::tag_groups(&self.s.map);
        head(ui, "Tag-Gruppen");
        if groups.is_empty() {
            ui.small(tr("Feste Auswahl von Tags, z. B. Status oder Priorität."));
        }
        let have = n.tags();
        for (g, tags) in groups {
            ui.horizontal_wrapped(|ui| {
                ui.label(egui::RichText::new(&g).small());
                for t in tags {
                    if pane_toggle(ui, have.contains(&t), &t).tip(tr("Tag am Punkt setzen oder entfernen")).clicked() {
                        let ids = self.targets();
                        self.exec("node.tag", json!({"ids": ids, "tag": t}));
                    }
                }
            });
        }
        if pane_button(ui, Icon::Tag, tr("Tag-Gruppen bearbeiten …")).tip(tr("Gruppen und ihre Tags anlegen, ändern oder löschen")).clicked() {
            self.run("tags.groupsEdit");
        }

        head(ui, "Erinnerung");
        ui.horizontal(|ui| {
            match n.prop(crate::model::P_REMIND) {
                Some(at) => {
                    ui.label(format!("🔔 {}", crate::i18n::date(at)));
                }
                None => {
                    ui.small(tr("keine"));
                }
            }
            if pane_button(ui, None, tr("Festlegen …")).tip(tr("Datum und Uhrzeit der Erinnerung wählen")).clicked() {
                self.run("node.remindEdit");
            }
        });
    }

    /// Menü „Nach Tag“: alle Tags der Map, Klick wählt die Punkte aus.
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
                        self.multi = ids[1..].iter().copied().collect();
                        self.center_on = Some(first);
                    }
                }
                ui.close();
            }
        }
    }
}
