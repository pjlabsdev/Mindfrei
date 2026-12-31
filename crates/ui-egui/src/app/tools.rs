//! Oberfläche der weiteren Befehle (`crate::more`): Auswählen, Themen-Werkzeuge, Spezial-Einfügen,
//! mehrere Themen, Tag-Verwaltung, Anhänge, Versionen, Dateien zusammenführen und Stapelexport.

use crate::app::syslook::SysUi as _;
use super::*;
use egui::RichText;

mod keys;
#[cfg(not(target_arch = "wasm32"))]
mod batch;
pub use keys::*;

/// Offene Fenster der Werkzeuge.
#[derive(Default)]
pub struct Tools {
    dlg: Option<Dlg>,
}

impl Tools {
    /// Ein Werkzeug-Dialog ist offen.
    pub fn open(&self) -> bool {
        self.dlg.is_some()
    }
}

enum Dlg {
    /// „Mehrere Themen“: eine Zeile je Thema
    Multi(String),
    /// „Inhalte einfügen“: Text und Art
    Paste(String, &'static str),
    /// Tag-Verwaltung: (alter Name, neuer Name, Anzahl)
    Tags(Vec<(String, String, usize)>),
    /// Versionen der gespeicherten Datei
    Versions(Vec<String>),
    /// Anhänge des Themas
    Attach,
    /// Stapelexport: Format und Inhalt
    #[cfg(not(target_arch = "wasm32"))]
    Batch(batch::Batch),
}

/// Ids aus einem Ergebnis `{"ids": [...]}`.
/// Zeitpunkt einer Sicherung in der Ortszeit („Heute, 9:02:15“); ihr Dateiname nennt ihn in UTC.
fn version_time(name: &str) -> String {
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(utc) = name.get(..19).and_then(|t| chrono::NaiveDateTime::parse_from_str(t, "%Y-%m-%d_%H-%M-%S").ok()) {
        let local = utc.and_utc().with_timezone(&chrono::Local).naive_local();
        let time = local.format("%H:%M:%S").to_string();
        return match (chrono::Local::now().date_naive() - local.date()).num_days() {
            0 => crate::i18n::trf("Heute, {}", &[&time]),
            1 => crate::i18n::trf("Gestern, {}", &[&time]),
            _ => crate::i18n::date(&local.format("%Y-%m-%d, %H:%M:%S").to_string()),
        };
    }
    name.trim_end_matches(".mm").to_string()
}

fn ids_of(v: &serde_json::Value) -> Vec<NodeId> {
    v["ids"].as_array().map(|a| a.iter().filter_map(|x| x.as_u64().map(|n| n as usize)).collect()).unwrap_or_default()
}

impl Mindfrei {
    /// „Inhalte einfügen“ mit dem Text der Zwischenablage vorbelegen, solange nichts getippt ist.
    pub(super) fn fill_paste_dialog(&mut self, t: &str) {
        if let Some(Dlg::Paste(text, _)) = &mut self.tools.dlg {
            if text.is_empty() {
                *text = t.to_string();
            }
        }
    }

    /// Punkte mit dem Befehl `cmd` auswählen. Gehört der bisherige Punkt dazu, bleibt er der eigentlich
    /// ausgewählte; findet sich keiner, bleibt die Auswahl, und ein Hinweis sagt das.
    pub(super) fn select_by(&mut self, id: &str, cmd: &str, params: serde_json::Value) {
        let was = (self.s.sel, self.multi.clone());
        let ids = self.exec(cmd, params).map(|v| ids_of(&v)).unwrap_or_default();
        (self.s.sel, self.multi) = was;
        self.select_seen(id, ids);
    }

    /// Von diesen Punkten auswählen, was die Ansicht zeigt.
    pub(super) fn select_seen(&mut self, id: &str, ids: Vec<NodeId>) {
        if matches!(self.view, View::Map | View::Outline) || ids.is_empty() {
            return self.select_all(id, &ids);
        }
        // Gantt und Tafel zeigen nicht alles: nichts ungesehen auswählen, was die nächste Taste löscht
        let shown = self.selectable();
        let seen: Vec<NodeId> = ids.into_iter().filter(|i| shown.contains(i)).collect();
        if seen.is_empty() {
            return self.no_change(gates::name_of(id), view_keys::NOTHING_SEEN);
        }
        self.select_all(id, &seen);
    }

    /// Diese Punkte auswählen und zeigen.
    pub(super) fn select_all(&mut self, id: &str, ids: &[NodeId]) {
        let Some(main) = ids.iter().copied().find(|&i| i == self.s.sel).or(ids.first().copied()) else {
            return self.no_change(gates::name_of(id), "Solche Punkte gibt es in der Map nicht");
        };
        for &i in ids {
            self.reveal(i);
        }
        self.multi = ids.iter().copied().filter(|&i| i != main).collect();
        self.s.sel = main;
        self.sel_arrow = None;
        self.deselected = None;
        self.center_on = Some(main);
        self.say_selected();
    }

    /// Zahl der ausgewählten Punkte in die Statuszeile.
    pub(super) fn say_selected(&mut self) {
        let n = self.targets().len();
        self.status = if n == 1 { "1 Punkt ausgewählt".into() } else { format!("{n} Punkte ausgewählt") };
    }

    /// Führt einen Werkzeug-Befehl der Oberfläche aus; `false`, wenn `id` keiner ist.
    pub(super) fn run_tool(&mut self, id: &str) -> bool {
        let targets = self.targets();
        match id {
            "select.sameLevel" | "select.sameType" | "select.branch" => self.select_by(id, id, json!({"id": self.s.sel})),
            "select.nextLevel" | "select.invert" => self.select_by(id, id, json!({"ids": targets})),
            _ if id.starts_with("select.with.") => self.select_by(id, "select.with", json!({"what": id.trim_start_matches("select.with.")})),
            "node.split" => self.exec_sel(id, json!({})),
            "node.copyInto" => {
                self.commit_edit();
                self.exec(id, json!({}));
                self.center_on = Some(self.s.sel);
            }
            "node.merge" => {
                if targets.len() < 2 {
                    self.refuse(gates::name_of(id), gates::SEVERAL);
                } else if self.exec(id, json!({"ids": targets})).is_some() {
                    self.multi.clear();
                }
            }
            "node.linkBoth" => {
                if targets.len() != 2 {
                    self.refuse(gates::name_of(id), gates::TWO);
                } else {
                    self.exec(id, json!({"id": targets[0], "target": targets[1]}));
                }
            }
            "node.sticky" => {
                self.commit_edit();
                if let Some(v) = self.exec(id, json!({})) {
                    let nid = v["id"].as_u64().unwrap_or(0) as usize;
                    self.start_edit(nid, true, None);
                }
            }
            _ if id.starts_with("node.alignFree.") => {
                let mode = id.trim_start_matches("node.alignFree.");
                let free: Vec<NodeId> = targets.iter().copied().filter(|&i| self.s.map.nodes[i].free.is_some()).collect();
                let l = self.last_layout.clone();
                let size = |i: NodeId| l.as_ref().and_then(|l| l.get(i)).map_or((80.0, 30.0), |p| (p.rect.w, p.rect.h));
                let widths: Vec<f32> = free.iter().map(|&i| size(i).0).collect();
                let heights: Vec<f32> = free.iter().map(|&i| size(i).1).collect();
                self.exec("node.alignFree", json!({"ids": free, "mode": mode, "widths": widths, "heights": heights}));
            }
            _ if id.starts_with("format.script.") => {
                // noch einmal gedrückt hebt es wieder auf, wie x² und x₂ in Word
                let want = id.trim_start_matches("format.script.");
                let on = self.shown_script() == want;
                self.exec_sel("format.script", json!({"mode": if on { "normal" } else { want }}));
            }
            _ if id.starts_with("node.shape.") => {
                let k = id.trim_start_matches("node.shape.");
                self.exec_sel("node.shape", json!({"shape": if k == "auto" { serde_json::Value::Null } else { json!(k) }}));
            }
            "edit.addMultiple" => self.tools.dlg = Some(Dlg::Multi(String::new())),
            "edit.pasteSpecial" => {
                self.tools.dlg = Some(Dlg::Paste(String::new(), "outline"));
                self.request_paste_text();
            }
            "tags.manage" => {
                let list = self.s.execute("inspect.tags", json!({"allPages": self.every_page})).unwrap_or_default();
                let tags = list.as_array().map(|a| a.iter().map(|t| (t["tag"].as_str().unwrap_or("").to_string(), t["tag"].as_str().unwrap_or("").to_string(), t["count"].as_u64().unwrap_or(0) as usize)).collect()).unwrap_or_default();
                self.tools.dlg = Some(Dlg::Tags(tags));
            }
            "file.versions" => match self.s.execute("file.versions", json!({})) {
                Ok(v) => self.tools.dlg = Some(Dlg::Versions(v["versions"].as_array().map(|a| a.iter().rev().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default())),
                Err(e) => self.failed(&e),
            },
            "file.backup" => match self.s.execute("file.backup", json!({})) {
                Ok(v) => self.status = format!("{} {}", crate::i18n::tr("Version gesichert:"), v["path"].as_str().unwrap_or("")),
                Err(e) => self.failed(&e),
            },
            "node.attachment" => self.tools.dlg = Some(Dlg::Attach),
            #[cfg(not(target_arch = "wasm32"))]
            "file.mergeVersions" => self.pick_version_to_merge(),
            #[cfg(not(target_arch = "wasm32"))]
            "file.merge" | "file.mergePages" => {
                self.commit_edit();
                if let Some(p) = native::FileDlg::new().add_filter(crate::i18n::tr("Alle Mindmaps"), crate::import::IMPORT_EXT).pick_file() {
                    let as_ = if id == "file.mergePages" { "pages" } else { "branch" };
                    if self.exec("file.merge", json!({"path": p.to_string_lossy(), "as": as_})).is_some() {
                        self.fit_next = true;
                    }
                }
            }
            #[cfg(not(target_arch = "wasm32"))]
            "file.importFolder" => {
                if let Some(p) = native::FileDlg::new().pick_folder() {
                    self.commit_edit();
                    if self.exec("file.importFolder", json!({"path": p.to_string_lossy(), "as": "branch"})).is_some() {
                        self.go_to(self.s.sel);
                        self.fit_next = true;
                    }
                }
            }
            #[cfg(not(target_arch = "wasm32"))]
            "file.exportCalendar" => {
                let name = sanitize(&self.s.map.nodes[self.s.map.root].text);
                if let Some(p) = native::FileDlg::new().add_filter(crate::i18n::tr("Kalender"), &["ics"]).set_file_name(format!("{name}.ics")).save_file() {
                    if self.exec("file.export", json!({"format": "ics", "path": p.to_string_lossy(), "pages": "all"})).is_some() {
                        self.status = format!("{} {}", crate::i18n::tr("Exportiert:"), p.display());
                    }
                }
            }
            #[cfg(not(target_arch = "wasm32"))]
            "file.exportTasks" => {
                let name = sanitize(&self.s.map.nodes[self.s.map.root].text);
                if let Some(p) = native::FileDlg::new().add_filter(crate::i18n::tr("Excel-Arbeitsmappe"), &["xlsx"]).add_filter(crate::i18n::tr("Tabelle (.csv)"), &["csv"]).set_file_name(format!("{name}.xlsx")).save_file() {
                    // die Endung bestimmt das Format
                    let csv = p.extension().is_some_and(|e| e.eq_ignore_ascii_case("csv"));
                    let what = if csv { json!({"format": "csv", "path": p.to_string_lossy(), "pages": "all"}) } else { json!({"format": "xlsx", "view": "gantt", "path": p.to_string_lossy(), "pages": "all"}) };
                    if self.exec("file.export", what).is_some() {
                        self.status = format!("{} {}", crate::i18n::tr("Exportiert:"), p.display());
                    }
                }
            }
            s if s.starts_with("kanban.sort.") => {
                let by = &s["kanban.sort.".len()..];
                self.exec_or(s, "kanban.sort", json!({"by": by}), "Die Karten stehen schon in dieser Reihenfolge");
            }
            #[cfg(not(target_arch = "wasm32"))]
            "file.exportBatch" => self.tools.dlg = Some(Dlg::Batch(Default::default())),
            _ => return false,
        }
        true
    }

    /// Fenster der Werkzeuge.
    pub(super) fn tools_window(&mut self, ctx: &egui::Context) {
        let Some(mut dlg) = self.tools.dlg.take() else { return };
        use super::dialog::{Dialog, Role};
        let open;
        let mut done = false;
        match &mut dlg {
            Dlg::Multi(text) => {
                let any = gate(!text.trim().is_empty(), "Zuerst mindestens eine Zeile eingeben");
                let r = Dialog::new(crate::i18n::tr("Mehrere Themen")).width(360.0).no_enter().button_if("Einfügen", Role::Default, any).button("Abbrechen", Role::Cancel).show(ctx, |ui| {
                    ui.label(crate::i18n::tr("Eine Zeile je Thema; eingerückte Zeilen werden Unterthemen."));
                    let field = ui.add(egui::TextEdit::multiline(text).desired_rows(8).desired_width(360.0));
                    super::dialog::first_field(ui, &field);
                });
                open = !r.cancel;
                if r.is("Einfügen") {
                    self.commit_edit();
                    // geht es nicht, bleibt der getippte Text stehen
                    done = self.insert_into_view("edit.addMultiple", json!({"text": text.as_str()})).is_some();
                    self.fit_next |= done;
                }
            }
            Dlg::Paste(text, mode) => {
                let any = gate(!text.trim().is_empty(), "Zuerst einen Text einfügen oder eingeben");
                let r = Dialog::new(crate::i18n::tr("Inhalte einfügen")).width(380.0).no_enter().button_if("OK", Role::Default, any).button("Abbrechen", Role::Cancel).show(ctx, |ui| {
                    ui.label(keys("Text hier einfügen (⌘V) und die Art wählen:"));
                    let field = ui.add(egui::TextEdit::multiline(text).desired_rows(8).desired_width(380.0));
                    super::dialog::first_field(ui, &field);
                    ui.add_space(4.0);
                    ui.label(crate::app::dialog::lead(ui, crate::i18n::tr("Als:")));
                    for (m, l) in [("outline", "Als Gliederung"), ("single", "Als ein Thema"), ("lines", "Jede Zeile ein Thema"), ("table", "Als Tabelle"), ("plain", "Nur Text in das Thema")] {
                        ui.sys_radio_value(mode, m, crate::i18n::tr(l));
                    }
                });
                open = !r.cancel;
                if r.is("OK") {
                    self.commit_edit();
                    done = self.insert_into_view("edit.pasteSpecial", json!({"text": text.as_str(), "as": *mode})).is_some();
                    if done {
                        self.center_on = Some(self.s.sel);
                    }
                }
            }
            Dlg::Tags(list) => {
                let (mut apply, mut again): (Option<(String, String)>, bool) = (None, false);
                let tagged: Vec<NodeId> = self.s.map.preorder().into_iter().filter(|&i| !self.s.map.nodes[i].tags().is_empty()).collect();
                let r = Dialog::new(crate::i18n::tr("Tags verwalten")).width(420.0).button_if("Alle Themen mit Tags auswählen", Role::Aside, gate(!tagged.is_empty(), "Die Map hat noch keine Tags.")).button("Schließen", Role::Cancel).show(ctx, |ui| {
                    again = self.every_page_box(ui);
                    if list.is_empty() {
                        ui.label(RichText::new(crate::i18n::tr("Die Map hat noch keine Tags.")).weak());
                    }
                    egui::ScrollArea::vertical().max_height(320.0).follow(ui, |ui| {
                        egui::Grid::new("tags").num_columns(4).spacing(vec2(8.0, 6.0)).show(ui, |ui| {
                            for (old, new, n) in list.iter_mut() {
                                ui.label(format!("{old} ({n})"));
                                // im Gitter gäbe es sonst nur die Mindestbreite einer Spalte
                                ui.add_sized(vec2(160.0, ui.spacing().interact_size.y), egui::TextEdit::singleline(new));
                                if ui.button(crate::i18n::tr("Umbenennen")).clicked() && new.trim() != old.as_str() {
                                    apply = Some((old.clone(), new.clone()));
                                }
                                if ui.button(crate::i18n::tr("Entfernen")).clicked() {
                                    apply = Some((old.clone(), String::new()));
                                }
                                ui.end_row();
                            }
                        });
                    });
                });
                open = !r.cancel;
                done = r.is("Alle Themen mit Tags auswählen");
                if let Some((from, to)) = apply {
                    again |= self.exec("tags.rename", json!({"from": from, "to": to, "allPages": self.every_page})).is_some();
                }
                if again {
                    self.run_tool("tags.manage");
                    return;
                }
                if done {
                    self.select_all("tags.manage", &tagged);
                }
            }
            Dlg::Versions(list) => {
                let mut restore = None;
                let r = Dialog::new(crate::i18n::tr("Versionen")).width(380.0).button("Schließen", Role::Cancel).show(ctx, |ui| {
                    super::dialog::hint(ui, crate::i18n::tr("Sicherungen der gespeicherten Datei (neueste zuerst). Beim Speichern entsteht automatisch eine."));
                    if list.is_empty() {
                        ui.label(RichText::new(crate::i18n::tr("Noch keine Versionen.")).weak());
                    }
                    egui::ScrollArea::vertical().max_height(320.0).follow(ui, |ui| {
                        for v in list.iter() {
                            ui.horizontal(|ui| {
                                ui.label(version_time(v));
                                if ui.button(crate::i18n::tr("Wiederherstellen")).clicked() {
                                    restore = Some(v.clone());
                                }
                            });
                        }
                    });
                });
                open = !r.cancel;
                if let Some(v) = restore {
                    let before = self.s.revision();
                    let ran = self.exec("file.restoreVersion", json!({"name": v})).is_some();
                    if ran && self.s.revision() == before {
                        // das Fenster bleibt offen, um eine andere zu wählen
                        self.no_change(gates::name_of("file.restoreVersion"), "Die Map ist schon auf diesem Stand");
                    } else if ran {
                        self.status = crate::i18n::tr("Version geladen – mit ⌘Z rückgängig").into();
                        self.fit_next = true;
                        done = true;
                    }
                }
            }
            #[cfg(not(target_arch = "wasm32"))]
            Dlg::Batch(b) => {
                (open, done) = b.show(ctx);
                if done {
                    self.run_batch(b);
                }
            }
            Dlg::Attach => {
                let id = self.s.sel;
                let list = crate::more::attachments(&self.s.map.nodes[id]);
                let mut action: Option<(&str, String)> = None;
                let r = Dialog::new(crate::i18n::tr("Anhänge")).width(380.0).button("Datei anhängen …", Role::Aside).button("Schließen", Role::Cancel).show(ctx, |ui| {
                    if list.is_empty() {
                        ui.label(RichText::new(crate::i18n::tr("Dieses Thema hat keine Anhänge.")).weak());
                    }
                    for (name, b64) in &list {
                        ui.horizontal(|ui| {
                            ui.label(format!("{name}  ({} KB)", b64.len() * 3 / 4 / 1024));
                            if ui.button(crate::i18n::tr("Öffnen")).clicked() {
                                action = Some(("open", name.clone()));
                            }
                            if ui.button(crate::i18n::tr("Speichern unter …")).clicked() {
                                action = Some(("save", name.clone()));
                            }
                            if ui.button(crate::i18n::tr("Entfernen")).clicked() {
                                action = Some(("remove", name.clone()));
                            }
                        });
                    }
                });
                open = !r.cancel;
                if r.is("Datei anhängen …") {
                    action = Some(("add", String::new()));
                }
                #[cfg(not(target_arch = "wasm32"))]
                match action {
                    Some(("add", _)) => {
                        if let Some(p) = native::FileDlg::new().pick_file() {
                            self.exec("node.attachment", json!({"id": id, "file": p.to_string_lossy()}));
                        }
                    }
                    Some(("remove", n)) => {
                        self.exec("node.attachment", json!({"id": id, "remove": n}));
                    }
                    Some(("save", n)) => {
                        if let Some(p) = native::FileDlg::new().set_file_name(&n).save_file() {
                            self.exec("node.attachment", json!({"id": id, "save": n, "to": p.to_string_lossy()}));
                        }
                    }
                    Some(("open", n)) => {
                        let dir = std::env::temp_dir().join("mindfrei-anhaenge");
                        let _ = std::fs::create_dir_all(&dir);
                        let to = dir.join(sanitize(&n));
                        if self.exec("node.attachment", json!({"id": id, "save": n, "to": to.to_string_lossy()})).is_some() {
                            self.open_with_care(to);
                        }
                    }
                    _ => {}
                }
                #[cfg(target_arch = "wasm32")]
                let _ = action;
            }
        }
        if open && !done {
            self.tools.dlg = Some(dlg);
        }
    }
}

#[cfg(test)]
mod key_tests;

#[cfg(all(test, not(target_arch = "wasm32")))]
mod version_tests {
    use super::version_time;

    #[test]
    fn versions_show_local_time() {
        let now = chrono::Utc::now();
        let today = version_time(&now.format("%Y-%m-%d_%H-%M-%S-001.mm").to_string());
        let hour = now.with_timezone(&chrono::Local).format("%H:%M:%S").to_string();
        assert!(today.ends_with(&hour), "{today}");
        assert!(!version_time("2025-03-04_10-20-30-002.mm").contains('_'));
        assert_eq!(version_time("Eigene.mm"), "Eigene");
    }
}
