//! Raster der Arbeitsfläche: Aussehen (Punkte, Linien, Kreuze), Abstand in mm, kräftigere
//! Hauptlinien, Farbe, Mitdrucken und das Ausrichten von Punkten am Raster.
//!
//! Das Raster geht vom Mittelpunkt der Map aus (Weltkoordinate 0, 0) und liegt damit fest,
//! unabhängig vom Blatt. 1 mm gilt bei Maßstab 1:1.

use crate::layout::Rect;
use crate::model::{Map, NodeId};
use crate::page::MM_TO_PT;
use serde::{Deserialize, Serialize};

mod commands;
pub mod standard;
pub use commands::specs;

/// Kleinster und größter Rasterabstand in mm
pub const STEP_MM: (f32, f32) = (1.0, 100.0);
/// höchstens jede soundsovielte Linie ist eine Hauptlinie
pub const MAJOR_MAX: u32 = 20;

/// Wie das Raster gezeichnet wird.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum GridKind {
    #[default]
    Dots,
    Lines,
    Crosses,
}

impl GridKind {
    pub const ALL: [(GridKind, &'static str, &'static str); 3] = [(GridKind::Dots, "dots", "Punkte"), (GridKind::Lines, "lines", "Linien"), (GridKind::Crosses, "crosses", "Kreuze")];
    pub fn id(self) -> &'static str {
        GridKind::ALL.iter().find(|k| k.0 == self).map_or("dots", |k| k.1)
    }
    pub fn parse(s: &str) -> Option<GridKind> {
        GridKind::ALL.iter().find(|k| k.1 == s).map(|k| k.0)
    }
}

/// Welche Stelle eines Punkts auf das Raster kommt.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Anchor {
    /// linke obere Ecke
    #[default]
    Corner,
    /// Mitte
    Center,
}

impl Anchor {
    pub const ALL: [(Anchor, &'static str, &'static str); 2] = [(Anchor::Corner, "corner", "Linke obere Ecke"), (Anchor::Center, "center", "Mitte des Punkts")];
    pub fn id(self) -> &'static str {
        Anchor::ALL.iter().find(|a| a.0 == self).map_or("corner", |a| a.1)
    }
    pub fn parse(s: &str) -> Option<Anchor> {
        Anchor::ALL.iter().find(|a| a.1 == s).map(|a| a.0)
    }
}

/// Einstellungen des Rasters; ob es zu sehen ist, steht in `MapStyle::grid`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GridSetup {
    pub kind: GridKind,
    pub step_mm: f32,
    /// jede soundsovielte Linie kräftiger; 0 = keine Hauptlinien
    pub major: u32,
    /// eigene Farbe (#rrggbb); None = passend zum Papier
    pub color: Option<String>,
    /// Deckkraft in Prozent
    pub strength: u32,
    /// Punkte rasten beim Ziehen am Raster ein
    pub snap: bool,
    pub anchor: Anchor,
    /// Raster auch in Druck, PDF und Bildern
    pub print: bool,
}

impl Default for GridSetup {
    fn default() -> Self {
        GridSetup { kind: GridKind::Dots, step_mm: 10.0, major: 0, color: None, strength: 100, snap: false, anchor: Anchor::Corner, print: false }
    }
}

/// Fertige Raster: (Kennung, Name, Art, Abstand in mm, Hauptlinien).
pub const PRESETS: [(&str, &str, GridKind, f32, u32); 5] = [
    ("dots", "Punkte 10 mm", GridKind::Dots, 10.0, 0),
    ("dots5", "Punkte 5 mm", GridKind::Dots, 5.0, 0),
    ("squared", "Kariert 5 mm", GridKind::Lines, 5.0, 0),
    ("millimeter", "Millimeterpapier", GridKind::Lines, 1.0, 10),
    ("drawing", "Zeichenraster 5 mm mit Hauptlinien", GridKind::Lines, 5.0, 5),
];

impl GridSetup {
    /// Abstand in Punkten der Arbeitsfläche
    pub fn step(&self) -> f32 {
        self.step_mm.clamp(STEP_MM.0, STEP_MM.1) * MM_TO_PT
    }

    /// Entspricht das Raster dieser Vorlage (Art, Abstand, Hauptlinien)?
    pub fn is_preset(&self, id: &str) -> bool {
        PRESETS.iter().any(|p| p.0 == id && p.2 == self.kind && (p.3 - self.step_mm).abs() < 0.01 && p.4 == self.major)
    }

    /// Verschiebung `delta` so ändern, dass `r` danach am Raster liegt.
    pub fn snap_delta(&self, r: &Rect, delta: (f32, f32)) -> (f32, f32) {
        let s = self.step();
        let a = self.anchor_of(r);
        let to = |a: f32, d: f32| ((a + d) / s).round() * s - a;
        (to(a.0, delta.0), to(a.1, delta.1))
    }

    /// Stelle eines Punkts, die auf dem Raster liegen soll.
    pub fn anchor_of(&self, r: &Rect) -> (f32, f32) {
        match self.anchor {
            Anchor::Corner => (r.x, r.y),
            Anchor::Center => r.center(),
        }
    }

    pub fn encode(&self) -> String {
        format!("{}:{}:{}:{}:{}:{}:{}:{}", self.kind.id(), self.step_mm, self.major, self.color.as_deref().unwrap_or(""), self.strength, self.snap, self.anchor.id(), self.print)
    }

    pub fn decode(s: &str) -> Self {
        let mut g = GridSetup::default();
        let mut it = s.trim().split(':');
        let mut next = || it.next().unwrap_or("");
        g.kind = GridKind::parse(next()).unwrap_or_default();
        if let Some(v) = next().parse::<f32>().ok().filter(|v| v.is_finite()) {
            g.step_mm = v.clamp(STEP_MM.0, STEP_MM.1);
        }
        g.major = next().parse::<u32>().unwrap_or(0).min(MAJOR_MAX);
        g.color = crate::theme::valid_color(next()).filter(|c| !crate::theme::is_no_color(Some(c)));
        g.strength = next().parse::<u32>().unwrap_or(100).clamp(10, 100);
        g.snap = next() == "true";
        g.anchor = Anchor::parse(next()).unwrap_or_default();
        g.print = next() == "true";
        g
    }
}

/// Lage eines Punkts auf der Arbeitsfläche, wie sie die Oberfläche misst.
#[derive(Clone, Copy, Debug)]
pub struct Spot {
    pub id: NodeId,
    pub rect: Rect,
    /// Sprechblase am Punkt
    pub callout: Option<Rect>,
}

/// Legt Punkte an das Raster: `ids` mit ihren Unterpunkten als Ganzes, ohne `ids` jeden Punkt der
/// Map einzeln. `spots` ist die jetzige Lage in Vorordnung (Eltern vor Kindern). Ein Punkt weicht
/// auf die nächste freie Rasterstelle aus, wenn er sonst einen anderen verdecken würde. Das
/// zentrale Thema und gesperrte Punkte bleiben unverändert. Gibt die Zahl verschobener Punkte zurück.
pub fn align(map: &mut Map, setup: &GridSetup, spots: &[Spot], ids: Option<&[NodeId]>) -> usize {
    let n = map.nodes.len();
    // Verschiebung jedes Punkts samt der geerbten seiner Eltern
    let mut shift = vec![(0.0f32, 0.0f32); n];
    // schon gesetzte Punkte: Lage vorher und jetzt
    let mut settled = Settled::default();
    let inside = |map: &Map, id: NodeId| ids.is_none_or(|l| l.iter().any(|&a| a == id || map.is_ancestor(a, id)));
    if ids.is_some() {
        // alles, was liegen bleibt, ist im Weg
        spots.iter().filter(|s| !inside(map, s.id)).flat_map(rects).for_each(|r| settled.add(r, r));
    }
    let step = setup.step();
    let mut moved = 0;
    for s in spots {
        if s.id >= n || !inside(map, s.id) {
            continue;
        }
        let inherited = map.nodes[s.id].parent.map_or((0.0, 0.0), |p| shift[p]);
        let wanted = s.id != map.root && !map.nodes[s.id].locked() && ids.is_none_or(|l| l.contains(&s.id));
        let mut total = inherited;
        if wanted {
            // bei einer Auswahl wandert der ganze Zweig mit und braucht Platz
            let group: Vec<Rect> = if ids.is_some() { spots.iter().filter(|o| o.id == s.id || map.is_ancestor(s.id, o.id)).flat_map(rects).collect() } else { rects(s).collect() };
            let near = setup.snap_delta(&s.rect, inherited);
            total = free_spot(&group, &settled, near, step);
        }
        shift[s.id] = total;
        rects(s).for_each(|r| settled.add(r, shifted(r, total)));
        let own = (total.0 - inherited.0, total.1 - inherited.1);
        if own.0.abs() > 0.01 || own.1.abs() > 0.01 {
            let root = map.root;
            let n = &mut map.nodes[s.id];
            // ein freies Thema trägt seine Lage selbst (gilt nur direkt unter dem zentralen Thema)
            let free = n.free.is_some() && n.parent == Some(root);
            let o = if free { n.free } else { n.offset }.unwrap_or_default();
            let at = Some((o.0 + own.0, o.1 + own.1));
            if free { n.free = at } else { n.offset = at }
            moved += 1;
        }
    }
    moved
}

fn rects(s: &Spot) -> impl Iterator<Item = Rect> {
    [Some(s.rect), s.callout].into_iter().flatten()
}

/// Schon gesetzte Flächen (vorher, jetzt), nach ihrer jetzigen Lage in Kacheln abgelegt: Bei
/// großen Maps wird so nur mit den Nachbarn verglichen und nicht mit allen Punkten.
#[derive(Default)]
struct Settled {
    items: Vec<(Rect, Rect)>,
    tiles: std::collections::HashMap<(i32, i32), Vec<usize>>,
}

impl Settled {
    const TILE: f32 = 256.0;

    /// Kacheln, die `r` mit 2 pt Abstand berührt.
    fn tiles(r: &Rect) -> impl Iterator<Item = (i32, i32)> {
        let t = |v: f32| (v / Self::TILE).floor() as i32;
        let (y0, y1) = (t(r.y - 2.0), t(r.y + r.h + 2.0));
        (t(r.x - 2.0)..=t(r.x + r.w + 2.0)).flat_map(move |x| (y0..=y1).map(move |y| (x, y)))
    }

    fn add(&mut self, before: Rect, now: Rect) {
        for t in Self::tiles(&now) {
            self.tiles.entry(t).or_default().push(self.items.len());
        }
        self.items.push((before, now));
    }

    /// Verdeckt `from`, nach `to` verschoben, eine Fläche, die es vorher nicht verdeckt hat?
    fn hit(&self, from: &Rect, to: &Rect) -> bool {
        Self::tiles(to).filter_map(|t| self.tiles.get(&t)).flatten().any(|&i| {
            let (before, now) = &self.items[i];
            near_each(to, now, 2.0) && !near_each(from, before, 0.0)
        })
    }
}

/// Kommen sich zwei Flächen näher als `gap`?
fn near_each(a: &Rect, b: &Rect, gap: f32) -> bool {
    a.x < b.x + b.w + gap && b.x < a.x + a.w + gap && a.y < b.y + b.h + gap && b.y < a.y + a.h + gap
}

fn shifted(r: Rect, d: (f32, f32)) -> Rect {
    Rect { x: r.x + d.0, y: r.y + d.1, ..r }
}

/// Nächste Verschiebung um ganze Rasterschritte ab `near`, bei der `group` nichts verdeckt. Was
/// schon vorher ineinander lag (Ringe, Blasen), zählt nicht als verdeckt.
fn free_spot(group: &[Rect], settled: &Settled, near: (f32, f32), step: f32) -> (f32, f32) {
    let hits = |d: (f32, f32)| group.iter().any(|g| settled.hit(g, &shifted(*g, d)));
    if !hits(near) {
        return near;
    }
    // genug Schritte, um auch bei feinem Raster an einem Punkt vorbeizukommen
    let reach = ((120.0 / step).ceil() as i32).clamp(3, 24);
    let mut around: Vec<(i32, i32)> = (-reach..=reach).flat_map(|x| (-reach..=reach).map(move |y| (x, y))).collect();
    // bei gleicher Entfernung lieber senkrecht ausweichen: Geschwister stehen meist untereinander
    around.sort_by_key(|&(x, y)| (x * x + y * y, x.abs()));
    around.into_iter().map(|(x, y)| (near.0 + x as f32 * step, near.1 + y as f32 * step)).find(|&d| !hits(d)).unwrap_or(near)
}

#[cfg(test)]
mod tests;
