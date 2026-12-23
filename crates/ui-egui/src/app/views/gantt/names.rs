//! Namen der Zuständigen neben den Balken: wie viel Platz sie rechts brauchen und wo sie stehen.

use super::*;
use std::sync::Arc;

/// Luft hinter einem Namen
const AFTER: f32 = 6.0;

/// Gesetzter Name einer Zeile und wie weit er nach rechts reicht.
pub(super) struct Owner {
    pub text: Arc<egui::Galley>,
    /// Ende des Balkens in Tagen ab Beginn der Zeitachse
    days: f32,
    /// Breite von dort bis hinter den Namen; hängt nicht von der Zeitskala ab
    px: f32,
}

/// Linke Kante des Namens; am Bildschirm rechts neben dem Griff zum Verknüpfen.
fn left(bar: Rect, paper: bool) -> f32 {
    if paper { bar.right() + 6.0 } else { links::handle(bar, false).right() + 3.0 }
}

impl Owner {
    /// Fläche des Namens neben seinem Balken.
    pub fn rect(&self, bar: Rect, paper: bool) -> Rect {
        let size = self.text.size();
        Rect::from_min_size(pos2(left(bar, paper), bar.center().y - size.y / 2.0), size)
    }
}

/// Breite eines Tages, bei der `days` Tage und alle Namen in `room` passen. Ein einzelner Name bekommt
/// höchstens 40 % davon, sonst blieben von den Balken nur Striche.
pub(super) fn fit<'a>(owners: impl Iterator<Item = &'a Owner>, days: f32, room: f32) -> f32 {
    owners.map(|o| (room - o.px.min(room * 0.4)) / o.days.max(1.0)).fold(room / days, f32::min)
}

/// Abstand vom Beginn der Zeitachse bis hinter den letzten Namen.
pub(super) fn reach<'a>(owners: impl Iterator<Item = &'a Owner>, day_w: f32) -> f32 {
    owners.map(|o| o.days * day_w + o.px).fold(0.0, f32::max)
}

impl Mindfrei {
    /// Namen aller Zeilen für eine Zeitachse von `min` bis `max`.
    pub(super) fn gantt_owners(&self, ui: &Ui, rows: &[rows::Row], color: Color32, (min, max): (i64, i64)) -> HashMap<NodeId, Owner> {
        let gap = left(Rect::ZERO, self.paper.is_some());
        let owner = |r: &rows::Row| {
            // ohne Sammelbalken stünde sein Name frei im Diagramm
            if r.summary && !self.gantt.summary.show {
                return None;
            }
            let node = &self.s.map.nodes[r.id];
            let name = node.attr(crate::model::TASK_OWNER).filter(|n| !n.trim().is_empty())?;
            let text = ui.painter().layout_no_wrap(name.replace('\n', " "), FontId::proportional(11.5), color);
            let end = r.end.or(r.start)?;
            // eine Raute steht mitten auf ihrem Tag und ragt um die halbe Breite darüber hinaus
            let (day, half) = if !r.summary && crate::more::is_milestone(node) { (end.clamp(min, max) as f32 + 0.5, DIAMOND / 2.0) } else { ((end + 1).clamp(min, max) as f32, 0.0) };
            let px = half + gap + text.size().x + AFTER;
            Some((r.id, Owner { text, days: day - min as f32, px }))
        };
        rows.iter().filter_map(owner).collect()
    }
}
