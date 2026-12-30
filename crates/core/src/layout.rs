//! Berechnet die Positionen aller sichtbaren Knoten in Weltkoordinaten.

use crate::model::{Map, NodeId, Side};

pub use crate::model::LayoutKind;

mod blocks;
mod special;
mod compute;
mod finish;
mod fish;
mod frames;
mod rings;
mod fans;
mod timeline;
mod tiles;
mod moved;
use blocks::*;
use fans::*;
use timeline::*;
use tiles::*;
use finish::*;
use fish::*;
use frames::*;
use rings::*;
use special::*;
pub use frames::{Frame, FRAME_PAD};
pub use compute::*;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub fn center(&self) -> (f32, f32) {
        (self.x + self.w / 2.0, self.y + self.h / 2.0)
    }
    pub fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.x && px <= self.x + self.w && py >= self.y && py <= self.y + self.h
    }
    pub fn right(&self) -> f32 {
        self.x + self.w
    }
    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }
}

#[derive(Clone, Debug)]
pub struct Placed {
    pub id: NodeId,
    pub rect: Rect,
    /// Ebene relativ zur Wurzel der Ansicht
    pub depth: usize,
    /// Richtung, in die dieser Punkt an seinem Elternpunkt hängt
    pub dir: Dir,
    /// Platz der Sprechblase, beim Anordnen freigehalten
    pub callout: Option<Rect>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dir {
    Right,
    Left,
    Down,
    Up,
    /// eingerückte Liste nach unten
    List,
    /// eingerückte Liste nach oben
    ListUp,
    /// freies Thema (ohne Kante zum Elternpunkt)
    Free,
    /// Hauptast auf der Achse (Zeitachse, Fischgräte)
    Spine,
}

/// Platz für eine Zusammenfassung rechts/links neben den Unterpunkten.
#[derive(Clone, Debug)]
pub struct SummaryBox {
    pub id: NodeId,
    /// Spanne der Unterpunkte quer zur Wachstumsrichtung
    pub span: (f32, f32),
    /// Lage der Klammer in Wachstumsrichtung
    pub at: f32,
    pub dir: Dir,
    pub label: Rect,
}

/// Getönte Fläche hinter Punkten: Kachel, Tabellenzelle oder Ringabschnitt.
#[derive(Clone, Debug, PartialEq)]
pub struct Panel {
    /// Punkt, dessen Farbe die Fläche trägt
    pub id: NodeId,
    pub rect: Rect,
    pub tone: Tone,
    /// Ringabschnitt um die Mitte von `rect`: Radius innen und außen, Winkel von und bis
    pub ring: Option<[f32; 4]>,
}

/// Kräftigkeit einer Fläche.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    /// Kopf einer Zeile oder Spalte, innerster Ring
    Strong,
    /// Kachel oder gefüllte Zelle
    Soft,
    /// leere Zelle, äußerer Ring
    Faint,
}

#[derive(Clone)]
pub struct Layout {
    pub placed: Vec<Placed>,
    /// Index in `placed` je NodeId (None = unsichtbar)
    pub index: Vec<Option<usize>>,
    pub bounds: Rect,
    pub kind: LayoutKind,
    pub root: NodeId,
    /// Heimatlage der Mitte: Bezugspunkt freier Themen, auch wenn das zentrale Thema selbst
    /// verschoben ist
    pub anchor: (f32, f32),
    pub summaries: Vec<SummaryBox>,
    /// Achsen (Zeitachse in Zeilen, Zeilen, senkrechte Zeitachse) als Linienzüge
    pub axes: Vec<Vec<(f32, f32)>>,
    /// eigene Kantenführung zu einem Punkt (Linienzug vom Elternpunkt zum Punkt), nach Punkt sortiert
    pub links: Vec<(NodeId, Vec<(f32, f32)>)>,
    /// Flächen hinter den Punkten (Kacheln, Zellen, Ringabschnitte)
    pub panels: Vec<Panel>,
    /// Umrandungen, äußere vor inneren
    pub frames: Vec<Frame>,
    /// Weg jedes Asts zum Elternpunkt (Index wie `placed`), ausweichend oder von Hand gebogen
    pub curves: crate::route::Curves,
    /// Weg jeder Beziehung (Index wie `map.arrows`)
    pub arrow_paths: crate::route::Paths,
    /// Umriss ohne die Linienwege (für `reroute`)
    plain_bounds: Rect,
    /// Linien nur vorläufig geführt (schnelle Folge von Änderungen, siehe `route::set_quick`):
    /// sobald Ruhe ist, mit `reroute` ohne Schnellmodus genau führen
    pub provisional: bool,
}

impl Layout {
    /// Weg des Asts zu `id` (Weltkoordinaten).
    pub fn path(&self, id: NodeId) -> Option<&crate::route::Path> {
        self.index.get(id).copied().flatten().and_then(|i| self.curves.get(i)).and_then(|p| p.as_deref())
    }

    /// Ziehpunkte des Asts zu `id` als eine Kurve (Anfang, erster und letzter Ziehpunkt, Ende).
    pub fn curve(&self, id: NodeId) -> Option<crate::route::Curve> {
        self.path(id).and_then(crate::route::handle_of)
    }

    /// Eigene Kantenführung zu `id`, falls die Anordnung eine vorgibt.
    pub fn link(&self, id: NodeId) -> Option<&[(f32, f32)]> {
        self.links.binary_search_by_key(&id, |l| l.0).ok().map(|i| self.links[i].1.as_slice())
    }

    /// Dieselbe Anordnung, aber nur mit den Punkten, für die `keep` gilt (an derselben Stelle);
    /// Beziehungen bleiben nur zwischen sichtbaren Punkten. Für die Präsentation Ast für Ast.
    pub fn only(&self, map: &crate::model::Map, keep: &dyn Fn(NodeId) -> bool) -> Layout {
        let mut placed = Vec::new();
        let mut curves = Vec::new();
        let mut index = vec![None; self.index.len()];
        for (i, p) in self.placed.iter().enumerate() {
            if keep(p.id) {
                index[p.id] = Some(placed.len());
                placed.push(p.clone());
                curves.push(self.curves.get(i).cloned().flatten());
            }
        }
        let arrows: Vec<_> = (0..map.arrows.len())
            .map(|i| {
                let a = &map.arrows[i];
                let shown = crate::route::arrow_ends(self, map, a).is_some_and(|(f, t)| keep(f) && keep(t));
                if shown { self.arrow_paths.get(i).cloned().flatten() } else { None }
            })
            .collect();
        let summaries: Vec<SummaryBox> = self.summaries.iter().filter(|s| keep(s.id)).cloned().collect();
        // Umrandungen nur um das, was schon zu sehen ist
        let frames = frames::frames(map, self.root, self.kind, &placed, &summaries);
        Layout {
            placed,
            index,
            bounds: self.bounds,
            kind: self.kind,
            root: self.root,
            anchor: self.anchor,
            summaries,
            axes: self.axes.clone(),
            links: self.links.iter().filter(|(i, _)| keep(*i)).cloned().collect(),
            panels: self.panels.iter().filter(|p| keep(p.id)).cloned().collect(),
            frames,
            curves: std::sync::Arc::new(curves),
            arrow_paths: std::sync::Arc::new(arrows),
            plain_bounds: self.plain_bounds,
            provisional: self.provisional,
        }
    }

    pub fn get(&self, id: NodeId) -> Option<&Placed> {
        self.index.get(id).copied().flatten().map(|i| &self.placed[i])
    }

    pub fn hit(&self, x: f32, y: f32) -> Option<NodeId> {
        self.placed.iter().rev().find(|p| p.rect.contains(x, y)).map(|p| p.id)
    }

    /// Umriss eines sichtbaren Teilbaums.
    pub fn subtree_bounds(&self, map: &Map, id: NodeId) -> Option<Rect> {
        let mut r = self.get(id)?.rect;
        let mut stack = if map.nodes[id].folded { vec![] } else { map.nodes[id].children.clone() };
        while let Some(c) = stack.pop() {
            if map.nodes[c].free.is_some() && map.nodes[c].parent == Some(map.root) {
                continue;
            }
            if let Some(p) = self.get(c) {
                r = union(r, p.rect);
                if !map.nodes[c].folded {
                    stack.extend(map.nodes[c].children.iter().copied());
                }
            }
        }
        for s in &self.summaries {
            if s.id == id || map.is_ancestor(id, s.id) {
                r = union(r, s.label);
            }
        }
        if let Some(f) = self.frames.iter().find(|f| f.id == id) {
            r = union(r, f.rect);
        }
        Some(r)
    }
}

pub fn union(a: Rect, b: Rect) -> Rect {
    let x0 = a.x.min(b.x);
    let y0 = a.y.min(b.y);
    let x1 = a.right().max(b.right());
    let y1 = a.bottom().max(b.bottom());
    Rect { x: x0, y: y0, w: x1 - x0, h: y1 - y0 }
}

/// Größe eines Knotens (Breite, Höhe) in Welteinheiten, abhängig von der Ebene.
pub type Measure<'a> = dyn Fn(NodeId, usize) -> (f32, f32) + 'a;

const LEVEL_GAP: [f32; 3] = [80.0, 48.0, 36.0];
const SIBLING_GAP: [f32; 3] = [28.0, 10.0, 6.0];
/// Geschwister, die höchstens so viel breiter sind, teilen sich eine Spalte
const COLUMN_SLACK: f32 = 70.0;
const LIST_INDENT: f32 = 28.0;
const LIST_GAP: f32 = 8.0;
const SUMMARY_GAP: f32 = 18.0;
/// Abstand der Sprechblase vom Punkt (Platz für die Spitze) und Zeilenhöhe darin
pub const CALLOUT_GAP: f32 = 16.0;
pub const CALLOUT_LINE: f32 = 17.0;
/// Zeilenhöhe in einer Zusammenfassung bei Standardgröße
pub const SUMMARY_LINE: f32 = 18.0;

/// Breite eines Textes in der Schrift der Sprechblasen (12,5 px).
pub type TextWidth<'a> = dyn Fn(&str) -> f32 + 'a;

/// Schätzung ohne Schriftmaße (Kommandozeile): etwas breiter als die mitgelieferten Schriften.
pub fn estimate_text_width(s: &str) -> f32 {
    s.chars().count() as f32 * 7.4
}

fn grow_rect(r: Rect, m: f32) -> Rect {
    Rect { x: r.x - m, y: r.y - m, w: r.w + 2.0 * m, h: r.h + 2.0 * m }
}

fn overlaps(a: &Rect, b: &Rect) -> bool {
    a.x < b.right() && b.x < a.right() && a.y < b.bottom() && b.y < a.bottom()
}

fn g(arr: &[f32; 3], depth: usize) -> f32 {
    arr[depth.min(2)] * SPACING.with(|s| s.get())
}

thread_local! {
    /// Abstandsfaktor der Map während der Berechnung
    static SPACING: std::cell::Cell<f32> = const { std::cell::Cell::new(1.0) };
}

/// Linien einer fertigen Anordnung neu führen, etwa wenn sich nur Biegungen geändert haben:
/// Lage und Größe der Punkte bleiben, nur betroffene Linien werden neu berechnet.
pub fn reroute(l: &mut Layout, map: &Map) {
    (l.curves, l.arrow_paths, l.provisional) = crate::route::route_all(l, map);
    l.bounds = l.plain_bounds;
    // umgeleitete Äste können über die Punkte hinausragen
    for c in l.curves.iter().flatten().filter(|p| p.len() > 1).flat_map(|p| p.iter()) {
        for (x, y) in crate::route::sample(c, 12) {
            l.bounds = union(l.bounds, Rect { x, y, w: 0.0, h: 0.0 });
        }
    }
}

/// Zulässiger Versatz für den gesamten sichtbaren Ast in Dokumentkoordinaten; beim Thema in der
/// Mitte nur für dieses Thema, die Äste bleiben liegen.
pub fn drag_delta(map: &Map, layout: &Layout, ids: &[NodeId], delta: (f32, f32), fixed: impl Iterator<Item = Rect>, tolerance: f64) -> Option<crate::bewegung::Ausrichtung> {
    use crate::bewegung::{ausrichten, Flaeche};
    if !ids.iter().any(|&i| layout.get(i).is_some()) {
        return None;
    }
    let mut moving = Vec::new();
    let mut obstacles = Vec::new();
    let mut branch = vec![false; map.nodes.len()];
    let mut stack = ids.to_vec();
    while let Some(n) = stack.pop() {
        if n >= branch.len() || branch[n] || layout.get(n).is_none() {
            continue;
        }
        branch[n] = true;
        // die Mitte wandert allein, ihre Äste nur, wenn sie selbst dabei sind
        if n != layout.root {
            stack.extend(map.nodes[n].children.iter().copied());
        }
    }
    let area = |r: Rect| Flaeche::neu(r.x.into(), r.y.into(), r.w.into(), r.h.into());
    for p in &layout.placed {
        let list = if branch[p.id] { &mut moving } else { &mut obstacles };
        list.push(area(p.rect));
        if let Some(r) = p.callout {
            list.push(area(r));
        }
    }
    for s in &layout.summaries {
        // die Zusammenfassung der Mitte steht bei den Ästen und bleibt mit ihnen liegen; wandern
        // alle zusammengefassten Punkte, geht sie mit
        let kids = &map.nodes[s.id].children;
        let all = kids.iter().any(|&c| branch[c]) && kids.iter().all(|&c| branch[c] || map.nodes[c].free.is_some());
        let list = if all || (branch[s.id] && s.id != layout.root) { &mut moving } else { &mut obstacles };
        list.push(area(s.label));
        let offset = if matches!(s.dir, Dir::Left | Dir::Up) { -12.0 } else { 0.0 };
        let start = s.span.0.min(s.span.1);
        let width = (s.span.1 - s.span.0).abs().max(1.0);
        let brace = if matches!(s.dir, Dir::Left | Dir::Right) {
            Rect { x: s.at + offset, y: start, w: 12.0, h: width }
        } else {
            Rect { x: start, y: s.at + offset, w: width, h: 12.0 }
        };
        list.push(area(brace));
    }
    // Umrandungen: die eigenen wandern mit, fremde halten den Ast auf. Umrandungen um den Ast
    // selbst wachsen mit und sind kein Hindernis.
    for f in &layout.frames {
        if branch[f.id] {
            moving.push(area(f.rect));
        } else if f.outline.is_empty() && !ids.iter().any(|&i| map.is_ancestor(f.id, i)) {
            obstacles.push(area(f.rect));
        }
    }
    obstacles.extend(fixed.map(area));
    ausrichten(&moving, &obstacles, (delta.0.into(), delta.1.into()), 6.0, tolerance)
}

/// Schritt beim Ziehen am Raster: die Verschiebung von `ids`, mit der `id` auf einer Rasterstelle nahe dem
/// Mausweg `delta` liegt. Ist dort besetzt, zählt nur die freie Achse, sonst die letzte freie
/// Stelle davor.
pub fn drag_on_grid(map: &Map, layout: &Layout, id: NodeId, ids: &[NodeId], delta: (f32, f32), fixed: &[Rect], grid: &crate::grid::GridSetup) -> (f32, f32) {
    let Some(p) = layout.get(id) else { return (0.0, 0.0) };
    let want = grid.snap_delta(&p.rect, delta);
    let mut short = None;
    for t in [want, (want.0, 0.0), (0.0, want.1)] {
        if t.0.abs() < 0.01 && t.1.abs() < 0.01 {
            continue;
        }
        let got = drag_delta(map, layout, ids, t, fixed.iter().copied(), 0.0).map(|a| a.zug.versatz);
        if got.is_some_and(|g| (g.0 as f32 - t.0).abs() < 0.05 && (g.1 as f32 - t.1).abs() < 0.05) {
            return t;
        }
        short = short.or(got);
    }
    // Der Zeiger steht im Hindernis: bis zur letzten Rasterstelle davor
    let Some(g) = short else { return (0.0, 0.0) };
    let step = grid.step();
    let near = grid.snap_delta(&p.rect, (g.0 as f32, g.1 as f32));
    let back = |v: f32, w: f32| if v == 0.0 { 0.0 } else { v - step * w.signum() };
    for t in [near, (back(near.0, want.0), near.1), (near.0, back(near.1, want.1)), (back(near.0, want.0), back(near.1, want.1))] {
        // nie weg vom Zeiger
        if t.0 * want.0 < 0.0 || t.1 * want.1 < 0.0 || (t.0.abs() < 0.01 && t.1.abs() < 0.01) {
            continue;
        }
        let got = drag_delta(map, layout, ids, t, fixed.iter().copied(), 0.0).map(|a| a.zug.versatz);
        if got.is_some_and(|g| (g.0 as f32 - t.0).abs() < 0.05 && (g.1 as f32 - t.1).abs() < 0.05) {
            return t;
        }
    }
    (0.0, 0.0)
}

#[cfg(test)]
mod tests;
