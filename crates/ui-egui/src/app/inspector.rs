//! Seitenleiste mit den Eigenschaften des gewählten Punkts, aufgebaut wie die Aufgabenbereiche
//! in Office: fester Kopf, darunter aufklappbare Abschnitte.

use super::icons::Icon;
use super::*;

mod arrow;
mod extras;
mod parts;
mod plan;
mod title_block;
mod topic;

#[cfg(test)]
pub(super) use parts::open_all;
pub(super) use parts::land;
use parts::{caption, colors, number, pane_head, row, scroll, section, Sec};

impl Mindfrei {
    pub(super) fn inspector(&mut self, ui: &mut egui::Ui) {
        // Schriftkopf-Werkzeuge offen (Klick auf den Schriftkopf): seine Eigenschaften zeigen
        if self.tb_tools {
            self.title_block_inspector(ui);
            return;
        }
        let id = self.s.sel;
        let none = self.no_topic();
        let card = |app: &Self, ui: &mut egui::Ui| {
            if !none {
                app.topic_card(ui, id);
            }
        };
        if pane_head(ui, "Eigenschaften", |ui| card(self, ui)) {
            self.show_panel = false;
        }
        scroll(ui, |ui| {
            self.arrow_section(ui);
            if none {
                if self.picked_arrow().is_none() {
                    parts::empty(ui, "Nichts ausgewählt", "Einen Punkt oder eine Beziehung in der Map anklicken, um den Inhalt und das Aussehen hier zu ändern.");
                }
                return;
            }
            self.content_section(ui, id);
            self.task_section(ui, id);
            self.format_section(ui, id);
            self.tags_section(ui, id);
            self.object_sections(ui, id);
            self.picture_section(ui, id);
            self.callout_section(ui, id);
            self.comments_section(ui, id);
        });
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
mod tests;
#[cfg(test)]
mod reach_tests;
