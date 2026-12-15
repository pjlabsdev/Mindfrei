//! Berechnet die Positionen aller sichtbaren Knoten in Weltkoordinaten.

use crate::model::{Map, NodeId, Side};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum LayoutKind {
    /// Klassische Mindmap: Äste links und rechts der Mitte
    Mindmap,
    /// Logisches Diagramm: alle Äste nach rechts
    Logic,
    /// Organigramm: von oben nach unten
    OrgChart,
}

impl LayoutKind {
    pub const ALL: [LayoutKind; 3] = [LayoutKind::Mindmap, LayoutKind::Logic, LayoutKind::OrgChart];
    pub fn label(self) -> &'static str {
        match self {
            LayoutKind::Mindmap => "Mindmap",
            LayoutKind::Logic => "Logisches Diagramm",
            LayoutKind::OrgChart => "Organigramm",
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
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
    pub depth: usize,
    /// Richtung, in die der Unterbaum wächst
    pub dir: Dir,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dir {
    Right,
    Left,
    Down,
}

pub struct Layout {
    pub placed: Vec<Placed>,
    /// Index in `placed` je NodeId (None = unsichtbar)
    pub index: Vec<Option<usize>>,
    pub bounds: Rect,
}

impl Layout {
    pub fn get(&self, id: NodeId) -> Option<&Placed> {
        self.index.get(id).copied().flatten().map(|i| &self.placed[i])
    }

    pub fn hit(&self, x: f32, y: f32) -> Option<NodeId> {
        self.placed.iter().rev().find(|p| p.rect.contains(x, y)).map(|p| p.id)
    }
}

/// Größe eines Knotens (Breite, Höhe) in Welteinheiten.
pub type Measure<'a> = dyn Fn(NodeId, usize) -> (f32, f32) + 'a;

pub struct Spacing {
    pub level_gap: [f32; 3],
    pub sibling_gap: [f32; 3],
}

impl Default for Spacing {
    fn default() -> Self {
        Self { level_gap: [80.0, 48.0, 36.0], sibling_gap: [28.0, 10.0, 6.0] }
    }
}

fn gap(arr: &[f32; 3], depth: usize) -> f32 {
    arr[depth.min(2)]
}

pub fn compute(map: &Map, kind: LayoutKind, measure: &Measure) -> Layout {
    let n = map.nodes.len();
    let sp = Spacing::default();
    let mut size = vec![(0.0f32, 0.0f32); n];
    let mut depth = vec![0usize; n];
    for id in map.preorder() {
        let d = map.depth(id);
        depth[id] = d;
        size[id] = measure(id, d);
    }

    let visible_children = |id: NodeId| -> Vec<NodeId> {
        if map.nodes[id].folded {
            Vec::new()
        } else {
            map.nodes[id].children.clone()
        }
    };

    // Ausdehnung des Unterbaums quer zur Wachstumsrichtung
    let mut extent = vec![0.0f32; n];
    fn calc_extent(
        id: NodeId,
        map: &Map,
        size: &[(f32, f32)],
        depth: &[usize],
        extent: &mut [f32],
        vertical: bool,
        sp: &Spacing,
        vis: &dyn Fn(NodeId) -> Vec<NodeId>,
    ) -> f32 {
        let own = if vertical { size[id].0 } else { size[id].1 };
        let kids = vis(id);
        if kids.is_empty() {
            extent[id] = own;
            return own;
        }
        let mut sum = 0.0;
        for (i, &c) in kids.iter().enumerate() {
            if i > 0 {
                sum += gap(&sp.sibling_gap, depth[c]);
            }
            sum += calc_extent(c, map, size, depth, extent, vertical, sp, vis);
        }
        extent[id] = own.max(sum);
        extent[id]
    }

    let mut placed: Vec<Placed> = Vec::new();
    let mut index = vec![None; n];

    #[allow(clippy::too_many_arguments)]
    fn place(
        id: NodeId,
        main: f32,
        cross_center: f32,
        dir: Dir,
        map: &Map,
        size: &[(f32, f32)],
        depth: &[usize],
        extent: &[f32],
        sp: &Spacing,
        vis: &dyn Fn(NodeId) -> Vec<NodeId>,
        placed: &mut Vec<Placed>,
        index: &mut [Option<usize>],
    ) {
        let (w, h) = size[id];
        let rect = match dir {
            Dir::Right => Rect { x: main, y: cross_center - h / 2.0, w, h },
            Dir::Left => Rect { x: main - w, y: cross_center - h / 2.0, w, h },
            Dir::Down => Rect { x: cross_center - w / 2.0, y: main, w, h },
        };
        index[id] = Some(placed.len());
        placed.push(Placed { id, rect, depth: depth[id], dir });
        let kids = vis(id);
        if kids.is_empty() {
            return;
        }
        let total: f32 = kids.iter().map(|&c| extent[c]).sum::<f32>()
            + kids.iter().skip(1).map(|&c| gap(&sp.sibling_gap, depth[c])).sum::<f32>();
        let mut cursor = cross_center - total / 2.0;
        let g = gap(&sp.level_gap, depth[id]);
        let child_main = match dir {
            Dir::Right => rect.right() + g,
            Dir::Left => rect.x - g,
            Dir::Down => rect.bottom() + g,
        };
        for (i, &c) in kids.iter().enumerate() {
            if i > 0 {
                cursor += gap(&sp.sibling_gap, depth[c]);
            }
            let cc = cursor + extent[c] / 2.0;
            place(c, child_main, cc, dir, map, size, depth, extent, sp, vis, placed, index);
            cursor += extent[c];
        }
    }

    let root = map.root;
    let (rw, rh) = size[root];
    let root_rect = Rect { x: -rw / 2.0, y: -rh / 2.0, w: rw, h: rh };
    index[root] = Some(0);
    placed.push(Placed { id: root, rect: root_rect, depth: 0, dir: Dir::Right });

    let vertical = kind == LayoutKind::OrgChart;
    let kids = visible_children(root);
    for &c in &kids {
        calc_extent(c, map, &size, &depth, &mut extent, vertical, &sp, &visible_children);
    }

    let groups: Vec<(Dir, Vec<NodeId>)> = match kind {
        LayoutKind::Mindmap => {
            let r: Vec<_> = kids.iter().copied().filter(|&c| map.nodes[c].side == Side::Right).collect();
            let l: Vec<_> = kids.iter().copied().filter(|&c| map.nodes[c].side == Side::Left).collect();
            vec![(Dir::Right, r), (Dir::Left, l)]
        }
        LayoutKind::Logic => vec![(Dir::Right, kids.clone())],
        LayoutKind::OrgChart => vec![(Dir::Down, kids.clone())],
    };

    for (dir, group) in groups {
        if group.is_empty() {
            continue;
        }
        let total: f32 = group.iter().map(|&c| extent[c]).sum::<f32>()
            + group.iter().skip(1).map(|_| gap(&sp.sibling_gap, 1)).sum::<f32>();
        let mut cursor = -total / 2.0;
        let main = match dir {
            Dir::Right => root_rect.right() + gap(&sp.level_gap, 0),
            Dir::Left => root_rect.x - gap(&sp.level_gap, 0),
            Dir::Down => root_rect.bottom() + gap(&sp.level_gap, 0),
        };
        for (i, &c) in group.iter().enumerate() {
            if i > 0 {
                cursor += gap(&sp.sibling_gap, 1);
            }
            let cc = cursor + extent[c] / 2.0;
            place(c, main, cc, dir, map, &size, &depth, &extent, &sp, &visible_children, &mut placed, &mut index);
            cursor += extent[c];
        }
    }

    let mut b = root_rect;
    let (mut x0, mut y0, mut x1, mut y1) = (b.x, b.y, b.right(), b.bottom());
    for p in &placed {
        x0 = x0.min(p.rect.x);
        y0 = y0.min(p.rect.y);
        x1 = x1.max(p.rect.right());
        y1 = y1.max(p.rect.bottom());
    }
    b = Rect { x: x0, y: y0, w: x1 - x0, h: y1 - y0 };
    Layout { placed, index, bounds: b }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Map {
        let mut m = Map::new("Root");
        for i in 0..6 {
            let b = m.add_child(m.root, &format!("Ast {i}"));
            for j in 0..3 {
                m.add_child(b, &format!("Punkt {i}.{j}"));
            }
        }
        m
    }

    #[test]
    fn no_overlaps_mindmap() {
        let m = sample();
        for kind in LayoutKind::ALL {
            let l = compute(&m, kind, &|_, d| (if d == 0 { 160.0 } else { 90.0 }, 24.0));
            assert_eq!(l.placed.len(), m.count());
            for a in &l.placed {
                for b in &l.placed {
                    if a.id == b.id {
                        continue;
                    }
                    let overlap = a.rect.x < b.rect.right()
                        && b.rect.x < a.rect.right()
                        && a.rect.y < b.rect.bottom()
                        && b.rect.y < a.rect.bottom();
                    assert!(!overlap, "{kind:?}: {} überlappt {}", a.id, b.id);
                }
            }
        }
    }

    #[test]
    fn folded_hides_children() {
        let mut m = sample();
        let b = m.nodes[m.root].children[0];
        m.nodes[b].folded = true;
        let l = compute(&m, LayoutKind::Mindmap, &|_, _| (80.0, 20.0));
        assert_eq!(l.placed.len(), m.count() - 3);
    }
}
