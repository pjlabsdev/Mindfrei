//! Formatbereich rechts, aufgebaut wie „Form formatieren“ in Office: Titel, Reiter und Symbole der
//! Seiten, darunter aufklappbare Abschnitte. Der Reiter „Inhalt“ enthält Text, Aufgabe und Tags.

use super::icons::Icon;
use super::*;

mod arrow;
mod effects;
mod extras;
mod fill;
mod pages;
mod parts;
mod plan;
mod size;
mod text;
mod title_block;
mod together;
mod topic;

#[cfg(test)]
pub(super) use parts::open_all;
pub(super) use effects::{shadow_preset, GLOWS, SHADOWS};
pub(super) use pages::Page;
pub(super) use parts::land;
pub(super) use together::SharedDraft;
pub(super) use parts::line;
use parts::{caption, colors, number, pane_head, row, scroll, section, Sec, LABEL};

impl Mindfrei {
    pub(super) fn inspector(&mut self, ui: &mut egui::Ui) {
        // Schriftkopf-Werkzeuge offen (Klick auf den Schriftkopf): seine Eigenschaften zeigen
        if self.tb_tools {
            self.title_block_inspector(ui);
            return;
        }
        let id = self.s.sel;
        if self.no_topic() {
            let title = if self.picked_arrow().is_some() { "Beziehung formatieren" } else { Page::Fill.title() };
            if pane_head(ui, title, |_| {}) {
                self.show_panel = false;
            }
            scroll(ui, |ui| {
                self.arrow_section(ui);
                if self.picked_arrow().is_none() {
                    parts::empty(ui, "Nichts ausgewählt", "Einen Punkt oder eine Beziehung in der Map anklicken, um den Inhalt und das Aussehen hier zu ändern.");
                }
            });
            return;
        }
        // ein Befehl führt in ein Feld: seine Seite zeigen
        if self.focus_note || self.focus_link || self.focus_task || self.focus_tags {
            self.pane_page = Page::Content;
        }
        if self.pane_page == Page::Picture && self.s.map.nodes[id].image.is_none() {
            self.pane_page = Page::Fill;
        }
        let title = self.pane_page.title();
        let head = |ui: &mut egui::Ui| {
            self.pane_tabs(ui);
            if self.pane_page == Page::Content {
                self.topic_card(ui, id);
            } else if self.targets().len() > 1 {
                parts::note(ui, &crate::i18n::trf("{} Punkte ausgewählt", &[&self.targets().len()]));
            }
        };
        if pane_head(ui, title, head) {
            self.show_panel = false;
        }
        // jede Seite rollt für sich
        ui.push_id(self.pane_page as usize, |ui| scroll(ui, |ui| match self.pane_page {
            Page::Fill => self.fill_page(ui, id),
            Page::Effects => self.effects_page(ui, id),
            Page::Size => self.size_page(ui, id),
            Page::Picture => self.picture_page(ui, id),
            Page::Font => self.text_page(ui, id),
            Page::TextBox => self.text_box_page(ui),
            Page::Content => {
                self.arrow_section(ui);
                self.content_section(ui, id);
                self.task_section(ui, id);
                self.tags_section(ui, id);
                self.object_sections(ui, id);
                self.picture_section(ui, id);
                self.callout_section(ui, id);
                self.comments_section(ui, id);
            }
        }));
    }

    /// Welcher Punkt gemeint ist: Astfarbe, Text, Ebene und Zahl der Unterpunkte; bei mehreren ihre Zahl und Namen.
    fn topic_card(&self, ui: &mut egui::Ui, id: NodeId) {
        let k = ribbon::Tok::of(self.theme());
        let n = &self.s.map.nodes[id];
        let depth = self.s.map.depth(id);
        let kind = match depth {
            _ if n.free.is_some() => crate::i18n::tr("Freies Thema").to_string(),
            0 => crate::i18n::tr("Zentrales Thema").to_string(),
            1 => crate::i18n::tr("Hauptast").to_string(),
            _ => crate::i18n::trf("Ebene {}", &[&depth]),
        };
        let color = draw::branch_color(&self.s.map, self.theme(), id);
        let name = |id: NodeId| self.s.map.nodes[id].text.lines().next().unwrap_or("");
        let all = self.targets();
        if all.len() > 1 {
            let names: Vec<&str> = all.iter().map(|&i| name(i)).filter(|t| !t.is_empty()).take(20).collect();
            return parts::card(ui, &k, color, &crate::i18n::trf("{} Punkte ausgewählt", &[&all.len()]), &names.join(", "));
        }
        let sub = format!("{kind} · {}", crate::i18n::trf("Unterpunkte: {}", &[&n.children.len()]));
        parts::card(ui, &k, color, name(id), &sub);
    }

    pub(super) fn set_layout(&mut self, kind: LayoutKind) {
        if self.s.map.style.layout != kind {
            self.exec("style.set", json!({"layout": kind.id()}));
            self.fit_next = true;
        }
    }

    pub(super) fn depth_rel(&self, id: NodeId) -> usize {
        let base = self.view_root.map(|r| self.s.map.depth(r)).unwrap_or(0);
        self.s.map.depth(id).saturating_sub(base)
    }
}

pub(super) fn swatch(ui: &mut egui::Ui, c: Color32, selected: bool, tip: &str) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(20.0, 20.0), Sense::click());
    let p = ui.painter();
    if c == Color32::TRANSPARENT {
        // automatisch: Farbe aus dem Design
        p.circle_stroke(rect.center(), 8.0, Stroke::new(1.0, ui.visuals().weak_text_color()));
        p.text(rect.center(), egui::Align2::CENTER_CENTER, "A", egui::FontId::proportional(10.0), ui.visuals().weak_text_color());
    } else {
        p.circle_filled(rect.center(), 8.0, c);
        // feiner Rand, damit auch Weiß auf Weiß zu sehen ist
        p.circle_stroke(rect.center(), 8.0, Stroke::new(1.0, ui.visuals().weak_text_color().gamma_multiply(0.5)));
    }
    if selected {
        p.circle_stroke(rect.center(), 10.0, Stroke::new(2.0, ui.visuals().selection.stroke.color));
    }
    let name = crate::i18n::tr(tip);
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, selected, name));
    resp.tip_icon(name)
}

/// Feld „Keine Farbe“: weißer Kreis mit roter Diagonale.
pub(super) fn swatch_none(ui: &mut egui::Ui, selected: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(20.0, 20.0), Sense::click());
    let p = ui.painter();
    p.circle_filled(rect.center(), 8.0, Color32::WHITE);
    p.circle_stroke(rect.center(), 8.0, Stroke::new(1.0, ui.visuals().weak_text_color()));
    let d = vec2(5.6, 5.6);
    p.line_segment([rect.center() + vec2(-d.x, d.y), rect.center() + vec2(d.x, -d.y)], Stroke::new(1.6, Color32::from_rgb(0xd1, 0x34, 0x38)));
    if selected {
        p.circle_stroke(rect.center(), 10.0, Stroke::new(2.0, ui.visuals().selection.stroke.color));
    }
    let name = crate::i18n::tr("Keine Farbe");
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, selected, name));
    resp.tip_icon(name)
}

/// Farbfeld zu einem gespeicherten Wert: `None` automatisch, „none“ keine Farbe, sonst die Farbe.
pub(super) fn swatch_value(ui: &mut egui::Ui, value: Option<&str>, selected: bool, tip: &str) -> egui::Response {
    if theme::is_no_color(value) {
        return swatch_none(ui, selected);
    }
    let c = value.and_then(parse_hex).unwrap_or(Color32::TRANSPARENT);
    swatch(ui, c, selected, tip)
}

pub(super) fn sanitize(s: &str) -> String {
    let s: String = s
        .lines()
        .next()
        .unwrap_or("Mindmap")
        .chars()
        .map(|c| if c.is_alphanumeric() || " -_.".contains(c) { c } else { ' ' })
        .collect();
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if s.is_empty() {
        "Mindmap".into()
    } else {
        s.chars().take(60).collect()
    }
}

#[cfg(test)]
mod format_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod reach_tests;
