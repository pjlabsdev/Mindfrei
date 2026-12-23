//! Raster über Linienstücken: Kreuzungen und Nachbarschaft, ohne jedes Stück jedes Mal zu prüfen.

use super::*;

pub(super) struct LineIndex<'a> {
    lines: &'a [(P, P)],
    x0: f32,
    y0: f32,
    inv: f32,
    cols: usize,
    rows: usize,
    /// Einträge der Zelle `k`: `items[first[k]..first[k + 1]]`
    first: Vec<u32>,
    items: Vec<u32>,
    /// zuletzt gezählte Strecke je Linienstück (gegen doppeltes Zählen über mehrere Zellen)
    seen: std::cell::RefCell<(u32, Vec<u32>)>,
}

impl<'a> LineIndex<'a> {
    const CELLS: f32 = 160.0;

    pub(super) fn new(lines: &'a [(P, P)]) -> Self {
        let bb = bounds_of(lines.iter().flat_map(|&(a, b)| [a, b]));
        let size = (bb.w.max(bb.h) / Self::CELLS).max(16.0);
        let ok = lines.len() >= 16 && bb.w.is_finite() && bb.h.is_finite();
        let (cols, rows) = if ok { ((bb.w / size) as usize + 1, (bb.h / size) as usize + 1) } else { (0, 0) };
        let mut index = Self { lines, x0: bb.x, y0: bb.y, inv: 1.0 / size, cols, rows, first: Vec::new(), items: Vec::new(), seen: Default::default() };
        if ok {
            // erst zählen, dann einsortieren: alle Zellen liegen in einer Liste
            let mut first = vec![0u32; cols * rows + 1];
            let cells = |a: P, b: P| index.span(a, b).into_iter().flat_map(move |(c0, c1, r0, r1)| (r0..=r1).flat_map(move |r| (c0..=c1).map(move |c| r * cols + c)));
            for &(a, b) in lines {
                cells(a, b).for_each(|k| first[k + 1] += 1);
            }
            for k in 1..first.len() {
                first[k] += first[k - 1];
            }
            let mut items = vec![0u32; first[cols * rows] as usize];
            let mut next = first.clone();
            for (i, &(a, b)) in lines.iter().enumerate() {
                cells(a, b).for_each(|k| {
                    items[next[k] as usize] = i as u32;
                    next[k] += 1;
                });
            }
            (index.first, index.items) = (first, items);
            index.seen.borrow_mut().1 = vec![0; lines.len()];
        }
        index
    }

    /// Zellbereich (Spalten, Zeilen) der Strecke a–b, auf das Raster beschnitten.
    fn span(&self, a: P, b: P) -> Option<(usize, usize, usize, usize)> {
        let key = |v: f32, o: f32| floor((v - o) * self.inv);
        let (c0, c1) = (key(a.0.min(b.0), self.x0), key(a.0.max(b.0), self.x0));
        let (r0, r1) = (key(a.1.min(b.1), self.y0), key(a.1.max(b.1), self.y0));
        let (cols, rows) = (self.cols as f32, self.rows as f32);
        if !(c1 >= 0.0 && r1 >= 0.0 && c0 < cols && r0 < rows) {
            return None;
        }
        let clamp = |v: f32, n: f32| v.clamp(0.0, n - 1.0) as usize;
        Some((clamp(c0, cols), clamp(c1, cols), clamp(r0, rows), clamp(r1, rows)))
    }

    /// Zahl der Kreuzungen der Streckenzüge durch `pts` mit allen Linienstücken.
    pub(super) fn crossings(&self, pts: &[P]) -> usize {
        if self.first.is_empty() {
            return pts.windows(2).map(|w| self.lines.iter().filter(|&&(c, d)| crate::route::seg_cross(w[0], w[1], c, d)).count()).sum();
        }
        let mut seen = self.seen.borrow_mut();
        let (stamp, marks) = &mut *seen;
        let mut n = 0;
        for w in pts.windows(2) {
            let Some((c0, c1, r0, r1)) = self.span(w[0], w[1]) else { continue };
            *stamp = stamp.wrapping_add(1);
            if *stamp == 0 {
                marks.iter_mut().for_each(|m| *m = 0);
                *stamp = 1;
            }
            for r in r0..=r1 {
                for &k in &self.items[self.first[r * self.cols + c0] as usize..self.first[r * self.cols + c1 + 1] as usize] {
                    let m = &mut marks[k as usize];
                    if *m != *stamp {
                        *m = *stamp;
                        let (p, q) = self.lines[k as usize];
                        n += crate::route::seg_cross(w[0], w[1], p, q) as usize;
                    }
                }
            }
        }
        n
    }

    /// Ruft `f` für alle Linienstücke auf, die im Rechteck um a–b (um `d` erweitert) liegen können.
    /// Ein Stück kann mehrmals vorkommen. Hört auf, sobald `f` wahr liefert.
    pub(super) fn any_near(&self, a: P, b: P, d: f32, mut f: impl FnMut(P, P) -> bool) -> bool {
        if self.first.is_empty() {
            return self.lines.iter().any(|&(p, q)| f(p, q));
        }
        let lo = (a.0.min(b.0) - d, a.1.min(b.1) - d);
        let hi = (a.0.max(b.0) + d, a.1.max(b.1) + d);
        let Some((c0, c1, r0, r1)) = self.span(lo, hi) else { return false };
        // die Zellen einer Zeile liegen hintereinander
        (r0..=r1).any(|r| {
            self.items[self.first[r * self.cols + c0] as usize..self.first[r * self.cols + c1 + 1] as usize].iter().any(|&k| {
                let (p, q) = self.lines[k as usize];
                f(p, q)
            })
        })
    }
}

/// Kreuzt der Linienzug `a` den Linienzug `b` oder läuft er dicht an ihm entlang?
pub(crate) fn meets(a: &[P], b: &[P]) -> bool {
    let segs: Vec<(P, P)> = b.windows(2).map(|w| (w[0], w[1])).collect();
    let index = LineIndex::new(&segs);
    a.windows(2).any(|w| index.any_near(w[0], w[1], 10.0, |p, q| crate::route::seg_cross(w[0], w[1], p, q) || seg_dist(w[0], p, q) < 10.0 || seg_dist(p, w[0], w[1]) < 10.0))
}
