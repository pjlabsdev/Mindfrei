//! Oberfläche der weiteren Befehle (`crate::more`): Auswählen, Themen-Werkzeuge, Spezial-Einfügen,
//! mehrere Themen, Tag-Verwaltung, Anhänge, Versionen, Dateien zusammenführen und Stapelexport.

use crate::app::syslook::SysUi as _;
use super::*;
use egui::RichText;

mod keys;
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
}

/// Ids aus einem Ergebnis `{"ids": [...]}`.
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

    /// Auswahl aus einem Befehlsergebnis übernehmen.
    fn take_selection(&mut self, v: &serde_json::Value) {
        let ids = ids_of(v);
        let Some(&first) = ids.first() else { return };
        self.multi.clear();
        self.sel_arrow = None;
        self.s.sel = first;
        for &i in &ids[1..] {
            self.reveal(i);
            self.multi.insert(i);
        }
        self.reveal(first);
        self.status = format!("{} {}", ids.len(), crate::i18n::tr("Punkte ausgewählt"));
    }

    /// Führt einen Werkzeug-Befehl der Oberfläche aus; `false`, wenn `id` keiner ist.
    pub(super) fn run_tool(&mut self, id: &str) -> bool {
        let targets = self.targets();
        match id {
            "select.sameLevel" | "select.sameType" | "select.branch" => {
                if let Some(v) = self.exec(id, json!({"id": self.s.sel})) {
                    self.take_selection(&v);
                }
            }
            "select.nextLevel" | "select.invert" => {
                if let Some(v) = self.exec(id, json!({"ids": targets})) {
                    self.take_selection(&v);
                }
            }
            _ if id.starts_with("select.with.") => {
                let what = id.trim_start_matches("select.with.");
                if let Some(v) = self.exec("select.with", json!({"what": what})) {
                    self.take_selection(&v);
                }
            }
            "node.moveTop" | "node.moveBottom" | "node.lock" | "node.shadow" | "node.split" => self.exec_sel(id, json!({})),
            "node.copyInto" => {
                self.commit_edit();
                self.exec(id, json!({}));
                self.center_on = Some(self.s.sel);
            }
            "node.merge" => {
                if targets.len() < 2 {
                    self.status = crate::i18n::tr("Zum Zusammenführen mehrere Themen auswählen (⌘-Klick)").into();
                } else if self.exec(id, json!({"ids": targets})).is_some() {
                    self.multi.clear();
                }
            }
            "node.linkBoth" => {
                if targets.len() != 2 {
                    self.status = crate::i18n::tr("Genau zwei Themen auswählen (⌘-Klick)").into();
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
            _ if id.starts_with("format.script.") => self.exec_sel("format.script", json!({"mode": id.trim_start_matches("format.script.")})),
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
                let list = self.s.execute("inspect.tags", json!({})).unwrap_or_default();
                let tags = list.as_array().map(|a| a.iter().map(|t| (t["tag"].as_str().unwrap_or("").to_string(), t["tag"].as_str().unwrap_or("").to_string(), t["count"].as_u64().unwrap_or(0) as usize)).collect()).unwrap_or_default();
                self.tools.dlg = Some(Dlg::Tags(tags));
            }
            "file.versions" => match self.s.execute("file.versions", json!({})) {
                Ok(v) => self.tools.dlg = Some(Dlg::Versions(v["versions"].as_array().map(|a| a.iter().rev().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default())),
                Err(e) => self.status = e,
            },
            "file.backup" => match self.s.execute("file.backup", json!({})) {
                Ok(v) => self.status = format!("{} {}", crate::i18n::tr("Version gesichert:"), v["path"].as_str().unwrap_or("")),
                Err(e) => self.status = e,
            },
            "node.attachment" => self.tools.dlg = Some(Dlg::Attach),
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
                        self.fit_next = true;
                    }
                }
            }
            #[cfg(not(target_arch = "wasm32"))]
            "file.exportBranch" => {
                let name = sanitize(&self.s.map.nodes[self.s.sel].text);
                let d = native::FileDlg::new()
                    .add_filter("Markdown", &["md"])
                    .add_filter("Mindmap (.mm)", &["mm"])
                    .add_filter("OPML", &["opml"])
                    .add_filter("Word", &["docx"])
                    .add_filter("JSON", &["json"])
                    .add_filter("HTML", &["html"])
                    .set_file_name(format!("{name}.md"));
                if let Some(p) = d.save_file() {
                    let fmt = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_else(|| "md".into());
                    if self.exec("file.exportBranch", json!({"id": self.s.sel, "format": fmt, "path": p.to_string_lossy()})).is_some() {
                        self.status = format!("{} {}", crate::i18n::tr("Exportiert:"), p.display());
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
                if let Some(p) = native::FileDlg::new().add_filter(crate::i18n::tr("Tabelle (.csv)"), &["csv"]).set_file_name(format!("{name}.csv")).save_file() {
                    if self.exec("file.export", json!({"format": "csv", "path": p.to_string_lossy(), "pages": "all"})).is_some() {
                        self.status = format!("{} {}", crate::i18n::tr("Exportiert:"), p.display());
                    }
                }
            }
            "task.milestone" => {
                self.exec("task.milestone", json!({"id": self.s.sel}));
            }
            s if s.starts_with("kanban.sort.") => {
                let by = &s["kanban.sort.".len()..];
                self.exec("kanban.sort", json!({"by": by}));
            }
            #[cfg(not(target_arch = "wasm32"))]
            "file.exportBatch" => {
                let Some(files) = native::FileDlg::new().add_filter(crate::i18n::tr("Alle Mindmaps"), crate::import::IMPORT_EXT).pick_files() else { return true };
                let Some(dir) = native::FileDlg::new().set_title(crate::i18n::tr("Zielordner für den Stapelexport (PDF)")).pick_folder() else { return true };
                let files: Vec<String> = files.iter().map(|f| f.to_string_lossy().to_string()).collect();
                match self.s.execute("file.exportBatch", json!({"files": files, "format": "pdf", "dir": dir.to_string_lossy()})) {
                    Ok(v) => self.status = crate::i18n::trf("{} exportiert, {} fehlgeschlagen", &[&v["exported"].as_u64().unwrap_or(0).to_string(), &v["failed"].as_array().map_or(0, Vec::len).to_string()]),
                    Err(e) => self.status = e,
                }
            }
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
                let r = Dialog::new(crate::i18n::tr("Mehrere Themen")).width(360.0).no_enter().button("Einfügen", Role::Default).button("Abbrechen", Role::Cancel).show(ctx, |ui| {
                    ui.label(crate::i18n::tr("Eine Zeile je Thema; eingerückte Zeilen werden Unterthemen."));
                    ui.add(egui::TextEdit::multiline(text).desired_rows(8).desired_width(360.0));
                });
                open = !r.cancel;
                done = r.is("Einfügen");
                if done {
                    self.commit_edit();
                    if self.exec("edit.addMultiple", json!({"text": text.as_str()})).is_some() {
                        self.fit_next = true;
                    }
                }
            }
            Dlg::Paste(text, mode) => {
                let r = Dialog::new(crate::i18n::tr("Inhalte einfügen")).width(380.0).no_enter().button("OK", Role::Default).button("Abbrechen", Role::Cancel).show(ctx, |ui| {
                    ui.label(crate::i18n::tr("Text hier einfügen (⌘V) und die Art wählen:"));
                    ui.add(egui::TextEdit::multiline(text).desired_rows(8).desired_width(380.0));
                    ui.add_space(4.0);
                    ui.label(RichText::new(crate::i18n::tr("Als:")).strong());
                    for (m, l) in [("outline", "Als Gliederung"), ("single", "Als ein Thema"), ("lines", "Jede Zeile ein Thema"), ("table", "Als Tabelle"), ("plain", "Nur Text in das Thema")] {
                        ui.sys_radio_value(mode, m, crate::i18n::tr(l));
                    }
                });
                open = !r.cancel;
                done = r.is("OK");
                if done {
                    self.commit_edit();
                    self.exec("edit.pasteSpecial", json!({"text": text.as_str(), "as": *mode}));
                }
            }
            Dlg::Tags(list) => {
                let mut apply: Option<(String, String)> = None;
                let r = Dialog::new(crate::i18n::tr("Tags verwalten")).width(420.0).button("Alle Themen mit Tags auswählen", Role::Aside).button("Schließen", Role::Cancel).show(ctx, |ui| {
                    if list.is_empty() {
                        ui.label(RichText::new(crate::i18n::tr("Die Map hat noch keine Tags.")).weak());
                    }
                    egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                        egui::Grid::new("tags").num_columns(4).spacing(vec2(8.0, 6.0)).show(ui, |ui| {
                            for (old, new, n) in list.iter_mut() {
                                ui.label(format!("{old} ({n})"));
                                ui.add(egui::TextEdit::singleline(new).desired_width(160.0));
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
                    if self.exec("tags.rename", json!({"from": from, "to": to})).is_some() {
                        self.tools.dlg = None;
                        self.run_tool("tags.manage");
                        return;
                    }
                }
                if done {
                    let ids: Vec<NodeId> = self.s.map.preorder().into_iter().filter(|&i| !self.s.map.nodes[i].tags().is_empty()).collect();
                    self.take_selection(&json!({"ids": ids}));
                }
            }
            Dlg::Versions(list) => {
                let mut restore = None;
                let r = Dialog::new(crate::i18n::tr("Versionen")).width(380.0).button("Schließen", Role::Cancel).show(ctx, |ui| {
                    super::dialog::hint(ui, crate::i18n::tr("Sicherungen der gespeicherten Datei (neueste zuerst). Beim Speichern entsteht automatisch eine."));
                    if list.is_empty() {
                        ui.label(RichText::new(crate::i18n::tr("Noch keine Versionen.")).weak());
                    }
                    egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                        for v in list.iter() {
                            ui.horizontal(|ui| {
                                ui.label(v.trim_end_matches(".mm").replacen('_', "  ", 1).replace('-', ":").replacen(':', "-", 2));
                                if ui.button(crate::i18n::tr("Wiederherstellen")).clicked() {
                                    restore = Some(v.clone());
                                }
                            });
                        }
                    });
                });
                open = !r.cancel;
                if let Some(v) = restore {
                    if self.exec("file.restoreVersion", json!({"name": v})).is_some() {
                        self.status = crate::i18n::tr("Version geladen – mit ⌘Z rückgängig").into();
                        self.fit_next = true;
                        done = true;
                    }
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
                            open_with_system(&to);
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
