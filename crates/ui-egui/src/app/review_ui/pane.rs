//! Bereich links: Trefferliste der Suche oder alle Kommentare.

use super::*;
use crate::app::icons::Icon;
use crate::app::ribbon::Tok;
use crate::app::syslook::{pane_button, pane_button_if};
use crate::i18n::{tr, tr_dyn, trf};
use egui::text::{LayoutJob, TextFormat};
use egui::{RichText, Sense, Ui};

/// So viele Fundstellen zeigt die Liste; mehr kostet nur Zeit und hilft beim Suchen nicht.
const MAX_ROWS: usize = 300;

/// Woher eine Fundstelle stammt, wenn nicht aus dem Text des Punkts.
fn field_name(field: &str) -> Option<String> {
    Some(match field {
        "text" => return None,
        "note" => tr("Notiz").into(),
        "cell" => tr("Tabelle").into(),
        "comment" => tr("Kommentar").into(),
        "callout" => tr("Callout").into(),
        other => tr_dyn(other),
    })
}

fn first_line(text: &str) -> String {
    let line = text.lines().next().unwrap_or_default();
    match line.char_indices().nth(40) {
        Some((i, _)) => format!("{}…", &line[..i]),
        None => line.to_string(),
    }
}

/// Anklickbarer Eintrag über die ganze Breite; der ausgewählte ist getönt.
fn card(ui: &mut Ui, k: &Tok, on: bool, mut job: LayoutJob) -> egui::Response {
    let w = ui.available_width();
    job.wrap.max_width = w - 16.0;
    let text = ui.painter().layout_job(job);
    let (r, resp) = ui.allocate_exact_size(vec2(w, text.size().y + 12.0), Sense::click());
    let fill = if on { k.accent_soft } else if resp.hovered() { k.hover } else { Color32::TRANSPARENT };
    ui.painter().rect_filled(r, 6.0, fill);
    ui.painter().galley(r.min + vec2(8.0, 6.0), text, k.text);
    resp
}

impl Mindfrei {
    /// Bereich links neben der Arbeitsfläche, falls Suche oder Kommentare ihn brauchen.
    pub(in crate::app) fn review_panel(&mut self, root: &mut Ui) {
        let Some(what) = self.review_pane() else { return };
        let k = Tok::of(self.theme());
        egui::Panel::left("review")
            .default_size(260.0)
            .show_separator_line(false)
            .frame(egui::Frame::new().fill(k.window).inner_margin(egui::Margin { left: 8, right: 6, top: 0, bottom: 4 }))
            .show(root, |ui| {
                egui::Frame::new().fill(k.card).stroke(Stroke::new(1.0, k.border)).corner_radius(10).inner_margin(egui::Margin::same(12)).show(ui, |ui| {
                    ui.set_min_height(ui.available_height());
                    match what {
                        Pane::Results => self.results_list(ui, &k),
                        Pane::Comments => self.comments_list(ui, &k),
                    }
                });
            });
    }

    fn results_list(&mut self, ui: &mut Ui, k: &Tok) {
        let n = self.review.found.len();
        ui.horizontal(|ui| {
            ui.label(RichText::new(tr("Suchergebnisse")).strong().size(15.0));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if pane_button(ui, Icon::Close, "").tip_icon(tr("Suchergebnisse schließen")).clicked() {
                    self.review.results_closed = true;
                }
                if pane_button_if(ui, n > 0, Icon::Chevron, "").tip_icon(tr("Nächster Treffer")).clicked() {
                    self.next_hit();
                }
                if pane_button_if(ui, n > 0, Icon::Ribbon, "").tip_icon(tr("Voriger Treffer")).clicked() {
                    self.prev_hit();
                }
            });
        });
        ui.add_space(6.0);
        if n == 0 {
            ui.label(RichText::new(tr("Keine Treffer. Gesucht wird in Texten, Tabellen, Notizen, Callouts, Kommentaren und Tags.")).color(k.dim));
            return;
        }
        let mut pick = None;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            for h in self.review.found.iter().take(MAX_ROWS) {
                let Some(node) = self.s.map.nodes.get(h.id).filter(|n| n.alive) else { continue };
                let plain = TextFormat { font_id: FontId::proportional(13.0), color: k.text, ..Default::default() };
                let mark = TextFormat { font_id: FontId::new(13.0, draw::ui_bold()), color: k.accent, ..Default::default() };
                let dim = TextFormat { font_id: FontId::proportional(11.5), color: k.dim, ..Default::default() };
                let mut job = LayoutJob::default();
                job.append(&h.before, 0.0, plain.clone());
                job.append(&h.found, 0.0, mark);
                job.append(&h.after, 0.0, plain);
                // darunter, wo es steht: im Text der Elternpunkt, sonst der Punkt selbst
                let place = match field_name(&h.field) {
                    Some(name) => Some(format!("{name} · {}", first_line(&node.text))),
                    None => node.parent.map(|p| first_line(&self.s.map.nodes[p].text)),
                };
                if let Some(p) = place {
                    job.append(&format!("\n{p}"), 0.0, dim);
                }
                if card(ui, k, h.id == self.s.sel && !self.nothing_selected(), job).clicked() {
                    pick = Some(h.id);
                }
            }
            if n > MAX_ROWS {
                ui.label(RichText::new(trf("{} weitere Treffer", &[&(n - MAX_ROWS)])).color(k.dim));
            }
        });
        if let Some(id) = pick {
            self.hit_pos = self.hits.iter().position(|&h| h == id).map_or(0, |p| p + 1);
            self.go_to(id);
        }
    }

    fn comments_list(&mut self, ui: &mut Ui, k: &Tok) {
        let list = self.s.map.all_comments();
        ui.horizontal(|ui| {
            ui.label(RichText::new(tr("Kommentare")).strong().size(15.0));
            ui.label(RichText::new(list.len().to_string()).color(k.dim));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if pane_button(ui, Icon::Close, "").tip_icon(tr("Kommentare schließen")).clicked() {
                    self.review.comments = false;
                }
                if pane_button(ui, Icon::Comment, "").tip_icon(tr("Neuer Kommentar am ausgewählten Punkt")).clicked() {
                    self.run("node.commentEdit");
                }
            });
        });
        ui.add_space(6.0);
        if list.is_empty() {
            ui.label(RichText::new(tr("Die Map hat keine Kommentare.")).color(k.dim));
            return;
        }
        let current = self.current_comment();
        let mut pick = None;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            for c in &list {
                let dim = TextFormat { font_id: FontId::proportional(11.5), color: k.dim, ..Default::default() };
                let mut job = LayoutJob::default();
                job.append(&c.author, 0.0, TextFormat { font_id: FontId::new(12.0, draw::ui_bold()), color: k.text, ..Default::default() });
                job.append(&format!("  {}\n", c.date), 0.0, dim.clone());
                job.append(&c.text, 0.0, TextFormat { font_id: FontId::proportional(13.0), color: k.text, ..Default::default() });
                job.append(&format!("\n{}", first_line(&self.s.map.nodes[c.id].text)), 0.0, dim);
                if card(ui, k, current == Some((c.id, c.index)), job).clicked() {
                    pick = Some((c.id, c.index));
                }
            }
        });
        if let Some(c) = pick {
            self.show_comment(c);
        }
    }
}
