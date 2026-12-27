//! Verbindung zwischen Kommentar und Punkt wie in Word: eine Linie von der Karte im
//! Kommentarbereich zum Punkt, in der Farbe des Verfassers. Der gewählte Thread und der unter dem
//! Zeiger haben eine feste Linie und einen Rahmen um ihren Punkt, die übrigen offenen eine
//! gestrichelte.

use super::*;
use mindfrei_core::comments::Thread;

/// Eine Karte, die gerade zu sehen ist.
pub struct Link {
    pub id: NodeId,
    /// Anfang der Linie: linker Rand der Karte
    pub from: Pos2,
    pub color: Color32,
    /// gewählt oder unter dem Zeiger
    pub strong: bool,
}

/// Verbindung im Fenster, fertig zum Zeichnen.
pub struct Wire {
    /// vom Punkt zur Karte
    line: [Pos2; 3],
    node: Rect,
    color: Color32,
    strong: bool,
}

/// Abstand des Rahmens vom Punkt; innen liegt noch der Rahmen der Auswahl
const RING: f32 = 7.0;
/// Die Linie läuft das letzte Stück waagerecht auf die Karte zu
const LEAD: f32 = 16.0;

impl Mindfrei {
    /// Wer einen Punkt mit Kommentaren auswählt, sieht seinen Thread im Bereich gewählt.
    pub(super) fn follow_selection(&mut self) {
        let sel = (!self.no_topic()).then_some(self.s.sel);
        if !self.review.comments || self.review.followed == sel {
            return;
        }
        self.review.followed = sel;
        let Some(id) = sel else { return };
        if self.review.comment.is_some_and(|c| c.0 == id) || self.review.focus.is_some() {
            return;
        }
        let all: Vec<Thread> = self.s.map.threads(id).into_iter().filter(|t| self.review.filter.shows(t)).collect();
        if let Some(t) = all.iter().find(|t| !t.resolved()).or(all.first()) {
            self.review.comment = Some((id, t.index));
            self.review.scroll = true;
        }
    }

    /// Verbindungen dieses Bildes. `place` nennt die Fläche eines Punkts im Fenster; ein
    /// eingeklappter Punkt wird durch den nächsten sichtbaren darüber vertreten.
    pub(in crate::app) fn comment_wires(&mut self, area: Rect, dark: bool, place: impl Fn(NodeId) -> Option<Rect>) -> Vec<Wire> {
        let links = std::mem::take(&mut self.review.links);
        let alive = |id: NodeId| self.s.map.nodes.get(id).is_some_and(|n| n.alive);
        let mut wires: Vec<Wire> = links
            .into_iter()
            // die Karten entstanden vor einem Seitenwechsel oder einer neuen Mindmap im selben Bild
            .filter(|l| alive(l.id))
            .filter_map(|l| {
                let node = std::iter::successors(Some(l.id), |&i| self.s.map.nodes[i].parent).find_map(&place)?;
                // außerhalb des Fensters zeigt nur die feste Linie noch die Richtung
                if !l.strong && !area.intersects(node) {
                    return None;
                }
                let bend = pos2(area.right() - LEAD, l.from.y);
                let end = node.expand(if l.strong { RING } else { 3.0 }).right_center();
                let color = if dark { l.color.lerp_to_gamma(Color32::WHITE, 0.45) } else { l.color };
                Some(Wire { line: [end, bend, l.from], node, color, strong: l.strong })
            })
            .collect();
        // die festen Linien zuletzt, also obenauf
        wires.sort_by_key(|w| w.strong);
        wires
    }
}

/// Linien, vor den Punkten gezeichnet: So bleibt deren Text lesbar. `painter` darf auch in den
/// Kommentarbereich zeichnen, `area` ist die Arbeitsfläche.
pub fn paint_lines(painter: &egui::Painter, area: Rect, wires: &[Wire]) {
    for w in wires {
        let inside = painter.with_clip_rect(area);
        let [end, bend, card] = w.line;
        // dieses Stück liegt zwischen Arbeitsfläche und Karte
        let mut edge = painter.clone();
        edge.set_clip_rect(Rect::from_min_max(pos2(area.right(), area.top()), pos2(card.x, area.bottom())));
        for p in [&inside, &edge] {
            if w.strong {
                p.add(egui::Shape::line(vec![end, bend, card], Stroke::new(1.8, w.color)));
            } else {
                draw::dash_line(p, &[end, bend, card], Stroke::new(1.3, w.color.gamma_multiply(0.8)), 5.0, 4.0);
            }
        }
    }
}

/// Rahmen und Endpunkte, über den Punkten gezeichnet.
pub fn paint_ends(painter: &egui::Painter, wires: &[Wire]) {
    for w in wires {
        if w.strong {
            painter.rect_stroke(w.node.expand(RING), CornerRadius::same(12), Stroke::new(1.8, w.color), StrokeKind::Middle);
        }
        painter.circle_filled(w.line[0], if w.strong { 3.5 } else { 2.5 }, w.color);
    }
}
