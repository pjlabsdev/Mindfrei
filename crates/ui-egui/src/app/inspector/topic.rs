//! Abschnitt „Text und Notiz“ und die Seite eines Hauptasts.

use super::*;
use crate::app::syslook::{pane_choice, pane_menu, pane_toggle_icon, popup};
use crate::i18n::{tr, trc};
use egui::{TextEdit, Ui};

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
        section(ui, "Text und Notiz", sec, |ui| {
            // Text, Notiz und Link hat jeder Punkt für sich
            if self.targets().len() > 1 {
                let name = self.s.map.nodes[id].text.lines().next().unwrap_or("").to_string();
                ui.label(egui::RichText::new(crate::i18n::trf("Gilt nur für „{}“", &[&name])).size(12.0).weak());
                ui.add_space(4.0);
            }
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
        land(ui, &r, std::mem::take(&mut self.focus_note), 0.0);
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
            land(ui, &r, std::mem::take(&mut self.focus_link), 0.0);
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
            // auf einer anderen Seite steht deren Name dahinter
            let name = self.s.map.topic_by_uid(uid).and_then(|(page, t)| {
                let name = self.s.map.page(page)?.nodes[t].text.lines().next().unwrap_or("").to_string();
                Some(if page == self.s.map.page_index { name } else { format!("{name} ({})", self.s.map.page_titles().get(page)?) })
            });
            ui.small(format!("→ {}", name.unwrap_or_else(|| tr("(fehlt)").into())));
        }
    }

    pub(super) fn side_row(&mut self, ui: &mut Ui, id: NodeId) {
        row(ui, trc("Ast", "Seite"), |ui| {
            let side = self.s.map.nodes[id].side;
            for (s, key, name, tip) in [(Side::Left, "left", "links", "Hauptast links vom zentralen Thema"), (Side::Right, "right", "rechts", "Hauptast rechts vom zentralen Thema")] {
                if pane_choice(ui, side == s, tr(name)).tip(tr(tip)).clicked() {
                    // eine Seite haben nur Hauptäste
                    let main: Vec<NodeId> = self.targets().into_iter().filter(|&i| self.s.map.depth(i) == 1).collect();
                    self.exec_for(&main, "node.set", json!({"side": key}));
                }
            }
        });
    }
}
