//! Oberfläche der Auswahl- und Themenwerkzeuge: Auswählen nach Art, Thema teilen,
//! zusammenführen, sperren, verschieben, kopieren, Größe und freie Themen ausrichten.

use super::*;
use egui::Ui;

/// Auswahlarten (Beschriftung, Art für `select.nodes`).
pub const SELECT_MODES: &[(&str, &str)] = &[
    ("Dieselbe Ebene", "sameLevel"),
    ("Nächste Ebene", "nextLevel"),
    ("Denselben Typ", "sameType"),
    ("Aktuelle Äste", "branch"),
    ("Auswahl umkehren", "invert"),
    ("Alle übergeordneten Themen", "parents"),
    ("Alle freien Themen", "floating"),
    ("Alle Umrandungen", "boundaries"),
    ("Alle Zusammenfassungen", "summaries"),
    ("Alle Callouts", "callouts"),
    ("Alle Punkte mit Tags", "tagged"),
    ("Alle Aufgaben", "tasks"),
];

/// Ausrichtungen freier Themen (Beschriftung, Art für `node.alignFree`).
pub const ALIGN_MODES: &[(&str, &str)] = &[
    ("Linksbündig", "left"),
    ("Horizontal zentrieren", "hcenter"),
    ("Rechtsbündig", "right"),
    ("Oben ausrichten", "top"),
    ("Vertikal zentrieren", "vcenter"),
    ("Unten ausrichten", "bottom"),
    ("Horizontal verteilen", "hdistribute"),
    ("Vertikal verteilen", "vdistribute"),
];

impl Mindfrei {
    /// Befehle dieser Werkzeuge; `true`, wenn `id` dazugehört.
    pub(super) fn run_tools(&mut self, id: &str) -> bool {
        if id == "style.bgImage" {
            self.pick_background_image();
            return true;
        }
        if let Some(mode) = id.strip_prefix("select.") {
            if mode == "arrows" {
                self.select_all_arrows();
            } else {
                self.select_mode(mode);
            }
            return true;
        }
        if let Some(mode) = id.strip_prefix("alignFree.") {
            self.align_free(mode);
            return true;
        }
        match id {
            "node.split" => {
                self.commit_edit();
                if let Some(v) = self.exec("node.split", json!({})) {
                    self.status = crate::i18n::trf("In {} Themen aufgeteilt", &[&(v["ids"].as_array().map(Vec::len).unwrap_or(0) + 1)]);
                }
            }
            "node.merge" => {
                self.commit_edit();
                let ids = self.ordered_targets();
                if ids.len() < 2 {
                    self.status = crate::i18n::tr("Zum Zusammenführen mindestens zwei Themen auswählen (⌘-Klick)").into();
                } else if self.exec("node.merge", json!({"ids": ids})).is_some() {
                    self.multi.clear();
                }
            }
            "node.lock" => {
                let on = !self.s.map.nodes[self.s.sel].locked();
                self.exec_sel("node.lock", json!({"locked": on}));
                self.status = crate::i18n::tr(if on { "Gesperrt: Text, Format und Lage bleiben unverändert" } else { "Entsperrt" }).into();
            }
            "node.moveFirst" | "node.moveLast" => {
                let pos = if id == "node.moveFirst" { "first" } else { "last" };
                self.exec_sel("node.moveTo", json!({"pos": pos}));
            }
            "node.copyUp" | "node.copyDown" | "node.copyChild" => {
                self.commit_edit();
                let w = &id["node.copy".len()..].to_lowercase();
                self.exec("node.copy", json!({"where": w}));
            }
            "node.clearText" => {
                let p = if self.multi.is_empty() { json!({}) } else { json!({"ids": self.targets()}) };
                self.exec("node.clearText", p);
            }
            "edit.pasteSpecialDlg" => {
                let t = if self.last_paste.is_empty() { self.last_copy.clone() } else { self.last_paste.clone() };
                self.paste_dlg = Some((t, "outline".into()));
            }
            "node.multiple" => self.paste_dlg = Some((String::new(), "lines".into())),
            #[cfg(not(target_arch = "wasm32"))]
            "file.importFolder" => {
                if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                    match self.s.execute("file.import", json!({"path": dir.to_string_lossy()})) {
                        Ok(_) => {
                            self.after_document_change();
                            self.status = crate::i18n::trf("Ordner importiert: {} Punkte", &[&self.s.map.count()]);
                        }
                        Err(e) => self.status = e,
                    }
                }
            }
            "node.sizeEdit" => {
                let n = &self.s.map.nodes[self.s.sel];
                self.size_edit = Some([n.prop_f32(crate::model::P_WIDTH), n.prop_f32(crate::model::P_HEIGHT), n.prop_f32(crate::model::P_MARGIN)]);
            }
            _ => return false,
        }
        true
    }

    /// Auswahl in Lesereihenfolge (für Zusammenführen).
    fn ordered_targets(&self) -> Vec<NodeId> {
        let t = self.targets();
        self.s.map.preorder().into_iter().filter(|i| t.contains(i)).collect()
    }

    fn select_mode(&mut self, mode: &str) {
        self.commit_edit();
        let ids = self.targets();
        match self.s.execute("select.nodes", json!({"mode": mode, "ids": ids})) {
            Ok(v) => {
                let found: Vec<NodeId> = v["ids"].as_array().map(|a| a.iter().filter_map(|x| x.as_u64().map(|x| x as usize)).collect()).unwrap_or_default();
                if found.is_empty() {
                    self.status = crate::i18n::tr("Nichts gefunden").into();
                    return;
                }
                self.sel_arrow = None;
                self.multi_arrows.clear();
                if !found.contains(&self.s.sel) {
                    self.s.sel = found[0];
                }
                self.multi = found.iter().copied().filter(|&i| i != self.s.sel).collect();
                self.status = format!("{} {}", found.len(), crate::i18n::tr("Punkte ausgewählt"));
            }
            Err(e) => self.status = e,
        }
    }

    fn select_all_arrows(&mut self) {
        let n = self.s.map.arrows.len();
        if n == 0 {
            self.status = crate::i18n::tr("Keine Beziehungen in der Map").into();
            return;
        }
        self.multi.clear();
        self.sel_arrow = Some(0);
        self.multi_arrows = (0..n).collect();
        self.status = crate::i18n::trf("{} Beziehungen ausgewählt", &[&n]);
    }

    /// Löscht alle markierten Beziehungen (höchste Nummer zuerst).
    pub(super) fn delete_arrows(&mut self) -> bool {
        let mut v: Vec<usize> = self.multi_arrows.drain().chain(self.sel_arrow.take()).collect();
        if v.is_empty() {
            return false;
        }
        v.sort_unstable();
        v.dedup();
        let ids: Vec<NodeId> = vec![self.s.map.root; v.len()];
        // ein Schritt im Verlauf
        let before = self.s.map.clone();
        let quiet = self.s.quiet;
        self.s.quiet = true;
        for &i in v.iter().rev() {
            let _ = self.s.execute("arrow.remove", json!({"index": i}));
        }
        self.s.quiet = quiet;
        let _ = ids;
        if self.s.map != before {
            self.s.undo.push(("Beziehungen löschen".into(), before));
            self.s.redo.clear();
            self.s.dirty = true;
        }
        true
    }

    fn align_free(&mut self, mode: &str) {
        let ids = self.targets();
        let mut sizes = serde_json::Map::new();
        if let Some(l) = &self.last_layout {
            for &i in &ids {
                if let Some(p) = l.get(i) {
                    sizes.insert(i.to_string(), json!([p.rect.w, p.rect.h]));
                }
            }
        }
        self.exec("node.alignFree", json!({"ids": ids, "mode": mode, "sizes": sizes}));
    }

    /// Menüeinträge „Auswählen“ (für Menüband und Kontextmenü).
    pub(super) fn select_menu(&mut self, ui: &mut Ui) {
        if ui.button(crate::i18n::tr("Alles auswählen")).clicked() {
            self.run("edit.selectAll");
            ui.close();
        }
        for (label, mode) in SELECT_MODES {
            if ui.button(crate::i18n::tr(label)).clicked() {
                self.run(&format!("select.{mode}"));
                ui.close();
            }
        }
        if ui.add_enabled(!self.s.map.arrows.is_empty(), egui::Button::new(crate::i18n::tr("Alle Beziehungen"))).clicked() {
            self.run("select.arrows");
            ui.close();
        }
        ui.menu_button(crate::i18n::tr("Nach Tag"), |ui| self.select_by_tag_menu(ui));
    }

    /// Menüeinträge der Themenwerkzeuge.
    pub(super) fn topic_tools_menu(&mut self, ui: &mut Ui) {
        let is_root = self.s.sel == self.s.map.root;
        let locked = self.s.map.nodes[self.s.sel].locked();
        let many = !self.multi.is_empty();
        let items: [(&str, &str, bool); 13] = [
            ("Mehrere Themen …", "node.multiple", true),
            ("Inhalte einfügen …", "edit.pasteSpecialDlg", true),
            ("Thema aufteilen", "node.split", !many),
            ("Themen zusammenführen", "node.merge", many),
            (if locked { "Entsperren" } else { "Sperren" }, "node.lock", true),
            ("An den Anfang verschieben", "node.moveFirst", !is_root),
            ("Ans Ende verschieben", "node.moveLast", !is_root),
            ("Nach oben kopieren", "node.copyUp", !is_root && !many),
            ("Nach unten kopieren", "node.copyDown", !is_root && !many),
            ("In Unterthema kopieren", "node.copyChild", !many),
            ("Größe des Themas …", "node.sizeEdit", !many),
            ("Text löschen", "node.clearText", true),
            ("Alle Formatierungen löschen", "format.clearSel", true),
        ];
        for (label, id, en) in items {
            if ui.add_enabled(en, egui::Button::new(crate::i18n::tr(label))).clicked() {
                if id == "format.clearSel" {
                    self.exec_sel("format.clear", json!({}));
                } else {
                    self.run(id);
                }
                ui.close();
            }
        }
        let free = self.targets().iter().filter(|&&i| self.s.map.nodes[i].free.is_some()).count();
        ui.add_enabled_ui(free >= 2, |ui| {
            ui.menu_button(crate::i18n::tr("Freie Themen ausrichten"), |ui| {
                for (label, mode) in ALIGN_MODES {
                    let en = !mode.ends_with("distribute") || free >= 3;
                    if ui.add_enabled(en, egui::Button::new(crate::i18n::tr(label))).clicked() {
                        self.run(&format!("alignFree.{mode}"));
                        ui.close();
                    }
                }
            });
        });
    }

    /// Fenster „Größe des Themas“.
    pub(super) fn size_window(&mut self, ctx: &egui::Context) {
        let Some(mut vals) = self.size_edit.take() else { return };
        let mut open = true;
        let mut apply = false;
        egui::Window::new(crate::i18n::tr("Größe des Themas")).collapsible(false).resizable(false).open(&mut open).show(ctx, |ui| {
            egui::Grid::new("pj_size_grid").num_columns(3).spacing(vec2(10.0, 6.0)).show(ui, |ui| {
                for (i, (label, lo, hi, def)) in [("Textbreite", 40.0, 1200.0, 260.0), ("Mindesthöhe", 10.0, 800.0, 40.0), ("Innenrand", 0.0, 60.0, 6.0)].into_iter().enumerate() {
                    let mut on = vals[i].is_some();
                    if ui.checkbox(&mut on, crate::i18n::tr(label)).changed() {
                        vals[i] = on.then_some(def);
                    }
                    let mut v = vals[i].unwrap_or(def);
                    if ui.add_enabled(on, egui::DragValue::new(&mut v).range(lo..=hi).suffix(" px")).changed() {
                        vals[i] = Some(v);
                    }
                    ui.end_row();
                }
            });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui.button(crate::i18n::tr("Übernehmen")).clicked() {
                    apply = true;
                }
                if ui.button(crate::i18n::tr("Zurücksetzen")).clicked() {
                    vals = [None, None, None];
                    apply = true;
                }
            });
        });
        if apply {
            self.exec_sel("node.size", json!({"width": vals[0], "height": vals[1], "margin": vals[2]}));
            self.layout_cache = None;
            self.lines_cache.clear();
            return;
        }
        if open {
            self.size_edit = Some(vals);
        }
    }

    /// Fenster „Inhalte einfügen“ / „Mehrere Themen“: Text eingeben oder einfügen, Art wählen.
    pub(super) fn paste_window(&mut self, ctx: &egui::Context) {
        let Some((mut text, mut mode)) = self.paste_dlg.take() else { return };
        let mut open = true;
        let mut apply = false;
        let title = if mode == "lines" && text.is_empty() { "Mehrere Themen" } else { "Inhalte einfügen" };
        egui::Window::new(crate::i18n::tr(title)).collapsible(false).default_width(460.0).open(&mut open).show(ctx, |ui| {
            ui.label(crate::i18n::tr("Text eingeben oder mit ⌘V einfügen; die neuen Themen kommen unter das ausgewählte."));
            ui.add(egui::TextEdit::multiline(&mut text).desired_rows(10).desired_width(f32::INFINITY));
            ui.add_space(4.0);
            for (m, label) in [
                ("outline", "Als Gliederung (Einrückung = Ebene)"),
                ("lines", "Jede Zeile ein Thema"),
                ("single", "Alles als ein Thema"),
                ("table", "Als Tabelle"),
                ("markdown", "Markdown"),
                ("html", "HTML"),
            ] {
                ui.radio_value(&mut mode, m.to_string(), crate::i18n::tr(label));
            }
            ui.add_space(6.0);
            if ui.add_enabled(!text.trim().is_empty(), egui::Button::new(crate::i18n::tr("Einfügen"))).clicked() {
                apply = true;
            }
        });
        if apply {
            self.commit_edit();
            if let Some(v) = self.exec("edit.pasteSpecial", json!({"text": text, "as": mode})) {
                self.status = crate::i18n::trf("{} eingefügt", &[&v["inserted"]]);
            }
            return;
        }
        if open {
            self.paste_dlg = Some((text, mode));
        }
    }
}
