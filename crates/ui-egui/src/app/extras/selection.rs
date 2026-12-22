//! Auswahl, Format übertragen, Links, Kontextmenüs und Übersichtskarte.

use crate::app::syslook::SysUi as _;
use super::*;

impl Mindfrei {
    /// Ausgewählter Punkt plus Mehrfachauswahl.
    pub(in crate::app) fn targets(&self) -> Vec<NodeId> {
        let mut v = vec![self.s.sel];
        for &m in &self.multi {
            if m != self.s.sel && m < self.s.map.nodes.len() && self.s.map.nodes[m].alive {
                v.push(m);
            }
        }
        v
    }

    /// Befehl auf alle markierten Punkte anwenden (ein Schritt im Verlauf).
    pub(in crate::app) fn exec_sel(&mut self, id: &str, params: serde_json::Value) {
        self.commit_edit();
        self.img_live = None;
        if self.table_redirect(id, &params) {
            return;
        }
        if self.multi.is_empty() {
            let mut p = params;
            if let Some(o) = p.as_object_mut() {
                o.entry("id").or_insert(json!(self.s.sel));
            }
            self.exec(id, p);
            return;
        }
        let mut ids = self.targets();
        if id == "node.delete" {
            // nur die obersten löschen – Unterpunkte gehen mit
            let all = ids.clone();
            ids.retain(|&i| !all.iter().any(|&a| a != i && self.s.map.is_ancestor(a, i)));
        }
        match self.s.execute_many(&ids, id, params) {
            Ok(n) => {
                self.status = format!("{n} Punkte geändert");
                if id == "node.delete" {
                    self.multi.clear();
                    self.s.fix_selection();
                }
                self.run_search();
            }
            Err(e) => self.status = e,
        }
    }

    /// Klick mit Strg/Cmd (umschalten) oder Umschalt (Bereich unter Geschwistern).
    pub(in crate::app) fn select_click(&mut self, id: NodeId, cmd: bool, shift: bool) {
        if cmd {
            if id == self.s.sel {
                if let Some(&other) = self.multi.iter().next() {
                    self.multi.remove(&other);
                    self.s.sel = other;
                }
            } else if !self.multi.remove(&id) {
                self.multi.insert(self.s.sel);
                self.s.sel = id;
            }
            return;
        }
        if shift {
            let a = self.s.sel;
            if let (Some(pa), Some(pb)) = (self.s.map.nodes[a].parent, self.s.map.nodes[id].parent) {
                if pa == pb {
                    let ch = &self.s.map.nodes[pa].children;
                    let (i, j) = (ch.iter().position(|&c| c == a), ch.iter().position(|&c| c == id));
                    if let (Some(i), Some(j)) = (i, j) {
                        for &c in &ch[i.min(j)..=i.max(j)] {
                            self.multi.insert(c);
                        }
                        self.multi.remove(&id);
                        self.s.sel = id;
                        return;
                    }
                }
            }
            self.multi.insert(self.s.sel);
            self.s.sel = id;
            return;
        }
        self.multi.clear();
        self.s.sel = id;
    }

    /// Ausrichtung eines Punkts ohne eigene Angabe, wie sie gezeichnet wird (siehe `draw::node_inner`).
    pub(super) fn auto_align(&self, id: NodeId) -> &'static str {
        use crate::layout::Dir;
        let centered = match self.last_layout.as_ref().and_then(|l| l.get(id)) {
            Some(p) => p.depth <= 1 || matches!(p.dir, Dir::Free | Dir::Down | Dir::Up | Dir::Spine),
            None => self.s.map.depth(id) <= 1,
        };
        if centered { "center" } else { "left" }
    }

    /// Aussehen von `from` auf `id` übertragen (Pinsel, „Format einfügen“).
    pub(in crate::app) fn apply_format(&mut self, from: NodeId, id: NodeId) {
        if from == id {
            return;
        }
        // automatische Astfarben so, wie sie gerade zu sehen sind
        let palette: Vec<String> = self.theme().branches.iter().map(|&c| crate::theme::to_hex(c)).collect();
        let (fa, ta) = (self.auto_align(from), self.auto_align(id));
        self.exec("format.copyFrom", json!({"id": id, "from": from, "palette": palette, "fromAuto": fa, "toAuto": ta}));
    }

    /// Klick bei aktivem Pinsel oder „Link zu Punkt“.
    pub(in crate::app) fn pick_click(&mut self, id: NodeId) -> bool {
        if let Some(from) = self.painter_from {
            if !self.painter_sticky {
                self.painter_from = None;
            }
            self.apply_format(from, id);
            return true;
        }
        if let Some(src) = self.link_pick.take() {
            if src != id {
                self.exec("node.linkTo", json!({"id": src, "target": id}));
                self.status = crate::i18n::tr("Link zum Punkt gesetzt – ein Klick auf das Link-Zeichen springt hin").into();
            }
            self.s.sel = src;
            return true;
        }
        false
    }

    /// Link eines Punkts öffnen: Punkte der Map anspringen, Adressen im Browser, Dateien im System.
    pub(in crate::app) fn follow_link(&mut self, ctx: &egui::Context, id: NodeId) {
        use mindfrei_core::links::{resolve, LinkTarget};
        let Some(l) = self.s.map.nodes.get(id).and_then(|n| n.link.clone()) else { return };
        let base = self.s.path.as_deref().and_then(std::path::Path::parent);
        match resolve(&l, base) {
            Some(LinkTarget::Topic(uid)) => match self.s.map.nodes.iter().position(|n| n.alive && n.uid == uid) {
                Some(t) => {
                    self.commit_edit();
                    self.multi.clear();
                    self.sel_arrow = None;
                    self.deselected = None;
                    // liegt das Ziel außerhalb des Fokus, den Fokus beenden – sonst bliebe es unsichtbar
                    if self.view_root.is_some_and(|r| r != t && !self.s.map.is_ancestor(r, t)) {
                        self.view_root = None;
                    }
                    self.reveal(t);
                    self.s.sel = t;
                    self.center_on = Some(t);
                }
                None => self.status = crate::i18n::tr("Der verlinkte Punkt ist nicht mehr in der Map").into(),
            },
            Some(LinkTarget::Url(u)) => {
                self.status = crate::i18n::trf("Link geöffnet: {}", &[&u]);
                ctx.open_url(egui::OpenUrl::new_tab(u));
            }
            Some(LinkTarget::File(p)) if p.exists() => {
                self.status = crate::i18n::trf("Link geöffnet: {}", &[&p.display()]);
                crate::app::render::open_with_system(&p);
            }
            Some(LinkTarget::File(p)) => self.status = crate::i18n::trf("Datei nicht gefunden: {}", &[&p.display()]),
            None => {}
        }
    }

    pub(in crate::app) fn context_menu_node(&mut self, ui: &mut Ui) {
        let k = Tok::of(self.theme());
        let one = self.multi.is_empty();
        if ui.button(crate::i18n::tr("Unterpunkt einfügen")).clicked() {
            self.add_child();
            ui.close();
        }
        if ui.add_enabled(one, egui::Button::new(crate::i18n::tr("Nachbarpunkt einfügen"))).clicked() {
            self.add_sibling();
            ui.close();
        }
        if ui.add_enabled(one, egui::Button::new(crate::i18n::tr("Text bearbeiten"))).clicked() {
            self.start_edit(self.s.sel, false, None);
            ui.close();
        }
        if self.s.map.nodes[self.s.sel].link.is_some() && ui.add_enabled(one, egui::Button::new(crate::i18n::tr("Link öffnen"))).clicked() {
            self.run("node.openLink");
            ui.close();
        }
        ui.separator();
        for (label, id) in [("Ausschneiden", "edit.cut"), ("Kopieren", "edit.copy"), ("Einfügen", "edit.paste"), ("Duplizieren", "edit.duplicate")] {
            if ui.add_enabled(one || id != "edit.duplicate", egui::Button::new(crate::i18n::tr(label))).clicked() {
                self.run(id);
                ui.close();
            }
        }
        ui.menu_button(crate::i18n::tr("Kopieren als"), |ui| {
            crate::app::syslook::menu_style(ui);
            self.copy_menu(ui);
        });
        ui.menu_button(crate::i18n::tr("Einfügen als"), |ui| {
            crate::app::syslook::menu_style(ui);
            self.paste_menu(ui);
        });
        ui.separator();
        ui.menu_button(crate::i18n::trc("Register", "Einfügen"), |ui| {
            crate::app::syslook::menu_style(ui);
            for (label, id) in [
                ("Notiz", "node.note"),
                ("Link", "node.link"),
                ("Link zu Punkt …", "node.linkPick"),
                ("Bild …", "node.imagePick"),
                ("Kommentar", "node.commentEdit"),
                ("Callout", "node.callout"),
                ("Aufgabe", "node.taskEdit"),
                ("Tags", "node.tagsEdit"),
                ("Beziehung", "arrow.start"),
                ("Umrandung", "node.boundary"),
                ("Zusammenfassung", "node.summary"),
            ] {
                if ui.button(crate::i18n::tr(label)).clicked() {
                    self.run(id);
                    ui.close();
                }
            }
        });
        ui.menu_button(crate::i18n::tr("Symbol"), |ui| {
            crate::app::syslook::menu_style(ui);
            for g in mindfrei_core::model::ICON_GROUPS {
                ui.menu_button(crate::i18n::tr(g.title), |ui| {
                    crate::app::syslook::menu_style(ui);
                    ui.horizontal_wrapped(|ui| {
                        ui.set_max_width(9.0 * 23.0);
                        for (name, _) in g.icons {
                            let (r, resp) = ui.allocate_exact_size(vec2(22.0, 22.0), Sense::click());
                            ribbon::paint_fill(ui, r, 4.0, &resp, &k, false, true);
                            draw::paint_icon(&mut draw::EguiPen { painter: ui.painter() }, name, r.center(), 15.0);
                            if resp.tip_icon(ribbon::icon_label(name)).clicked() {
                                self.exec_sel("node.icon", json!({"icon": name}));
                            }
                        }
                    });
                });
            }
        });
        ui.menu_button(crate::i18n::tr("Markierung"), |ui| {
            crate::app::syslook::menu_style(ui);
            for (name, col) in MARKERS {
                if ui.button(crate::i18n::tr(name)).clicked() {
                    self.exec_sel("format.marker", json!({"color": col}));
                    ui.close();
                }
            }
            ui.separator();
            if ui.button(crate::i18n::tr("Weitere Farben …")).clicked() {
                let cur = self.s.map.nodes[self.s.sel].background.clone();
                self.open_colors(colors_ui::ColorTarget::Sel("format.marker", "color"), cur.as_deref());
                ui.close();
            }
        });
        if ui.button(crate::i18n::tr("Format übertragen")).clicked() {
            self.painter_from = Some(self.s.sel);
            self.painter_sticky = false;
            ui.close();
        }
        let is_root = self.s.sel == self.s.map.root;
        let moved = self.s.map.nodes[self.s.sel].offset.is_some() || (is_root && self.s.map.shift() != (0.0, 0.0));
        if moved && ui.button(crate::i18n::tr("Lage zurücksetzen")).clicked() {
            // am zentralen Thema nur dessen eigene Lage, nicht die aller Äste
            self.exec("node.resetPosition", serde_json::json!({"only": is_root}));
            ui.close();
        }
        if self.s.map.nodes[self.s.sel].bend.is_some() && ui.button(crate::i18n::tr("Linienform zurücksetzen")).clicked() {
            self.exec("line.reset", serde_json::json!({}));
            ui.close();
        }
        ui.separator();
        if ui.add_enabled(one, egui::Button::new(crate::i18n::tr("Fokus auf diesen Teilbaum"))).clicked() {
            self.view_root = Some(self.s.sel);
            self.fit_next = true;
            ui.close();
        }
        if ui.add_enabled(one && self.s.can("node.makeMain"), egui::Button::new(crate::i18n::tr("Zum Hauptast machen"))).clicked() {
            self.run("node.makeMain");
            ui.close();
        }
        if ui.add_enabled(one && self.s.sel != self.s.map.root, egui::Button::new(crate::i18n::tr("Als freies Thema lösen"))).clicked() {
            self.run("node.detach");
            ui.close();
        }
        ui.separator();
        let n = self.targets().len();
        let label = if n > 1 { crate::i18n::trf("{} Punkte löschen", &[&n]) } else { crate::i18n::tr("Löschen").into() };
        if ui.add_enabled(self.s.sel != self.s.map.root || n > 1, egui::Button::new(RichText::new(label).color(Color32::from_rgb(0xC4, 0x2B, 0x1C)))).clicked() {
            self.delete_selected();
            ui.close();
        }
    }

    pub(in crate::app) fn context_menu_canvas(&mut self, ui: &mut Ui, world: (f32, f32)) {
        if ui.button(crate::i18n::tr("Freies Thema hier")).clicked() {
            let rp = self.last_layout.as_ref().map_or((0.0, 0.0), |l| l.anchor);
            if let Some(v) = self.exec("node.addFloating", json!({"x": world.0 - rp.0, "y": world.1 - rp.1})) {
                let id = v["id"].as_u64().unwrap_or(0) as usize;
                self.start_edit(id, true, None);
            }
            ui.close();
        }
        if ui.button(crate::i18n::tr("Einfügen")).clicked() {
            self.run("edit.paste");
            ui.close();
        }
        ui.separator();
        for (label, id) in [("Einpassen", "view.fit"), ("Alles einklappen", "view.collapseAll"), ("Alles ausklappen", "view.expandAll"), ("Übersichtskarte ein/aus", "view.minimap"), ("Zen-Modus", "view.zen")] {
            if ui.button(crate::i18n::tr(label)).clicked() {
                self.run(id);
                ui.close();
            }
        }
        ui.separator();
        ui.menu_button(crate::i18n::tr("Anordnung"), |ui| {
            crate::app::syslook::menu_style(ui);
            for k in LayoutKind::ALL {
                if ui.sys_radio(self.s.map.style.layout == k, crate::i18n::tr(k.label())).clicked() {
                    self.set_layout(k);
                    ui.close();
                }
            }
        });
        ui.menu_button(crate::i18n::tr("Design"), |ui| {
            crate::app::syslook::menu_style(ui);
            for d in crate::theme::designs() {
                if ui.button(crate::i18n::tr(d.name)).clicked() {
                    self.exec("style.design", json!({"name": d.name}));
                    ui.close();
                }
            }
        });
    }

    /// Übersichtskarte unten rechts; Klicken/Ziehen verschiebt die Ansicht.
    pub(in crate::app) fn minimap(&mut self, ui: &mut Ui, area: Rect, layout: &Layout, theme: &Theme) {
        let k = Tok::of(theme);
        let b = layout.bounds;
        let mm = Rect::from_min_size(area.right_bottom() - vec2(226.0, 166.0), vec2(210.0, 150.0));
        let s = ((mm.width() - 12.0) / b.w.max(1.0)).min((mm.height() - 12.0) / b.h.max(1.0));
        let off = mm.center() - vec2(b.x + b.w / 2.0, b.y + b.h / 2.0) * s;
        let p = ui.painter();
        p.rect_filled(mm, 8.0, k.card.gamma_multiply(0.94));
        p.rect_stroke(mm, 8.0, Stroke::new(1.0, k.border), StrokeKind::Inside);
        for pl in &layout.placed {
            let r = Rect::from_min_size(off + vec2(pl.rect.x, pl.rect.y) * s, vec2(pl.rect.w, pl.rect.h) * s);
            let col = if pl.depth == 0 { theme.root_fill } else { draw::branch_color(&self.s.map, theme, pl.id) };
            p.rect_filled(r.expand(0.5), 1.0, col.gamma_multiply(if pl.depth >= 2 { 0.55 } else { 1.0 }));
        }
        // sichtbarer Ausschnitt
        let z = self.zoom;
        let origin = area.center() + self.pan;
        let w0 = (area.min - origin) / z;
        let w1 = (area.max - origin) / z;
        let vr = Rect::from_min_max(off + w0 * s, off + w1 * s).intersect(mm);
        p.rect_stroke(vr, 2.0, Stroke::new(1.5, k.accent), StrokeKind::Outside);
        let resp = ui.interact(mm, ui.scope_id().with("pj_minimap"), Sense::click_and_drag());
        if let Some(pos) = resp.interact_pointer_pos().filter(|_| resp.clicked() || resp.dragged()) {
            let world = (pos - off) / s;
            self.pan = -world * z;
        }
    }
}
