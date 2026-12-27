//! Zellnamen in Formeln nachführen: Wandert eine Zelle, zeigt `=B2*C2` danach auf ihren neuen Platz.

use super::formula::{cell_name, parse_cell, At};
use super::TableFmt;

/// Richtungen, die sich beim Spiegeln der Tabelle vertauschen
const TURN: [(&str, &str); 4] = [("ABOVE", "LEFT"), ("BELOW", "RIGHT"), ("ÜBER", "LINKS"), ("UNTER", "RECHTS")];

/// Ein Stück einer Formel.
enum Part<'a> {
    Text(&'a str),
    Cell(At),
    /// linke obere und rechte untere Zelle
    Range(At, At),
}

fn parts(f: &str) -> Vec<Part<'_>> {
    let word = |from: usize| from + f[from..].find(|c: char| !c.is_alphanumeric()).unwrap_or(f.len() - from);
    let cell = |from: usize, to: usize| parse_cell(&f[from..to].to_uppercase()).filter(|_| !f[to..].trim_start().starts_with('('));
    let gap = |from: usize| from + f[from..].len() - f[from..].trim_start().len();
    let (mut out, mut i) = (Vec::new(), 0);
    while let Some(c) = f[i..].chars().next() {
        if !c.is_alphanumeric() {
            out.push(Part::Text(&f[i..i + c.len_utf8()]));
            i += c.len_utf8();
            continue;
        }
        let end = word(i);
        let Some(a) = cell(i, end) else {
            out.push(Part::Text(&f[i..end]));
            i = end;
            continue;
        };
        let other = f[gap(end)..].strip_prefix(':').map(|_| gap(gap(end) + 1)).and_then(|b| Some((cell(b, word(b))?, word(b))));
        match other {
            Some((b, to)) => {
                out.push(Part::Range((a.0.min(b.0), a.1.min(b.1)), (a.0.max(b.0), a.1.max(b.1))));
                i = to;
            }
            None => {
                out.push(Part::Cell(a));
                i = end;
            }
        }
    }
    out
}

impl TableFmt {
    /// Zellnamen in allen Formeln ändern. Gibt es eine Zelle nicht mehr (`None`), fällt die Formel weg
    /// und ihr letztes Ergebnis bleibt stehen.
    pub(super) fn move_refs(&mut self, one: impl Fn(At) -> Option<At>, range: impl Fn(At, At) -> Option<(At, At)>) {
        let name = |a: At| cell_name(a.0, a.1);
        for x in self.cells.values_mut() {
            let Some(f) = &x.formula else { continue };
            let new: Option<String> = parts(f)
                .into_iter()
                .map(|p| {
                    Some(match p {
                        Part::Text(t) => t.to_string(),
                        Part::Cell(a) => name(one(a)?),
                        Part::Range(a, b) => range(a, b).map(|(a, b)| format!("{}:{}", name(a), name(b)))?,
                    })
                })
                .collect();
            match new {
                Some(f) => x.formula = Some(f),
                None => *x = x.without_formula(),
            }
        }
    }

    /// Zeilen sind Spalten geworden: aus `B1` wird `A2`, aus `ABOVE` wird `LEFT`.
    pub(super) fn flip_refs(&mut self) {
        self.move_refs(|a| Some((a.1, a.0)), |a, b| Some(((a.1, a.0), (b.1, b.0))));
        for f in self.cells.values_mut().filter_map(|x| x.formula.as_mut()) {
            let turned = |w: &str| TURN.iter().find_map(|(a, b)| if w == *a { Some(*b) } else { (w == *b).then_some(*a) });
            *f = parts(f)
                .into_iter()
                .map(|p| match p {
                    Part::Text(t) => turned(&t.to_uppercase()).unwrap_or(t).to_string(),
                    Part::Cell(a) => cell_name(a.0, a.1),
                    Part::Range(a, b) => format!("{}:{}", cell_name(a.0, a.1), cell_name(b.0, b.1)),
                })
                .collect();
        }
    }
}
