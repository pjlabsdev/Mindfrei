//! Eine Seite zusammenführen: welche Punkte es gibt, wo sie hängen und in welcher Reihenfolge.

use super::place::{untangle, Choice, Place};
use super::*;
use crate::model::Arrow;

/// Ein Baum mit Verzeichnis seiner Kennungen.
struct Tree<'a> {
    map: &'a Map,
    /// in Vorordnung
    order: Vec<NodeId>,
    at: HashMap<&'a str, NodeId>,
}

impl<'a> Tree<'a> {
    fn new(map: &'a Map) -> Self {
        let order = map.preorder();
        let at = order.iter().map(|&i| (map.nodes[i].uid.as_str(), i)).collect();
        Tree { map, order, at }
    }

    fn has(&self, uid: &str) -> bool {
        self.at.contains_key(uid)
    }

    fn node(&self, uid: &str) -> Option<&'a Node> {
        self.at.get(uid).map(|&i| &self.map.nodes[i])
    }

    fn place(&self, uid: &str) -> Option<Place> {
        self.at.get(uid).and_then(|&i| Place::of(self.map, i))
    }

    fn uid(&self, id: NodeId) -> &'a str {
        &self.map.nodes[id].uid
    }

    /// Kennungen aller Punkte in Vorordnung.
    fn uids(&self) -> impl Iterator<Item = &'a str> + '_ {
        self.order.iter().map(|&i| self.uid(i))
    }
}

/// Steht auf beiden Seiten dasselbe? Lage und Reihenfolge zählen mit, Klappen nicht.
pub(super) fn same_page(a: &Map, b: &Map) -> bool {
    let (x, y) = (Tree::new(a), Tree::new(b));
    x.order.len() == y.order.len()
        && a.style == b.style
        && arrows(&x) == arrows(&y)
        && x.uids().zip(y.uids()).all(|(p, q)| p == q && x.place(p) == y.place(p) && x.node(p).zip(y.node(p)).is_some_and(|(n, o)| fields::same(n, o)))
}

/// Punkte von `side`, die die andere Seite gelöscht hat und die wegbleiben. Hat `side` in einem
/// gelöschten Ast gearbeitet, bleibt er ganz: `kept` zählt solche Äste.
fn dropped<'a>(side: &Tree<'a>, other: &Tree, base: Option<&Tree>, kept: &mut usize) -> HashSet<&'a str> {
    let mut out = HashSet::new();
    let Some(base) = base else { return out };
    let gone = |uid: &str| base.has(uid) && !other.has(uid);
    let moved = |uid: &str| side.place(uid) != base.place(uid);
    for &id in &side.order {
        let above = side.map.nodes[id].parent;
        if !gone(side.uid(id)) || above.is_some_and(|p| gone(side.uid(p))) {
            continue;
        }
        let (mut branch, mut touched) = (Vec::new(), false);
        let mut stack = vec![id];
        while let Some(n) = stack.pop() {
            let uid = side.uid(n);
            if gone(uid) {
                touched |= moved(uid) || !side.node(uid).zip(base.node(uid)).is_some_and(|(a, b)| fields::same(a, b));
                branch.push(uid);
                stack.extend(&side.map.nodes[n].children);
            } else if !base.has(uid) || moved(uid) {
                // hier neu eingefügt oder hierher verschoben
                touched = true;
            }
        }
        if touched {
            *kept += 1;
        } else {
            out.extend(branch);
        }
    }
    out
}

/// Beziehungen einer Seite: von, nach, die wievielte dazwischen.
fn arrows(t: &Tree) -> Vec<(String, String, Arrow)> {
    let uid = |id: NodeId| t.map.nodes.get(id).map(|n| n.uid.clone()).unwrap_or_default();
    t.map.arrows.iter().map(|a| (uid(a.from), uid(a.to), Arrow { from: 0, to: 0, ..a.clone() })).collect()
}

/// Gestaltung der Map, jede Angabe für sich.
fn merge_style(out: &mut Map, mine: &Map, base: Option<&Map>, theirs: &Map, newer: bool) -> bool {
    if mine.style == theirs.style {
        return false;
    }
    let read = |m: &Map| serde_json::to_value(&m.style).unwrap_or_default();
    let (m, t, b) = (read(mine), read(theirs), base.map(read));
    let mut all = read(out);
    let mut changed = false;
    if let (Some(now), Some(t)) = (all.as_object_mut(), t.as_object()) {
        for (k, v) in t {
            if takes_theirs(b.as_ref().map(|b| &b[k]), &m[k], v, newer) {
                now.insert(k.clone(), v.clone());
                changed = true;
            }
        }
    }
    match serde_json::from_value(all) {
        Ok(style) if changed => {
            out.style = style;
            true
        }
        _ => false,
    }
}

/// Führt eine Seite zusammen. `mine` ist `live`, wie es in der Datei steht.
#[allow(clippy::too_many_arguments)]
pub(super) fn merge_page(live: &Map, mine: &Map, base: Option<&Map>, theirs: &Map, how: &How, numbers: Option<&Map>, report: &mut Report, current: bool) -> Map {
    let (l, m, t, b) = (Tree::new(live), Tree::new(mine), Tree::new(theirs), base.map(Tree::new));
    let b = b.as_ref();
    let newer = how.mine_newer;
    let root = key(live);
    // welche Punkte bleiben
    let mut kept = 0;
    let drop_mine = dropped(&m, &t, b, &mut kept);
    let drop_theirs = dropped(&t, &m, b, &mut kept);
    report.kept += kept;
    let mut uids: Vec<&str> = m.uids().filter(|u| !drop_mine.contains(u)).collect();
    uids.extend(t.uids().filter(|u| !m.has(u) && !drop_theirs.contains(u)));
    let there: HashSet<&str> = uids.iter().copied().collect();
    // wo sie hängen
    let mut places: HashMap<String, Choice> = HashMap::new();
    for &u in uids.iter().filter(|u| **u != root) {
        let (pm, pt) = (m.place(u), t.place(u));
        let theirs_wins = match (&pm, &pt) {
            (Some(x), Some(y)) => takes_theirs(b.and_then(|b| b.place(u)).as_ref(), x, y, newer),
            (x, _) => x.is_none(),
        };
        let (place, other, side) = if theirs_wins { (pt, pm, &t) } else { (pm, pt, &m) };
        let Some(mut place) = place else { continue };
        // der Elternpunkt ist weg: an den nächsten darüber
        while !there.contains(place.parent.as_str()) {
            place.parent = side.place(&place.parent).map_or_else(|| root.to_string(), |p| p.parent);
        }
        let other = other.filter(|o| *o != place && there.contains(o.parent.as_str()));
        places.insert(u.to_string(), Choice { place, theirs: theirs_wins, other });
    }
    report.unmoved += untangle(&mut places, root, newer);

    let mut out = live.clone();
    // Nummern: eigene behalten, neue wie in `numbers`, sonst hinten an
    let known = numbers.map(Tree::new);
    let mut ids: HashMap<&str, NodeId> = HashMap::new();
    let mut next = live.nodes.len().max(numbers.map_or(0, |n| n.nodes.len()));
    let mut touched: Vec<NodeId> = Vec::new();
    for &u in &uids {
        if let Some(&id) = l.at.get(u) {
            ids.insert(u, id);
            continue;
        }
        let Some(n) = t.node(u) else { continue };
        let old = known.as_ref().and_then(|k| k.at.get(u).copied()).filter(|&i| out.nodes.get(i).is_none_or(|n| !n.alive));
        let id = old.unwrap_or(next);
        next = next.max(id + 1);
        while out.nodes.len() <= id {
            out.nodes.push(Node { alive: false, ..Node::new("") });
        }
        let mut n = n.clone();
        (n.parent, n.alive) = (None, true);
        n.children.clear();
        out.nodes[id] = n;
        ids.insert(u, id);
        report.added += 1;
        touched.push(id);
    }
    for u in &drop_mine {
        if let Some(&id) = l.at.get(u) {
            out.nodes[id].alive = false;
            report.removed += 1;
        }
    }
    // Angaben und Platz
    for &u in &uids {
        let (Some(&id), Some(x)) = (ids.get(u), m.node(u)) else { continue };
        let mut changed = false;
        if let Some(y) = t.node(u).filter(|y| !fields::same(x, y)) {
            let mut n = out.nodes[id].clone();
            let (new, clashes) = fields::merge(&mut n, x, b.and_then(|b| b.node(u)), y, how);
            report.conflicts += clashes;
            if new {
                out.nodes[id] = n;
                changed = true;
            }
        }
        if let Some(c) = places.get(u).filter(|c| m.place(u).as_ref() != Some(&c.place)) {
            c.place.put(&mut out.nodes[id]);
            changed = true;
        }
        if changed {
            report.changed += 1;
            touched.push(id);
        }
    }
    // Reihenfolge der Geschwister
    let mut below: HashMap<&str, Vec<&str>> = HashMap::new();
    for &u in &uids {
        if let Some(c) = places.get(u) {
            below.entry(c.place.parent.as_str()).or_default().push(u);
        }
    }
    for &u in &uids {
        let wanted = below.remove(u).unwrap_or_default();
        let row = |tree: &Tree| -> Vec<String> {
            let kids = tree.at.get(u).map(|&i| tree.map.nodes[i].children.as_slice()).unwrap_or_default();
            kids.iter().map(|&c| tree.uid(c)).filter(|c| wanted.contains(c)).map(String::from).collect()
        };
        let base_row = b.map(row);
        let mut line = list::order(base_row.as_deref(), &row(&m), &row(&t), newer, how.mine_first);
        let mut rest: Vec<&str> = wanted.iter().copied().filter(|w| !line.iter().any(|x| x == w)).collect();
        rest.sort_unstable();
        line.extend(rest.into_iter().map(String::from));
        let Some(&id) = ids.get(u) else { continue };
        let kids: Vec<NodeId> = line.iter().filter_map(|c| ids.get(c.as_str()).copied()).collect();
        for &k in &kids {
            if out.nodes[k].parent != Some(id) {
                out.nodes[k].parent = Some(id);
            }
        }
        if out.nodes[id].children != kids {
            out.nodes[id].children = kids;
        }
    }
    // Beziehungen
    let (am, at) = (arrows(&m), arrows(&t));
    if am != at {
        let ab = b.map(arrows);
        let list = list::entries(ab.as_deref(), &am, &at, newer, |a| format!("{} {}", a.0, a.1));
        if list != am || out.arrows.iter().any(|a| !out.nodes[a.from].alive || !out.nodes[a.to].alive) {
            out.arrows = list.into_iter().filter_map(|(f, t, a)| Some(Arrow { from: *ids.get(f.as_str())?, to: *ids.get(t.as_str())?, ..a })).collect();
            report.changed += 1;
        }
    }
    let nodes = &out.nodes;
    out.arrows.retain(|a| nodes[a.from].alive && nodes[a.to].alive);
    report.changed += usize::from(merge_style(&mut out, mine, base, theirs, newer));
    if current {
        report.nodes = touched;
    }
    out
}
