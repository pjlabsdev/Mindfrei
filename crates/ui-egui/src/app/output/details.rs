//! „Notizen und Details“ auf Papier: Was auf der Map nur als Symbol steht, im Wortlaut.

use super::*;
use egui::Ui;

/// Breite des Texts höchstens; auf Bildern wären die Zeilen sonst zu lang.
const TEXT_WIDTH: f32 = 860.0;
const LABEL_WIDTH: f32 = 110.0;

impl Mindfrei {
    /// Zeichnet je Punkt mit Notiz, Kommentar, Link oder Anhang einen Abschnitt und meldet jede
    /// Textzeile als mögliche Stelle für den Seitenwechsel.
    pub(super) fn details_sheet(&mut self, ui: &mut Ui) {
        use crate::i18n::{tr, tr_dyn};
        let (ink, dim) = (Color32::from_gray(35), Color32::from_gray(105));
        let bold = draw::ui_bold();
        let at = ui.max_rect().min + vec2(4.0, 4.0);
        let width = (ui.max_rect().width() - 8.0).clamp(LABEL_WIDTH + 80.0, TEXT_WIDTH);
        let p = ui.painter().clone();
        let map = &self.s.map;
        let mut y = at.y;
        let (mut breaks, mut spots) = (vec![y], Vec::new());
        let title = map.nodes[map.root].text.replace('\n', " ");
        let g = p.layout(format!("{title} – {}", tr("Notizen und Details")), FontId::new(20.0, bold.clone()), ink, width);
        y += g.size().y + 14.0;
        p.galley(pos2(at.x, breaks[0]), g, ink);
        // Eingeklapptes gehört dazu: der Zustand ist hier nicht zu sehen
        for id in map.preorder() {
            let n = &map.nodes[id];
            if !export::has_details(n) {
                continue;
            }
            breaks.push(y);
            // Weg vom Hauptast zum Punkt
            let mut path = Vec::new();
            let mut up = n.parent;
            while let Some(i) = up.filter(|&i| i != map.root) {
                path.push(map.nodes[i].text.replace('\n', " "));
                up = map.nodes[i].parent;
            }
            if !path.is_empty() {
                path.reverse();
                let g = p.layout(path.join(" › "), FontId::proportional(11.5), dim, width);
                let h = g.size().y;
                p.galley(pos2(at.x, y), g, dim);
                y += h + 1.0;
            }
            let g = p.layout(n.text.replace('\n', " "), FontId::new(15.0, bold.clone()), ink, width);
            let h = g.size().y;
            if n.link.is_none() {
                spots.push((id, Rect::from_min_size(pos2(at.x, y), g.size())));
            }
            p.galley(pos2(at.x, y), g, ink);
            y += h + 5.0;
            for (k, (label, text)) in export::details(n).into_iter().enumerate() {
                // Daten so, wie die Sprache sie schreibt
                let text = if label == "Aufgabe" { text.split(" · ").map(crate::i18n::date).collect::<Vec<_>>().join(" · ") } else { text };
                // Namen eigener Attribute bleiben, wie sie sind
                let known = ["Notiz", "Link", "Aufgabe", "Tags", "Kommentar", "Anhang"].contains(&label.as_str());
                let link = label == "Link";
                let text = if link { link_back::shown(map, &text) } else { text };
                let g = p.layout(if known { tr_dyn(&label) } else { label }, FontId::proportional(12.5), dim, LABEL_WIDTH - 10.0);
                let label_h = g.size().y;
                p.galley(pos2(at.x, y), g, dim);
                let g = p.layout(text.trim_end().to_string(), FontId::proportional(13.5), ink, width - LABEL_WIDTH);
                // die erste Zeile bleibt bei der Überschrift
                breaks.extend(g.rows.iter().enumerate().filter(|(i, _)| k + i > 0).map(|(_, r)| y + r.pos.y));
                let h = g.size().y.max(label_h);
                if link {
                    spots.push((id, Rect::from_min_size(pos2(at.x + LABEL_WIDTH, y), g.size())));
                }
                p.galley(pos2(at.x + LABEL_WIDTH, y), g, ink);
                y += h + 5.0;
            }
            y += 6.0;
            p.hline(at.x..=at.x + width, y, Stroke::new(0.7, Color32::from_gray(215)));
            y += 9.0;
        }
        if let Some(pv) = &mut self.paper {
            pv.area = Some(Rect::from_min_max(at, pos2(at.x + width, y)));
            pv.breaks = breaks;
            pv.spots = spots;
        }
    }
}
