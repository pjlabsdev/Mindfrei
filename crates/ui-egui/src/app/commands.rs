//! Ausführen der Befehle aus Menüband, Tasten und Befehlssuche.

use super::*;

impl Mindfrei {
    /// Führt einen Befehl über seinen Namen aus (Befehlssuche, Menüs).
    pub(super) fn run(&mut self, id: &str) {
        if !self.allowed(id) {
            return;
        }
        if self.zen && self.leave_zen_for(id) {
            return;
        }
        // mitten im Ziehen legt ein Befehl zuerst zurück, was am Zeiger hängt: In einer anderen Ansicht
        // oder auf einer anderen Seite käme das Loslassen nie an
        if self.dragging() && !id.starts_with("view.zoom") {
            self.abort_drag();
        }
        self.note_picked();
        // hinter dem Bereich „Datei“ bliebe unsichtbar, was der Befehl tut
        if self.backstage.is_some() && !backstage::stays_for(id) {
            self.backstage = None;
        }
        if self.run_on_label(id) || self.run_option(id) || self.table_run(id) || self.run_group(id) {
            return;
        }
        // Was nur das Gantt-Diagramm zeigt, schaltet man nicht ungesehen um
        if matches!(id, "view.ganttToday" | "view.ganttYear" | "view.ganttWeeks" | "view.ganttWeekLabel" | "view.ganttCritical" | "view.ganttBaseline" | "view.ganttOverdue" | "view.ganttSummary") {
            self.view = View::Gantt;
        }
        match id {
            "node.child" => self.add_child(),
            "node.sibling" => self.add_sibling(),
            "node.main" => {
                self.commit_edit();
                self.multi.clear();
                self.sel_arrow = None;
                // der neue Hauptast hängt an der Mitte und läge außerhalb des Fokus
                self.view_root = None;
                if let Some(v) = self.exec("node.addMain", json!({})) {
                    let id = v["id"].as_u64().unwrap_or(0) as usize;
                    self.start_edit(id, true, None);
                }
            }
            "node.edit" => self.start_edit(self.s.sel, false, None),
            "node.delete" => self.staying_seen(Self::delete_selected),
            "node.makeMain" => {
                self.commit_edit();
                if self.exec(id, json!({})).is_some() {
                    // hängt jetzt an der Mitte und läge außerhalb des Fokus
                    self.view_root = None;
                    self.center_on = Some(self.s.sel);
                }
            }
            // dort steht das zentrale Thema nicht, siehe `go_to_edge`
            "node.home" if !matches!(self.view, View::Map | View::Outline) => {
                self.commit_edit();
                self.go_to_edge(false);
            }
            "node.home" => {
                // zurück zum zentralen Thema (im Fokus: zum Fokuspunkt)
                self.commit_edit();
                self.multi.clear();
                self.sel_arrow = None;
                self.s.sel = self.view_root.unwrap_or(self.s.map.root);
                self.deselected = None;
                self.center_on = Some(self.s.sel);
            }
            "edit.copy" => self.copy(None),
            "edit.cut" => self.staying_seen(Self::cut),
            "edit.paste" => self.request_paste(None),
            _ if id.starts_with("edit.copy.") => self.copy(id.strip_prefix("edit.copy.")),
            _ if id.starts_with("edit.paste.") => self.request_paste(id.strip_prefix("edit.paste.")),
            #[cfg(not(target_arch = "wasm32"))]
            "settings.export" => self.export_settings(),
            #[cfg(not(target_arch = "wasm32"))]
            "settings.import" => self.pick_settings(),
            "node.note" => {
                self.open_topic_pane();
                self.focus_note = true;
            }
            "node.link" => {
                self.open_topic_pane();
                self.focus_link = true;
            }
            "node.linkRemove" => {
                self.commit_edit();
                let ids: Vec<NodeId> = self.targets().into_iter().filter(|&i| self.s.map.nodes[i].link.is_some()).collect();
                self.exec_for(&ids, "node.set", json!({"link": ""}));
            }
            "node.openLink" => {
                if let Some(ctx) = self.ctx.clone() {
                    self.follow_link(&ctx, self.s.sel);
                }
            }
            "node.floating" => {
                self.commit_edit();
                if let Some(v) = self.exec("node.addFloating", json!({})) {
                    let id = v["id"].as_u64().unwrap_or(0) as usize;
                    self.view = View::Map;
                    self.start_edit(id, true, None);
                }
            }
            "arrow.start" => {
                self.commit_edit();
                self.start_on_map();
                self.link_from = if self.link_from.is_some() { None } else { Some(self.s.sel) };
            }
            "arrow.front" | "arrow.back" => self.layer_arrow(id),
            "arrow.format" => {
                self.open_format_pane(inspector::Page::Content);
                self.focus_relation = true;
            }
            "node.linkPick" => {
                self.start_on_map();
                self.link_pick = if self.link_pick.is_some() { None } else { Some((self.s.map.page_index, self.s.sel)) };
            }
            "node.imagePick" => {
                #[cfg(not(target_arch = "wasm32"))]
                if let Some(p) = native::FileDlg::new().add_filter(crate::i18n::tr("Bilder"), &["png", "jpg", "jpeg", "gif", "bmp", "webp", "tif", "tiff"]).pick_file() {
                    let before = self.s.revision();
                    self.exec_sel("node.image", json!({"file": p.to_string_lossy()}));
                    if self.s.revision() != before {
                        // wie in Office: nach dem Einfügen stehen die Bildwerkzeuge bereit
                        self.open_picture_tab();
                    }
                }
            }
            "font.bigger" | "font.smaller" => {
                // wie „Schrift vergrößern/verkleinern“ in Office, aber je Punkt: Verhältnisse bleiben
                let (delta, end) = if id == "font.bigger" { (1, gates::BIGGEST) } else { (-1, gates::SMALLEST) };
                self.exec_sel_or(id, "node.fontStep", json!({"delta": delta}), end);
            }
            "font.biggerPt" | "font.smallerPt" => {
                // um einen Punkt wie Strg+] / Strg+[
                let (delta, end) = if id == "font.biggerPt" { (1, gates::BIGGEST) } else { (-1, gates::SMALLEST) };
                self.exec_sel_or(id, "node.fontStep", json!({"delta": delta, "points": true}), end);
            }
            "format.clearChar" => self.exec_sel_or(id, "format.clear", json!({}), gates::PLAIN),
            "format.copy" => {
                self.format_clip = Some(self.format_of(self.s.sel));
                self.status = "Format kopiert – Format einfügen (⇧⌘V) überträgt es auf die Auswahl".into();
            }
            "format.paste" => match self.format_clip {
                Some(from) => self.paste_format(from),
                None => self.refuse(gates::name_of(id), gates::NO_FORMAT),
            },
            "font.allBigger" | "font.allSmaller" => {
                let (delta, end) = if id == "font.allBigger" { (1, gates::BIGGEST) } else { (-1, gates::SMALLEST) };
                self.commit_edit();
                self.exec_or(id, "node.fontStep", json!({"all": true, "delta": delta}), end);
            }
            "format.painter" => {
                self.painter_from = if self.painter_from.is_some() { None } else { Some(self.format_of(self.s.sel)) };
                self.painter_sticky = false;
                self.view = View::Map;
            }
            "format.painterMulti" => {
                let off = self.painter_from.is_some() && self.painter_sticky;
                self.painter_from = (!off).then(|| self.format_of(self.s.sel));
                self.painter_sticky = true;
                self.view = View::Map;
            }
            "view.minimap" => self.minimap = !self.minimap,
            "view.miniBar" => {
                self.mini_toolbar = !self.mini_toolbar;
                self.mini_hidden_for = None;
                self.status = crate::i18n::tr(if self.mini_toolbar {
                    "Formatleiste eingeschaltet"
                } else {
                    "Formatleiste ausgeschaltet, wieder einschalten mit Rechtsklick auf die Arbeitsfläche"
                }).into();
            }
            "view.miniBarFold" => self.beh.mini.folded = !self.beh.mini.folded,
            "view.miniBarHome" => self.beh.mini.place = None,
            "view.ganttToday" => self.gantt.today = !self.gantt.today,
            "view.ganttYear" => self.gantt.year = !self.gantt.year,
            "view.ganttWeeks" => self.gantt.weeks = !self.gantt.weeks,
            "view.ganttWeekLabel" => self.gantt.week_label = !self.gantt.week_label,
            "view.ganttAddTask" => {
                self.view = View::Gantt;
                self.add_task();
            }
            "view.ganttLink" => self.gantt_link_toggle(),
            "view.ganttCritical" => self.gantt.critical = !self.gantt.critical,
            "view.ganttBaseline" => self.gantt.baseline = !self.gantt.baseline,
            "view.ganttOverdue" => self.gantt.overdue = !self.gantt.overdue,
            "view.ganttSummary" => self.gantt.summary.show = !self.gantt.summary.show,
            "task.keepPlan" | "task.dropPlan" => {
                if self.exec(id, json!({})).is_some() && id == "task.keepPlan" {
                    self.gantt.baseline = true;
                    self.status = "Plan festgehalten: Verschiebungen sind jetzt unter den Balken zu sehen".into();
                }
            }
            "view.ganttGoToday" => {
                self.view = View::Gantt;
                self.gantt_view.go_today = true;
            }
            _ if views::GANTT_SCALES.iter().any(|s| s.0 == id) => {
                self.view = View::Gantt;
                self.gantt.day_w = views::GANTT_SCALES.iter().find(|s| s.0 == id).map_or(0.0, |s| s.2);
            }
            "view.zen" => {
                self.zen = !self.zen;
                if let Some(c) = &self.ctx {
                    c.send_viewport_cmd(egui::ViewportCommand::Fullscreen(self.zen));
                }
            }
            "view.selection" => {
                if let (Some(l), Some(area)) = (&self.last_layout, self.canvas_rect) {
                    let b = self.targets().into_iter().filter_map(|t| l.subtree_bounds(&self.s.map, t)).reduce(layout::union);
                    if let Some(b) = b.map(|b| Rect::from_min_size(pos2(b.x, b.y), vec2(b.w, b.h))) {
                        self.glide.want();
                        // ganz zeigen, auch wenn sie sehr groß ist; eine kleine höchstens doppelt so groß
                        self.zoom = zoom::whole(b, area).min(2.0);
                        self.pan = -b.center().to_vec2() * self.zoom;
                    }
                }
            }
            "style.grid" => self.toggle_grid(),
            "node.taskEdit" => {
                self.open_topic_pane();
                self.focus_task = true;
            }
            "node.tagsEdit" => {
                self.open_topic_pane();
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
                    let result = self.result_map();
                    let list = mindfrei_core::slides::shown(result.as_deref().unwrap_or(&self.s.map));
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
                self.view = View::Map;
                if self.view_root.is_some() {
                    self.end_focus();
                } else if self.s.sel != self.s.map.root {
                    self.focus_on(self.s.sel);
                }
            }
            "find.replace" => {
                if self.replace.is_none() {
                    self.replace = Some((self.last_search(), String::new()));
                    self.replace_find_only = false;
                } else {
                    self.replace = None;
                }
            }
            "file.import" => self.request(Pending::Import),
            "edit.undo" => self.undo(),
            "edit.redo" => self.redo(),
            "edit.repeat" => self.repeat_step(),
            other => self.run_view_file(other),
        }
    }
}
