//! Bereich links: Trefferliste der Suche.

use super::*;
use crate::app::icons::Icon;
use crate::app::ribbon::{small, Tok};
use crate::app::syslook::{pane_title, Tips as _};
use crate::i18n::{tr, tr_dyn, trf};
use egui::text::{LayoutJob, TextFormat};
use egui::{RichText, Sense, Ui};

/// So viele Fundstellen zeigt die Liste; mehr kostet nur Zeit und hilft beim Suchen nicht.
const MAX_ROWS: usize = 300;

/// „Auf anderen Seiten: 3“ über einer Liste, die nur die offene Seite zeigt; ein Klick führt hin.
pub(super) fn elsewhere(ui: &mut Ui, found: &[(usize, NodeId, usize)]) -> Option<(usize, NodeId)> {
    let &(page, id, _) = found.first()?;
    let n: usize = found.iter().map(|f| f.2).sum();
    let hit = ui.link(trf("Auf anderen Seiten: {}", &[&n])).tip(tr("Zur nächsten Seite damit")).clicked();
    ui.add_space(4.0);
    hit.then_some((page, id))
}

/// Woher eine Fundstelle stammt, wenn nicht aus dem Text des Punkts.
fn field_name(field: &str) -> Option<String> {
    Some(match field {
        "text" => return None,
        "note" => tr("Notiz").into(),
        "cell" => tr("Tabelle").into(),
        "comment" => tr("Kommentar").into(),
        "callout" => tr("Callout").into(),
        "summary" => tr("Zusammenfassung").into(),
        "arrow" => tr("Beziehung").into(),
        other => tr_dyn(other),
    })
}

pub(in crate::app) fn first_line(text: &str) -> String {
    let line = text.lines().next().unwrap_or_default();
    match line.char_indices().nth(40) {
        Some((i, _)) => format!("{}…", &line[..i]),
        None => line.to_string(),
    }
}

/// Anklickbarer Eintrag über die ganze Breite; der ausgewählte ist getönt.
pub(in crate::app) fn card(ui: &mut Ui, k: &Tok, on: bool, mut job: LayoutJob) -> egui::Response {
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
    /// Bereich links neben der Arbeitsfläche, solange die Suche ihn braucht.
    pub(in crate::app) fn review_panel(&mut self, root: &mut Ui) {
        let k = Tok::of(self.theme());
        let max = frame::pane_max(root, 260.0);
        side::Side::left("review", 260.0).range(200.0, max).show(root, self.results_open() || self.findings_open() || self.data.pane.is_some(), &k, |ui| {
            if self.data.pane.is_some() && !self.results_open() {
                self.data_pane(ui, &k);
            } else if self.results_open() || !self.findings_open() {
                self.results_list(ui, &k);
            } else {
                self.findings_list(ui, &k);
            }
        });
    }

    fn results_list(&mut self, ui: &mut Ui, k: &Tok) {
        let n = self.review.found.len();
        let closed = pane_title(ui, "Ergebnisse", (n > 0).then_some(n), "Suchergebnisse schließen", |ui, k| {
            if small(ui, k, Icon::Chevron, "", "Nächster Treffer", false, self.gate("find.next")).clicked() {
                self.next_hit();
            }
            if small(ui, k, Icon::Ribbon, "", "Voriger Treffer", false, self.gate("find.prev")).clicked() {
                self.prev_hit();
            }
        });
        if closed {
            self.review.results_closed = true;
        }
        ui.add_space(6.0);
        if self.every_page_box(ui) {
            // die Liste ist schon neu, die Zahl darüber erst im nächsten Bild
            ui.ctx().request_repaint();
        }
        let n = if self.review.found.is_empty() { 0 } else { n.max(1) };
        if n == 0 {
            ui.label(RichText::new(tr("Keine Treffer. Gesucht wird in Texten, Tabellen, Notizen, Callouts, Kommentaren und Tags.")).color(k.dim));
            return;
        }
        let mut pick = None;
        egui::ScrollArea::vertical().auto_shrink([false, false]).follow(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            let (here, pages) = (self.s.map.page_index, self.s.map.page_count());
            let titles = if pages > 1 && self.every_page { self.s.map.page_titles() } else { Vec::new() };
            let mut above = None;
            for h in self.review.found.iter().take(MAX_ROWS) {
                let Some((map, node)) = self.s.map.page(h.page).and_then(|m| Some((m, m.nodes.get(h.id).filter(|n| n.alive)?))) else { continue };
                // über den Treffern jeder Seite steht ihr Name
                if let Some(title) = titles.get(h.page).filter(|_| above != Some(h.page)) {
                    ui.add_space(if above.is_some() { 8.0 } else { 0.0 });
                    ui.label(RichText::new(tr_dyn(title)).size(12.0).strong().color(k.dim));
                    above = Some(h.page);
                }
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
                    None => node.parent.map(|p| first_line(&map.nodes[p].text)),
                };
                if let Some(p) = place {
                    job.append(&format!("\n{p}"), 0.0, dim);
                }
                if card(ui, k, (h.page, h.id) == (here, self.s.sel) && !self.no_topic(), job).means(|| trf("Treffer an Punkt {}", &[&h.id])).clicked() {
                    pick = Some((h.page, h.id));
                }
            }
            if n > MAX_ROWS {
                ui.label(RichText::new(trf("{} weitere Treffer", &[&(n - MAX_ROWS)])).color(k.dim));
            }
        });
        if let Some(to) = pick {
            self.hit_pos = self.review.stops.iter().position(|&s| s == to).map_or(0, |p| p + 1);
            self.go_to_page(to.0, to.1);
        }
    }
}
