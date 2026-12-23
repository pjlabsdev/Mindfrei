//! Abschnitte, die nur erscheinen, wenn der Punkt etwas davon hat (Symbole, Umrandung …),
//! sowie Bild, Callout und Kommentare.

use super::*;
use crate::app::syslook::{pane_button, pane_button_if};
use crate::i18n::tr;
use egui::{RichText, TextEdit, Ui};

/// Vorschläge für die Farbe einer Umrandung
const BOUNDARIES: [&str; 6] = ["#9ad7d3", "#f6c3c3", "#fbe29a", "#bfe3c8", "#c6d9f5", "#dccbf3"];

impl Mindfrei {
    pub(super) fn first_line(&self, id: NodeId) -> &str {
        self.s.map.nodes[id].text.lines().next().unwrap_or("")
    }

    /// Symbole, Zusammenfassung, Umrandung, Beziehungen und freies Thema, soweit vorhanden.
    pub(super) fn object_sections(&mut self, ui: &mut Ui, id: NodeId) {
        let k = ribbon::Tok::of(self.theme());
        let n = self.s.map.nodes[id].clone();
        if !n.icons.is_empty() {
            section(ui, "Symbole", Sec { hint: n.icons.len().to_string(), ..Sec::open() }, |ui| {
                ui.horizontal_wrapped(|ui| {
                    for ic in &n.icons {
                        let (r, resp) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::click());
                        if resp.hovered() {
                            ui.painter().rect_filled(r, 4.0, k.hover);
                        }
                        draw::paint_icon(&mut draw::EguiPen { painter: ui.painter() }, ic, r.center(), 17.0);
                        if resp.tip_icon(format!("{} – Klick entfernt", ribbon::icon_label(ic))).clicked() {
                            let with: Vec<NodeId> = self.targets().into_iter().filter(|&i| self.s.map.nodes[i].icons.contains(ic)).collect();
                            self.exec_for(&with, "node.icon", json!({"icon": ic}));
                        }
                    }
                });
            });
        }
        if let Some(sm) = n.summary.clone() {
            section(ui, "Zusammenfassung", Sec::open(), |ui| {
                let mut t = sm;
                let r = ui.add(TextEdit::multiline(&mut t).desired_rows(1).desired_width(f32::INFINITY));
                self.panel_snap(&r);
                if r.changed() {
                    self.s.rec_typed("node.summary", id, json!({"text": t}));
                    self.s.map.nodes[id].summary = Some(t);
                    self.s.dirty = true;
                }
                self.label_format_row(ui, mindfrei_core::textfmt::summary(&n), json!({"part": "summary", "id": id}));
            });
        }
        if n.boundary.is_some() {
            section(ui, "Umrandung", Sec::open(), |ui| self.boundary_rows(ui, id, n.boundary.as_deref()));
        }
        let rel: Vec<usize> = (0..self.s.map.arrows.len()).filter(|&i| self.s.map.arrows[i].from == id || self.s.map.arrows[i].to == id).collect();
        if !rel.is_empty() {
            section(ui, "Beziehungen", Sec { hint: rel.len().to_string(), ..Sec::open() }, |ui| {
                for i in rel {
                    let a = &self.s.map.arrows[i];
                    let (arrow, other) = if a.from == id { ("→", a.to) } else { ("←", a.from) };
                    let label = if a.label.is_empty() { String::new() } else { format!(" ({})", a.label) };
                    let txt = format!("{arrow} {}{label}", self.first_line(other));
                    if ui.selectable_label(self.sel_arrow == Some(i), txt).clicked() {
                        self.sel_arrow = Some(i);
                    }
                }
            });
        }
        if n.free.is_some() {
            section(ui, "Freies Thema", Sec::open(), |ui| {
                if pane_button(ui, Icon::MainBranch, tr("An das zentrale Thema anhängen")).tip(tr("Freies Thema wird zum Hauptast")).clicked() {
                    self.run("node.attach");
                }
            });
        }
    }

    fn boundary_rows(&mut self, ui: &mut Ui, id: NodeId, current: Option<&str>) {
        let framed: Vec<NodeId> = self.targets().into_iter().filter(|&i| self.s.map.nodes[i].boundary.is_some()).collect();
        colors(ui, BOUNDARIES.len() + 1, |ui| {
            for c in BOUNDARIES {
                let col = parse_hex(c).unwrap_or(Color32::GRAY);
                if swatch(ui, col, current == Some(c), c).clicked() {
                    self.exec_for(&framed, "node.boundary", json!({"color": c}));
                }
            }
            self.color_wheel(ui, colors_ui::ColorTarget::Exec("node.boundary", "color", json!({"id": id})), current, &BOUNDARIES, Default::default());
        });
        if pane_button(ui, Icon::Delete, tr("Entfernen")).tip(tr("Umrandung entfernen; die Punkte bleiben")).clicked() {
            self.exec_for(&framed, "node.boundary", json!({"color": null}));
        }
    }

    pub(super) fn picture_section(&mut self, ui: &mut Ui, id: NodeId) {
        let image = self.s.map.nodes[id].image.clone();
        section(ui, "Bild", Sec::filled(image.is_some()), |ui| {
            if let Some(img) = &image {
                ui.small(image_ui::image_label(img));
            }
            ui.horizontal_wrapped(|ui| {
                if pane_button(ui, Icon::Image, tr("Bild wählen …")).tip(tr("Bilddatei auswählen und in den Punkt einfügen")).clicked() {
                    self.run("node.imagePick");
                }
                if image.is_some() && pane_button(ui, Icon::Delete, tr("Entfernen")).tip(tr("Bild vom Punkt entfernen")).clicked() {
                    let with: Vec<NodeId> = self.targets().into_iter().filter(|&i| self.s.map.nodes[i].image.is_some()).collect();
                    self.exec_for(&with, "node.image", json!({"file": null}));
                }
            });
            caption(ui, "Tipp: Bilddatei einfach auf einen Punkt ziehen.");
        });
    }

    pub(super) fn callout_section(&mut self, ui: &mut Ui, id: NodeId) {
        let n = self.s.map.nodes[id].clone();
        let mut co = n.callout.clone().unwrap_or_default();
        let hint = co.lines().next().unwrap_or("").to_string();
        section(ui, "Callout", Sec { hint, ..Sec::filled(n.callout.is_some()) }, |ui| {
            let r = ui.add(TextEdit::multiline(&mut co).desired_rows(1).hint_text(tr("Sprechblase am Punkt")).desired_width(f32::INFINITY));
            self.panel_snap(&r);
            if r.changed() {
                self.s.rec_typed("node.callout", id, json!({"text": co}));
                self.s.map.nodes[id].callout = if co.trim().is_empty() { None } else { Some(co) };
                self.s.dirty = true;
            }
            if n.callout.is_some() {
                self.label_format_row(ui, mindfrei_core::textfmt::callout(&n), json!({"part": "callout", "id": id}));
            }
        });
    }

    pub(super) fn comments_section(&mut self, ui: &mut Ui, id: NodeId) {
        let list = self.s.map.nodes[id].comments();
        let focus = std::mem::take(&mut self.focus_comment);
        let hint = if list.is_empty() { String::new() } else { list.len().to_string() };
        let sec = Sec { reveal: focus, hint, ..Sec::filled(!list.is_empty() || !self.comment_draft.is_empty()) };
        section(ui, "Kommentare", sec, |ui| {
            let k = ribbon::Tok::of(self.theme());
            for (i, (author, date, text)) in list.into_iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(author).font(FontId::new(12.0, draw::ui_bold())));
                    ui.label(RichText::new(date).size(12.0).color(k.dim));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ribbon::small(ui, &k, Icon::Close, "", "Kommentar löschen", false, true).clicked() {
                            self.exec("node.commentRemove", json!({"id": id, "index": i}));
                        }
                    });
                });
                ui.label(text);
                ui.add_space(4.0);
            }
            let r = ui.add(TextEdit::multiline(&mut self.comment_draft).desired_rows(2).hint_text(tr("Kommentar schreiben …")).desired_width(f32::INFINITY));
            if focus {
                r.request_focus();
            }
            row(ui, tr("Name"), |ui| ui.add(TextEdit::singleline(&mut self.author).desired_width(ui.available_width())));
            let written = gate(!self.comment_draft.trim().is_empty(), "Zuerst den Kommentar schreiben");
            if pane_button_if(ui, written, Icon::Comment, tr("Hinzufügen"), tr("Kommentar mit Name und Datum an den Punkt hängen")).clicked() {
                let text = std::mem::take(&mut self.comment_draft);
                let author = if self.author.trim().is_empty() { tr("Ich").to_string() } else { self.author.clone() };
                self.exec("node.comment", json!({"id": id, "text": text, "author": author}));
            }
        });
    }
}
