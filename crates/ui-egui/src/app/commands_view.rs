//! Befehle für Anordnung, Ansicht, Datei und Export (Fortsetzung von `run`).

use super::*;

impl Mindfrei {
    /// Befehle für Anordnung, Ansicht, Datei und Export (Fortsetzung von `run`).
    pub(super) fn run_view_file(&mut self, id: &str) {
        match id {
            "layout.mindmap" | "layout.logic" | "layout.org" => {
                let k = match id {
                    "layout.mindmap" => LayoutKind::Mindmap,
                    "layout.logic" => LayoutKind::Logic,
                    _ => LayoutKind::OrgChart,
                };
                self.set_layout(k);
            }
            "layout.freeMove" => {
                self.free_move = !self.free_move;
                self.status = if self.free_move { "Freie Lage: Punkte per Ziehen frei verschieben".into() } else { "Ziehen hängt Punkte um".into() };
            }
            "view.darkMode" => {
                self.ui_mode = if self.ui_dark() { UiMode::Light } else { UiMode::Dark };
                self.style_dirty = true;
            }
            "view.uiLight" => self.ui_mode = UiMode::Light,
            "view.uiDark" => self.ui_mode = UiMode::Dark,
            "view.uiSystem" => self.ui_mode = UiMode::System,
            "view.paperToggle" => self.canvas_mode = if self.canvas_dark() { CanvasMode::Light } else { CanvasMode::Dark },
            "view.paperLight" => self.canvas_mode = CanvasMode::Light,
            "view.paperDark" => self.canvas_mode = CanvasMode::Dark,
            "view.paperUi" => self.canvas_mode = CanvasMode::FollowUi,
            // in der Gantt-Ansicht wirkt der Zoom auf die Zeitskala
            "view.fit" if self.view == View::Gantt => (self.gantt.day_w, self.gantt_view.glide) = (0.0, true),
            "view.zoom100" if self.view == View::Gantt => {
                self.gantt_view.glide = true;
                self.set_view_zoom(1.0);
            }
            link_back::ID => self.go_back(),
            returning::LAST_EDIT => self.go_to_last_edit(),
            "view.fit" => (self.fit_next, self.fit_grow) = (true, true),
            "view.zoomIn" | "view.zoomOut" => self.step_view_zoom(id == "view.zoomIn"),
            "view.zoom100" => {
                self.glide.want();
                self.zoom_to(1.0);
                self.center_on = Some(self.s.sel);
            }
            "view.collapseAll" => self.set_fold_all(true),
            "view.expandAll" => self.set_fold_all(false),
            "view.panel" => {
                self.show_panel = !self.show_panel;
                // „Eigenschaften“ meint den Inhalt; den Formatbereich öffnet „Thema formatieren“
                self.pane_page = if self.show_panel { inspector::Page::Content } else { self.pane_page };
            }
            "view.ribbon" => self.ribbon_collapsed = !self.ribbon_collapsed,
            "find" => self.open_search(),
            "find.next" => self.next_hit(),
            "find.prev" => self.prev_hit(),
            "help.palette" => self.palette = Some(String::new()),
            #[cfg(not(target_arch = "wasm32"))]
            "window.new" | "window.twin" | "window.sideBySide" | "window.syncScroll" | "window.next" | "window.prev" => self.window_command(id),
            "window.minimize" => {
                if let Some(c) = &self.ctx {
                    c.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                }
            }
            "file.new" => self.request(Pending::Template(0)),
            "file.open" => self.request(Pending::Open),
            "file.recent" => {
                self.commit_edit();
                self.backstage = Some(backstage::Page::Open);
            }
            "file.save" => {
                self.save(false);
            }
            "file.saveAs" => {
                self.save(true);
            }
            #[cfg(not(target_arch = "wasm32"))]
            "file.reveal" => self.reveal_file(),
            "file.copyPath" => self.copy_file_path(),
            #[cfg(not(target_arch = "wasm32"))]
            "file.export.md" => self.export("md"),
            #[cfg(not(target_arch = "wasm32"))]
            "file.export.opml" => self.export("opml"),
            #[cfg(not(target_arch = "wasm32"))]
            "file.export.svg" => self.export("svg"),
            #[cfg(not(target_arch = "wasm32"))]
            "file.export.png" => self.export("png"),
            #[cfg(not(target_arch = "wasm32"))]
            "file.export.pdf" => self.export("pdf"),
            #[cfg(not(target_arch = "wasm32"))]
            "file.export.html" => self.export("html"),
            #[cfg(not(target_arch = "wasm32"))]
            "file.print" if self.backstage == Some(backstage::Page::Print) => drop(self.print()),
            #[cfg(not(target_arch = "wasm32"))]
            "file.quickPrint" => self.quick_print(),
            // Tastenkürzel und Menü zeigen wie in Word zuerst Auswahl und Vorschau
            "file.print" => {
                self.commit_edit();
                self.backstage = Some(backstage::Page::Print);
            }
            "file.exportPage" | "file.exportBranch" => {
                self.commit_edit();
                self.export_choice.only_selected = id == "file.exportBranch";
                self.backstage = Some(backstage::Page::Export);
            }
            #[cfg(not(target_arch = "wasm32"))]
            other if other.starts_with("file.export.") => {
                let k = other.trim_start_matches("file.export.").to_string();
                self.export(&k);
            }
            "layout.right" => self.set_layout(LayoutKind::Logic),
            "layout.left" => self.set_layout(LayoutKind::Left),
            "layout.tree" => self.set_layout(LayoutKind::Tree),
            "layout.timeline" => self.set_layout(LayoutKind::Timeline),
            "layout.fishbone" => self.set_layout(LayoutKind::Fishbone),
            "view.outline" => self.view = View::Outline,
            "view.map" => self.view = View::Map,
            "view.gantt" => self.view = View::Gantt,
            "view.brainstorm" => {
                self.commit_edit();
                self.view = View::Brainstorm;
                self.board.focus_idea = true;
            }
            "view.kanban" => {
                self.commit_edit();
                self.view = View::Kanban;
            }
            "node.formulaEdit" => {
                self.commit_edit();
                self.open_formula();
            }
            "node.tableEdit" => {
                self.commit_edit();
                self.open_table();
            }
            "file.embedImages" => {
                if let Some(v) = self.exec("file.embedImages", json!({})) {
                    let done = v["embedded"].as_u64().unwrap_or(0) as usize;
                    let failed = v["failed"].as_array().cloned().unwrap_or_default();
                    match failed.first().and_then(|e| e.as_str()) {
                        Some(e) if done == 0 => self.failed(e),
                        Some(e) => self.tell(notice::Kind::Partly, gates::name_of(id), &format!("{}: {}", crate::i18n::trn(failed.len(), "1 Bild ließ sich nicht einbetten", "{} Bilder ließen sich nicht einbetten"), crate::i18n::tr_dyn(e))),
                        None => self.status = crate::i18n::trn(done, "1 Bild eingebettet", "{} Bilder eingebettet"),
                    }
                }
            }
            "page.add" | "page.next" | "page.prev" | "page.delete" => {
                let p = match id {
                    "page.next" => ("page.switch", json!({"delta": 1})),
                    "page.prev" => ("page.switch", json!({"delta": -1})),
                    other => (other, json!({})),
                };
                self.run_page(p.0, p.1);
            }
            "style.numbering" => {
                let v = !self.s.map.style.numbering;
                self.exec("style.set", json!({"numbering": v}));
            }
            "file.autosave" => {
                self.autosave = !self.autosave;
                // wie in Word: Ohne Datei gibt es nichts, wohin gespeichert würde
                #[cfg(not(target_arch = "wasm32"))]
                if self.autosave && self.s.path.is_none() {
                    self.commit_edit();
                    self.backstage = Some(backstage::Page::SaveAs);
                }
            }
            "file.backstage" => {
                self.commit_edit();
                self.backstage = Some(backstage::Page::Home);
            }
            "file.options" => {
                self.commit_edit();
                self.backstage = Some(backstage::Page::Options);
            }
            "file.printPage" | "file.newPage" => {
                self.commit_edit();
                self.backstage = Some(if id == "file.printPage" { backstage::Page::Print } else { backstage::Page::New });
            }
            "help.keys" => self.show_help = true,
            "help.manual" => {
                let at = manual::chapter_for(self.ribbon_tab, self.view, self.backstage.is_some());
                self.manual.show(Some(at));
            }
            "node.before" | "node.parent" => {
                self.add_and_edit(if id == "node.before" { "node.addBefore" } else { "node.addParent" }, json!({}));
            }
            "edit.selectAll" if !matches!(self.view, View::Map | View::Outline) => {
                if !self.select_shown() {
                    self.no_change(gates::name_of(id), view_keys::NOTHING_SEEN);
                }
            }
            "edit.selectAll" => {
                // alle sichtbaren Punkte (im Fokus nur den Teilbaum)
                let root = self.view_root.unwrap_or(self.s.map.root);
                let mut stack = vec![root];
                self.multi.clear();
                (self.sel_arrow, self.deselected) = (None, None);
                while let Some(id) = stack.pop() {
                    if id != self.s.sel {
                        self.multi.insert(id);
                    }
                    if !self.s.map.nodes[id].folded || id == root {
                        stack.extend(self.s.map.nodes[id].children.iter().copied());
                    }
                }
                self.say_selected();
            }
            "help.about" => self.show_about = true,
            #[cfg(not(target_arch = "wasm32"))]
            "help.update" => {
                if let Some(c) = self.ctx.clone() {
                    self.updates.check(&c, false);
                }
            }
            other if self.run_dev(other) => {}
            other if self.run_quick(other) => {}
            other if self.run_details(other) => {}
            other if self.run_slides(other) => {}
            "style.default" | "style.defaultReset" | "format.default" | "format.defaultReset" => _ = self.run_standard(id),
            other if self.run_own_designs(other) => {}
            other if self.run_page_tools(other) => {}
            other if self.run_tool(other) => {}
            other if self.run_macro(other) => {}
            other if self.run_content(other) => {}
            other if self.run_spell(other) => {}
            other if self.run_review(other) => {}
            other if self.run_speech(other) => {}
            other if self.run_image(other) => {}
            other => {
                const KNOWN: [&str; 7] = ["theme.", "design.", "direction.", "paper.", "style.spacing.", "view.titleBlock", "view.sheet"];
                if !KNOWN.iter().any(|p| other.starts_with(p)) {
                    if let Some(c) = mindfrei_core::engine::find_command(other) {
                        let before = self.s.revision();
                        if self.exec(other, json!({})).is_some() && c.undoable && self.s.revision() == before {
                            self.no_change(gates::name_of(other), "Hier gibt es gerade nichts zu ändern");
                        }
                        // die Hauptäste wechseln die Seite, der ausgewählte Punkt oft mit
                        if other == "layout.balance" {
                            self.center_on = Some(self.s.sel);
                        }
                    } else {
                        // ein Befehl, den keine Stelle kennt: lieber melden als stumm nichts tun
                        self.refuse(None, &format!("Unbekannter Befehl: {other}"));
                    }
                    return;
                }
                if let Some(i) = other.strip_prefix("theme.").and_then(|n| n.parse::<usize>().ok()) {
                    if let Some(t) = self.themes.get(i) {
                        let n = t.name;
                        self.exec("style.set", json!({"theme": n}));
                    }
                }
                if let Some(d) = other.strip_prefix("design.") {
                    self.exec("style.design", json!({"name": d}));
                }
                if let Some(d) = other.strip_prefix("direction.") {
                    if self.exec("layout.direction", json!({"dir": d})).is_some() {
                        self.fit_next = true;
                    }
                }
                if other == "view.titleBlock" {
                    self.insert_title_block();
                } else if other == "view.sheetManager" {
                    self.open_sheet_manager(None);
                } else if other == "view.sheetFields" {
                    self.open_fields_dialog();
                } else if other == "view.sheetSave" {
                    self.open_sheet_save();
                } else if other == "view.sheetImport" {
                    if self.import_sheet().is_some() {
                        self.open_title_block(None);
                    }
                } else if other == "view.sheetExport" {
                    self.export_sheet(None);
                } else if let Some(v) = other.strip_prefix("paper.frame.") {
                    if self.exec_sheet("style.paper", json!({"frame": v})).is_some() {
                        self.fit_next = true;
                    }
                } else if let Some(v) = other.strip_prefix("paper.tb.") {
                    if self.exec_sheet("style.paper", json!({"titleBlock": {"preset": v}})).is_some() {
                        self.open_title_block(None);
                    }
                } else if let Some(v) = other.strip_prefix("paper.") {
                    let p = match v {
                        "headerDefault" => json!({"header": ["{titel}", "{datum}", crate::i18n::tr("Seite {seite} von {seiten}")]}),
                        "headerNone" => json!({"header": ["", "", ""]}),
                        "footerDefault" => json!({"footer": ["{datei}", "", crate::i18n::tr("Seite {seite} von {seiten}")]}),
                        "footerNone" => json!({"footer": ["", "", ""]}),
                        "pageNumber" => self.page_number_params(Some((true, 1)), false),
                        "pageNumberNone" => self.page_number_params(None, false),
                        "auto" | "portrait" | "landscape" => json!({"orientation": v}),
                        "fix" => json!({"fixed": !self.s.map.style.page.as_deref().map(crate::page::PageSetup::decode).unwrap_or_default().fixed}),
                        "realign" => json!({"realign": true}),
                        paper => json!({"paper": paper}),
                    };
                    if self.exec("style.paper", p).is_some() {
                        self.fit_next = true;
                    }
                }
                if let Some(v) = other.strip_prefix("style.spacing.").and_then(|v| v.parse::<f32>().ok()) {
                    self.exec("style.set", json!({"spacing": v}));
                    self.fit_next = true;
                }
            }
        }
    }
}
