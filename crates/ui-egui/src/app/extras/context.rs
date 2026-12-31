//! Rechtsklick-Menüs der Arbeitsfläche: Reihenfolge und Symbole wie in Word, zuerst die
//! Zwischenablage, dann der Inhalt, das Format und zuletzt Löschen.

use super::*;
use crate::app::gates::ONE_ONLY;
use crate::app::icons::Icon;
use crate::app::syslook::{color_item, icon_item, icon_sub, SysUi as _};

impl Mindfrei {
    /// Menütaste und Umschalt+F10 öffnen das Menü der Auswahl wie in Word. Solange ein Menü offen ist,
    /// gehören die Tasten ihm und nicht der Map dahinter; dann `true`. Nur Esc geht weiter.
    pub(in crate::app) fn menu_keys(&mut self, ctx: &egui::Context) -> bool {
        if egui::Popup::is_any_open(ctx) {
            // durch die Einträge führt egui selbst: ↑ ↓ mit Umlauf, → ins Untermenü, ← zurück
            return !ctx.input(|i| i.key_pressed(Key::Escape));
        }
        let views = [View::Map, View::Outline, View::Gantt, View::Kanban, View::Brainstorm];
        // steht man in einer Liste oder auf einer Folie, öffnet sich deren Menü
        let other = key_menu::has_own_menu(ctx) || self.slide_chosen();
        self.menu_key = views.contains(&self.view) && !other && ctx.input_mut(edit_menu::menu_key);
        if self.menu_key && self.view != View::Map {
            // liegt der Punkt gerade außerhalb des Bildes, holt die Ansicht ihn herein
            self.center_on = Some(self.s.sel);
        }
        false
    }

    /// Menü an der Zeile, Karte oder Spalte von Punkt `id`: per Rechtsklick am Zeiger, per Menütaste
    /// unter dem Text wie in Word.
    pub(in crate::app) fn menu_of_topic(&mut self, resp: &egui::Response, id: NodeId, entries: impl FnOnce(&mut Self, &mut Ui)) {
        self.dropped.spots.push((id, resp.interact_rect));
        if resp.secondary_clicked() {
            self.menu_at = None;
        }
        // nicht an der Zeile, deren Kennung sich beim Rollen ändern kann
        let mut menu = egui::Popup::context_menu(resp).id(egui::Id::unique(("punkt-menue", id)));
        if self.s.sel == id {
            if std::mem::take(&mut self.menu_key) {
                self.menu_at = Some(resp.rect.left_bottom());
                menu = menu.open_memory(Some(egui::SetOpenCommand::Bool(true)));
                edit_menu::ignore_resting_pointer(&resp.ctx);
            }
            if self.menu_at.is_some() {
                // die Ansicht rollt womöglich noch: das Menü bleibt an seinem Punkt
                menu = menu.at_position(resp.rect.left_bottom() + vec2(24.0, 2.0));
            }
        }
        let shown = menu.show(|ui| {
            crate::app::syslook::menu_style(ui);
            entries(self, ui);
        });
        if shown.is_none() && self.s.sel == id {
            self.menu_at = None;
        }
    }

    /// Muss die Ansicht Punkt `id` zeichnen, auch wenn er außerhalb des Bildes liegt? Dorthin rollt sie
    /// gerade, oder sein Menü ist mit der Tastatur geöffnet und ginge sonst wieder zu.
    pub(in crate::app) fn must_draw(&self, id: NodeId) -> bool {
        self.center_on == Some(id) || ((self.menu_key || self.menu_at.is_some()) && self.s.sel == id)
    }

    /// Wofür das mit der Tastatur geöffnete Menü gilt und wo es steht: am Punkt (`topic`), in der Mitte
    /// der Beziehung (`line`) oder auf der Arbeitsfläche.
    pub(in crate::app) fn menu_target(&mut self, topic: Option<Rect>, line: Option<Pos2>, area: Rect) -> Pos2 {
        self.ctx_on_arrow = self.picked_arrow().is_some();
        self.ctx_on_node = !self.ctx_on_arrow && !self.no_topic();
        let topic = topic.filter(|_| self.ctx_on_node).map(|r| r.left_bottom() + vec2(8.0, 2.0));
        topic.or(line.filter(|_| self.ctx_on_arrow)).unwrap_or(area.center())
    }

    /// Eintrag, der einen Befehl ausführt; geht er gerade nicht, steht der Grund im Infotext.
    pub(in crate::app) fn context_run(&mut self, ui: &mut Ui, icon: Icon, label: &str, id: &str) {
        self.context_run_if(ui, icon, label, id, Gate::OPEN);
    }

    /// Wie `context_run`, mit einer Bedingung mehr.
    fn context_run_if(&mut self, ui: &mut Ui, icon: Icon, label: &str, id: &str, also: Gate) {
        let g = self.gate(id);
        if icon_item(ui, icon, label, if g.open() { also } else { g }).clicked() {
            self.run(id);
            ui.close();
        }
    }

    /// Menü eines Punkts; in niedrigen Fenstern rollt es, statt unten abgeschnitten zu sein.
    pub(in crate::app) fn context_menu_node(&mut self, ui: &mut Ui) {
        let h = (ui.ctx().content_rect().height() - 24.0).max(120.0);
        egui::ScrollArea::vertical().max_height(h).min_scrolled_height(h).follow(ui, |ui| self.node_entries(ui));
    }

    /// Menü einer Zeile im Gantt-Diagramm, wie bei Vorgängen in MS Project.
    pub(in crate::app) fn context_menu_task(&mut self, ui: &mut Ui, id: NodeId, summary: bool) {
        self.context_run(ui, Icon::Cut, "Ausschneiden", "edit.cut");
        self.context_run(ui, Icon::Copy, "Kopieren", "edit.copy");
        self.context_run(ui, Icon::Paste, "Einfügen", "edit.paste");
        ui.separator();
        self.context_run(ui, Icon::Edit, "Text bearbeiten", "node.edit");
        self.context_run(ui, Icon::Sibling, "Aufgabe danach einfügen", "node.sibling");
        self.context_run(ui, Icon::Child, "Aufgabe darunter einfügen", "node.child");
        self.context_run(ui, Icon::Outdent, "Eine Ebene höher", "node.outdent");
        self.context_run(ui, Icon::Indent, "Eine Ebene tiefer", "node.indent");
        ui.separator();
        if !summary {
            self.context_run(ui, Icon::Task, "Meilenstein", "task.milestone");
            self.context_run(ui, Icon::Recent, "Termine und Fortschritt …", "node.taskEdit");
        }
        self.context_run(ui, Icon::Note, "Notiz", "node.note");
        if icon_item(ui, Icon::LayoutMind, "Auf der Map zeigen", true).clicked() {
            self.show_on_map(id);
            ui.close();
        }
        ui.separator();
        self.delete_entry(ui);
    }

    /// In die Mindmap wechseln und den Punkt dort in die Mitte holen.
    pub(in crate::app) fn show_on_map(&mut self, id: NodeId) {
        self.go_to(id);
        self.view = View::Map;
    }

    /// Beziehung oder Link von hier aus ziehen: das geht in der Mindmap, und der Anfang ist zu sehen.
    pub(in crate::app) fn start_on_map(&mut self) {
        if self.view != View::Map {
            self.show_on_map(self.s.sel);
        }
    }

    fn node_entries(&mut self, ui: &mut Ui) {
        let one = gate(self.multi.is_empty(), ONE_ONLY);
        self.context_run(ui, Icon::Cut, "Ausschneiden", "edit.cut");
        self.context_run(ui, Icon::Copy, "Kopieren", "edit.copy");
        self.context_run(ui, Icon::Paste, "Einfügen", "edit.paste");
        icon_sub(ui, Some(Icon::Copy), "Kopieren als", |ui| self.copy_menu(ui));
        icon_sub(ui, Some(Icon::Paste), "Einfügen als", |ui| self.paste_menu(ui));
        ui.separator();
        if one.open() && self.s.map.nodes[self.s.sel].image.is_some() {
            self.context_run(ui, Icon::Image, "Bild ändern …", "node.imagePick");
            #[cfg(not(target_arch = "wasm32"))]
            self.context_run(ui, Icon::Save, "Bild speichern …", "image.saveAs");
            ui.separator();
        }
        self.context_run_if(ui, Icon::Edit, "Text bearbeiten", "node.edit", one.clone());
        self.context_run(ui, Icon::Child, "Unterpunkt einfügen", "node.child");
        self.context_run_if(ui, Icon::Sibling, "Nachbarpunkt einfügen", "node.sibling", one.clone());
        self.context_run(ui, Icon::Duplicate, "Duplizieren", "edit.duplicate");
        icon_sub(ui, Some(Icon::Plus), "Hinzufügen", |ui| {
            for (icon, label, id) in [
                (Icon::Link, "Link", "node.link"),
                (Icon::Comment, "Kommentar", "node.commentEdit"),
                (Icon::Note, "Notiz", "node.note"),
                (Icon::Link, "Link zu Punkt …", "node.linkPick"),
                (Icon::Image, "Bild …", "node.imagePick"),
                #[cfg(not(target_arch = "wasm32"))]
                (Icon::Screenshot, "Bildschirmfoto …", "node.screenshot"),
                (Icon::Callout, "Callout", "node.callout"),
                (Icon::Task, "Aufgabe", "node.taskEdit"),
                (Icon::Tag, "Tags", "node.tagsEdit"),
                (Icon::Relation, "Beziehung", "arrow.start"),
                (Icon::Boundary, "Umrandung", "node.boundary"),
                (Icon::Summary, "Zusammenfassung", "node.summary"),
            ] {
                self.context_run(ui, icon, label, id);
            }
        });
        // wie bei einem Hyperlink in Word
        if self.targets().iter().any(|&i| self.s.map.nodes[i].link.is_some()) {
            self.context_run_if(ui, Icon::Edit, "Link bearbeiten", "node.link", one.clone());
            self.context_run_if(ui, Icon::Link, "Link öffnen", "node.openLink", one.clone());
            self.context_run_if(ui, Icon::Copy, "Link kopieren", "edit.copy.link", one);
            self.context_run(ui, Icon::Delete, "Link entfernen", "node.linkRemove");
        }
        if self.s.map.nodes[self.s.sel].has_comments() {
            let closed = self.current_thread().is_some_and(|t| t.resolved());
            icon_sub(ui, Some(Icon::Comment), "Kommentar", |ui| {
                self.context_run(ui, Icon::CommentReply, "Antworten", "comment.reply");
                self.context_run(ui, Icon::Edit, "Kommentar bearbeiten", "comment.edit");
                self.context_run(ui, Icon::CommentResolve, if closed { "Erneut öffnen" } else { "Thread auflösen" }, "comment.resolve");
                self.context_run(ui, Icon::CommentDelete, "Kommentar löschen", "comment.delete");
            });
        }
        if self.targets().iter().any(|&i| self.s.map.decided_at(i).is_some()) {
            self.context_run(ui, Icon::ChangeAccept, "Änderung annehmen", "track.accept");
            self.context_run(ui, Icon::ChangeReject, "Änderung ablehnen", "track.reject");
        }
        ui.separator();
        self.context_run(ui, Icon::TextColor, "Schriftart …", "dialog.font");
        self.context_run(ui, Icon::LineSpacing, "Absatz …", "dialog.paragraph");
        icon_sub(ui, Some(Icon::Smiley), "Symbol", |ui| self.context_symbols(ui));
        if self.gate("menu.motif").open() {
            let k = Tok::of(self.theme());
            icon_sub(ui, Some(Icon::Motif), "Motiv", |ui| ribbon::motif_library(self, ui, &k));
        }
        icon_sub(ui, Some(Icon::Highlight), "Markierung", |ui| self.context_markers(ui));
        self.context_run(ui, Icon::Brush, "Format übertragen", "format.painter");
        self.context_run(ui, Icon::Save, "Als Standardformat festlegen", "format.default");
        self.context_run(ui, Icon::FormatPane, "Thema formatieren …", "dialog.topic");
        ui.separator();
        self.context_place(ui);
        ui.separator();
        self.delete_entry(ui);
    }

    /// „Löschen“ für alle markierten Punkte, bei mehreren mit ihrer Zahl.
    pub(in crate::app) fn delete_entry(&mut self, ui: &mut Ui) {
        let n = self.targets().len();
        let label = if n > 1 { crate::i18n::trf("{} Punkte löschen", &[&n]) } else { crate::i18n::tr("Löschen").into() };
        if icon_item(ui, Icon::Delete, &label, self.gate("node.delete")).clicked() {
            self.run("node.delete");
            ui.close();
        }
    }

    /// Fokus, Lage und Linienform des Punkts.
    fn context_place(&mut self, ui: &mut Ui) {
        let is_root = self.s.sel == self.s.map.root;
        let one = gate(self.multi.is_empty(), ONE_ONLY).and(!is_root, "Das zentrale Thema zeigt schon die ganze Map");
        if icon_item(ui, Icon::Focus, "Fokus auf diesen Teilbaum", one).clicked() {
            self.focus_on(self.s.sel);
            ui.close();
        }
        self.context_run(ui, Icon::MainBranch, "Zum Hauptast machen", "node.makeMain");
        self.context_run(ui, Icon::Floating, "Als freies Thema lösen", "node.detach");
        let any = |f: fn(&crate::model::Node) -> bool| self.targets().iter().any(|&i| f(&self.s.map.nodes[i]));
        let moved = any(|n| n.offset.is_some()) || (is_root && self.s.map.shift() != (0.0, 0.0));
        let bent = any(|n| n.bend.is_some());
        if moved && icon_item(ui, Icon::ResetPos, "Lage zurücksetzen", true).clicked() {
            // am zentralen Thema nur dessen eigene Lage, nicht die aller Äste
            self.exec_sel("node.resetPosition", serde_json::json!({"only": is_root}));
            ui.close();
        }
        if bent && icon_item(ui, Icon::LineCurve, "Linienform zurücksetzen", true).clicked() {
            self.exec_sel("line.reset", serde_json::json!({}));
            ui.close();
        }
    }

    fn context_symbols(&mut self, ui: &mut Ui) {
        let recent = recent_icons::list();
        if !recent.is_empty() {
            self.symbol_cells(ui, &recent);
            ui.separator();
        }
        for g in mindfrei_core::model::ICON_GROUPS {
            ui.menu_button(crate::i18n::tr(g.title), |ui| {
                crate::app::syslook::menu_style(ui);
                self.symbol_cells(ui, &g.icons.iter().map(|i| i.0).collect::<Vec<_>>());
            });
        }
    }

    fn symbol_cells(&mut self, ui: &mut Ui, names: &[&'static str]) {
        let k = Tok::of(self.theme());
        ui.horizontal_wrapped(|ui| {
            ui.set_max_width(9.0 * 23.0);
            for name in names {
                let (r, resp) = ui.allocate_exact_size(vec2(22.0, 22.0), Sense::click());
                ribbon::paint_fill(ui, r, 4.0, &resp, &k, false, true);
                draw::paint_icon(&mut draw::EguiPen { painter: ui.painter() }, name, r.center(), 15.0);
                if resp.tip_icon(ribbon::icon_label(name)).clicked() {
                    self.run(&format!("node.icon.{name}"));
                }
            }
        });
    }

    fn context_markers(&mut self, ui: &mut Ui) {
        for (name, col) in MARKERS {
            if color_item(ui, col, name).clicked() {
                self.exec_sel("format.marker", json!({"color": col}));
                ui.close();
            }
        }
        ui.separator();
        if icon_item(ui, Icon::ThemeColors, "Weitere Farben …", true).clicked() {
            let cur = self.shared_node().background;
            self.open_colors(colors_ui::ColorTarget::Sel("format.marker", "color"), cur.as_deref());
            ui.close();
        }
    }

    /// Menü einer Beziehung: Ebene wie bei Formen in Word, dann Verlauf und Löschen.
    pub(in crate::app) fn context_menu_arrow(&mut self, ui: &mut Ui) {
        let Some(i) = self.picked_arrow() else { return ui.close() };
        for (icon, label, id) in [(Icon::LineFront, "In den Vordergrund", "arrow.front"), (Icon::LineBack, "In den Hintergrund", "arrow.back")] {
            self.context_run(ui, icon, label, id);
        }
        ui.separator();
        // Wegpunkt an der angeklickten Stelle, oder den angeklickten entfernen
        match self.waypoint_near(i, self.ctx_world, 10.0) {
            Some(n) => {
                if icon_item(ui, Icon::Delete, "Wegpunkt entfernen", true).clicked() {
                    self.remove_waypoint(i, n);
                    ui.close();
                }
            }
            None => {
                if icon_item(ui, Icon::LineElbow, "Wegpunkt hier hinzufügen", true).clicked() {
                    self.add_waypoint(i, Some(self.ctx_world));
                    ui.close();
                }
            }
        }
        self.context_run(ui, Icon::ResetLine, "Linienform zurücksetzen", "arrow.resetBend");
        if icon_item(ui, Icon::LineSwap, "Beziehung umkehren", true).clicked() {
            self.reverse_arrow(i);
            ui.close();
        }
        ui.separator();
        if icon_item(ui, Icon::Delete, "Beziehung löschen", true).clicked() {
            self.remove_arrow(i);
            ui.close();
        }
        ui.separator();
        self.context_run(ui, Icon::FormatPane, "Beziehung formatieren …", "arrow.format");
    }

    pub(in crate::app) fn context_menu_canvas(&mut self, ui: &mut Ui, world: (f32, f32)) {
        self.context_run(ui, Icon::Paste, "Einfügen", "edit.paste");
        ui.separator();
        if icon_item(ui, Icon::Floating, "Freies Thema hier", true).clicked() {
            let rp = self.last_layout.as_ref().map_or((0.0, 0.0), |l| l.anchor);
            if let Some(v) = self.exec("node.addFloating", json!({"x": world.0 - rp.0, "y": world.1 - rp.1})) {
                let id = v["id"].as_u64().unwrap_or(0) as usize;
                self.start_edit(id, true, None);
            }
            ui.close();
        }
        ui.separator();
        for (icon, label, id) in [
            (Icon::Fit, "Einpassen", "view.fit"),
            (Icon::CollapseAll, "Alles einklappen", "view.collapseAll"),
            (Icon::ExpandAll, "Alles ausklappen", "view.expandAll"),
            (Icon::Minimap, "Übersichtskarte ein/aus", "view.minimap"),
            (Icon::MiniBar, "Formatleiste ein/aus", "view.miniBar"),
            (Icon::Zen, "Zen-Modus", "view.zen"),
        ] {
            self.context_run(ui, icon, label, id);
        }
        ui.separator();
        icon_sub(ui, Some(Icon::LayoutMind), "Anordnung", |ui| {
            for k in LayoutKind::ALL {
                if ui.sys_radio(self.s.map.style.layout == k, crate::i18n::tr(k.label())).clicked() {
                    self.set_layout(k);
                    ui.close();
                }
            }
        });
        icon_sub(ui, Some(Icon::Design), "Design", |ui| {
            let now = self.current_design();
            for d in mindfrei_core::design_groups::visible() {
                if ui.sys_radio(now.as_deref() == Some(d.name), crate::i18n::tr(d.name)).clicked() {
                    self.exec("style.design", json!({"name": d.name}));
                    ui.close();
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Beschriftungen des Punktmenüs in der gezeichneten Reihenfolge.
    fn labels(app: &mut Mindfrei) -> Vec<String> {
        fn texts(s: &egui::Shape, out: &mut Vec<String>) {
            match s {
                egui::Shape::Vec(v) => v.iter().for_each(|s| texts(s, out)),
                egui::Shape::Text(t) => out.push(t.galley.job.text.trim().to_string()),
                _ => {}
            }
        }
        let ctx = app.ctx.clone().unwrap();
        let mut out = Vec::new();
        for _ in 0..2 {
            let mut o = ctx.run_ui(egui::RawInput::default(), |ui| app.context_menu_node(ui));
            o.textures_delta.clear();
            out.clear();
            o.shapes.iter().for_each(|s| texts(&s.shape, &mut out));
        }
        out
    }

    #[test]
    fn clipboard_comes_first_and_pictures_get_their_own_entries() {
        let mut m = Map::new("Mitte");
        let a = m.add_child(m.root, "A");
        let mut app = crate::app::headless::app(m);
        app.s.sel = a;
        let plain = labels(&mut app);
        assert_eq!(plain[..3], ["Ausschneiden", "Kopieren", "Einfügen"]);
        assert_eq!(plain.iter().filter(|l| *l == "Einfügen").count(), 1);
        assert!(plain.iter().any(|l| l == "Schriftart …") && plain.iter().any(|l| l == "Absatz …"));
        assert!(!plain.iter().any(|l| l == "Bild ändern …"));
        app.s.map.nodes[a].image = Some(crate::app::headless::sample_picture().into());
        let picture = labels(&mut app);
        assert!(picture.iter().any(|l| l == "Bild ändern …") && picture.iter().any(|l| l == "Bild speichern …"));
    }

    /// Wie bei einem Hyperlink in Word: bearbeiten, öffnen, kopieren, entfernen. Entfernen gilt allen.
    #[test]
    fn links_have_their_entries() {
        let mut m = Map::new("Mitte");
        let (a, b, c) = (m.add_child(m.root, "A"), m.add_child(m.root, "B"), m.add_child(m.root, "C"));
        for i in [a, b] {
            m.nodes[i].link = Some("https://example.org".into());
        }
        let mut app = crate::app::headless::app(m);
        app.s.sel = c;
        assert!(!labels(&mut app).iter().any(|l| l == "Link öffnen"));
        assert!(!app.gate("node.linkRemove").open());
        app.s.sel = a;
        let all = labels(&mut app);
        let at = |t: &str| all.iter().position(|l| l == t).unwrap_or_else(|| panic!("„{t}“ fehlt"));
        assert!(at("Link bearbeiten") < at("Link öffnen") && at("Link öffnen") < at("Link kopieren") && at("Link kopieren") < at("Link entfernen"));
        app.run("edit.copy.link");
        assert_eq!(app.last_copy, "https://example.org");
        app.s.sel = c;
        app.multi = [a, b, c].into_iter().collect();
        let steps = app.s.undo.len();
        app.run("node.linkRemove");
        assert!([a, b].iter().all(|&i| app.s.map.nodes[i].link.is_none()) && app.s.undo.len() == steps + 1);
    }
}
