//! Wer dieselbe Mindmap offen hat und an welchem Punkt: Rahmen mit Namen auf der Arbeitsfläche, Namen in
//! der Statusleiste.

use super::*;
use crate::i18n::{tr, trf};
use egui::{RichText, Ui};
use mindfrei_core::merge::{Person, Spot};

/// So viele stehen mit Namen in der Statusleiste, weitere als Zahl.
const NAMED: usize = 3;
/// Höhe eines Namensschilds
const TAG: f32 = 17.0;

impl Mindfrei {
    /// Der eigene Punkt, wie ihn die anderen sehen.
    pub(super) fn spot(&self) -> Spot {
        let id = self.edit.as_ref().map(|e| e.id).or((!self.no_topic()).then_some(self.s.sel));
        let uid = id.and_then(|i| self.s.map.nodes.get(i)).map(|n| n.uid.clone()).unwrap_or_default();
        Spot { writing: self.edit.is_some() && !uid.is_empty(), uid }
    }

    /// Zeichnet um den Punkt jeder Person einen Rahmen in ihrer Farbe, darüber ihren Namen. Liegt der Punkt
    /// in einem zugeklappten Ast, steht der Rahmen um den nächsten sichtbaren darüber.
    pub(in crate::app) fn paint_people(&self, painter: &egui::Painter, rect: impl Fn(NodeId) -> Option<Rect>) {
        let m = &self.s.map;
        // so weit reichen die Schilder an einem Punkt schon
        let mut ends: Vec<(NodeId, f32)> = Vec::new();
        for p in self.people() {
            let mut at = mindfrei_core::slides::node_of(m, &p.spot.uid);
            while let Some(i) = at.filter(|&i| rect(i).is_none()) {
                at = m.nodes[i].parent;
            }
            let Some((i, r)) = at.and_then(|i| Some((i, rect(i)?.expand(6.0)))) else { continue };
            let color = draw::author_color(&p.name);
            let first = !ends.iter().any(|e| e.0 == i);
            if first {
                painter.rect_stroke(r, CornerRadius::same(9), Stroke::new(2.0, color), StrokeKind::Outside);
                ends.push((i, r.left()));
            }
            let Some(end) = ends.iter_mut().find(|e| e.0 == i) else { continue };
            let label = if p.spot.writing { trf("{} schreibt …", &[&p.name]) } else { p.name.clone() };
            let text = painter.layout_no_wrap(label, FontId::proportional(11.5), Color32::WHITE);
            let tag = Rect::from_min_size(pos2(end.1, r.top() - TAG - 2.0), vec2(text.size().x + 12.0, TAG));
            painter.rect_filled(tag, CornerRadius::same(4), color);
            painter.galley(pos2(tag.left() + 6.0, tag.center().y - text.size().y / 2.0), text, Color32::WHITE);
            end.1 = tag.right() + 3.0;
        }
    }

    /// „Anna schreibt gerade an „Budget““
    pub(super) fn where_is(&self, p: &Person) -> String {
        let find = |m: &Map| mindfrei_core::slides::node_of(m, &p.spot.uid).map(|i| m.nodes[i].text.lines().next().unwrap_or_default().chars().take(60).collect::<String>());
        match find(&self.s.map).or_else(|| self.s.map.pages.iter().find_map(|x| find(&x.map))) {
            Some(t) if p.spot.writing => trf("{} schreibt gerade an „{}“", &[&p.name, &t]),
            Some(t) => trf("{} ist gerade bei „{}“", &[&p.name, &t]),
            None => trf("{} hat diese Mindmap offen", &[&p.name]),
        }
    }

    /// Statusleiste: wer noch da ist. Ein Klick führt zum Punkt der Person.
    pub(in crate::app) fn people_status(&mut self, ui: &mut Ui, k: &ribbon::Tok) {
        let people = self.people();
        if people.is_empty() {
            return;
        }
        let wide = ui.available_width() > 860.0;
        let mut go = None;
        for p in people.iter().take(NAMED) {
            let name = wide.then(|| ui.painter().layout_no_wrap(p.name.chars().take(24).collect(), FontId::proportional(12.5), k.dim));
            let (r, resp) = ui.allocate_exact_size(vec2(22.0 + name.as_ref().map_or(0.0, |g| g.size().x + 6.0), 20.0), Sense::click());
            if resp.hovered() {
                ui.painter().rect_filled(r, 3.0, k.hover);
            }
            review_ui::paint_face(ui.painter(), pos2(r.left() + 11.0, r.center().y), 16.0, &p.name);
            if let Some(g) = name {
                ui.painter().galley(pos2(r.left() + 22.0, r.center().y - g.size().y / 2.0), g, k.dim);
            }
            let mut tip = self.where_is(p);
            if !p.spot.uid.is_empty() {
                tip = format!("{tip}\n{}", tr("Klicken zeigt den Punkt"));
            }
            if resp.tip(tip).means(|| "Person in der Statusleiste".into()).clicked() {
                go = Some(p.spot.uid.clone());
            }
        }
        if people.len() > NAMED {
            let rest: Vec<String> = people[NAMED..].iter().map(|p| self.where_is(p)).collect();
            ui.add(egui::Label::new(RichText::new(format!("+{}", rest.len())).size(12.5).color(k.dim)).selectable(false)).tip(rest.join("\n"));
        }
        ui.add_space(8.0);
        if let Some(uid) = go.filter(|u| !u.is_empty()) {
            if !self.jump_to_uid(&uid) {
                self.status = tr("Dieser Punkt ist hier noch nicht angekommen").into();
            }
        }
    }

    /// Ohne AutoSpeichern warten die anderen auf jedes Speichern: Das sagt die Statusleiste, solange jemand da ist.
    pub(in crate::app) fn others_wait(&self) -> bool {
        !self.autosave && !self.s.read_only && self.s.path.is_some() && !self.watch.is_alone()
    }
}
