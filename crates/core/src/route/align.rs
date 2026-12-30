//! Letzte Führung als Ausgangspunkt, auch wenn Punkte dazukamen, wegfielen oder umzogen.

use super::*;
use std::borrow::Cow;

/// Platz eines Punkts im Aufbau: Elternpunkt, Richtung, Tiefe, eigene Kante der Anordnung.
type Seat = (Option<NodeId>, Dir, usize, bool);

/// Aufbau, zu dem eine Führung gehört: Punkte (Reihenfolge wie `layout.placed`) und Beziehungen.
#[derive(Clone)]
pub(super) struct Form {
    shape: (Shape, Option<Shape>),
    seats: Vec<(NodeId, Seat)>,
    arrows: Vec<(NodeId, NodeId)>,
}

impl Form {
    pub(super) fn of(layout: &Layout, map: &Map) -> Form {
        Form {
            shape: (map.style.shape, map.style.main_shape),
            seats: layout.placed.iter().map(|p| (p.id, (map.nodes[p.id].parent, p.dir, p.depth, layout.link(p.id).is_some()))).collect(),
            arrows: map.arrows.iter().map(|a| (a.from, a.to)).collect(),
        }
    }
}

/// Führung vor der Änderung mit Listen in der Reihenfolge der neuen Anordnung.
pub(super) struct Start<'a> {
    pub(super) memo: Cow<'a, Memo>,
    /// Stellen neuer und weggefallener Punkte und Äste
    pub(super) fresh: Vec<Rect>,
}

impl Memo {
    /// Ausgangspunkt für eine Anordnung mit dem Aufbau `sig`. Neue Punkte und solche mit anderem
    /// Platz im Baum gelten als dazugekommen, die alten Stellen als geändert. `None`, wenn zu wenig
    /// gemeinsam ist.
    pub(super) fn start(&self, layout: &Layout, map: &Map, sig: u64, quick: bool) -> Option<Start<'_>> {
        if self.sig == sig {
            return Some(Start { memo: Cow::Borrowed(self), fresh: Vec::new() });
        }
        let form = Form::of(layout, map);
        if form.shape != self.form.shape {
            return None;
        }
        // alte Stelle in den Listen je Punkt
        let mut was: Vec<Option<usize>> = vec![None; map.nodes.len().max(self.form.seats.iter().map(|s| s.0 + 1).max().unwrap_or(0))];
        for (i, (id, _)) in self.form.seats.iter().enumerate() {
            was[*id] = Some(i);
        }
        let old_rect = |id: NodeId| was.get(id).copied().flatten().map(|i| self.rects[i].0);
        let mut kept = vec![false; self.form.seats.len()];
        let (mut rects, mut edges) = (Vec::with_capacity(form.seats.len()), Vec::with_capacity(form.seats.len()));
        let mut fresh: Vec<Rect> = Vec::new();
        // Punkt mit seinem Rand; bei Listen gehört auch der Winkel vom Elternpunkt dazu
        let spot = |r: Rect, callout: Option<Rect>, up: Option<Rect>, dir: Dir| {
            let whole = if matches!(dir, Dir::List | Dir::ListUp) { up.map_or(r, |u| crate::layout::union(u, r)) } else { r };
            [Some(whole), callout].into_iter().flatten().map(|r| grow(r, 2.0 * PAD))
        };
        for (p, (id, seat)) in layout.placed.iter().zip(&form.seats) {
            match was[*id].filter(|&i| self.form.seats[i].1 == *seat) {
                Some(i) => {
                    kept[i] = true;
                    rects.push(self.rects[i]);
                    edges.push(self.edges[i].clone());
                }
                None => {
                    // ein umgehängter Punkt kann in andere Umrandungen geraten sein: nicht abgleichen
                    if !quick && was[*id].is_some() && !(layout.frames.is_empty() && self.frames.is_empty()) {
                        return None;
                    }
                    rects.push((p.rect, p.callout));
                    edges.push(EdgeMemo::default());
                    fresh.extend(spot(p.rect, p.callout, seat.0.and_then(|q| layout.get(q)).map(|q| q.rect), p.dir));
                }
            }
        }
        let gone = kept.iter().filter(|k| !**k).count();
        if gone * 2 > kept.len() {
            return None;
        }
        for (i, _) in kept.iter().enumerate().filter(|(_, k)| !**k) {
            let (r, callout) = self.rects[i];
            let (parent, dir, ..) = self.form.seats[i].1;
            fresh.extend(spot(r, callout, parent.and_then(old_rect), dir));
            let lines = self.edges[i].base.map(|c| vec![c]);
            fresh.extend([lines.as_ref(), self.edges[i].path.as_deref()].into_iter().flatten().filter_map(path_box).map(|r| grow(r, 1.0)));
        }
        let (mut arrow_in, mut rounds, mut arrows) = (self.arrow_in.clone(), self.rounds.clone(), self.arrows.clone());
        if form.arrows != self.form.arrows {
            // Genau: Die Beziehungen hängen voneinander ab, alle neu. Schnell: jede behält ihren Weg.
            let mut left: HashMap<(NodeId, NodeId), Vec<usize>> = HashMap::new();
            if quick {
                self.form.arrows.iter().enumerate().rev().for_each(|(i, a)| left.entry(*a).or_default().push(i));
            }
            let from: Vec<Option<usize>> = form.arrows.iter().map(|a| left.get_mut(a).and_then(Vec::pop)).collect();
            // Weggefallene Beziehungen: Wer ihnen ausgewichen ist, muss neu geführt werden
            let mut taken = vec![false; self.form.arrows.len()];
            from.iter().flatten().for_each(|&i| taken[i] = true);
            for (i, _) in taken.iter().enumerate().filter(|(_, t)| !**t) {
                let old = self.rounds.iter().map(|r| r.get(i)).chain([self.arrows.get(i)]).flatten().flatten();
                fresh.extend(old.filter_map(path_box).map(|r| grow(r, 1.0)));
            }
            arrow_in = from.iter().map(|i| i.and_then(|i| self.arrow_in[i])).collect();
            rounds = self.rounds.iter().map(|r| from.iter().map(|i| i.and_then(|i| r[i].clone())).collect()).collect();
            arrows = std::sync::Arc::new(from.iter().map(|i| i.and_then(|i| self.arrows[i].clone())).collect());
        }
        let memo = Memo { key: self.key, sig, form, rects, frames: self.frames.clone(), edges, extras: self.extras.clone(), arrow_in, rounds, arrows, curves: self.curves.clone(), provisional: self.provisional };
        Some(Start { memo: Cow::Owned(memo), fresh })
    }
}
