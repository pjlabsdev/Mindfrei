//! Wegsuche im Kostenfeld: von allen Anschlüssen zugleich zu allen Anschlüssen.

use super::*;

/// Anfang oder Ende einer Suche.
pub(super) struct Gate {
    pub(super) at: P,
    /// Laufrichtung an dieser Stelle
    pub(super) dir: P,
    pub(super) cost: f32,
}

/// Kosten einer Achtelwendung. Mehr als eine Achtelwendung je Zelle gibt es nicht: so hat jede
/// Kehre Platz für einen Bogen.
const TURN: f32 = 11.0;

/// Etwas überschätzter Restweg: die Suche läuft gezielter auf das Ziel zu und bleibt trotzdem höchstens
/// um diesen Faktor über dem billigsten Weg.
const HASTE: f32 = 1.1;

/// Nächste der acht Richtungen.
fn heading(d: P) -> usize {
    (0..8).max_by(|&a, &b| dot(unit(DIRS[a]), d).total_cmp(&dot(unit(DIRS[b]), d))).unwrap_or(0)
}

/// Richtungen reihum in Achtelwendungen.
const DIRS: [P; 8] = [(1.0, 0.0), (1.0, 1.0), (0.0, 1.0), (-1.0, 1.0), (-1.0, 0.0), (-1.0, -1.0), (0.0, -1.0), (1.0, -1.0)];

/// A* über das Feld; ein Zustand ist eine Zelle samt Laufrichtung.
/// Liefert den Anfang, das Ende und die Zellen dazwischen.
pub(super) fn search(f: &Field, starts: &[Gate], goals: &[Gate]) -> Option<(usize, usize, Vec<P>)> {
    let n = f.w * f.h * 8;
    let mut g = vec![f32::INFINITY; n + goals.len()];
    let mut prev = vec![u32::MAX; n + goals.len()];
    let ends: Vec<Option<usize>> = goals.iter().map(|t| f.cell_of(t.at).map(|(x, y)| f.idx(x, y) * 8 + heading(t.dir))).collect();
    // Schätzung je Zelle nur einmal rechnen
    let mut memo = vec![f32::NAN; f.w * f.h];
    let mut guess = |c: usize| {
        if memo[c].is_nan() {
            let p = f.center(c % f.w, c / f.w);
            // die Zielstelle liegt bis zu eine halbe Zelle neben der Mitte ihrer Zelle
            memo[c] = goals.iter().map(|t| (len(sub(p, t.at)) - f.cell).max(0.0) * HASTE + t.cost).fold(f32::INFINITY, f32::min);
        }
        memo[c]
    };
    let mut heap = BinaryHeap::new();
    let begin: Vec<Option<usize>> = starts.iter().map(|s| f.cell_of(s.at).map(|(x, y)| f.idx(x, y) * 8 + heading(s.dir))).collect();
    for (s, i) in starts.iter().zip(&begin) {
        let Some(i) = *i else { continue };
        let c = s.cost + f.cost[i / 8] * f.cell;
        if c < g[i] {
            g[i] = c;
            heap.push(Open(c + guess(i / 8), i as u32, c));
        }
    }
    while let Some(Open(_, i, gi)) = heap.pop() {
        let i = i as usize;
        if i >= n {
            // am Ziel: Zellen zurückverfolgen
            let mut cells = Vec::new();
            let (mut cur, mut first) = (prev[i], 0);
            while cur != u32::MAX {
                first = cur as usize;
                cells.push(f.center(first / 8 % f.w, first / 8 / f.w));
                cur = prev[first];
            }
            cells.reverse();
            let s = (0..starts.len()).filter(|&k| begin[k] == Some(first)).min_by(|&a, &b| starts[a].cost.total_cmp(&starts[b].cost))?;
            return Some((s, i - n, cells));
        }
        // veraltet: der Zustand wurde seitdem billiger erreicht
        if gi > g[i] {
            continue;
        }
        for (k, t) in goals.iter().enumerate() {
            if ends[k] == Some(i) && gi + t.cost < g[n + k] {
                let c = gi + t.cost;
                (g[n + k], prev[n + k]) = (c, i as u32);
                heap.push(Open(c, (n + k) as u32, c));
            }
        }
        let (cell, d) = (i / 8, i % 8);
        let (x, y) = ((cell % f.w) as i32, (cell / f.w) as i32);
        for (k, bend) in [(d, 0.0), ((d + 1) % 8, TURN), ((d + 7) % 8, TURN)] {
            let (dx, dy) = (DIRS[k].0 as i32, DIRS[k].1 as i32);
            let (nx, ny) = (x + dx, y + dy);
            if nx < 0 || ny < 0 || nx as usize >= f.w || ny as usize >= f.h {
                continue;
            }
            let c = f.idx(nx as usize, ny as usize);
            let slant = dx != 0 && dy != 0;
            let step = if slant { std::f32::consts::SQRT_2 } else { 1.0 } * f.cell;
            // schräg an einer Ecke vorbei zählt wie über die Ecke
            let soft = if slant { f.cost[c].max(f.cost[f.idx(nx as usize, y as usize)]).max(f.cost[f.idx(x as usize, ny as usize)]) } else { f.cost[c] };
            let cost = gi + step * (1.0 + soft) + bend + if f.line[c] { CROSS * 0.7 } else { 0.0 };
            let j = c * 8 + k;
            if cost < g[j] {
                (g[j], prev[j]) = (cost, i as u32);
                heap.push(Open(cost + guess(c), j as u32, cost));
            }
        }
    }
    None
}
