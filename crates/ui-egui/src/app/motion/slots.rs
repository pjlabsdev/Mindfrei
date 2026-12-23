//! Zeilen und Karten gleiten an ihren neuen Platz (Gantt, Gliederung, Kanban, Brainstorming).
//! Die Ansichten legen alles wie immer an; hier entsteht nur der Versatz beim Zeichnen.

use super::*;
use crate::model::NodeId;
use egui::{Pos2, Vec2};
use std::collections::HashMap;

/// Mehr Einträge springen.
const MOST: usize = 2000;

#[derive(Clone, Copy)]
struct Slot {
    goal: Pos2,
    /// Versatz am Anfang der Bewegung und ihr Beginn
    from: Vec2,
    start: f64,
    /// seit wann es den Eintrag gibt
    born: f64,
    frame: u64,
}

#[derive(Default)]
pub struct Slots {
    items: HashMap<NodeId, Slot>,
    key: u64,
    frame: u64,
    /// In diesem Bild gilt jeder Platz sofort
    still: bool,
}

/// Wo ein Eintrag gezeichnet wird, gemessen von seinem Platz, und wie deckend.
#[derive(Clone, Copy)]
pub struct Seen {
    pub shift: Vec2,
    pub alpha: f32,
}

impl Slots {
    /// Neues Bild mit `count` Einträgen. Ändert sich `key` (Breite, Zeitskala) oder war die Ansicht
    /// eben nicht zu sehen, gibt es nichts zu bewegen; `still` hält auch sonst alles fest.
    pub fn begin(&mut self, ctx: &Context, key: impl std::hash::Hash, count: usize, still: bool) {
        use std::hash::BuildHasher;
        let key = std::hash::BuildHasherDefault::<std::collections::hash_map::DefaultHasher>::default().hash_one(key);
        let frame = ctx.cumulative_frame_nr();
        let last = self.frame;
        if !on() || count > MOST {
            self.items.clear();
        }
        self.items.retain(|_, s| s.frame == last);
        self.still = still || !on() || count > MOST || key != self.key || last + 1 < frame || self.items.is_empty();
        (self.key, self.frame) = (key, frame);
    }

    /// Platz `at` (gemessen vom Anfang des Inhalts, nicht vom Fenster) in diesem Bild.
    pub fn place(&mut self, ctx: &Context, id: NodeId, at: Pos2) -> Seen {
        let rest = Seen { shift: Vec2::ZERO, alpha: 1.0 };
        if !on() {
            return rest;
        }
        let now = ctx.input(|i| i.time);
        let fixed = Slot { goal: at, from: Vec2::ZERO, start: f64::NEG_INFINITY, born: f64::NEG_INFINITY, frame: self.frame };
        let slot = match self.items.get(&id).copied() {
            _ if self.still => fixed,
            None => Slot { born: now, ..fixed },
            Some(old) if old.goal == at => Slot { frame: self.frame, ..old },
            Some(old) => {
                let was = old.from * (1.0 - progress(ctx, old.start, LONG));
                Slot { from: old.goal + was - at, start: now, born: old.born, ..fixed }
            }
        };
        self.items.insert(id, slot);
        Seen { shift: slot.from * (1.0 - progress(ctx, slot.start, LONG)), alpha: progress(ctx, slot.born, LONG) }
    }

    /// Mit der Maus getragen: von hier aus geht es nach dem Loslassen weiter.
    pub fn carry(&mut self, id: NodeId, at: Pos2) {
        if on() {
            self.items.insert(id, Slot { goal: at, from: Vec2::ZERO, start: f64::NEG_INFINITY, born: f64::NEG_INFINITY, frame: self.frame });
        }
    }
}
