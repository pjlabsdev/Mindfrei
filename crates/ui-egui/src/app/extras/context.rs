//! Rechtsklick-Menüs der Arbeitsfläche: Reihenfolge und Symbole wie in Word, zuerst die
//! Zwischenablage, dann der Inhalt, das Format und zuletzt Löschen.

use super::*;
use crate::app::icons::Icon;
use crate::app::syslook::{color_item, icon_item, icon_sub, SysUi as _};

impl Mindfrei {
    /// Eintrag, der einen Befehl ausführt.
    fn context_run(&mut self, ui: &mut Ui, icon: Icon, label: &str, id: &str, enabled: bool) {
        if icon_item(ui, icon, label, enabled).clicked() {
            self.run(id);
            ui.close();
        }
    }

    /// Menü eines Punkts; in niedrigen Fenstern rollt es, statt unten abgeschnitten zu sein.
    pub(in crate::app) fn context_menu_node(&mut self, ui: &mut Ui) {
        let h = (ui.ctx().content_rect().height() - 24.0).max(120.0);
        egui::ScrollArea::vertical().max_height(h).min_scrolled_height(h).show(ui, |ui| self.node_entries(ui));
    }

    fn node_entries(&mut self, ui: &mut Ui) {
        let one = self.multi.is_empty();
        self.context_run(ui, Icon::Cut, "Ausschneiden", "edit.cut", true);
        self.context_run(ui, Icon::Copy, "Kopieren", "edit.copy", true);
        self.context_run(ui, Icon::Paste, "Einfügen", "edit.paste", true);
        icon_sub(ui, Some(Icon::Copy), "Kopieren als", |ui| self.copy_menu(ui));
        icon_sub(ui, Some(Icon::Paste), "Einfügen als", |ui| self.paste_menu(ui));
        ui.separator();
        if one && self.s.map.nodes[self.s.sel].image.is_some() {
            self.context_run(ui, Icon::Image, "Bild ändern …", "node.imagePick", true);
            #[cfg(not(target_arch = "wasm32"))]
            self.context_run(ui, Icon::Save, "Bild speichern …", "image.saveAs", true);
            ui.separator();
        }
        self.context_run(ui, Icon::Edit, "Text bearbeiten", "node.edit", one);
        self.context_run(ui, Icon::Child, "Unterpunkt einfügen", "node.child", true);
        self.context_run(ui, Icon::Sibling, "Nachbarpunkt einfügen", "node.sibling", one);
        self.context_run(ui, Icon::Duplicate, "Duplizieren", "edit.duplicate", one);
        icon_sub(ui, Some(Icon::Plus), "Hinzufügen", |ui| {
            for (icon, label, id) in [
                (Icon::Link, "Link", "node.link"),
                (Icon::Comment, "Kommentar", "node.commentEdit"),
                (Icon::Note, "Notiz", "node.note"),
                (Icon::Link, "Link zu Punkt …", "node.linkPick"),
                (Icon::Image, "Bild …", "node.imagePick"),
                (Icon::Callout, "Callout", "node.callout"),
                (Icon::Task, "Aufgabe", "node.taskEdit"),
                (Icon::Tag, "Tags", "node.tagsEdit"),
                (Icon::Relation, "Beziehung", "arrow.start"),
                (Icon::Boundary, "Umrandung", "node.boundary"),
                (Icon::Summary, "Zusammenfassung", "node.summary"),
            ] {
                self.context_run(ui, icon, label, id, true);
            }
        });
        if self.s.map.nodes[self.s.sel].link.is_some() {
            self.context_run(ui, Icon::Link, "Link öffnen", "node.openLink", one);
        }
        ui.separator();
        self.context_run(ui, Icon::TextColor, "Schriftart …", "dialog.font", true);
        self.context_run(ui, Icon::LineSpacing, "Absatz …", "dialog.paragraph", true);
        icon_sub(ui, Some(Icon::Smiley), "Symbol", |ui| self.context_symbols(ui));
        icon_sub(ui, Some(Icon::Highlight), "Markierung", |ui| self.context_markers(ui));
        self.context_run(ui, Icon::Brush, "Format übertragen", "format.painter", true);
        ui.separator();
        self.context_place(ui, one);
        ui.separator();
        let n = self.targets().len();
        let label = if n > 1 { crate::i18n::trf("{} Punkte löschen", &[&n]) } else { crate::i18n::tr("Löschen").into() };
        if icon_item(ui, Icon::Delete, &label, self.s.sel != self.s.map.root || n > 1).clicked() {
            self.delete_selected();
            ui.close();
        }
    }

    /// Fokus, Lage und Linienform des Punkts.
    fn context_place(&mut self, ui: &mut Ui, one: bool) {
        let is_root = self.s.sel == self.s.map.root;
        if icon_item(ui, Icon::Focus, "Fokus auf diesen Teilbaum", one).clicked() {
            self.view_root = Some(self.s.sel);
            self.fit_next = true;
            ui.close();
        }
        self.context_run(ui, Icon::MainBranch, "Zum Hauptast machen", "node.makeMain", one && self.s.can("node.makeMain"));
        self.context_run(ui, Icon::Floating, "Als freies Thema lösen", "node.detach", one && !is_root);
        let moved = self.s.map.nodes[self.s.sel].offset.is_some() || (is_root && self.s.map.shift() != (0.0, 0.0));
        if moved && icon_item(ui, Icon::ResetPos, "Lage zurücksetzen", true).clicked() {
            // am zentralen Thema nur dessen eigene Lage, nicht die aller Äste
            self.exec("node.resetPosition", serde_json::json!({"only": is_root}));
            ui.close();
        }
        if self.s.map.nodes[self.s.sel].bend.is_some() && icon_item(ui, Icon::LineCurve, "Linienform zurücksetzen", true).clicked() {
            self.exec("line.reset", serde_json::json!({}));
            ui.close();
        }
    }

    fn context_symbols(&mut self, ui: &mut Ui) {
        let k = Tok::of(self.theme());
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
            let cur = self.s.map.nodes[self.s.sel].background.clone();
            self.open_colors(colors_ui::ColorTarget::Sel("format.marker", "color"), cur.as_deref());
            ui.close();
        }
    }

    /// Menü einer Beziehung: Ebene wie bei Formen in Word, dann Verlauf und Löschen.
    pub(in crate::app) fn context_menu_arrow(&mut self, ui: &mut Ui) {
        let Some(i) = self.picked_arrow() else { return ui.close() };
        for (icon, label, id) in [(Icon::LineFront, "In den Vordergrund", "arrow.front"), (Icon::LineBack, "In den Hintergrund", "arrow.back")] {
            self.context_run(ui, icon, label, id, self.command_enabled(id));
        }
        ui.separator();
        if icon_item(ui, Icon::ResetLine, "Linienform zurücksetzen", self.s.map.arrows[i].bend.is_some()).clicked() {
            self.exec("arrow.set", json!({"index": i, "bend": null}));
            ui.close();
        }
        if icon_item(ui, Icon::LineSwap, "Beziehung umkehren", true).clicked() {
            self.reverse_arrow(i);
            ui.close();
        }
        ui.separator();
        if icon_item(ui, Icon::Delete, "Beziehung löschen", true).clicked() {
            self.remove_arrow(i);
            ui.close();
        }
    }

    pub(in crate::app) fn context_menu_canvas(&mut self, ui: &mut Ui, world: (f32, f32)) {
        self.context_run(ui, Icon::Paste, "Einfügen", "edit.paste", true);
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
            (Icon::Zen, "Zen-Modus", "view.zen"),
        ] {
            self.context_run(ui, icon, label, id, true);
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
            for d in crate::theme::designs() {
                if ui.button(crate::i18n::tr(d.name)).clicked() {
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
}
