//! Datenmodell: ein Baum aus Knoten in einer Arena.

use serde::{Deserialize, Serialize};

pub type NodeId = usize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Side {
    Left,
    Right,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Node {
    pub text: String,
    pub note: String,
    pub link: Option<String>,
    /// Hintergrundfarbe als #rrggbb (Markierung)
    pub background: Option<String>,
    /// Astfarbe als #rrggbb (nur sinnvoll ab Ebene 1)
    pub color: Option<String>,
    pub bold: bool,
    pub folded: bool,
    pub side: Side,
    pub icons: Vec<String>,
    pub parent: Option<NodeId>,
    pub children: Vec<NodeId>,
    /// Unbekannte Attribute aus der .mm-Datei, damit nichts verloren geht
    pub extra_attrs: Vec<(String, String)>,
    pub alive: bool,
}

impl Node {
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            note: String::new(),
            link: None,
            background: None,
            color: None,
            bold: false,
            folded: false,
            side: Side::Right,
            icons: Vec::new(),
            parent: None,
            children: Vec::new(),
            extra_attrs: Vec::new(),
            alive: true,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Map {
    pub nodes: Vec<Node>,
    pub root: NodeId,
}

impl Default for Map {
    fn default() -> Self {
        Self::new("Zentrales Thema")
    }
}

impl Map {
    pub fn new(root_text: &str) -> Self {
        Self { nodes: vec![Node::new(root_text)], root: 0 }
    }

    pub fn node(&self, id: NodeId) -> &Node {
        &self.nodes[id]
    }

    pub fn node_mut(&mut self, id: NodeId) -> &mut Node {
        &mut self.nodes[id]
    }

    pub fn depth(&self, mut id: NodeId) -> usize {
        let mut d = 0;
        while let Some(p) = self.nodes[id].parent {
            id = p;
            d += 1;
        }
        d
    }

    /// Hauptast (Kind der Wurzel), zu dem ein Knoten gehört.
    pub fn branch_of(&self, mut id: NodeId) -> Option<NodeId> {
        if id == self.root {
            return None;
        }
        while let Some(p) = self.nodes[id].parent {
            if p == self.root {
                return Some(id);
            }
            id = p;
        }
        None
    }

    pub fn side_of(&self, id: NodeId) -> Side {
        self.branch_of(id).map(|b| self.nodes[b].side).unwrap_or(Side::Right)
    }

    /// Fügt ein Kind ans Ende an. Neue Hauptäste kommen auf die schwächer besetzte Seite.
    pub fn add_child(&mut self, parent: NodeId, text: &str) -> NodeId {
        let mut n = Node::new(text);
        n.parent = Some(parent);
        if parent == self.root {
            let (l, r) = self.nodes[self.root]
                .children
                .iter()
                .fold((0, 0), |(l, r), &c| match self.nodes[c].side {
                    Side::Left => (l + 1, r),
                    Side::Right => (l, r + 1),
                });
            n.side = if l < r { Side::Left } else { Side::Right };
        }
        let id = self.nodes.len();
        self.nodes.push(n);
        self.nodes[parent].children.push(id);
        self.nodes[parent].folded = false;
        id
    }

    /// Fügt einen Geschwisterknoten direkt nach `after` ein.
    pub fn add_sibling(&mut self, after: NodeId, text: &str) -> Option<NodeId> {
        let parent = self.nodes[after].parent?;
        let mut n = Node::new(text);
        n.parent = Some(parent);
        n.side = self.nodes[after].side;
        let id = self.nodes.len();
        self.nodes.push(n);
        let pos = self.nodes[parent].children.iter().position(|&c| c == after).unwrap_or(0);
        self.nodes[parent].children.insert(pos + 1, id);
        Some(id)
    }

    /// Entfernt einen Knoten samt Unterbaum. Liefert den Knoten, der danach ausgewählt werden soll.
    pub fn remove(&mut self, id: NodeId) -> Option<NodeId> {
        let parent = self.nodes[id].parent?;
        let siblings = &mut self.nodes[parent].children;
        let pos = siblings.iter().position(|&c| c == id)?;
        siblings.remove(pos);
        let next = if siblings.is_empty() {
            parent
        } else {
            siblings[pos.min(siblings.len() - 1)]
        };
        let mut stack = vec![id];
        while let Some(n) = stack.pop() {
            self.nodes[n].alive = false;
            stack.extend(self.nodes[n].children.iter().copied());
        }
        Some(next)
    }

    /// Verschiebt einen Knoten innerhalb seiner Geschwister um `delta`.
    pub fn move_within(&mut self, id: NodeId, delta: i32) {
        let Some(parent) = self.nodes[id].parent else { return };
        let ch = &mut self.nodes[parent].children;
        let Some(pos) = ch.iter().position(|&c| c == id) else { return };
        let new = (pos as i32 + delta).clamp(0, ch.len() as i32 - 1) as usize;
        if new != pos {
            ch.remove(pos);
            ch.insert(new, id);
        }
    }

    /// Hängt einen Knoten an einen neuen Elternknoten (Drag & Drop).
    pub fn reparent(&mut self, id: NodeId, new_parent: NodeId) -> bool {
        if id == self.root || id == new_parent || self.is_ancestor(id, new_parent) {
            return false;
        }
        let Some(old) = self.nodes[id].parent else { return false };
        self.nodes[old].children.retain(|&c| c != id);
        self.nodes[id].parent = Some(new_parent);
        self.nodes[new_parent].children.push(id);
        self.nodes[new_parent].folded = false;
        if new_parent == self.root {
            self.nodes[id].side = self.nodes[id].side;
        }
        true
    }

    pub fn is_ancestor(&self, anc: NodeId, mut id: NodeId) -> bool {
        while let Some(p) = self.nodes[id].parent {
            if p == anc {
                return true;
            }
            id = p;
        }
        false
    }

    /// Alle lebenden Knoten in Vorordnung.
    pub fn preorder(&self) -> Vec<NodeId> {
        let mut out = Vec::new();
        let mut stack = vec![self.root];
        while let Some(n) = stack.pop() {
            out.push(n);
            for &c in self.nodes[n].children.iter().rev() {
                stack.push(c);
            }
        }
        out
    }

    pub fn count(&self) -> usize {
        self.preorder().len()
    }

    /// Kompaktiert die Arena (entfernt gelöschte Knoten). Liefert eine Abbildung alt → neu.
    pub fn compact(&mut self) -> Vec<Option<NodeId>> {
        let order = self.preorder();
        let mut map = vec![None; self.nodes.len()];
        for (new, &old) in order.iter().enumerate() {
            map[old] = Some(new);
        }
        let mut nodes = Vec::with_capacity(order.len());
        for &old in &order {
            let mut n = self.nodes[old].clone();
            n.parent = n.parent.and_then(|p| map[p]);
            n.children = n.children.iter().filter_map(|&c| map[c]).collect();
            nodes.push(n);
        }
        self.nodes = nodes;
        self.root = 0;
        map
    }

    pub fn find(&self, query: &str) -> Vec<NodeId> {
        let q = query.to_lowercase();
        if q.is_empty() {
            return Vec::new();
        }
        self.preorder()
            .into_iter()
            .filter(|&id| {
                let n = &self.nodes[id];
                n.text.to_lowercase().contains(&q) || n.note.to_lowercase().contains(&q)
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn add_remove_and_compact() {
        let mut m = Map::new("Root");
        let a = m.add_child(m.root, "A");
        let b = m.add_child(m.root, "B");
        assert_ne!(m.nodes[a].side, m.nodes[b].side);
        let a1 = m.add_child(a, "A1");
        let _a2 = m.add_sibling(a1, "A2").unwrap();
        assert_eq!(m.count(), 5);
        m.remove(a);
        assert_eq!(m.count(), 2);
        m.compact();
        assert_eq!(m.nodes.len(), 2);
        assert_eq!(m.nodes[1].text, "B");
    }

    #[test]
    fn reparent_rejects_cycles() {
        let mut m = Map::new("Root");
        let a = m.add_child(m.root, "A");
        let a1 = m.add_child(a, "A1");
        assert!(!m.reparent(a, a1));
        let b = m.add_child(m.root, "B");
        assert!(m.reparent(a1, b));
        assert_eq!(m.nodes[b].children, vec![a1]);
    }
}
