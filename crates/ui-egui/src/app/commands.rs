//! Ausführen der Befehle aus Menüband, Tasten und Befehlssuche.

use super::*;

impl Mindfrei {
    /// Führt einen Befehl über seinen Namen aus (Befehlssuche, Menüs).
    pub(super) fn run(&mut self, id: &str) {
        if self.run_option(id) || self.table_run(id) {
            return;
        }
        if self.zen && self.leave_zen_for(id) {
            return;
        }
        // Gliederung, Kanban und Brainstorming haben keinen Zoom: den der Map in Ruhe lassen
        if zoom::ZOOM.contains(&id) && !self.command_enabled(id) {
            return;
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
            "node.delete" => self.delete_selected(),
            "node.up" | "node.down" => {
                self.exec(if id == "node.up" { "node.moveUp" } else { "node.moveDown" }, json!({}));
            }
            "node.indent" | "node.outdent" => {
                self.commit_edit();
                self.exec(id, json!({}));
                self.center_on = Some(self.s.sel);
            }
            "node.makeMain" => {
                self.commit_edit();
                if self.exec(id, json!({})).is_some() {
                    // hängt jetzt an der Mitte und läge außerhalb des Fokus
                    self.view_root = None;
                    self.center_on = Some(self.s.sel);
                }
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
            "node.fold" => self.toggle_fold(self.s.sel),
            "node.bold" => {
                // gemischte Auswahl: alle fett, sonst alle umschalten (wie Word)
                let all_bold = std::iter::once(self.s.sel).chain(self.multi.iter().copied()).all(|i| self.s.map.is_bold(i, self.s.map.depth(i)));
                self.exec_sel("node.font", json!({"bold": !all_bold}));
            }
            "edit.duplicate" => {
                self.commit_edit();
                self.exec(id, json!({}));
            }
            "edit.copy" => self.copy(None),
            "edit.cut" => self.cut(),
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
            "node.openLink" => {
                if self.s.map.nodes[self.s.sel].link.is_none() {
                    self.status = crate::i18n::tr("Der Punkt hat keinen Link").into();
                } else if let Some(ctx) = self.ctx.clone() {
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
            "arrow.front" | "arrow.back" => self.layer_arrow(id == "arrow.back"),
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
                if let Some(p) = native::FileDlg::new().add_filter(crate::i18n::tr("Bilder"), &["png", "jpg", "jpeg", "gif", "bmp", "webp", "tif", "tiff"]).pick_file() {
                    let before = self.s.undo.len();
                    self.exec_sel("node.image", json!({"file": p.to_string_lossy()}));
                    if self.s.undo.len() != before {
                        // wie in Office: nach dem Einfügen stehen die Bildwerkzeuge bereit
                        self.open_picture_tab();
                    }
                }
            }
            "node.commentEdit" => {
                self.open_topic_pane();
                self.focus_comment = true;
            }
            "node.callout" => self.exec_sel("node.callout", json!({})),
            "node.italic" => {
                let v = !self.s.map.nodes[self.s.sel].italic;
                self.exec_sel("node.font", json!({"italic": v}));
            }
            "node.underline" => {
                let v = !self.s.map.nodes[self.s.sel].underline;
                self.exec_sel("node.font", json!({"underline": v}));
            }
            "node.strike" => {
                let v = !self.s.map.nodes[self.s.sel].strike;
                self.exec_sel("node.font", json!({"strike": v}));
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
            "view.ganttToday" => self.gantt.today = !self.gantt.today,
            "view.ganttYear" => self.gantt.year = !self.gantt.year,
            "view.ganttWeeks" => self.gantt.weeks = !self.gantt.weeks,
            "view.ganttWeekLabel" => self.gantt.week_label = !self.gantt.week_label,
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
            "task.unlink" => {
                self.exec("task.unlink", json!({"to": self.s.sel}));
            }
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
                        self.glide.want();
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
            other => self.run_view_file(other),
        }
    }
}
