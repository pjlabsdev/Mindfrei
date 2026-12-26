//! Überarbeitungsbereich links neben der Arbeitsfläche: alle Änderungen der Seite als Karten.

use super::card::face;
use super::changes::kind_name;
use super::*;
use crate::app::icons::Icon;
use crate::app::ribbon::{small, small_menu, Tok};
use crate::app::syslook::{pane_title, popup, Tips as _};
use crate::i18n::{tr, tr_dyn, trf};
use egui::text::{LayoutJob, TextFormat};
use egui::{Label, RichText, Sense, Ui};
use mindfrei_core::track::{field_label, merged, Entry, Kind, Origin, Verdict, MARKUPS};

/// So viele Karten zeigt die Liste; der Rest steht als Zahl darunter.
const MOST: usize = 200;
/// Längere Texte zeigt die Karte nur bis hierher
const CLIP: usize = 240;

enum Act {
    Pick(NodeId, usize),
    Decide(NodeId, usize, Verdict),
}

fn clip(s: &str) -> String {
    match s.char_indices().nth(CLIP) {
        Some((i, _)) => format!("{}…", &s[..i]),
        None => s.to_string(),
    }
}

/// Wert eines Felds zum Lesen; `None`, wenn er dafür nicht taugt (Bilder, Tabellen).
fn readable(v: &serde_json::Value) -> Option<String> {
    match v {
        serde_json::Value::Null => Some(String::new()),
        serde_json::Value::String(s) if !s.starts_with("data:") && s.len() < 400 => Some(s.clone()),
        serde_json::Value::Bool(_) | serde_json::Value::Number(_) => Some(v.to_string()),
        _ => None,
    }
}

impl Mindfrei {
    pub(in crate::app) fn changes_panel(&mut self, root: &mut Ui) {
        let k = Tok::of(self.theme());
        let max = frame::pane_max(root, 280.0);
        side::Side::left("changes", 280.0).range(220.0, max).show(root, self.review.changes, &k, |ui| self.changes_list(ui, &k));
    }

    fn changes_list(&mut self, ui: &mut Ui, k: &Tok) {
        let list = self.s.map.changes();
        let closed = pane_title(ui, "Überarbeitungen", (!list.is_empty()).then_some(list.len()), "Überarbeitungsbereich schließen", |ui, k| {
            let b = small_menu(ui, k, Icon::Markup, "", "Wie viel von den Änderungen zu sehen ist", self.review.markup != Markup::All, self.gate("menu.markup"));
            popup(&b).show(|ui| self.markup_choices(ui));
        });
        if closed {
            self.review.changes = false;
        }
        ui.add_space(6.0);
        let elsewhere = self.s.map.changes_elsewhere();
        if elsewhere > 0 {
            ui.label(RichText::new(trf("Auf anderen Seiten: {}", &[&elsewhere])).color(k.dim));
            ui.add_space(4.0);
        }
        if list.is_empty() {
            ui.label(RichText::new(tr(if self.s.map.tracking() { "Noch keine Änderungen. Ab jetzt steht hier jede Änderung an einem Punkt." } else { "Es gibt keine offenen Änderungen." })).color(k.dim));
            if !self.s.map.tracking() {
                ui.add_space(6.0);
                if syslook::pane_button(ui, Icon::TrackChanges, tr("Änderungen nachverfolgen")).clicked() {
                    self.run("track.set");
                }
            }
            return;
        }
        let picked = self.picked_change(&list);
        // die gewählte Karte ist immer dabei
        let from = picked.map_or(0, |p| p.saturating_sub(MOST - 1));
        let mut act = None;
        let scroll = std::mem::take(&mut self.review.scroll_change);
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            if from > 0 {
                ui.label(RichText::new(trf("{} weitere Änderungen", &[&from])).color(k.dim));
            }
            for (i, e) in list.iter().enumerate().skip(from).take(MOST) {
                let on = picked == Some(i);
                let r = self.change_card(ui, k, e, on, &mut act);
                if on && scroll {
                    ui.scroll_to_rect_animation(r, None, egui::style::ScrollAnimation::none());
                }
            }
            let rest = list.len().saturating_sub(from + MOST);
            if rest > 0 {
                ui.label(RichText::new(trf("{} weitere Änderungen", &[&rest])).color(k.dim));
            }
        });
        match act {
            Some(Act::Pick(id, index)) => self.show_change(id, index),
            Some(Act::Decide(id, index, v)) => self.decide_entry(id, index, v),
            None => {}
        }
    }

    /// Einträge des Menüs „Einfaches Markup, Alle Markups …“.
    pub(in crate::app) fn markup_choices(&mut self, ui: &mut Ui) {
        for (m, name) in MARKUPS {
            if ui.selectable_label(self.review.markup == m, tr(name)).clicked() {
                self.run(&format!("track.markup.{}", m.id()));
                ui.close();
            }
        }
    }

    fn change_card(&self, ui: &mut Ui, k: &Tok, e: &Entry, on: bool, act: &mut Option<Act>) -> Rect {
        let c = &e.change;
        let look = egui::UiBuilder::new().id_salt(("pj_change", e.id, e.index)).sense(Sense::click());
        let r = ui.scope_builder(look, |ui| {
            let hot = ui.response().contains_pointer();
            let (fill, edge) = if on { (k.card, k.accent) } else if hot { (k.hover, k.input_border) } else { (k.card, k.border) };
            egui::Frame::new().fill(fill).stroke(Stroke::new(1.0, edge)).corner_radius(6).inner_margin(egui::Margin::symmetric(10, 8)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = 3.0;
                ui.horizontal_top(|ui| {
                    face(ui, &c.author, 24.0);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 1.0;
                        ui.allocate_ui_with_layout(vec2(ui.available_width(), 24.0), egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 2.0;
                            for (icon, tip, v) in [(Icon::ChangeReject, "Änderung ablehnen", Verdict::Reject), (Icon::ChangeAccept, "Änderung annehmen", Verdict::Accept)] {
                                if small(ui, k, icon, "", tip, false, syslook::gate(!self.s.map.nodes[e.id].locked(), gates::LOCKED)).clicked() {
                                    *act = Some(Act::Decide(e.id, e.index, v));
                                }
                            }
                            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                                ui.add(Label::new(RichText::new(&c.author).font(FontId::new(13.0, draw::ui_bold())).color(k.text)).truncate().selectable(false));
                            });
                        });
                        ui.add(Label::new(RichText::new(crate::i18n::date(&c.date)).size(11.5).color(k.dim)).truncate().selectable(false));
                    });
                });
                let mut job = self.change_job(k, e);
                job.wrap.max_width = ui.available_width();
                ui.add(Label::new(job).wrap().selectable(false));
            });
        });
        let resp = r.response.means(|| trf("Änderung an Punkt {}", &[&e.id]));
        if resp.clicked() && act.is_none() {
            *act = Some(Act::Pick(e.id, e.index));
        }
        resp.rect
    }

    /// Was geschah und womit: alter Text durchgestrichen, neuer unterstrichen.
    fn change_job(&self, k: &Tok, e: &Entry) -> LayoutJob {
        let c = &e.change;
        let n = &self.s.map.nodes[e.id];
        let ink = { let a = draw::author_color(&c.author); if k.text.r() > 128 { draw::mix(a, Color32::WHITE, 0.45) } else { a } };
        let plain = TextFormat { font_id: FontId::proportional(13.0), color: k.text, ..Default::default() };
        let dim = TextFormat { font_id: FontId::proportional(11.5), color: k.dim, ..Default::default() };
        let new = TextFormat { color: ink, underline: Stroke::new(1.0, ink), ..plain.clone() };
        let old = TextFormat { color: ink, strikethrough: Stroke::new(1.0, ink), ..plain.clone() };
        let mut job = LayoutJob::default();
        let mut head = tr(kind_name(c.kind)).to_string();
        if c.kind == Kind::Content {
            head = format!("{head}: {}", tr_dyn(field_label(&c.field)));
        }
        job.append(&format!("{head}\n"), 0.0, dim.clone());
        let mut both = |a: &str, b: &str| {
            let m = merged(&clip(a), &clip(b));
            let mut at = 0;
            for (o, len) in &m.parts {
                let f = match o {
                    Origin::Both => &plain,
                    Origin::Old => &old,
                    Origin::New => &new,
                };
                job.append(&m.text[at..at + len], 0.0, f.clone());
                at += len;
            }
        };
        let own = if n.text.trim().is_empty() { tr("(ohne Text)").to_string() } else { clip(&n.text) };
        match c.kind {
            Kind::Insert => both("", &own),
            Kind::Delete => both(&own, ""),
            Kind::Text => both(c.old_text().unwrap_or_default(), &n.text),
            Kind::Move | Kind::Format | Kind::Content => both(&own, &own),
        }
        let mut more = Vec::new();
        match c.kind {
            Kind::Insert | Kind::Delete if e.below > 0 => more.push(trf("dazu Punkte darunter: {}", &[&e.below])),
            Kind::Move => more.extend(c.old.get("from").and_then(|v| v.as_str()).map(|f| trf("vorher unter „{}“", &[&pane::first_line(f)]))),
            Kind::Format => {
                let mut names: Vec<String> = c.old.keys().map(|f| tr_dyn(field_label(f))).collect();
                names.dedup();
                more.push(names.join(", "));
            }
            Kind::Content => more.extend(c.old.iter().filter_map(|(f, was)| {
                let (was, now) = (readable(was)?, readable(&n.tracked_value(f))?);
                let show = |s: &str| if s.trim().is_empty() { "–".to_string() } else { trf("„{}“", &[&pane::first_line(s)]) };
                Some(format!("{} → {}", show(&was), show(&now)))
            })),
            _ => {}
        }
        for m in more.iter().filter(|m| !m.is_empty()) {
            job.append(&format!("\n{m}"), 0.0, dim.clone());
        }
        job
    }
}
