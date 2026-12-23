//! Zeilen des Gantt-Diagramms: Aufgaben mit Datum und darüber die Punkte, zu denen sie gehören.
//! Die Ansicht und das Excel-Blatt zeigen dieselben Zeilen.

use super::Dates;
use crate::model::{Map, NodeId, TASK_PROGRESS};
use std::collections::HashSet;

/// Eine Zeile.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Row {
    pub id: NodeId,
    pub start: Option<i64>,
    pub end: Option<i64>,
    /// Fortschritt von 0 bis 1
    pub progress: f32,
    /// Sammelbalken: Punkt ohne eigenes Datum über Aufgaben mit Datum
    pub summary: bool,
    /// hat Aufgaben unter sich, lässt sich also zuklappen
    pub parent: bool,
}

/// Zeitraum und erledigte Arbeitstage aller Aufgaben unter einem Punkt.
#[derive(Clone, Copy, Default)]
struct Sum {
    span: Option<(i64, i64)>,
    days: f32,
    done: f32,
}

impl Sum {
    fn add(&mut self, o: Sum) {
        self.span = match (self.span, o.span) {
            (Some(a), Some(b)) => Some((a.0.min(b.0), a.1.max(b.1))),
            (a, b) => a.or(b),
        };
        self.days += o.days;
        self.done += o.done;
    }
}

/// Alle sichtbaren Zeilen in der Reihenfolge der Map. `dates` liefert die gezeigten Daten, unter
/// Punkten in `closed` steht nichts. Das zentrale Thema bekommt keinen Sammelbalken.
pub fn rows(map: &Map, dates: impl Fn(NodeId) -> Dates, closed: &HashSet<NodeId>) -> Vec<Row> {
    let order = map.preorder();
    let mut below = vec![Sum::default(); map.nodes.len()];
    let progress = |id: NodeId| map.nodes[id].attr(TASK_PROGRESS).and_then(|v| v.trim_end_matches('%').trim().parse::<f32>().ok()).unwrap_or(0.0).clamp(0.0, 100.0) / 100.0;
    // von unten nach oben zusammenzählen: eigene Daten einer Aufgabe gelten statt der ihrer Unterpunkte
    for &id in order.iter().rev() {
        let (s, e) = dates(id);
        let all = match (s.or(e), e.or(s)) {
            (Some(a), Some(b)) => {
                let days = crate::more::workdays(a, b).max(1) as f32;
                Sum { span: Some((a, b)), days, done: days * progress(id) }
            }
            _ => below[id],
        };
        if let Some(p) = map.nodes[id].parent {
            below[p].add(all);
        }
    }
    let mut hidden = vec![false; map.nodes.len()];
    let mut out = Vec::new();
    for id in order {
        if map.nodes[id].parent.is_some_and(|p| hidden[p] || closed.contains(&p)) {
            hidden[id] = true;
            continue;
        }
        let (start, end) = dates(id);
        let sum = below[id];
        if start.is_some() || end.is_some() {
            out.push(Row { id, start, end, progress: progress(id), summary: false, parent: sum.span.is_some() });
        } else if let Some((a, b)) = sum.span.filter(|_| id != map.root) {
            out.push(Row { id, start: Some(a), end: Some(b), progress: sum.done / sum.days.max(1.0), summary: true, parent: true });
        }
    }
    out
}
