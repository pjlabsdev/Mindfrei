//! Oberfläche der weiteren Befehle (`crate::more`): Auswählen, Themen-Werkzeuge, Spezial-Einfügen,
//! mehrere Themen, Tag-Verwaltung, Anhänge, Versionen, Dateien zusammenführen und Stapelexport.

use super::*;
use egui::RichText;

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
            "edit.pasteSpecial" => self.tools.dlg = Some(Dlg::Paste(String::new(), "outline")),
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
                if let Some(p) = rfd::FileDialog::new().add_filter(crate::i18n::tr("Alle Mindmaps"), crate::import::IMPORT_EXT).pick_file() {
                    let as_ = if id == "file.mergePages" { "pages" } else { "branch" };
                    if self.exec("file.merge", json!({"path": p.to_string_lossy(), "as": as_})).is_some() {
                        self.fit_next = true;
                    }
                }
            }
            #[cfg(not(target_arch = "wasm32"))]
            "file.importFolder" => {
                if let Some(p) = rfd::FileDialog::new().pick_folder() {
                    self.commit_edit();
                    if self.exec("file.importFolder", json!({"path": p.to_string_lossy(), "as": "branch"})).is_some() {
                        self.fit_next = true;
                    }
                }
            }
            #[cfg(not(target_arch = "wasm32"))]
            "file.exportBranch" => {
                let name = sanitize(&self.s.map.nodes[self.s.sel].text);
                let d = rfd::FileDialog::new()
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
                if let Some(p) = rfd::FileDialog::new().add_filter(crate::i18n::tr("Kalender"), &["ics"]).set_file_name(format!("{name}.ics")).save_file() {
                    if self.exec("file.export", json!({"format": "ics", "path": p.to_string_lossy(), "pages": "all"})).is_some() {
                        self.status = format!("{} {}", crate::i18n::tr("Exportiert:"), p.display());
                    }
                }
            }
            #[cfg(not(target_arch = "wasm32"))]
            "file.exportTasks" => {
                let name = sanitize(&self.s.map.nodes[self.s.map.root].text);
                if let Some(p) = rfd::FileDialog::new().add_filter(crate::i18n::tr("Tabelle (.csv)"), &["csv"]).set_file_name(format!("{name}.csv")).save_file() {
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
                let Some(files) = rfd::FileDialog::new().add_filter(crate::i18n::tr("Alle Mindmaps"), crate::import::IMPORT_EXT).pick_files() else { return true };
                let Some(dir) = rfd::FileDialog::new().set_title(crate::i18n::tr("Zielordner für den Stapelexport (PDF)")).pick_folder() else { return true };
                let files: Vec<String> = files.iter().map(|f| f.to_string_lossy().to_string()).collect();
                match self.s.execute("file.exportBatch", json!({"files": files, "format": "pdf", "dir": dir.to_string_lossy()})) {
                    Ok(v) => self.status = crate::i18n::trf("{} exportiert, {} fehlgeschlagen", &[&v["written"].as_array().map_or(0, Vec::len).to_string(), &v["failed"].as_array().map_or(0, Vec::len).to_string()]),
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
                        ui.radio_value(mode, m, crate::i18n::tr(l));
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
                        if let Some(p) = rfd::FileDialog::new().pick_file() {
                            self.exec("node.attachment", json!({"id": id, "file": p.to_string_lossy()}));
                        }
                    }
                    Some(("remove", n)) => {
                        self.exec("node.attachment", json!({"id": id, "remove": n}));
                    }
                    Some(("save", n)) => {
                        if let Some(p) = rfd::FileDialog::new().set_file_name(&n).save_file() {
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

/// Aufnahme eines eigenen Tastenkürzels
#[derive(Default)]
pub struct KeyRec {
    /// wartet auf die nächste Taste
    pub recording: bool,
    /// aufgenommene Tasten, z. B. „Cmd+Shift+K“
    pub combo: String,
    /// gewählter Befehl (Index in der Befehlsliste)
    pub cmd: Option<usize>,
    /// Suchtext für die Befehlsliste
    pub filter: String,
}

/// „Cmd+Shift+K“ → Umschalttasten und Taste. `Cmd` ist ⌘ auf dem Mac, sonst Strg.
pub fn parse_combo(s: &str) -> Option<(Modifiers, Key)> {
    let mut m = Modifiers::NONE;
    let mut key = None;
    for part in s.split('+').map(str::trim).filter(|p| !p.is_empty()) {
        match part {
            "Cmd" => m |= Modifiers::COMMAND,
            "Shift" => m |= Modifiers::SHIFT,
            "Alt" => m |= Modifiers::ALT,
            "Ctrl" => m |= Modifiers::CTRL,
            k => key = Some(Key::from_name(k)?),
        }
    }
    key.map(|k| (m, k))
}

/// Tasten als Text für [`parse_combo`].
pub fn combo_text(m: Modifiers, k: Key) -> String {
    let mut out = String::new();
    if m.command {
        out.push_str("Cmd+");
    } else if m.ctrl {
        out.push_str("Ctrl+");
    }
    if m.alt {
        out.push_str("Alt+");
    }
    if m.shift {
        out.push_str("Shift+");
    }
    out.push_str(k.name());
    out
}

impl Mindfrei {
    /// Eigene Tastenkürzel ansehen, aufnehmen und entfernen (im Fenster „Tastenkürzel“).
    pub(super) fn custom_keys_ui(&mut self, ui: &mut egui::Ui) {
        ui.label(egui::RichText::new(crate::i18n::tr("Eigene Tastenkürzel")).strong());
        let names = |id: &str| super::chrome::COMMANDS.iter().find(|c| c.1 == id).map_or(id.to_string(), |c| crate::i18n::tr(c.0).to_string());
        let mut remove = None;
        for (i, (combo, id)) in self.custom_keys.iter().enumerate() {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(combo).monospace());
                ui.label(names(id));
                if ui.small_button("✕").on_hover_text(crate::i18n::tr("Entfernen")).clicked() {
                    remove = Some(i);
                }
            });
        }
        if let Some(i) = remove {
            self.custom_keys.remove(i);
        }
        if self.key_rec.recording {
            // nächste Taste mit Umschalttasten übernehmen
            let got = ui.ctx().input_mut(|i| {
                let mut got = None;
                i.events.retain(|e| match e {
                    &egui::Event::Key { key, pressed: true, modifiers, .. } if got.is_none() && !matches!(key, Key::Escape) => {
                        got = Some(combo_text(modifiers, key));
                        false
                    }
                    _ => true,
                });
                got
            });
            if let Some(c) = got {
                self.key_rec.combo = c;
                self.key_rec.recording = false;
            }
        }
        ui.horizontal(|ui| {
            let label = if self.key_rec.recording {
                crate::i18n::tr("Taste drücken …").to_string()
            } else if self.key_rec.combo.is_empty() {
                crate::i18n::tr("Tasten aufnehmen").to_string()
            } else {
                self.key_rec.combo.clone()
            };
            if ui.button(label).clicked() {
                self.key_rec.recording = !self.key_rec.recording;
            }
            ui.add(egui::TextEdit::singleline(&mut self.key_rec.filter).hint_text(crate::i18n::tr("Befehl suchen …")).desired_width(160.0));
            let sel = self.key_rec.cmd.and_then(|i| super::chrome::COMMANDS.get(i)).map_or(crate::i18n::tr("Befehl wählen").to_string(), |c| crate::i18n::tr(c.0).to_string());
            let f = self.key_rec.filter.to_lowercase();
            egui::ComboBox::from_id_salt("custom_key_cmd").selected_text(sel).width(220.0).show_ui(ui, |ui| {
                for (i, (label, _)) in super::chrome::COMMANDS.iter().enumerate() {
                    let t = crate::i18n::tr(label);
                    if f.is_empty() || t.to_lowercase().contains(&f) {
                        ui.selectable_value(&mut self.key_rec.cmd, Some(i), t);
                    }
                }
            });
            let ok = parse_combo(&self.key_rec.combo).is_some() && self.key_rec.cmd.is_some();
            if ui.add_enabled(ok, egui::Button::new(crate::i18n::tr("Hinzufügen"))).clicked() {
                if let Some(c) = self.key_rec.cmd.and_then(|i| super::chrome::COMMANDS.get(i)) {
                    let combo = std::mem::take(&mut self.key_rec.combo);
                    self.custom_keys.retain(|k| k.0 != combo);
                    self.custom_keys.push((combo, c.1.to_string()));
                    self.key_rec.cmd = None;
                }
            }
        });
    }
}

#[cfg(test)]
mod key_tests {
    use super::*;

    #[test]
    fn combos_roundtrip() {
        let (m, k) = parse_combo("Cmd+Shift+K").unwrap();
        assert_eq!(k, Key::K);
        assert!(m.command && m.shift && !m.alt);
        assert_eq!(combo_text(m, k), "Cmd+Shift+K");
        assert_eq!(parse_combo("Alt+F5").map(|c| c.1), Some(Key::F5));
        assert!(parse_combo("Cmd+Quatsch").is_none());
        assert!(parse_combo("Cmd+").is_none());
    }
}
