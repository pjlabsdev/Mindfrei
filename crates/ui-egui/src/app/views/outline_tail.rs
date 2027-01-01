//! Was in der Gliederung hinter und unter dem Text eines Punkts steht: Notiz, Tabelle, Bild, Link,
//! Tags und Termine. Was neben dem Text keinen Platz hat, rückt in eine eigene Zeile darunter.

use super::*;
use std::sync::Arc;

/// Höhe der Zeile unter dem Text.
const LINE: f32 = 16.0;

pub(super) struct Behind {
    kinds: Option<Arc<egui::Galley>>,
    link: Option<Arc<egui::Galley>>,
    below: bool,
}

impl Behind {
    /// `last`: wo die letzte Zeile des Texts endet; erst gefragt, wenn etwas dahinter steht.
    pub(super) fn new(ui: &Ui, map: &Map, id: NodeId, room: f32, k: &Tok, link: Color32, last: impl FnOnce() -> f32) -> Self {
        let n = &map.nodes[id];
        let small = FontId::proportional(11.0);
        let carried = crate::app::objects::carried(n);
        let kinds = (!carried.is_empty()).then(|| inspector::line(ui, &carried.join(" · "), small.clone(), k.dim, room));
        let used = kinds.as_ref().map_or(0.0, |g| g.size().x + 12.0);
        let link = n.link.as_ref().map(|l| inspector::line(ui, &link_back::shown(map, l), small, link, (room - used).max(60.0)));
        let wide = used + link.as_ref().map_or(0.0, |g| g.size().x);
        // rechts bleibt derselbe Rand wie beim Text
        Self { below: wide > 0.0 && last() + 10.0 + wide > room + 20.0, kinds, link }
    }

    /// So viel höher wird die Zeile.
    pub(super) fn below(&self) -> f32 {
        if self.below { LINE } else { 0.0 }
    }

    /// Zeichnet ab `at` (linke Kante, Mitte der Zeile). Gibt die Fläche zurück.
    pub(super) fn paint(&self, p: &egui::Painter, at: Pos2) -> Option<Rect> {
        let mut all: Option<Rect> = None;
        for (g, r) in [(&self.kinds, self.kinds_at(at)), (&self.link, self.link_at(at))] {
            if let (Some(g), Some(r)) = (g, r) {
                p.galley(r.min, g.clone(), Color32::PLACEHOLDER);
                all = Some(all.map_or(r, |a| a.union(r)));
            }
        }
        all
    }

    fn kinds_at(&self, at: Pos2) -> Option<Rect> {
        self.kinds.as_ref().map(|g| Align2::LEFT_CENTER.anchor_size(at, g.size()))
    }

    pub(super) fn link_at(&self, at: Pos2) -> Option<Rect> {
        let x = self.kinds_at(at).map_or(at.x, |r| r.right() + 12.0);
        self.link.as_ref().map(|g| Align2::LEFT_CENTER.anchor_size(pos2(x, at.y), g.size()))
    }
}

/// Tags und Termin eines Punkts, bei Platzmangel in mehreren Zeilen.
pub(super) fn details(ui: &Ui, map: &Map, id: NodeId, room: f32, color: Color32) -> Arc<egui::Galley> {
    let mut parts = map.nodes[id].tags().into_iter().map(|tg| format!("#{tg}")).collect::<Vec<_>>();
    parts.extend(draw::info_line(map, id));
    ui.painter().layout(parts.join("\u{a0}\u{a0} "), FontId::proportional(11.5), color, room)
}
