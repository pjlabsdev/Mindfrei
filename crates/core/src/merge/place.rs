//! Wo ein Punkt hängt: Elternpunkt und Lage gehören zusammen, die neuere Lage gilt als Ganzes.

use super::*;
use crate::model::Side;

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Place {
    pub parent: String,
    pub side: Side,
    free: Option<(f32, f32)>,
    offset: Option<(f32, f32)>,
    bend: Option<[(f32, f32); 2]>,
}

impl Place {
    /// `None` für das zentrale Thema.
    pub fn of(map: &Map, id: NodeId) -> Option<Self> {
        let n = &map.nodes[id];
        let p = n.parent?;
        // die Seite zählt nur bei Hauptthemen, tiefer liegende stehen mit ihnen
        let side = if p == map.root { n.side } else { Side::Right };
        Some(Place { parent: map.nodes[p].uid.clone(), side, free: n.free, offset: n.offset, bend: n.bend })
    }

    pub fn put(&self, n: &mut Node) {
        (n.side, n.free, n.offset, n.bend) = (self.side, self.free, self.offset, self.bend);
    }
}

/// Der gewählte Platz und, wenn die Fassungen sich widersprechen, der andere.
pub(super) struct Choice {
    pub place: Place,
    pub theirs: bool,
    pub other: Option<Place>,
}

/// Löst Kreise auf, die entstehen, wenn zwei Äste ineinander verschoben wurden: Das neuere
/// Verschieben entfällt. Liefert, wie viele es waren.
pub(super) fn untangle(places: &mut HashMap<String, Choice>, root: &str, mine_newer: bool) -> usize {
    let mut names: Vec<String> = places.keys().cloned().collect();
    names.sort();
    let mut safe: HashSet<String> = HashSet::from([root.to_string()]);
    let mut undone = 0;
    for start in names {
        'again: loop {
            let mut way: Vec<String> = Vec::new();
            let mut at = start.clone();
            while !safe.contains(&at) {
                if let Some(i) = way.iter().position(|w| *w == at) {
                    let mut ring = way.split_off(i);
                    ring.sort();
                    let can = |k: &&String, newer: bool| places[*k].other.as_ref().is_some_and(|o| o.parent != places[*k].place.parent) && (!newer || places[*k].theirs != mine_newer);
                    let back = ring.iter().find(|k| can(k, true)).or_else(|| ring.iter().find(|k| can(k, false))).or(ring.first()).cloned();
                    if let Some(c) = back.and_then(|k| places.get_mut(&k)) {
                        match c.other.take() {
                            Some(o) => (c.place, c.theirs) = (o, !c.theirs),
                            None => c.place.parent = root.to_string(),
                        }
                    }
                    undone += 1;
                    continue 'again;
                }
                way.push(at.clone());
                match places.get(&at) {
                    Some(c) => at.clone_from(&c.place.parent),
                    None => break,
                }
            }
            safe.extend(way);
            break;
        }
    }
    undone
}
