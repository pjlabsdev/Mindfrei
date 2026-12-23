//! Abschnitte „Inhalt“ und „Format“.

use super::*;
use crate::app::syslook::{pane_menu, pane_toggle, pane_toggle_icon, popup};
use crate::i18n::{tr, trc};
use egui::{TextEdit, Ui};

/// Vorschläge für die Schriftfarbe
const TEXT_COLORS: [&str; 8] = ["#242424", "#c42b1c", "#d08a1f", "#2f8f6b", "#00838a", "#2f6db5", "#8a5cc2", "#ffffff"];

/// Aufzählungsformate wie in Word: Punkt, Zahl, römisch, Buchstaben, Klammern
const LISTS: [(&str, &str); 11] = [
    ("bullet", "• Punkt"),
    ("dash", "– Strich"),
    ("check", "☐ Kästchen"),
    ("number", "1. 2. 3."),
    ("paren", "1) 2) 3)"),
    ("parens", "(1) (2) (3)"),
    ("roman", "I. II. III."),
    ("romanLower", "i. ii. iii."),
    ("letter", "A. B. C."),
    ("letterLower", "a) b) c)"),
    ("none", "Ohne Aufzählung"),
];

impl Mindfrei {
    pub(super) fn content_section(&mut self, ui: &mut Ui, id: NodeId) {
        let sec = Sec { reveal: self.focus_note || self.focus_link, ..Sec::open() };
        section(ui, "Inhalt", sec, |ui| {
            caption(ui, "Text");
            let mut text = self.s.map.nodes[id].text.clone();
            let r = ui.add(TextEdit::multiline(&mut text).desired_rows(2).desired_width(f32::INFINITY));
            self.panel_snap(&r);
            if r.changed() {
                self.s.map.nodes[id].text.clone_from(&text);
                self.s.rec_typed("node.edit", id, json!({"newText": text}));
                self.run_search();
            }
            ui.add_space(4.0);
            self.note_field(ui, id);
            ui.add_space(4.0);
            self.link_field(ui, id);
        });
    }

    fn note_field(&mut self, ui: &mut Ui, id: NodeId) {
        crate::app::syslook::field_row(ui, |ui| {
            caption(ui, "Notiz");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let some = gate(self.targets().iter().any(|&i| !self.s.map.nodes[i].note.trim().is_empty()), "Die Notiz ist noch leer. Zuerst etwas hineinschreiben, dann werden ihre Zeilen zur Liste.");
                let list = ui.gated(some, "Aufzählung", |ui| pane_menu(ui, tr("Aufzählung"))).inner.tip(tr("Zeilen der Notiz als Liste: Punkte, Zahlen, Buchstaben …"));
                popup(&list).show(|ui| {
                    for (style, label) in LISTS {
                        if ui.button(tr(label)).clicked() {
                            self.exec_sel("note.list", json!({"style": style}));
                            ui.close();
                        }
                    }
                });
            });
        });
        let mut note = self.s.map.nodes[id].note.clone();
        let r = ui.add(TextEdit::multiline(&mut note).desired_rows(4).desired_width(f32::INFINITY).hint_text(tr("Details, Quellen, Gedanken …")));
        if std::mem::take(&mut self.focus_note) {
            r.request_focus();
        }
        self.panel_snap(&r);
        if r.changed() {
            self.s.map.nodes[id].note.clone_from(&note);
            self.s.rec_typed("node.set", id, json!({"note": note}));
        }
    }

    fn link_field(&mut self, ui: &mut Ui, id: NodeId) {
        caption(ui, "Link");
        let mut link = self.s.map.nodes[id].link.clone().unwrap_or_default();
        let has = !link.is_empty();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let buttons = if has { 64.0 } else { 32.0 };
            let r = ui.add(TextEdit::singleline(&mut link).hint_text(tr("https://…")).desired_width(ui.available_width() - buttons));
            if std::mem::take(&mut self.focus_link) {
                r.request_focus();
            }
            self.panel_snap(&r);
            if r.changed() {
                self.s.map.nodes[id].link = (!link.trim().is_empty()).then(|| link.clone());
                self.s.rec_typed("node.set", id, json!({"link": link.trim()}));
            }
            // über denselben Weg wie in der Map: auch Punkte, Dateien und Adressen ohne https://
            if has && pane_toggle_icon(ui, false, Icon::Share).tip_icon(format!("{}: {link}", tr("Link öffnen"))).clicked() {
                let ctx = ui.ctx().clone();
                self.follow_link(&ctx, id);
            }
            if pane_toggle_icon(ui, self.link_pick.is_some(), Icon::Selection).tip_icon(format!("{}\n{}", tr("Ziel in der Map wählen"), tr("Danach den Punkt anklicken, zu dem der Link führen soll"))).clicked() {
                self.run("node.linkPick");
            }
        });
        if self.link_pick.is_some() {
            ui.small(tr("Ziel anklicken …"));
        } else if let Some(uid) = self.s.map.nodes[id].link.as_deref().and_then(|l| l.strip_prefix('#')) {
            let name = self.s.map.nodes.iter().find(|x| x.alive && x.uid == uid).map(|x| x.text.lines().next().unwrap_or("").to_string());
            ui.small(format!("→ {}", name.unwrap_or_else(|| tr("(fehlt)").into())));
        }
    }

    pub(super) fn format_section(&mut self, ui: &mut Ui, id: NodeId) {
        section(ui, "Format", Sec::open(), |ui| {
            self.font_rows(ui, id);
            self.fill_rows(ui, id);
            if self.s.map.depth(id) == 1 && self.s.map.style.layout.two_sided() {
                self.side_row(ui, id);
            }
        });
    }

    fn font_rows(&mut self, ui: &mut Ui, id: NodeId) {
        let n = self.s.map.nodes[id].clone();
        caption(ui, "Schrift");
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let depth = self.s.map.depth(id);
            let pt = crate::model::base_font_size(depth) * self.format_node().font_scale.unwrap_or(1.0);
            if let Some(pt) = crate::app::syslook::size_box(ui, id, pt, crate::app::syslook::Take::Leave) {
                self.exec_sel("node.font", json!({"size": pt}));
            }
            for (icon, tip, cmd) in [(Icon::Bold, "Fett", "node.bold"), (Icon::Italic, "Kursiv", "node.italic"), (Icon::Underline, "Unterstrichen", "node.underline")] {
                if pane_toggle_icon(ui, self.is_on(cmd), icon).tip_icon(tr(tip)).clicked() {
                    self.run(cmd);
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if pane_toggle_icon(ui, false, Icon::ClearFormat).tip_icon(tr("Größe, Farbe, kursiv und unterstrichen wieder wie im Design")).clicked() {
                    self.exec_sel_or("format.clearChar", "node.font", json!({"color": null, "scale": null, "italic": false, "underline": false}), gates::PLAIN);
                }
            });
        });
        ui.add_space(4.0);
        caption(ui, "Schriftfarbe");
        colors(ui, TEXT_COLORS.len() + 1, |ui| {
            for c in TEXT_COLORS {
                let col = parse_hex(c).unwrap_or(Color32::GRAY);
                if swatch(ui, col, n.text_color.as_deref() == Some(c), c).clicked() {
                    self.exec_sel("node.font", json!({"color": c}));
                }
            }
            self.color_wheel(ui, colors_ui::ColorTarget::Sel("node.font", "color"), n.text_color.as_deref(), &TEXT_COLORS, colors_ui::MenuOpts { auto: Some("Automatisch"), none: false });
        });
    }

    fn fill_rows(&mut self, ui: &mut Ui, id: NodeId) {
        let depth = self.s.map.depth(id);
        caption(ui, if depth >= 2 { "Markierung" } else { "Füllung" });
        colors(ui, MARKERS.len() + 1, |ui| {
            for (name, col) in MARKERS {
                let current = self.s.map.nodes[id].background.as_deref() == col;
                if swatch_value(ui, col, current, name).clicked() {
                    self.exec_sel("format.marker", json!({"color": col}));
                }
            }
            let cur = self.s.map.nodes[id].background.clone();
            let quick: Vec<&str> = MARKERS.iter().filter_map(|m| m.1).collect();
            self.color_wheel(ui, colors_ui::ColorTarget::Sel("format.marker", "color"), cur.as_deref(), &quick, colors_ui::MenuOpts { auto: Some("Wie das Design"), none: true });
        });
        if depth == 0 {
            return;
        }
        let branch = self.s.map.branch_of(id).unwrap_or(id);
        caption(ui, "Astfarbe");
        let palette = self.branch_choices();
        colors(ui, palette.len() + 3, |ui| {
            let mut pick = None;
            if swatch(ui, Color32::TRANSPARENT, self.s.map.nodes[branch].color.is_none(), "automatisch").clicked() {
                pick = Some(None);
            }
            if swatch_none(ui, theme::is_no_color(self.s.map.nodes[branch].color.as_deref())).clicked() {
                pick = Some(Some(theme::NO_COLOR.to_string()));
            }
            for c in palette {
                let hex = to_hex(c);
                let current = self.s.map.nodes[branch].color.as_deref().map(|s| s.eq_ignore_ascii_case(&hex)).unwrap_or(false);
                if swatch(ui, c, current, &hex).clicked() {
                    pick = Some(Some(hex));
                }
            }
            if let Some(color) = pick {
                self.exec_sel("format.branchColor", json!({"color": color}));
            }
            self.branch_wheel(ui, branch);
        });
    }

    fn side_row(&mut self, ui: &mut Ui, id: NodeId) {
        row(ui, trc("Ast", "Seite"), |ui| {
            let side = self.s.map.nodes[id].side;
            for (s, key, name, tip) in [(Side::Left, "left", "links", "Hauptast links vom zentralen Thema"), (Side::Right, "right", "rechts", "Hauptast rechts vom zentralen Thema")] {
                if pane_toggle(ui, side == s, tr(name)).tip(tr(tip)).clicked() {
                    // eine Seite haben nur Hauptäste
                    let main: Vec<NodeId> = self.targets().into_iter().filter(|&i| self.s.map.depth(i) == 1).collect();
                    self.exec_for(&main, "node.set", json!({"side": key}));
                }
            }
        });
    }
}
