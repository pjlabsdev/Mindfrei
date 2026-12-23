//! Zwischenstand einer Anordnung, während die Punkte an ihren neuen Platz gleiten.

use super::*;
use crate::route::Path;

type Shift = (f32, f32);

fn at(p: (f32, f32), d: Shift) -> (f32, f32) {
    (p.0 + d.0, p.1 + d.1)
}

fn rect(r: Rect, d: Shift) -> Rect {
    Rect { x: r.x + d.0, y: r.y + d.1, ..r }
}

/// Punkt `i` von `n` einer Linie, deren Enden um `a` und `b` verschoben sind.
fn along(a: Shift, b: Shift, i: usize, n: usize) -> Shift {
    let t = i as f32 / n.saturating_sub(1).max(1) as f32;
    (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)
}

fn path(p: &Path, a: Shift, b: Shift) -> Path {
    let n = p.len() * 4;
    p.iter().enumerate().map(|(k, c)| std::array::from_fn(|j| at(c[j], along(a, b, k * 4 + j, n)))).collect()
}

impl Layout {
    /// Dieselbe Anordnung, jeder Punkt um `shift` versetzt. Linien, Klammern und Flächen gehen mit;
    /// ohne Versatz ist das Ergebnis genau die Anordnung selbst.
    pub fn moved(&self, map: &Map, shift: &dyn Fn(NodeId) -> Shift) -> Layout {
        let parent = |id: NodeId| map.nodes.get(id).and_then(|n| n.parent).filter(|&p| self.get(p).is_some()).map_or((0.0, 0.0), shift);
        // Klammern und Umrandungen umfassen mehrere Punkte: mittlerer Versatz der Unterpunkte
        let group = |id: NodeId| {
            let kids: Vec<Shift> = map.nodes.get(id).map(|n| n.children.iter().filter(|&&c| self.get(c).is_some()).map(|&c| shift(c)).collect()).unwrap_or_default();
            if kids.is_empty() {
                return shift(id);
            }
            let n = kids.len() as f32;
            (kids.iter().map(|k| k.0).sum::<f32>() / n, kids.iter().map(|k| k.1).sum::<f32>() / n)
        };
        let still = |d: Shift| d == (0.0, 0.0);
        let mut out = self.clone();
        for p in &mut out.placed {
            let d = shift(p.id);
            if !still(d) {
                p.rect = rect(p.rect, d);
                p.callout = p.callout.map(|r| rect(r, d));
            }
        }
        let curves = self.curves.iter().enumerate().map(|(i, c)| {
            let (Some(c), Some(p)) = (c, self.placed.get(i)) else { return c.clone() };
            let (a, b) = (parent(p.id), shift(p.id));
            if still(a) && still(b) { Some(c.clone()) } else { Some(std::sync::Arc::new(path(c, a, b))) }
        });
        out.curves = std::sync::Arc::new(curves.collect());
        let arrows = self.arrow_paths.iter().enumerate().map(|(i, c)| {
            let (Some(c), Some(w)) = (c, map.arrows.get(i)) else { return c.clone() };
            let (a, b) = (shift(w.from), shift(w.to));
            if still(a) && still(b) { Some(c.clone()) } else { Some(path(c, a, b)) }
        });
        out.arrow_paths = std::sync::Arc::new(arrows.collect());
        for (id, pts) in &mut out.links {
            let (a, b, n) = (parent(*id), shift(*id), pts.len());
            for (i, p) in pts.iter_mut().enumerate() {
                *p = at(*p, along(a, b, i, n));
            }
        }
        for s in &mut out.summaries {
            let d = group(s.id);
            s.label = rect(s.label, d);
            let (across, out) = if matches!(s.dir, Dir::Left | Dir::Right) { (d.1, d.0) } else { (d.0, d.1) };
            s.span = (s.span.0 + across, s.span.1 + across);
            s.at += out;
        }
        for f in &mut out.frames {
            let d = group(f.id);
            f.rect = rect(f.rect, d);
            f.outline.iter_mut().for_each(|p| *p = at(*p, d));
        }
        for p in &mut out.panels {
            // Ringabschnitte liegen alle um dieselbe Mitte
            p.rect = rect(p.rect, shift(if p.ring.is_some() { self.root } else { p.id }));
        }
        let d = shift(self.root);
        out.axes.iter_mut().flatten().for_each(|p| *p = at(*p, d));
        out
    }
}
