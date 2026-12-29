//! Oberfläche für Erinnerungen, Tag-Gruppen und die Suche nach Tags.

use super::*;
use super::icons::Icon;
use super::syslook::pane_button;
use egui::Ui;

/// Zustand der Fenster zu Erinnerungen und Tag-Gruppen.
#[derive(Default)]
pub struct Content {
    /// Zeitpunkt (egui) der letzten Prüfung auf fällige Erinnerungen
    checked: f64,
    /// Bis wann Erinnerungen schon gemeldet sind (JJJJ-MM-TT HH:MM)
    seen: Option<String>,
    /// Fällige Erinnerungen: (Seite und Punkt, Text, Zeitpunkt)
    alerts: Vec<((usize, NodeId), String, String)>,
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
                // verschiedene Zeiten: Das Feld bleibt leer, damit „OK“ nicht ungesehen eine davon allen gibt
                let cur = self.common(|a, i| a.s.map.nodes[i].prop(crate::model::P_REMIND).map(String::from));
                self.content.edit = Some(cur.map(|t| crate::i18n::date(&t.unwrap_or_else(tomorrow_nine))).unwrap_or_default());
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
                let at = (d["page"].as_u64().unwrap_or(0) as usize, d["id"].as_u64().unwrap_or(0) as NodeId);
                self.content.alerts.push((at, text, d["at"].as_str().unwrap_or("").to_string()));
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
            let set = self.targets().iter().any(|&i| self.s.map.nodes[i].prop(crate::model::P_REMIND).is_some());
            let r = Dialog::new(tr("Erinnerung"))
                .width(320.0)
                .button_if("OK", Role::Default, gate(valid, "Bitte als TT.MM.JJJJ HH:MM eingeben"))
                .button("Abbrechen", Role::Cancel)
                .button_if("Erinnerung löschen", Role::Aside, gate(set, "Der Punkt hat noch keine Erinnerung"))
                .show(ctx, |ui| {
                    ui.label(tr("Wann soll Mindfrei an diesen Punkt erinnern?"));
                    ui.horizontal(|ui| {
                        let field = ui.add(egui::TextEdit::singleline(&mut at).hint_text(tr("TT.MM.JJJJ HH:MM")).desired_width(180.0));
                        super::dialog::first_field(ui, &field);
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
                        // im Gitter gäbe es sonst nur die Mindestbreite einer Spalte
                        let row = ui.spacing().interact_size.y;
                        let first = ui.add_sized(vec2(110.0, row), egui::TextEdit::singleline(name).hint_text(tr("Gruppe")));
                        if i == 0 {
                            super::dialog::first_field(ui, &first);
                        }
                        ui.add_sized(vec2(240.0, row), egui::TextEdit::singleline(tags).hint_text(tr("Tags, mit Komma trennen")));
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
                for (i, (_, text, at)) in self.content.alerts.iter().enumerate() {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(crate::i18n::date(at)).small());
                        if ui.link(text).clicked() {
                            go = Some(i);
                        }
                    });
                }
            });
            let mut close = r.cancel;
            if let Some((was, text, when)) = go.and_then(|i| self.content.alerts.get(i)).cloned() {
                match self.reminded(was, &text, &when) {
                    Some((page, id)) => {
                        if page != self.s.map.page_index {
                            self.run_page("page.switch", json!({"index": page}));
                        }
                        if page == self.s.map.page_index {
                            self.go_to(id);
                        }
                    }
                    None => self.refuse(Some("Erinnerung"), "Den Punkt dafür gibt es nicht mehr"),
                }
                close = true;
            }
            if close {
                self.content.alerts.clear();
            }
        }
    }

    /// Seite und Punkt einer gemeldeten Erinnerung. Inzwischen können Seiten verschoben oder eine andere
    /// Datei geöffnet sein: Zeitpunkt und Text müssen noch passen.
    fn reminded(&self, was: (usize, NodeId), text: &str, when: &str) -> Option<(usize, NodeId)> {
        let pages = crate::export::pages(&self.s.map, crate::export::Scope::All);
        let fits = |n: &crate::model::Node| n.alive && n.prop(crate::model::P_REMIND) == Some(when) && n.text.lines().next().unwrap_or("") == text;
        if pages.get(was.0).and_then(|p| p.1.nodes.get(was.1)).is_some_and(fits) {
            return Some(was);
        }
        pages.iter().enumerate().find_map(|(i, p)| Some((i, p.1.nodes.iter().position(fits)?)))
    }

    /// Menü „Nach Tag“: alle Tags der Map, Klick wählt die Punkte aus.
    pub(super) fn select_by_tag_menu(&mut self, ui: &mut Ui) {
        let tags = mindfrei_core::content::all_tags(&self.s.map);
        if tags.is_empty() {
            ui.label(crate::i18n::tr("Die Map hat keine Tags."));
            return;
        }
        for (t, n) in tags {
            if ui.add_gated(gate(n > 0, "Kein Punkt trägt diesen Tag"), &t, egui::Button::new(format!("{t}  ({n})"))).clicked() {
                self.select_by("tags.manage", "select.tag", json!({"tag": t}));
                ui.close();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reminder_on_another_page_leads_there() {
        let mut p = surfaces::start(|_| {});
        let id = p.app.exec("node.addMain", json!({"text": "Rechnung"})).unwrap()["id"].as_u64().unwrap() as NodeId;
        p.app.exec("node.remind", json!({"ids": [id], "at": "2026-01-05 09:00"}));
        p.app.exec("page.add", json!({"title": "Zwei"}));
        p.app.content.seen = Some("2026-01-05 08:59".into());
        p.app.content.checked = 0.0;
        p.frames(vec![], 1);
        let alert = p.app.content.alerts.first().cloned().expect("gemeldet");
        assert_eq!((alert.0, alert.1.as_str()), ((0, id), "Rechnung"));
        // Seiten getauscht: der Punkt wird trotzdem gefunden, nach einer anderen Mindmap nicht mehr
        p.app.exec("page.move", json!({"to": 0}));
        assert_eq!(p.app.reminded(alert.0, &alert.1, &alert.2), Some((1, id)));
        p.app.exec("file.new", json!({}));
        assert_eq!(p.app.reminded(alert.0, &alert.1, &alert.2), None);
    }
}
