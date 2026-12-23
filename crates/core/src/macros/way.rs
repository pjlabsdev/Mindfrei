//! Der Weg von einem Thema zu einem anderen, unabhängig von der Stelle in der Map.

use super::*;

/// Erst `up` Ebenen hinauf, dann `shift` Nachbarn weiter, dann die Unterpunkte `down` hinab.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Way {
    #[serde(skip_serializing_if = "is_zero")]
    pub up: usize,
    #[serde(skip_serializing_if = "is_zero")]
    pub shift: i64,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub down: Vec<usize>,
}

pub(super) fn is_zero<T: Default + PartialEq>(n: &T) -> bool {
    *n == T::default()
}

impl Way {
    pub fn is_here(&self) -> bool {
        *self == Way::default()
    }

    /// Weg von `from` nach `to`.
    pub fn between(map: &Map, from: NodeId, to: NodeId) -> Way {
        let (a, b) = (line(map, from), line(map, to));
        let common = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
        let place = |n: NodeId| map.nodes[n].parent.and_then(|p| map.nodes[p].children.iter().position(|&c| c == n)).unwrap_or(0);
        let mut way = Way { up: a.len() - common, shift: 0, down: Vec::new() };
        let mut rest = &b[common..];
        // beide in Nachbarästen: vom Ast des Ausgangspunkts aus zählen, nicht vom ersten Kind
        if let (Some(&x), Some(&y)) = (a.get(common), b.get(common)) {
            way.up -= 1;
            way.shift = place(y) as i64 - place(x) as i64;
            rest = &rest[1..];
        }
        way.down = rest.iter().map(|&n| place(n)).collect();
        way
    }

    /// Das Thema am Ende des Wegs.
    pub fn follow(&self, map: &Map, from: NodeId) -> Option<NodeId> {
        let mut n = from;
        for _ in 0..self.up {
            n = map.nodes.get(n)?.parent?;
        }
        if self.shift != 0 {
            let row = &map.nodes[map.nodes.get(n)?.parent?].children;
            let i = row.iter().position(|&c| c == n)? as i64;
            n = *row.get(usize::try_from(i.checked_add(self.shift)?).ok()?)?;
        }
        for &i in &self.down {
            n = *map.nodes.get(n)?.children.get(i)?;
        }
        Some(n)
    }
}

/// Vorfahren von der Wurzel bis zum Thema selbst.
fn line(map: &Map, n: NodeId) -> Vec<NodeId> {
    let mut out = vec![n];
    let mut cur = n;
    while let Some(p) = map.nodes[cur].parent {
        out.push(p);
        cur = p;
    }
    out.reverse();
    out
}
