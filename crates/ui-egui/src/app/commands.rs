//! Ausführen der Befehle aus Menüband, Tasten und Befehlssuche.

use super::*;

impl Mindfrei {
    /// Führt einen Befehl über seinen Namen aus (Befehlssuche, Menüs).
    pub(super) fn run(&mut self, id: &str) {
        match id {
            "node.child" => self.add_child(),
            "node.sibling" => self.add_sibling(),
            "node.main" => {
                self.commit_edit();
                self.s.sel = self.s.map.root;
                self.add_child();
            }
            "node.edit" => self.start_edit(self.s.sel, false, None),
            "node.delete" => self.delete_selected(),
            "node.up" | "node.down" => {
                self.exec(if id == "node.up" { "node.moveUp" } else { "node.moveDown" }, json!({}));
            }
            "node.indent" | "node.outdent" => {
                self.commit_edit();
                self.exec(id, json!({}));
                self.center_on = Some(self.s.sel);
            }
            "node.home" => {
                // zurück zum zentralen Thema (im Fokus: zum Fokuspunkt)
                self.commit_edit();
                self.multi.clear();
                self.sel_arrow = None;
                self.s.sel = self.view_root.unwrap_or(self.s.map.root);
                self.center_on = Some(self.s.sel);
            }
            "node.fold" => self.toggle_fold(self.s.sel),
            "node.bold" if self.multi.is_empty() && self.s.map.depth(self.s.sel) < 2 => {
                // wie „format.bold“ und die Schaltfläche: zentrales Thema und Hauptthemen sind immer fett
                self.status = "Zentrales Thema und Hauptthemen sind immer fett".into();
            }
            "node.bold" => {
                // gemischte Auswahl: alle fett, sonst alle umschalten (wie Word)
                let all_bold = std::iter::once(self.s.sel).chain(self.multi.iter().copied()).all(|i| self.s.map.nodes[i].bold);
                self.exec_sel("node.font", json!({"bold": !all_bold}));
            }
            "edit.copy" | "edit.cut" | "edit.duplicate" | "edit.paste" => {
                self.commit_edit();
                if id == "edit.paste" {
                    self.paste_text(None);
                } else if let Some(v) = self.exec(id, json!({})) {
                    if let Some(t) = v.get("text").and_then(|t| t.as_str()) {
                        self.last_copy = t.to_string();
                        self.pending_copy = Some(t.to_string());
                    }
                }
            }
            "node.note" => {
                self.show_panel = true;
                self.focus_note = true;
            }
            "node.link" => {
                self.show_panel = true;
                self.focus_link = true;
            }
            "node.floating" => {
                self.commit_edit();
                if let Some(v) = self.exec("node.addFloating", json!({})) {
                    let id = v["id"].as_u64().unwrap_or(0) as usize;
                    self.view = View::Map;
                    self.start_edit(id, true, None);
                }
            }
            "node.attach" => {
                self.exec("node.attach", json!({}));
            }
            "node.detach" => {
                self.exec("node.float", json!({"x": 280.0, "y": -240.0}));
            }
            "arrow.start" => {
                self.commit_edit();
                self.view = View::Map;
                self.link_from = if self.link_from.is_some() { None } else { Some(self.s.sel) };
            }
            "node.boundary" | "node.summary" => {
                self.commit_edit();
                self.exec(id, json!({}));
            }
            "node.linkPick" => {
                self.view = View::Map;
                self.link_pick = if self.link_pick.is_some() { None } else { Some(self.s.sel) };
            }
            "node.imagePick" => {
                #[cfg(not(target_arch = "wasm32"))]
                if let Some(p) = rfd::FileDialog::new().add_filter(crate::i18n::tr("Bilder"), &["png", "jpg", "jpeg", "gif", "bmp", "webp", "tif", "tiff"]).pick_file() {
                    self.exec_sel("node.image", json!({"file": p.to_string_lossy()}));
                }
            }
            "node.commentEdit" => {
                self.show_panel = true;
                self.focus_comment = true;
            }
            "node.callout" => self.exec_sel("node.callout", json!({})),
            "node.italic" => {
                let v = !self.s.map.nodes[self.s.sel].italic;
                self.exec_sel("node.font", json!({"italic": v}));
            }
            "font.bigger" | "font.smaller" => {
                // wie „Schrift vergrößern/verkleinern“ in Office, aber je Punkt: Verhältnisse bleiben
                let delta = if id == "font.bigger" { 1 } else { -1 };
                self.exec_sel("node.fontStep", json!({"delta": delta}));
            }
            "font.biggerPt" | "font.smallerPt" => {
                // um einen Punkt wie Strg+] / Strg+[
                let delta = if id == "font.biggerPt" { 1 } else { -1 };
                self.exec_sel("node.fontStep", json!({"delta": delta, "points": true}));
            }
            "align.left" | "align.center" | "align.right" => {
                // wie in Word: noch einmal drücken stellt die übliche Ausrichtung wieder her
                let want = &id["align.".len()..];
                let v = if self.s.map.nodes[self.s.sel].align.as_deref() == Some(want) { serde_json::Value::Null } else { json!(want) };
                self.exec_sel("node.font", json!({"align": v}));
            }
            "format.clearChar" => self.exec_sel("format.clear", json!({})),
            "format.copy" => {
                self.format_clip = Some(self.s.sel);
                self.status = "Format kopiert – Format einfügen (⇧⌘V) überträgt es auf die Auswahl".into();
            }
            "format.paste" => match self.format_clip {
                Some(from) => {
                    self.commit_edit();
                    for id in self.targets() {
                        self.apply_format(from, id);
                    }
                }
                None => self.status = "Zuerst ein Format kopieren (⇧⌘C)".into(),
            },
            "font.allBigger" | "font.allSmaller" => {
                let delta = if id == "font.allBigger" { 1 } else { -1 };
                self.commit_edit();
                self.exec("node.fontStep", json!({"all": true, "delta": delta}));
            }
            "format.painter" => {
                self.painter_from = if self.painter_from.is_some() { None } else { Some(self.s.sel) };
                self.painter_sticky = false;
                self.view = View::Map;
            }
            "format.painterMulti" => {
                self.painter_from = Some(self.s.sel);
                self.painter_sticky = true;
                self.view = View::Map;
            }
            "view.minimap" => self.minimap = !self.minimap,
            "view.zen" => {
                self.zen = !self.zen;
                if let Some(c) = &self.ctx {
                    c.send_viewport_cmd(egui::ViewportCommand::Fullscreen(self.zen));
                }
            }
            "view.selection" => {
                if let (Some(l), Some(area)) = (&self.last_layout, self.canvas_rect) {
                    let mut b: Option<layout::Rect> = None;
                    for t in self.targets() {
                        if let Some(r) = l.subtree_bounds(&self.s.map, t) {
                            b = Some(b.map_or(r, |x| layout::union(x, r)));
                        }
                    }
                    if let Some(b) = b {
                        self.zoom = ((area.width() - 120.0) / b.w.max(1.0)).min((area.height() - 120.0) / b.h.max(1.0)).clamp(0.3, 2.0);
                        self.pan = -vec2(b.x + b.w / 2.0, b.y + b.h / 2.0) * self.zoom;
                    }
                }
            }
            "style.grid" => {
                let v = !self.s.map.style.grid;
                self.exec("style.set", json!({"grid": v}));
            }
            "node.taskEdit" => {
                self.show_panel = true;
                self.focus_task = true;
            }
            "node.tagsEdit" => {
                self.show_panel = true;
                self.focus_tags = true;
            }
            "view.outlineNarrow" | "view.outlineWide" => {
                self.outline_narrow = id == "view.outlineNarrow";
                self.run("view.outline");
            }
            "view.present" | "view.presentFrom" | "view.presentTraverse" => {
                self.commit_edit();
                self.present_traverse = id == "view.presentTraverse";
                self.present_t0 = self.ctx.as_ref().map_or(0.0, |c| c.input(|i| i.time));
                let start = if id == "view.presentTraverse" {
                    0
                } else if id == "view.presentFrom" {
                    let list = mindfrei_core::slides::shown(&self.s.map);
                    mindfrei_core::slides::slide_of(&self.s.map, &list, self.s.sel).unwrap_or(0)
                } else {
                    0
                };
                self.present = Some(start);
                self.present_fit = true;
                if let Some(c) = &self.ctx {
                    c.send_viewport_cmd(egui::ViewportCommand::Fullscreen(true));
                }
            }
            "view.focus" => {
                self.view_root = if self.view_root.is_some() || self.s.sel == self.s.map.root { None } else { Some(self.s.sel) };
                self.view = View::Map;
                self.fit_next = true;
            }
            "find.replace" => {
                if self.replace.is_none() {
                    self.replace = Some((self.search.clone(), String::new()));
                } else {
                    self.replace = None;
                }
            }
            "file.import" => self.request(Pending::Import),
            "edit.undo" => self.undo(),
            "edit.redo" => self.redo(),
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
            "view.fit" => self.fit_next = true,
            "view.zoomIn" => self.zoom = (self.zoom * 1.2).min(4.0),
            "view.zoomOut" => self.zoom = (self.zoom / 1.2).max(0.15),
            "view.zoom100" => {
                self.zoom = 1.0;
                self.center_on = Some(self.s.sel);
            }
            "view.collapseAll" => self.set_fold_all(true),
            "view.expandAll" => self.set_fold_all(false),
            "view.panel" => self.show_panel = !self.show_panel,
            "view.ribbon" => self.ribbon_collapsed = !self.ribbon_collapsed,
            "find" => self.focus_search = true,
            "find.next" => self.next_hit(),
            "file.new" => self.request(Pending::Template(0)),
            "file.open" => self.request(Pending::Open),
            "file.save" => {
                self.save(false);
            }
            "file.saveAs" => {
                self.save(true);
            }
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
            "file.print" => self.print(),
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
                    self.status = format!("{} Bilder eingebettet", v.get("embedded").and_then(|x| x.as_u64()).unwrap_or(0));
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
            "file.autosave" => self.autosave = !self.autosave,
            "file.backstage" => {
                self.commit_edit();
                self.backstage = Some(backstage::Page::Home);
            }
            "file.options" => {
                self.commit_edit();
                self.backstage = Some(backstage::Page::Options);
            }
            "help.keys" => self.show_help = true,
            "node.before" | "node.parent" => {
                self.commit_edit();
                let cmd = if id == "node.before" { "node.addBefore" } else { "node.addParent" };
                if let Some(v) = self.exec(cmd, json!({})) {
                    let nid = v["id"].as_u64().unwrap_or(0) as usize;
                    self.start_edit(nid, true, None);
                }
            }
            "edit.selectAll" => {
                // alle sichtbaren Punkte (im Fokus nur den Teilbaum)
                let root = self.view_root.unwrap_or(self.s.map.root);
                let mut stack = vec![root];
                self.multi.clear();
                while let Some(id) = stack.pop() {
                    if id != self.s.sel {
                        self.multi.insert(id);
                    }
                    if !self.s.map.nodes[id].folded || id == root {
                        stack.extend(self.s.map.nodes[id].children.iter().copied());
                    }
                }
                self.status = format!("{} {}", self.multi.len() + 1, crate::i18n::tr("Punkte ausgewählt"));
            }
            "help.about" => self.show_about = true,
            #[cfg(not(target_arch = "wasm32"))]
            "help.update" => {
                if let Some(c) = self.ctx.clone() {
                    self.updates.check(&c, false);
                }
            }
            other if self.run_slides(other) => {}
            other if self.run_tool(other) => {}
            other if self.run_content(other) => {}
            other if self.run_spell(other) => {}
            other if self.run_image(other) => {}
            other => {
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
                    self.open_title_block(None);
                } else if let Some(v) = other.strip_prefix("paper.tb.") {
                    if self.exec("style.paper", json!({"titleBlock": {"preset": v}})).is_some() {
                        self.open_title_block(None);
                    }
                } else if let Some(v) = other.strip_prefix("paper.") {
                    let p = match v {
                        "headerDefault" => json!({"header": ["{titel}", "{datum}", "Seite {seite} von {seiten}"]}),
                        "headerNone" => json!({"header": ["", "", ""]}),
                        "auto" | "portrait" | "landscape" => json!({"orientation": v}),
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
