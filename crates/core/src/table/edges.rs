//! Linien aus anderen Programmen: Dort hat jede Zelle ihre vier Seiten, hier gehört eine Linie beiden Nachbarn.

use super::*;
use std::collections::BTreeMap;

/// Seiten einer Zelle: oben, unten, links, rechts; `None`: nichts gesagt.
pub(crate) type Sides = [Option<Line>; 4];

/// Gesammelte Linien, je mit der Angabe, ob sie der Zelle selbst gegeben wurden.
#[derive(Default)]
pub(crate) struct Edges {
    h: BTreeMap<(usize, usize), (bool, Line)>,
    v: BTreeMap<(usize, usize), (bool, Line)>,
}

fn add(m: &mut BTreeMap<(usize, usize), (bool, Line)>, at: (usize, usize), own: bool, l: &Line) {
    // was einer Zelle selbst gegeben wurde, geht vor, dann die Linie vor keiner, dann die breitere
    let rank = |own: bool, l: &Line| (own, l.kind != LineKind::None, l.width);
    if m.get(&at).is_none_or(|(o, old)| rank(own, l) > rank(*o, old)) {
        m.insert(at, (own, l.clone()));
    }
}

/// Eine dünne schwarze Linie ist das Übliche und richtet sich nach dem Design der Map.
fn usual(l: &Line, thin: f32) -> bool {
    l.kind == LineKind::Solid && l.width <= thin && matches!(l.color.as_str(), "#000000" | "#cccccc")
}

impl Edges {
    /// Seiten einer Zelle in Zeile `r` über `h` Zeilen und `w` Spalten.
    pub fn cell(&mut self, (r, c): (usize, usize), (h, w): (usize, usize), own: bool, sides: &Sides) {
        for (k, line) in sides.iter().enumerate() {
            let Some(l) = line else { continue };
            match k {
                0 | 1 => (c..c + w).for_each(|c| add(&mut self.h, (if k == 0 { r } else { r + h }, c), own, l)),
                _ => (r..r + h).for_each(|r| add(&mut self.v, (r, if k == 2 { c } else { c + w }), own, l)),
            }
        }
    }

    /// In die Tabelle schreiben, deren erste Zeile hier `from` ist. `thin`: bis zu dieser Breite ist eine schwarze
    /// Linie das Übliche. Gibt es keine einzige Linie, bleibt es bei den Linien des Designs, außer `bare` sagt,
    /// dass die Tabelle wirklich keine haben soll.
    pub fn put(&self, t: &mut Table, from: usize, thin: f32, bare: bool) {
        let any = |m: &BTreeMap<_, (bool, Line)>| m.values().any(|l| l.1.kind != LineKind::None);
        if !any(&self.h) && !any(&self.v) && !(bare && !(self.h.is_empty() && self.v.is_empty())) {
            return;
        }
        let (rows, cols) = (t.rows(), t.cols());
        let given = |l: Option<&(bool, Line)>| match l {
            Some((_, l)) if usual(l, thin) => None,
            Some((_, l)) => Some(l.clone()),
            None => Some(Line::none()),
        };
        let within = |t: &Table, a: (usize, usize), b: (usize, usize)| t.fmt.merge_at(a.0, a.1).is_some_and(|m| m.contains(b.0, b.1));
        for (line, c) in (0..=rows).flat_map(|r| (0..cols).map(move |c| (r, c))) {
            if line > 0 && line < rows && within(t, (line - 1, c), (line, c)) {
                continue;
            }
            if let Some(l) = given(self.h.get(&(from + line, c))) {
                t.fmt.lines_h.insert((line, c), l);
            }
        }
        for (r, line) in (0..rows).flat_map(|r| (0..=cols).map(move |c| (r, c))) {
            if line > 0 && line < cols && within(t, (r, line - 1), (r, line)) {
                continue;
            }
            if let Some(l) = given(self.v.get(&(from + r, line))) {
                t.fmt.lines_v.insert((r, line), l);
            }
        }
    }
}
