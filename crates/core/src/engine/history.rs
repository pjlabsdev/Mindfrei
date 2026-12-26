//! Verlauf für Rückgängig und Wiederholen.
//!
//! Ein Schritt ist der Stand der ganzen Map. Nur der neueste liegt vollständig im Speicher; jeder
//! ältere merkt sich bloß, worin er sich vom nächstjüngeren unterscheidet. Sonst läge jeder Punkt
//! und jedes eingebettete Bild so oft im Speicher, wie es Schritte gibt.

use super::*;
use crate::model::{Node, Page};
use std::sync::Arc;

/// Unterschied eines Stands zum nächstjüngeren.
#[derive(Clone, Debug)]
struct Delta {
    /// Zahl der Punkte in diesem Stand
    len: usize,
    /// Punkte, die im jüngeren Stand anders sind oder fehlen
    nodes: Vec<(NodeId, Arc<Node>)>,
    /// Weitere Seiten, falls sie sich unterscheiden
    pages: Option<Vec<Page>>,
    /// Alles Übrige; Punkte und Seiten sind hier leer
    rest: Map,
}

impl Delta {
    fn new(mut old: Map, newer: &Map) -> Self {
        let nodes = std::mem::take(&mut old.nodes);
        let pages = std::mem::take(&mut old.pages);
        let len = nodes.len();
        let nodes = (0..len).filter(|&i| !nodes.shared_with(&newer.nodes, i) && nodes.get(i) != newer.nodes.get(i)).filter_map(|i| Some((i, nodes.shared(i)?.clone()))).collect();
        Delta { len, nodes, pages: (pages != newer.pages).then_some(pages), rest: old }
    }

    /// Der vollständige Stand, aus dem nächstjüngeren wiederhergestellt.
    fn restore(self, newer: &Map) -> Map {
        let mut map = self.rest;
        let mut changed = self.nodes.into_iter().peekable();
        map.nodes = (0..self.len).filter_map(|i| changed.next_if(|(k, _)| *k == i).map(|(_, n)| n).or_else(|| newer.nodes.shared(i).cloned())).collect();
        map.pages = self.pages.unwrap_or_else(|| newer.pages.clone());
        map
    }
}

/// Stapel von Ständen mit Namen des Schritts, neuester zuletzt.
#[derive(Clone, Debug, Default)]
pub struct History {
    top: Option<(String, Map)>,
    /// ältere Schritte, jeder auf den nächsten in der Liste (der letzte auf `top`) bezogen
    older: std::collections::VecDeque<(String, Delta)>,
    /// je hinzugekommener Schritte, auch der längst wieder entfernten
    pushed: u64,
}

impl History {
    pub fn len(&self) -> usize {
        self.older.len() + usize::from(self.top.is_some())
    }

    pub fn is_empty(&self) -> bool {
        self.top.is_none()
    }

    pub fn clear(&mut self) {
        *self = Self { pushed: self.pushed, ..Self::default() };
    }

    /// Wie viele Schritte je hinzugekommen sind. Anders als die Länge wächst die Zahl auch dann
    /// weiter, wenn der Verlauf voll ist.
    pub fn pushed(&self) -> u64 {
        self.pushed
    }

    pub fn push(&mut self, step: (String, Map)) {
        self.pushed += 1;
        if let Some((label, map)) = self.top.take() {
            self.older.push_back((label, Delta::new(map, &step.1)));
        }
        self.top = Some(step);
    }

    pub fn pop(&mut self) -> Option<(String, Map)> {
        let step = self.top.take()?;
        self.top = self.older.pop_back().map(|(label, d)| (label, d.restore(&step.1)));
        Some(step)
    }

    /// Der neueste Schritt.
    pub fn last(&self) -> Option<&(String, Map)> {
        self.top.as_ref()
    }

    /// Namen der Schritte, neuester zuerst.
    pub fn labels(&self) -> impl Iterator<Item = &str> {
        self.top.iter().map(|s| s.0.as_str()).chain(self.older.iter().rev().map(|s| s.0.as_str()))
    }

    /// Ältere Schritte, neuester zuerst: Zahl der Punkte davor, ihre Seite und die geänderten Punkte
    /// mit ihrem Stand davor.
    pub(super) fn steps_back(&self) -> impl Iterator<Item = (usize, usize, impl Iterator<Item = (NodeId, &Node)>)> {
        self.older.iter().rev().map(|(_, d)| (d.len, d.rest.page_index, d.nodes.iter().map(|(i, n)| (*i, &**n))))
    }

    /// Behält die neuesten `max` Schritte.
    pub fn keep(&mut self, max: usize) {
        if max == 0 {
            return self.clear();
        }
        let drop = self.len().saturating_sub(max);
        self.older.drain(..drop.min(self.older.len()));
    }

    /// Zahl der Punkte, die der Verlauf zusätzlich zum neuesten Stand im Speicher hält.
    #[cfg(test)]
    pub(super) fn stored_nodes(&self) -> usize {
        self.older.iter().map(|(_, d)| d.nodes.len() + d.pages.iter().flatten().map(|p| p.map.nodes.len()).sum::<usize>()).sum()
    }
}
