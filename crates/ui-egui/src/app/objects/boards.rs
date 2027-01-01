//! Seitenregister sowie Brainstorming- und Kanban-Ansicht.

use super::*;

/// So breit wird der Name auf einem Seitenreiter höchstens.
const LONGEST_TAB: f32 = 200.0;

/// Hält ein eben gezeigtes Feld im Fokus. `true`: Enter oder ein Klick daneben hat es verlassen.
/// Erst fragen, dann anfordern: Mit neuem Fokus gälte es nie als verlassen.
fn keep_focus(r: &egui::Response) -> bool {
    let left = r.lost_focus();
    if !left && !r.has_focus() {
        r.request_focus();
    }
    left
}

impl Mindfrei {
    // ---------- Seiten ----------

    /// Seitenreiter in der Statusleiste: Klick wechselt, Ziehen verschiebt, Doppelklick benennt um, Rechtsklick für mehr.
    pub(in crate::app) fn page_tabs(&mut self, ui: &mut Ui, k: &Tok) {
        let titles = self.s.map.page_titles();
        let cur = self.s.map.page_index;
        let mut action: Option<(&str, serde_json::Value)> = None;
        let mut tabs = Vec::new();
        // in einem schmalen Fenster bleibt neben dem Reiter noch Platz für „+“
        let longest = LONGEST_TAB.min(ui.clip_rect().width() - 70.0).max(60.0);
        for (i, title) in titles.iter().enumerate() {
            if let Some((ri, name)) = &mut self.page_rename {
                if *ri == i {
                    let r = ui.add(egui::TextEdit::singleline(name).id(rename_field()).desired_width(110.0).font(FontId::proportional(12.5)));
                    let left = keep_focus(&r);
                    let enter = ui.input(|inp| inp.key_pressed(Key::Enter));
                    let esc = ui.input(|inp| inp.key_pressed(Key::Escape));
                    if esc {
                        self.page_rename = None;
                    } else if enter || left {
                        self.commit_page_rename();
                    }
                    continue;
                }
            }
            let on = i == cur;
            // ein langer Name endet mit „…“, sonst schiebt er die anderen Reiter aus dem Fenster
            let name = crate::i18n::tr_dyn(title);
            let g = crate::app::inspector::line(ui, &name, FontId::proportional(12.5), if on { k.text } else { k.dim }, longest);
            let cut = g.elided;
            let (r, resp) = ui.allocate_exact_size(vec2(g.size().x + 18.0, 20.0), Sense::click_and_drag());
            tabs.push(r);
            let resp = resp.means(|| crate::i18n::trf("Seite {}", &[&(i + 1)]));
            if on {
                // nach dem Wechsel und nach neuer Breite in Sicht holen, wenn nicht alle Reiter Platz haben
                let shown = egui::Id::unique("pj_page_shown");
                let now = (cur, titles.len(), ui.clip_rect().width() as i32);
                if ui.ctx().data(|d| d.get_temp::<(usize, usize, i32)>(shown)) != Some(now) {
                    ui.scroll_to_rect(r.expand2(vec2(30.0, 0.0)), None);
                    ui.ctx().data_mut(|d| d.insert_temp(shown, now));
                }
                ui.painter().rect_filled(r, 4.0, k.card);
                ui.painter().rect_stroke(r, 4.0, Stroke::new(1.0, k.border), egui::StrokeKind::Inside);
                ui.painter().line_segment([pos2(r.left() + 5.0, r.bottom() - 1.5), pos2(r.right() - 5.0, r.bottom() - 1.5)], Stroke::new(2.0, k.accent));
            } else if resp.hovered() {
                ui.painter().rect_filled(r, 4.0, k.hover);
            }
            ui.painter().galley(pos2(r.left() + 9.0, r.center().y - g.size().y / 2.0), g, k.text);
            if self.grab_page(i, &resp) {
                action = Some(("page.switch", json!({"index": i})));
            }
            if resp.double_clicked() {
                self.page_rename = Some((i, title.clone()));
            } else if (resp.clicked() || resp.secondary_clicked()) && !on {
                // wie in Excel: der Rechtsklick zeigt die Seite, auf die sich das Menü bezieht
                action = Some(("page.switch", json!({"index": i})));
            }
            let how = crate::i18n::tr("Klick: Seite zeigen · Ziehen: verschieben · Doppelklick: umbenennen · Rechtsklick: mehr");
            let resp = if cut { resp.tip(format!("{name}\n{how}")) } else { resp.tip(how) };
            crate::app::key_menu::show(&resp, false, |ui| {
                use crate::app::{icons::Icon, syslook::icon_item};
                crate::app::syslook::menu_style(ui);
                if !on {
                    // mit der Menütaste geöffnet: auch dann zeigt sich die Seite, um die es geht
                    action = Some(("page.switch", json!({"index": i})));
                }
                if icon_item(ui, Icon::Edit, "Umbenennen", true).clicked() {
                    self.page_rename = Some((i, title.clone()));
                    ui.close();
                }
                if icon_item(ui, Icon::Duplicate, "Seite kopieren", true).clicked() {
                    action = Some(("page.add", json!({"copy": true, "source": i, "title": crate::i18n::trf("{} (Kopie)", &[&title])})));
                    ui.close();
                }
                if icon_item(ui, Icon::Outdent, "Nach links", gate(i == cur && cur > 0, "Die Seite steht schon ganz links")).clicked() {
                    action = Some(("page.move", json!({"to": cur - 1})));
                    ui.close();
                }
                if icon_item(ui, Icon::Indent, "Nach rechts", gate(i == cur && cur + 1 < titles.len(), "Die Seite steht schon ganz rechts")).clicked() {
                    action = Some(("page.move", json!({"to": cur + 1})));
                    ui.close();
                }
                ui.separator();
                if icon_item(ui, Icon::Delete, "Seite löschen", self.gate("page.delete")).clicked() {
                    action = Some(("page.delete", json!({"index": i})));
                    ui.close();
                }
            });
        }
        if let Some(to) = self.drop_page(ui, &tabs, k.accent) {
            action = Some(("page.move", json!({"to": to})));
        }
        let (r, resp) = ui.allocate_exact_size(vec2(20.0, 20.0), Sense::click());
        if resp.hovered() {
            ui.painter().rect_filled(r, 4.0, k.hover);
        }
        icons::paint(ui.painter(), Rect::from_center_size(r.center(), vec2(16.0, 16.0)), icons::Icon::Plus, k.dim, k.dim);
        if resp.tip_icon(crate::i18n::tr("Neue Seite")).clicked() {
            action = Some(("page.add", json!({})));
        }
        if let Some((cmd, p)) = action {
            self.run_page(cmd, p);
        }
    }

    pub(in crate::app) fn run_page(&mut self, cmd: &str, p: serde_json::Value) {
        // offene Eingaben gehören zur bisherigen Seite
        if !self.commit_document_edits() {
            return;
        }
        if cmd != "page.rename" {
            self.post_page_drafts();
        }
        let before = self.s.map.page_index;
        if self.exec(cmd, p).is_some() && (cmd != "page.rename") && (cmd != "page.move" || before != self.s.map.page_index) {
            let (view, held) = (self.view, (self.link_pick, self.painter_from, self.painter_sticky, self.format_clip));
            let (pages, document) = (std::mem::take(&mut self.returning.pages), self.document);
            self.after_page_change();
            self.returning.pages = pages;
            self.view = view;
            self.restore_page();
            if cmd == "page.switch" {
                self.same_document(document);
            }
            (self.link_pick, self.painter_from, self.painter_sticky, self.format_clip) = held;
            self.board = Board::default();
        }
    }

    // ---------- Brainstorming und Kanban ----------

    pub(in crate::app) fn brainstorm_view(&mut self, ui: &mut Ui) {
        self.board_view(ui, true);
    }

    pub(in crate::app) fn kanban_view(&mut self, ui: &mut Ui) {
        self.board_view(ui, false);
    }

    /// Öffnet sich daneben ein Bereich, wird die Tafel schmaler: Die ausgewählte Karte rückt mit ins Bild,
    /// wenn sie vorher zu sehen war.
    pub(super) fn hold_card(&mut self, ui: &Ui, id: NodeId, at: Rect) {
        if id != self.s.sel || self.paper.is_some() || self.no_topic() {
            return;
        }
        let window = ui.clip_rect();
        let seen = window.expand(1.0).contains_rect(at);
        if window.width() < self.board.window && self.board.held {
            if !seen {
                ui.scroll_to_rect(at.expand(12.0), None);
            }
        } else {
            self.board.held = seen;
        }
        self.board.window = window.width();
    }

    pub(super) fn board_view(&mut self, ui: &mut Ui, brainstorm: bool) {
        let t = self.theme().clone();
        let k = Tok::of(&t);
        let root = self.s.map.root;
        if self.board.group.is_some_and(|g| !self.alive(g) || self.s.map.nodes[g].parent != Some(root)) {
            self.board.group = None;
        }
        if self.board.drag.is_some_and(|d| !self.alive(d.id)) || self.paper.is_some() {
            self.board.drag = None;
        }
        // Esc: Karte bleibt, wo sie war
        if self.board.drag.is_some() && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            self.board.drag = None;
        }
        if self.board.edit.as_ref().is_some_and(|e| !self.alive(e.0)) {
            self.board.edit = None;
        }
        if self.board.drag.is_none() {
            self.board.carried.clear();
        }
        let result = self.result_map();
        let cols = self.columns();
        let mut act: Vec<(&'static str, serde_json::Value)> = Vec::new();
        let mut select: Option<NodeId> = None;
        egui::Frame::NONE.fill(k.window).inner_margin(egui::Margin::same(14)).show(ui, |ui| {
            ui.set_min_size(ui.available_size());
            // Kopf
            let paper = self.paper.is_some();
            if !paper {
                // die Bedienelemente rechts zuerst: Name und Erklärung bekommen den Rest und kürzen sich
                let height = 28.0;
                ui.allocate_ui_with_layout(vec2(ui.available_width(), height), egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if !brainstorm {
                        let sort = crate::app::syslook::pane_menu(ui, crate::i18n::tr("Sortieren")).tip(crate::i18n::tr("Karten in jeder Spalte sortieren"));
                        crate::app::syslook::popup(&sort).show(|ui| {
                            for (by, label) in [("text", "Nach Name"), ("due", "Nach Termin"), ("priority", "Nach Priorität"), ("progress", "Nach Fortschritt")] {
                                if ui.button(crate::i18n::tr(label)).clicked() {
                                    act.push(("kanban.sort", json!({"by": by})));
                                    ui.close();
                                }
                            }
                        });
                        let w = (ui.available_width() * 0.45).clamp(90.0, 200.0);
                        ui.add(egui::TextEdit::singleline(&mut self.board.filter).hint_text(crate::i18n::tr("Karten filtern …")).desired_width(w));
                    }
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        let name = self.s.map.nodes[root].text.replace('\n', " ");
                        ui.add(egui::Label::new(RichText::new(name).size(20.0).strong().color(k.text)).truncate());
                        ui.add_space(12.0);
                        let hint = if brainstorm { "Ideen sammeln: Text eingeben, Enter. Karten in Gruppen ziehen." } else { "Spalten = Hauptäste, Karten = ihre Unterpunkte. Karten zwischen Spalten ziehen." };
                        // für ein paar Buchstaben lohnt die Erklärung nicht
                        if ui.available_width() > 120.0 {
                            ui.add(egui::Label::new(RichText::new(crate::i18n::tr(hint)).size(12.5).color(k.dim)).truncate());
                        }
                    });
                });
                ui.add_space(8.0);
            }
            if brainstorm && !paper {
                // schmale Fläche: das Feld wird kürzer, danach rückt der Timer in die nächste Zeile
                ui.horizontal_wrapped(|ui| {
                    let w = (ui.available_width() - 360.0).clamp(140.0, 360.0);
                    let r = ui.add(egui::TextEdit::singleline(&mut self.board.idea).hint_text(crate::i18n::tr("Neue Idee …")).desired_width(w).font(FontId::proportional(16.0)));
                    if self.board.focus_idea {
                        r.request_focus();
                        self.board.focus_idea = false;
                    }
                    let enter = r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                    let written = gate(!self.board.idea.trim().is_empty(), "Zuerst links eine Idee eintippen");
                    let add = ui.gated(written.clone(), "Hinzufügen", |ui| crate::app::syslook::pane_button(ui, super::super::icons::Icon::Plus, crate::i18n::tr("Hinzufügen"))).inner;
                    if (add.tip(crate::i18n::tr("Idee in die gewählte Gruppe legen")).clicked() || enter) && written.open() {
                        let group = self.board.group.map(|g| json!(g)).unwrap_or(Json::Null);
                        act.push(("brainstorm.idea", json!({"text": self.board.idea.trim(), "group": group})));
                        self.board.idea.clear();
                        self.board.focus_idea = true;
                    }
                    ui.label(RichText::new(crate::i18n::tr("in")).color(k.dim));
                    let name = |g: Option<NodeId>| g.map(|g| self.s.map.nodes[g].text.clone()).unwrap_or_else(|| crate::i18n::tr("Ideen").to_string());
                    let mut g = self.board.group;
                    crate::app::syslook::combo("idea_group").selected_text(name(g)).width(160.0).show_ui(ui, |ui| {
                        ui.selectable_value(&mut g, None, crate::i18n::tr("Ideen"));
                        for &c in &cols {
                            ui.selectable_value(&mut g, Some(c), self.s.map.nodes[c].text.clone());
                        }
                    }).response.accessible_name(crate::i18n::tr("Gruppe"));
                    self.board.group = g;
                    ui.add_space(18.0);
                    // Timer
                    let now = ui.input(|i| i.time);
                    match self.board.timer_end {
                        Some(end) if end > now => {
                            let left = (end - now).ceil() as u64;
                            ui.label(RichText::new(format!("{}:{:02}", left / 60, left % 60)).size(16.0).color(k.link()).monospace());
                            if crate::app::syslook::pane_button(ui, None, crate::i18n::tr("Stopp")).tip(crate::i18n::tr("Timer anhalten")).clicked() {
                                self.board.timer_end = None;
                            }
                            ui.ctx().request_repaint_after(std::time::Duration::from_millis(250));
                        }
                        Some(_) => {
                            ui.label(RichText::new(crate::i18n::tr("Zeit ist um")).size(15.0).color(Color32::from_rgb(210, 80, 50)));
                            if crate::app::syslook::pane_button(ui, None, crate::i18n::tr("OK")).clicked() {
                                self.board.timer_end = None;
                            }
                        }
                        None => {
                            if self.board.timer_min == 0 {
                                self.board.timer_min = 10;
                            }
                            crate::app::syslook::spin(ui, &mut self.board.timer_min, 1..=120, 1.0, 74.0, |d| d.suffix(" min"));
                            if crate::app::syslook::pane_button(ui, None, crate::i18n::tr("Timer starten")).tip(crate::i18n::tr("Zeit für das Brainstorming herunterzählen")).clicked() {
                                self.board.timer_end = Some(now + self.board.timer_min as f64 * 60.0);
                            }
                        }
                    }
                });
                ui.add_space(10.0);
            }
            // Spalten
            let col_w = if brainstorm { 220.0 } else { 260.0 };
            let pointer = ui.input(|i| i.pointer.interact_pos());
            // Zielstelle der gezogenen Karte in diesem Bild; die Lücke steht an der des letzten
            let mut to: Option<CardSlot> = None;
            let held = self.board.drag;
            let gap = held.and_then(|d| d.to.or_else(|| self.card_home(d.id)));
            egui::ScrollArea::both().auto_shrink([false, false]).follow(ui, |ui| {
                self.take_page_scroll(ui);
                let area = ui.clip_rect();
                self.board.origin = ui.min_rect().min;
                let count = if paper { usize::MAX } else { cols.iter().map(|&c| result.as_deref().unwrap_or(&self.s.map).nodes[c].children.len()).sum() };
                self.board.slots.begin(ui.ctx(), (brainstorm, self.document), count, held.is_some());
                let board = ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing = vec2(12.0, 8.0);
                    for &c in &cols {
                        let col = draw::branch_color(&self.s.map, &t, c);
                        let cards: Vec<NodeId> = result.as_deref().unwrap_or(&self.s.map).nodes[c].children.clone();
                        let frame = egui::Frame::new().fill(k.card).stroke(Stroke::new(1.0, k.border)).corner_radius(10).inner_margin(egui::Margin::same(10));
                        let fr = frame.show(ui, |ui| ui.vertical(|ui| {
                            ui.set_width(col_w);
                            ui.set_min_height(120.0);
                            // Spaltenkopf
                            let (hr, hresp) = ui.allocate_exact_size(vec2(col_w, 26.0), Sense::click());
                            let hresp = hresp.means(|| crate::i18n::trf("Spaltenkopf von Punkt {}", &[&c]));
                            if self.center_on == Some(c) && !paper {
                                ui.scroll_to_rect(hr.expand(20.0), None);
                                self.center_on = None;
                            }
                            self.hold_card(ui, c, hr);
                            let editing_head = self.board.edit.as_ref().is_some_and(|e| e.0 == c);
                            if !editing_head {
                                // ausgewählte Spalte getönt, wie eine Zeile der Gliederung
                                if (self.s.sel == c || self.multi.contains(&c)) && !paper {
                                    ui.painter().rect_filled(hr, 4.0, k.accent_soft);
                                } else if hresp.hovered() {
                                    ui.painter().rect_filled(hr, 4.0, k.hover);
                                }
                                ui.painter().rect_filled(Rect::from_min_size(hr.min, vec2(4.0, hr.height())), 2.0, col);
                                let title = self.s.map.nodes[c].text.replace('\n', " ");
                                if let Some(pv) = &mut self.paper {
                                    pv.spots.push((c, hr));
                                }
                                one_line(ui.painter(), title, FontId::new(15.0, draw::ui_bold()), k.text, pos2(hr.left() + 12.0, hr.center().y), col_w - 44.0);
                                ui.painter().text(pos2(hr.right() - 4.0, hr.center().y), Align2::RIGHT_CENTER, cards.len().to_string(), FontId::proportional(12.5), k.dim);
                            }
                            if hresp.secondary_clicked() {
                                self.select_for_menu(c);
                            }
                            self.menu_of_topic(&hresp, c, |app, ui| app.column_menu(ui, c, brainstorm, &mut act));
                            if hresp.clicked() {
                                select = Some(c);
                            }
                            if hresp.double_clicked() {
                                self.board.edit = Some((c, self.s.map.nodes[c].text.clone(), true));
                            }
                            if editing_head {
                                self.card_editor(ui, hr, &mut act);
                            }
                            ui.add_space(4.0);
                            // (Mitte ohne die Lücken, Karte) – gezogene und gefilterte Karten fehlen
                            let mut slots: Vec<(f32, NodeId)> = Vec::new();
                            let mut shift = 0.0;
                            let filter = if brainstorm { String::new() } else { self.board.filter.trim().to_lowercase() };
                            for &id in &cards {
                                if held.is_some() && self.board.carried.contains(&id) || !filter.is_empty() && !card_matches(&self.s.map.nodes[id], &filter) {
                                    continue;
                                }
                                if let Some(d) = held {
                                    let slot = (c, Some(id));
                                    shift += Self::card_gap(ui, &k, d, slot, gap == Some(slot), col_w);
                                }
                                let r = self.card(ui, &k, &t, id, col, col_w, brainstorm, &mut act, &mut select);
                                slots.push((r.center().y - shift, id));
                            }
                            if let Some(d) = held {
                                Self::card_gap(ui, &k, d, (c, None), gap == Some((c, None)), col_w);
                            }
                            // Karte hinzufügen
                            ui.add_space(2.0);
                            if !paper && ui.add(egui::Button::new(RichText::new(crate::i18n::tr(if brainstorm { "+ Idee" } else { "+ Karte" })).color(k.dim)).frame(false)).clicked() {
                                act.push(("@new-card", json!({"id": c})));
                            }
                            slots
                        }).inner);
                        let rect = fr.response.rect;
                        if let (Some(d), Some(p)) = (held, pointer) {
                            // die Spalte gilt in voller Höhe der Tafel, auch unter ihrer letzten Karte
                            if area.contains(p) && rect.expand(6.0).x_range().contains(p.x) {
                                let top = p.y - d.grab.y;
                                to = Some((c, fr.inner.iter().find(|s| s.0 >= top).map(|s| s.1)));
                            }
                        }
                    }
                    if paper {
                        return;
                    }
                    // neue Spalte
                    ui.vertical(|ui| {
                        ui.set_width(col_w * 0.8);
                        if let Some(name) = &mut self.board.new_col {
                            let r = ui.add(egui::TextEdit::singleline(name).id(new_col_field()).hint_text(crate::i18n::tr("Name")).desired_width(col_w * 0.8));
                            if ui.input(|i| i.key_pressed(Key::Escape)) {
                                self.board.new_col = None;
                            } else if keep_focus(&r) {
                                if !name.trim().is_empty() {
                                    act.push(("node.addMain", json!({"text": name.trim()})));
                                }
                                self.board.new_col = None;
                            }
                        } else if ui.button(crate::i18n::tr(if brainstorm { "+ Gruppe" } else { "+ Spalte" })).clicked() {
                            self.board.new_col = Some(String::new());
                        }
                    });
                });
                if let (Some(_), Some(p)) = (held, pointer) {
                    scroll_at_edge(ui, area, p);
                }
                if let Some(pv) = &mut self.paper {
                    pv.area = Some(board.response.rect.expand(2.0));
                }
            });
            // Karte unter dem Zeiger mitführen, beim Loslassen ablegen
            if let (Some(mut d), Some(p)) = (held, pointer) {
                if d.to != to {
                    d.to = to;
                    ui.ctx().request_repaint();
                }
                let (down, released) = ui.input(|i| (i.pointer.primary_down(), i.pointer.primary_released()));
                self.board.drag = down.then_some(d);
                if down {
                    self.card_lifted(ui, &k, &t, d, p, col_w, brainstorm);
                } else if released {
                    let steps = self.card_drop(d);
                    if !steps.is_empty() {
                        act.push(("@move", json!(steps)));
                    }
                }
            }
        });
        if let Some(id) = select {
            let col = self.board_place(id).map_or(id, |p| p.0);
            let order = self.cards_shown(col);
            self.select_row(id, &order, ui.input(|i| i.modifiers));
            self.show_pane_soon(ui.ctx());
        }
        for (cmd, p) in act {
            match cmd {
                "@keep" | "@cancel" => self.finish_card(cmd == "@keep"),
                "@move" => {
                    let steps = p.as_array().into_iter().flatten().map(|p| ("kanban.move", p.clone())).collect();
                    self.run_steps("kanban.move", steps);
                }
                "@new-card" => self.add_and_edit("node.addChild", p),
                _ => {
                    self.exec(cmd, p);
                }
            }
        }
    }
}
