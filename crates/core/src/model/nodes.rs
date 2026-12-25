//! Die Arena der Punkte: Kopien teilen jeden unveränderten Punkt.
//!
//! Jeder Befehl hält den Stand davor fest und vergleicht ihn danach, auch die Oberfläche merkt sich
//! den gezeichneten Stand. Geteilte Punkte machen daraus je Punkt einen Zeiger: Kopieren und
//! Vergleichen kosten auch bei Tausenden Punkten fast nichts, und im Speicher liegt nur, was sich ändert.

use super::{Node, NodeId};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Nodes(Vec<Arc<Node>>);

impl Nodes {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn get(&self, id: NodeId) -> Option<&Node> {
        self.0.get(id).map(|n| &**n)
    }

    pub fn get_mut(&mut self, id: NodeId) -> Option<&mut Node> {
        self.0.get_mut(id).map(Arc::make_mut)
    }

    pub fn push(&mut self, node: Node) {
        self.0.push(Arc::new(node));
    }

    pub fn iter(&self) -> Iter<'_> {
        self.0.iter().map(|n| &**n)
    }

    /// Alle Punkte zum Ändern. Löst jeden aus der Teilung mit Kopien; ändert sich nur ein Teil,
    /// ist [`Nodes::change`] viel billiger.
    pub fn iter_mut(&mut self) -> IterMut<'_> {
        self.0.iter_mut().map(Arc::make_mut)
    }

    /// Ändert nur die Punkte, für die `which` gilt; alle anderen bleiben geteilt.
    pub fn change(&mut self, which: impl Fn(&Node) -> bool, mut with: impl FnMut(&mut Node)) {
        for n in self.0.iter_mut().filter(|n| which(n)) {
            with(Arc::make_mut(n));
        }
    }

    /// Ist der Punkt `id` in beiden derselbe, ohne den Inhalt anzusehen? `false` heißt nur
    /// „vielleicht geändert“.
    pub fn shared_with(&self, other: &Nodes, id: NodeId) -> bool {
        matches!((self.0.get(id), other.0.get(id)), (Some(a), Some(b)) if Arc::ptr_eq(a, b))
    }

    /// Der Punkt zum Merken: Solange jemand ihn hält, behält er seinen Inhalt.
    pub fn shared(&self, id: NodeId) -> Option<&Arc<Node>> {
        self.0.get(id)
    }

    /// Übernimmt den geteilten Punkt `id` aus `other`.
    pub fn share(&mut self, other: &Nodes, id: NodeId) {
        if let (Some(mine), Some(theirs)) = (self.0.get_mut(id), other.0.get(id)) {
            mine.clone_from(theirs);
        }
    }
}

impl PartialEq for Nodes {
    fn eq(&self, other: &Self) -> bool {
        self.len() == other.len() && self.0.iter().zip(&other.0).all(|(a, b)| Arc::ptr_eq(a, b) || a == b)
    }
}

impl std::ops::Index<NodeId> for Nodes {
    type Output = Node;
    fn index(&self, id: NodeId) -> &Node {
        &self.0[id]
    }
}

impl std::ops::IndexMut<NodeId> for Nodes {
    fn index_mut(&mut self, id: NodeId) -> &mut Node {
        Arc::make_mut(&mut self.0[id])
    }
}

pub type Iter<'a> = std::iter::Map<std::slice::Iter<'a, Arc<Node>>, fn(&'a Arc<Node>) -> &'a Node>;
pub type IterMut<'a> = std::iter::Map<std::slice::IterMut<'a, Arc<Node>>, fn(&'a mut Arc<Node>) -> &'a mut Node>;

impl<'a> IntoIterator for &'a Nodes {
    type Item = &'a Node;
    type IntoIter = Iter<'a>;
    fn into_iter(self) -> Iter<'a> {
        self.iter()
    }
}

impl<'a> IntoIterator for &'a mut Nodes {
    type Item = &'a mut Node;
    type IntoIter = IterMut<'a>;
    fn into_iter(self) -> IterMut<'a> {
        self.iter_mut()
    }
}

impl From<Vec<Node>> for Nodes {
    fn from(nodes: Vec<Node>) -> Self {
        nodes.into_iter().collect()
    }
}

impl FromIterator<Node> for Nodes {
    fn from_iter<T: IntoIterator<Item = Node>>(nodes: T) -> Self {
        Nodes(nodes.into_iter().map(Arc::new).collect())
    }
}

impl FromIterator<Arc<Node>> for Nodes {
    fn from_iter<T: IntoIterator<Item = Arc<Node>>>(nodes: T) -> Self {
        Nodes(nodes.into_iter().collect())
    }
}
