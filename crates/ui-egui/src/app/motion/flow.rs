//! Punkte gleiten an ihren neuen Platz, wenn sich die Anordnung ändert: neue kommen aus ihrem
//! Elternpunkt, gelöschte und eingeklappte verschwinden darin. Klicks treffen, was zu sehen ist.

use super::*;
use crate::app::measure::{LayoutCache, Lines};
use crate::app::draw::{EguiImagePen, Part, Scene, Show};
use crate::app::Mindfrei;
use crate::layout::{Layout, Rect};
use crate::model::{Map, NodeId};
use std::collections::HashSet;
use std::rc::Rc;

/// Mehr Punkte springen: so viele Lagen je Bild kosten mehr, als die Bewegung nützt.
const MOST: usize = 3000;
/// Anteil des Wegs vom Elternpunkt, den ein neuer Punkt gleitet
const OUT_OF_PARENT: f32 = 0.45;

type Shift = (f32, f32);

/// Punkte, die es nicht mehr gibt, mit dem Stand, aus dem sie stammen.
pub struct Gone {
    pub map: Map,
    pub lines: Rc<Lines>,
    pub layout: Layout,
    pub ids: HashSet<NodeId>,
}

#[derive(Default)]
pub struct Flow {
    last: Option<Rc<Layout>>,
    /// Mitte der Ansicht und Seite: nur dort lässt sich vergleichen
    root: Option<(NodeId, usize, usize)>,
    edit: Option<NodeId>,
    start: f64,
    /// Versatz je Punkt am Anfang der Bewegung
    shift: Vec<Shift>,
    pub fresh: HashSet<NodeId>,
    pub gone: Option<Gone>,
    /// Stand vor der letzten Änderung, aus dem Zwischenspeicher der Anordnung
    pub before: Option<LayoutCache>,
}

/// Was in diesem Bild zu sehen ist: die Anordnung unterwegs und wie weit sie ist.
pub struct Now {
    pub layout: Rc<Layout>,
    pub t: f32,
}

/// Versatz von `new` zurück nach `old`. Wächst ein Punkt nur, bleibt die Kante stehen, die steht.
fn back(old: &Rect, new: &Rect) -> Shift {
    let least = |a: f32, b: f32, c: f32| [a, b, c].into_iter().min_by(|x, y| x.abs().total_cmp(&y.abs())).unwrap_or(0.0);
    let ((ox, oy), (nx, ny)) = (old.center(), new.center());
    (least(old.x - new.x, old.right() - new.right(), ox - nx), least(old.y - new.y, old.bottom() - new.bottom(), oy - ny))
}

impl Flow {
    pub fn reset(&mut self) {
        *self = Flow::default();
    }

    fn at(&self, id: NodeId, t: f32) -> Shift {
        self.shift.get(id).map_or((0.0, 0.0), |s| (s.0 * (1.0 - t), s.1 * (1.0 - t)))
    }

    /// Neue Anordnung `new`: Bewegung vom gerade Gezeigten dorthin vorbereiten.
    fn begin(&mut self, old: &Layout, new: &Layout, map: &Map, now: f64, t: f32) {
        // nur Linien neu geführt: eine laufende Bewegung geht weiter wie bisher
        let equal = |a: &Rect, b: &Rect| (a.x, a.y, a.w, a.h) == (b.x, b.y, b.w, b.h);
        if old.placed.len() == new.placed.len() && old.placed.iter().zip(&new.placed).all(|(a, b)| a.id == b.id && equal(&a.rect, &b.rect)) {
            return;
        }
        let mut shift = vec![(0.0, 0.0); new.index.len()];
        let mut fresh = HashSet::new();
        // Elternpunkte stehen in `placed` nicht immer zuerst: neue in einem zweiten Durchgang
        for p in &new.placed {
            match old.get(p.id) {
                Some(o) => {
                    let (b, was) = (back(&o.rect, &p.rect), self.at(p.id, t));
                    shift[p.id] = (b.0 + was.0, b.1 + was.1);
                }
                None => {
                    fresh.insert(p.id);
                }
            }
        }
        for p in new.placed.iter().filter(|p| fresh.contains(&p.id)) {
            // der nächste Vorfahr, der schon da war
            let mut up = map.nodes[p.id].parent;
            while let Some(u) = up.filter(|u| fresh.contains(u)) {
                up = map.nodes[u].parent;
            }
            let Some(a) = up.and_then(|u| new.get(u)) else { continue };
            let ((ax, ay), (x, y)) = (a.rect.center(), p.rect.center());
            let s = shift[a.id];
            shift[p.id] = (s.0 + (ax - x) * OUT_OF_PARENT, s.1 + (ay - y) * OUT_OF_PARENT);
        }
        let ids: HashSet<NodeId> = old.placed.iter().map(|p| p.id).filter(|&id| new.get(id).is_none()).collect();
        self.gone = self.before.take().filter(|b| !ids.is_empty() && ids.iter().all(|&id| id < b.map.nodes.len())).map(|b| {
            let layout = if self.shift.is_empty() { (*b.layout).clone() } else { b.layout.moved(&b.map, &|id| self.at(id, t)) };
            Gone { map: b.map, lines: b.lines, layout, ids }
        });
        let moving = shift.iter().any(|s| s.0.abs() + s.1.abs() > 0.5);
        if moving || !fresh.is_empty() || self.gone.is_some() {
            (self.start, self.shift, self.fresh) = (now, shift, fresh);
        } else {
            self.settle();
        }
    }

    fn settle(&mut self) {
        self.shift.clear();
        self.fresh.clear();
        self.gone = None;
    }

    fn running(&self) -> bool {
        !self.shift.is_empty() || self.gone.is_some()
    }
}

impl Gone {
    /// Lage der verschwindenden Punkte: sie folgen ihrem Elternpunkt und laufen auf ihn zu.
    pub fn layout_at(&self, now: &Layout, t: f32) -> Layout {
        let nearest = |id: NodeId| {
            let mut up = Some(id);
            while let Some(u) = up.filter(|u| self.ids.contains(u)) {
                up = self.map.nodes[u].parent;
            }
            up.and_then(|u| Some((self.layout.get(u)?.rect, now.get(u)?.rect)))
        };
        self.layout.moved(&self.map, &|id| {
            let Some((was, is)) = nearest(id) else { return (0.0, 0.0) };
            let ((wx, wy), (ix, iy)) = (was.center(), is.center());
            if !self.ids.contains(&id) {
                return (ix - wx, iy - wy);
            }
            let (x, y) = self.layout.get(id).map_or((wx, wy), |p| p.rect.center());
            (ix - wx + (wx - x) * OUT_OF_PARENT * t, iy - wy + (wy - y) * OUT_OF_PARENT * t)
        })
    }
}

impl Mindfrei {
    /// Zwischenstand der Anordnung für dieses Bild. `None`: nichts bewegt sich.
    pub(in crate::app) fn flow(&mut self, ctx: &Context, layout: &Rc<Layout>) -> Option<Now> {
        let edit = self.edit.as_ref().map(|e| e.id);
        let place = Some((layout.root, self.s.map.page_index, self.s.map.pages.len()));
        let seen = self.seen_map();
        let map = seen.as_deref().unwrap_or(&self.s.map);
        let f = &mut self.flow;
        let same = f.last.as_ref().is_some_and(|l| Rc::ptr_eq(l, layout));
        if !same {
            let old = f.last.replace(layout.clone());
            // ziehen, tippen und Regler folgen der Hand ohne Verzögerung
            let hand = ctx.input(|i| i.pointer.any_down()) || (edit.is_some() && edit == f.edit);
            let small = layout.placed.len() <= MOST;
            let known = old.filter(|o| on() && small && o.placed.len() <= MOST && f.root == place && self.last_layout.is_some());
            let t = progress(ctx, f.start, LONG);
            match known {
                Some(old) if !hand || old.placed.len() != layout.placed.len() => {
                    let now = ctx.input(|i| i.time);
                    f.begin(&old, layout, map, now, if f.running() { t } else { 1.0 });
                }
                Some(_) if edit.is_some() => {}
                _ => f.settle(),
            }
        }
        f.before = None;
        (f.root, f.edit) = (place, edit);
        if !f.running() {
            return None;
        }
        let t = progress(ctx, f.start, LONG);
        if t >= 1.0 {
            f.settle();
            return None;
        }
        let moved = if f.shift.is_empty() { layout.clone() } else { Rc::new(layout.moved(map, &|id| f.at(id, t))) };
        Some(Now { layout: moved, t })
    }
}

/// Rahmen um die Auswahl gleitet von Punkt zu Punkt (wie der Zellrahmen in Excel).
#[derive(Default)]
pub struct RingFlow {
    sel: Option<NodeId>,
    /// Lage in der Map, Rundung
    seen: Option<(egui::Rect, f32)>,
    from: Option<((egui::Rect, f32), f64)>,
}

impl Mindfrei {
    /// Lage des Auswahlrahmens, solange er unterwegs ist (Bildschirm), sonst `None`.
    pub(in crate::app) fn ring_flow(&mut self, ctx: &Context, layout: &Layout, origin: egui::Pos2, z: f32) -> Option<(egui::Rect, f32)> {
        let id = self.s.sel;
        let here = layout.get(id).filter(|_| !self.no_topic() && z > 0.0).map(|p| {
            let r = egui::Rect::from_min_size(origin + egui::vec2(p.rect.x, p.rect.y) * z, egui::vec2(p.rect.w, p.rect.h) * z);
            crate::app::draw::ring(p, r)
        });
        let world = |(r, rad): (egui::Rect, f32)| (egui::Rect::from_min_max(((r.min - origin) / z).to_pos2(), ((r.max - origin) / z).to_pos2()), rad);
        let ring = &mut self.ring;
        if ring.sel != Some(id) {
            ring.from = ring.seen.filter(|_| ring.sel.is_some() && on()).map(|s| (s, ctx.input(|i| i.time)));
            ring.sel = Some(id);
        }
        let Some(goal) = here else {
            (ring.seen, ring.from) = (None, None);
            return None;
        };
        ring.seen = Some(world(goal));
        let (from, start) = ring.from?;
        let t = progress(ctx, start, SHORT);
        if t >= 1.0 {
            ring.from = None;
            return None;
        }
        let old = egui::Rect::from_min_max(origin + from.0.min.to_vec2() * z, origin + from.0.max.to_vec2() * z);
        let lerp = |a: egui::Pos2, b: egui::Pos2| a + (b - a) * t;
        let r = egui::Rect::from_min_max(lerp(old.min, goal.0.min), lerp(old.max, goal.0.max));
        ring.seen = Some(world((r, goal.1)));
        Some((r, from.1 + (goal.1 - from.1) * t))
    }

    /// Neue Punkte blenden ein, verschwundene aus.
    pub(in crate::app) fn draw_coming_and_going(&self, scene: &Scene<'_>, painter: &egui::Painter, now: &Now) {
        let fade = |a: f32| {
            let mut p = painter.clone();
            p.multiply_opacity(a);
            p
        };
        if !self.flow.fresh.is_empty() {
            let p = fade(now.t);
            let show = Show { part: Part::Just(&self.flow.fresh), ..scene.show };
            Scene { show, ..*scene }.draw(&mut EguiImagePen { painter: &p, images: &self.images });
        }
        if let Some(g) = &self.flow.gone {
            let p = fade((1.0 - 1.6 * now.t).max(0.0));
            let layout = g.layout_at(&now.layout, now.t);
            let lines = |id: NodeId| g.lines.get(&id).cloned().unwrap_or_default();
            let none = HashSet::new();
            let show = Show { part: Part::Just(&g.ids), ..Default::default() };
            Scene { map: &g.map, layout: &layout, lines: &lines, show, selected: None, multi: &none, hits: &none, sel_arrow: None, hover: None, ui: false, ..*scene }
                .draw(&mut EguiImagePen { painter: &p, images: &self.images });
        }
    }
}
