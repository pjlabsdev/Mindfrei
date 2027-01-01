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

/// Zeile und Spalte
pub type Cell = (usize, usize);

/// Was beim Ändern ausgewählt war. Wie in Word ist es nach dem Rückgängigmachen wieder ausgewählt.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Picked {
    pub page: usize,
    /// der zuerst gewählte Punkt vorn
    pub topics: Vec<NodeId>,
    /// eine Beziehung statt der Punkte
    pub arrow: Option<usize>,
    /// Zellen einer Tabelle: Punkt, Anfang und Ende der Markierung
    pub cells: Option<(NodeId, Cell, Cell)>,
}

/// Stapel von Ständen mit Namen des Schritts, neuester zuletzt.
#[derive(Clone, Debug, Default)]
pub struct History {
    top: Option<(String, Map)>,
    /// so viele fremde Fassungen steckten in `top`, als es entstand
    top_merges: usize,
    top_picked: Option<Picked>,
    /// ältere Schritte, jeder auf den nächsten in der Liste (der letzte auf `top`) bezogen
    older: std::collections::VecDeque<(String, Delta, usize, Option<Picked>)>,
    /// je hinzugekommener Schritte, auch der längst wieder entfernten
    pushed: u64,
    /// so viele fremde Fassungen stecken in der jetzigen Map ([`crate::merge`])
    pub merges: usize,
    /// so viele steckten im zuletzt herausgenommenen Schritt
    pub popped_merges: usize,
    /// die jetzige Auswahl; die Oberfläche hält sie aktuell
    pub picked: Option<Picked>,
    /// die Auswahl des zuletzt herausgenommenen Schritts
    pub popped_picked: Option<Picked>,
}

impl History {
    pub fn len(&self) -> usize {
        self.older.len() + usize::from(self.top.is_some())
    }

    pub fn is_empty(&self) -> bool {
        self.top.is_none()
    }

    pub fn clear(&mut self) {
        *self = Self { pushed: self.pushed, merges: self.merges, ..Self::default() };
    }

    /// Wie viele Schritte je hinzugekommen sind. Anders als die Länge wächst die Zahl auch dann
    /// weiter, wenn der Verlauf voll ist.
    pub fn pushed(&self) -> u64 {
        self.pushed
    }

    pub fn push(&mut self, step: (String, Map)) {
        self.pushed += 1;
        if let Some((label, map)) = self.top.take() {
            self.older.push_back((label, Delta::new(map, &step.1), self.top_merges, self.top_picked.take()));
        }
        self.top = Some(step);
        self.top_merges = self.merges;
        self.top_picked = self.picked.clone();
    }

    pub fn pop(&mut self) -> Option<(String, Map)> {
        let step = self.top.take()?;
        self.popped_merges = self.top_merges;
        self.popped_picked = self.top_picked.take();
        self.top = self.older.pop_back().map(|(label, d, merges, picked)| {
            (self.top_merges, self.top_picked) = (merges, picked);
            (label, d.restore(&step.1))
        });
        Some(step)
    }

    /// Nimmt den neuesten Schritt zurück, als hätte es ihn nie gegeben: Er hat nichts geändert.
    pub(crate) fn unpush(&mut self) {
        if self.pop().is_some() {
            self.pushed -= 1;
        }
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
        self.older.iter().rev().map(|(_, d, ..)| (d.len, d.rest.page_index, d.nodes.iter().map(|(i, n)| (*i, &**n))))
    }

    /// Behält die neuesten `max` Schritte.
    pub fn keep(&mut self, max: usize) {
        if max == 0 {
            return self.clear();
        }
        let drop = self.len().saturating_sub(max);
        self.older.drain(..drop.min(self.older.len()));
    }

    /// Vergisst Schritte, die weniger als `least` fremde Fassungen enthalten.
    pub fn forget_before(&mut self, least: usize) {
        if self.top.is_some() && self.top_merges < least {
            self.clear();
        }
        self.older.retain(|s| s.2 >= least);
    }

    /// Zahl der Punkte, die der Verlauf zusätzlich zum neuesten Stand im Speicher hält.
    #[cfg(test)]
    pub(super) fn stored_nodes(&self) -> usize {
        self.older.iter().map(|(_, d, ..)| d.nodes.len() + d.pages.iter().flatten().map(|p| p.map.nodes.len()).sum::<usize>()).sum()
    }
}
