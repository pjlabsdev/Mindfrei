//! Zwei Mindmaps vergleichen: was in der einen neu, geändert, verschoben oder gelöscht ist.
//!
//! Zugeordnet wird von oben nach unten: gleiche Kennung, gleicher Text, ähnlicher Text unter
//! demselben Punkt. Was dann übrig ist und anderswo gleich heißt, gilt als verschoben.

use crate::engine::{always, cmd, str_param, CommandSpec};
use crate::model::{Map, Node, NodeId, COMMENT, TAGS, TASK_KEYS};
use serde_json::{json, Value as Json};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Added,
    Removed,
    Changed,
    Moved,
}

impl Kind {
    pub fn id(self) -> &'static str {
        match self {
            Kind::Added => "added",
            Kind::Removed => "removed",
            Kind::Changed => "changed",
            Kind::Moved => "moved",
        }
    }
}

/// Ein Unterschied, gesehen von der neuen Fassung aus.
#[derive(Clone, Debug, PartialEq)]
pub struct Change {
    pub kind: Kind,
    /// Seite der neuen Fassung (0-basiert); bei einer gelöschten Seite die nächste davor
    pub page: usize,
    /// Punkt der neuen Fassung; bei Gelöschtem der Punkt, unter dem es stand
    pub id: NodeId,
    pub text: String,
    /// bisheriger Text, wenn er sich geändert hat, bei Verschobenem der frühere Elternpunkt; ohne ihn steht
    /// der Punkt nur an anderer Stelle unter demselben
    pub before: Option<String>,
    /// was sich geändert hat (deutsche Namen: Text, Notiz, Format …)
    pub fields: Vec<&'static str>,
    /// Unterpunkte, die mit neu oder gelöscht sind
    pub below: usize,
}

/// Seiten in Dateireihenfolge.
pub(crate) fn pages(m: &Map) -> Vec<&Map> {
    let mut v: Vec<&Map> = m.pages.iter().map(|p| &p.map).collect();
    v.insert(m.page_index.min(v.len()), m);
    v
}

/// Unterschiede von `old` zu `new`, in Leserichtung der neuen Fassung.
pub fn compare(old: &Map, new: &Map) -> Vec<Change> {
    let (a, b) = (pages(old), pages(new));
    let mut out = Vec::new();
    let same = same_pages(&a, &b);
    for (page, m) in b.iter().enumerate() {
        match same[page] {
            Some(o) => out.extend(Pairs::of(a[o], m).changes(page)),
            None => out.push(whole(Kind::Added, page, m, m.root)),
        }
    }
    for (i, o) in a.iter().enumerate().filter(|(i, _)| !same.contains(&Some(*i))) {
        let near = i.min(b.len()).saturating_sub(1);
        out.push(whole(Kind::Removed, near, o, b[near].root));
    }
    out
}

/// Welche alte Seite jede neue ist: dieselbe Kennung, derselbe Text in der Mitte, sonst dieselbe Stelle.
/// Eine davor eingefügte Seite macht so nicht alle folgenden neu.
fn same_pages(a: &[&Map], b: &[&Map]) -> Vec<Option<usize>> {
    let mut out: Vec<Option<usize>> = vec![None; b.len()];
    let root = |m: &Map| m.nodes[m.root].clone();
    // bis 0.8.0 trug eine kopierte Seite dieselbe Kennung wie ihre Vorlage: Zusammen gehört, was am meisten gleich hat
    let mut pairs: Vec<(usize, usize, usize)> = Vec::new();
    for (page, m) in b.iter().enumerate() {
        pairs.extend((0..a.len()).filter(|&i| same_uid(&root(a[i]), &root(m))).map(|i| (crate::merge::in_common(a[i], m), page, i)));
    }
    pairs.sort_by_key(|&(n, page, i)| (std::cmp::Reverse(n), page, i));
    for (_, page, i) in pairs {
        if out[page].is_none() && !out.contains(&Some(i)) {
            out[page] = Some(i);
        }
    }
    for (page, m) in b.iter().enumerate() {
        if out[page].is_none() && !root(m).text.trim().is_empty() {
            out[page] = (0..a.len()).find(|&i| !out.contains(&Some(i)) && same_text(&root(a[i]), &root(m)));
        }
    }
    for page in 0..b.len() {
        if out[page].is_none() && page < a.len() && !out.contains(&Some(page)) {
            out[page] = Some(page);
        }
    }
    out
}

/// Eine ganze Seite ist neu oder fehlt.
fn whole(kind: Kind, page: usize, m: &Map, id: NodeId) -> Change {
    Change { kind, page, id, text: m.nodes[m.root].text.clone(), before: None, fields: vec![], below: m.count().saturating_sub(1) }
}

struct Pairs<'a> {
    old: &'a Map,
    new: &'a Map,
    /// neu → alt und alt → neu
    from: HashMap<NodeId, NodeId>,
    to: HashMap<NodeId, NodeId>,
}

impl<'a> Pairs<'a> {
    fn of(old: &'a Map, new: &'a Map) -> Self {
        let mut p = Pairs { old, new, from: HashMap::new(), to: HashMap::new() };
        p.pair(old.root, new.root);
        p.below(vec![(old.root, new.root)]);
        // übrig und anderswo gleich benannt: verschoben
        let mut left: HashMap<&str, Vec<NodeId>> = HashMap::new();
        for id in old.preorder().into_iter().rev().filter(|i| !p.to.contains_key(i)) {
            left.entry(old.nodes[id].text.trim()).or_default().push(id);
        }
        for id in new.preorder() {
            if p.from.contains_key(&id) || new.nodes[id].text.trim().is_empty() {
                continue;
            }
            let Some(list) = left.get_mut(new.nodes[id].text.trim()) else { continue };
            // ein verschobener Ast kann seine Unterpunkte schon zugeordnet haben
            while let Some(o) = list.pop() {
                if !p.to.contains_key(&o) {
                    p.pair(o, id);
                    p.below(vec![(o, id)]);
                    break;
                }
            }
        }
        p
    }

    fn pair(&mut self, o: NodeId, n: NodeId) {
        self.from.insert(n, o);
        self.to.insert(o, n);
    }

    /// Ordnet die Unterpunkte schon zugeordneter Paare einander zu.
    fn below(&mut self, mut todo: Vec<(NodeId, NodeId)>) {
        while let Some((o, n)) = todo.pop() {
            let mut a: Vec<NodeId> = self.old.nodes[o].children.iter().copied().filter(|i| !self.to.contains_key(i)).collect();
            let mut b: Vec<NodeId> = self.new.nodes[n].children.iter().copied().filter(|i| !self.from.contains_key(i)).collect();
            for same in [same_uid as fn(&Node, &Node) -> bool, same_text, alike] {
                b.retain(|&n| {
                    let Some(i) = a.iter().position(|&o| same(&self.old.nodes[o], &self.new.nodes[n])) else { return true };
                    let o = a.remove(i);
                    self.from.insert(n, o);
                    self.to.insert(o, n);
                    todo.push((o, n));
                    false
                });
            }
        }
    }

    fn changes(&self, page: usize) -> Vec<Change> {
        let mut out = Vec::new();
        // Unterpunkte, die unter demselben Punkt an einer anderen Stelle stehen
        let mut turned: HashSet<NodeId> = HashSet::new();
        for id in self.new.preorder() {
            let n = &self.new.nodes[id];
            let Some(&o) = self.from.get(&id) else {
                // nur der oberste Punkt eines neuen Asts steht in der Liste
                if n.parent.is_some_and(|p| self.from.contains_key(&p)) {
                    out.push(Change { kind: Kind::Added, page, id, text: n.text.clone(), before: None, fields: vec![], below: self.lone(self.new, &self.from, id) });
                }
                continue;
            };
            let was = &self.old.nodes[o];
            let mut fields = differences(was, n);
            if self.relations(o, id) {
                fields.push("Beziehungen");
            }
            let before: Vec<NodeId> = was.children.iter().filter_map(|c| self.to.get(c).copied()).filter(|&c| self.new.nodes[c].parent == Some(id)).collect();
            let after: Vec<NodeId> = n.children.iter().copied().filter(|c| before.contains(c)).collect();
            turned.extend(crate::track::out_of_order(&before, &after, NodeId::MAX));
            let moved = was.parent.map(|p| self.to.get(&p).copied()) != n.parent.map(Some);
            if moved {
                let place = was.parent.map(|p| self.old.nodes[p].text.clone());
                out.push(Change { kind: Kind::Moved, page, id, text: n.text.clone(), before: place, fields: fields.clone(), below: 0 });
            } else if turned.contains(&id) || was.free.is_some() != n.free.is_some() {
                out.push(Change { kind: Kind::Moved, page, id, text: n.text.clone(), before: None, fields, below: 0 });
            } else if !fields.is_empty() {
                let before = (was.text != n.text).then(|| was.text.clone());
                out.push(Change { kind: Kind::Changed, page, id, text: n.text.clone(), before, fields, below: 0 });
            }
            for &c in was.children.iter().filter(|c| !self.to.contains_key(c)) {
                out.push(Change { kind: Kind::Removed, page, id, text: self.old.nodes[c].text.clone(), before: None, fields: vec![], below: self.lone(self.old, &self.to, c) });
            }
        }
        out
    }

    /// Gehen von dem Punkt andere Beziehungen aus als bisher?
    fn relations(&self, o: NodeId, n: NodeId) -> bool {
        let list = |m: &'a Map, id: NodeId, to: &dyn Fn(NodeId) -> Option<NodeId>| {
            let mut v: Vec<(Option<NodeId>, &str)> = m.arrows.iter().filter(|a| a.from == id).map(|a| (to(a.to), a.label.as_str())).collect();
            v.sort();
            v
        };
        list(self.old, o, &|t| self.to.get(&t).copied()) != list(self.new, n, &Some)
    }

    /// Unterpunkte von `id` ohne Gegenstück.
    fn lone(&self, m: &Map, known: &HashMap<NodeId, NodeId>, id: NodeId) -> usize {
        let (mut n, mut todo) = (0, m.nodes[id].children.clone());
        while let Some(c) = todo.pop() {
            n += usize::from(!known.contains_key(&c));
            todo.extend(&m.nodes[c].children);
        }
        n
    }
}

fn same_uid(a: &Node, b: &Node) -> bool {
    !a.uid.is_empty() && a.uid == b.uid
}

fn same_text(a: &Node, b: &Node) -> bool {
    a.text.trim() == b.text.trim()
}

/// Mindestens die Hälfte der Wörter gleich, bei einzelnen Wörtern derselbe lange Anfang.
fn alike(a: &Node, b: &Node) -> bool {
    let words = |s: &str| s.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_lowercase).collect::<Vec<_>>();
    let (a, b) = (words(&a.text), words(&b.text));
    if a.is_empty() || b.is_empty() {
        return false;
    }
    let shared = a.iter().filter(|w| b.contains(w)).count();
    if shared * 2 >= a.len().max(b.len()) {
        return true;
    }
    if let ([a], [b]) = (a.as_slice(), b.as_slice()) {
        let start = a.chars().zip(b.chars()).take_while(|(x, y)| x == y).count();
        return start >= 4 && start * 3 >= a.chars().count().max(b.chars().count()) * 2;
    }
    false
}

/// Was sich an einem Punkt geändert hat.
fn differences(a: &Node, b: &Node) -> Vec<&'static str> {
    let attrs = |n: &Node, want: &dyn Fn(&str) -> bool| n.attributes.iter().filter(|(k, _)| want(k)).cloned().collect::<Vec<_>>();
    let known = |k: &str| k == COMMENT || k == TAGS || TASK_KEYS.contains(&k);
    let props = |n: &Node| {
        let mut v = n.extra_attrs.clone();
        v.sort();
        v
    };
    let look = |n: &Node| (n.background.clone(), n.color.clone(), n.text_color.clone(), n.font.clone(), n.font_scale, n.align.clone());
    let bold = |n: &Node| [n.bold, n.not_bold, n.italic, n.underline, n.strike];
    let checks = [
        ("Text", a.text != b.text),
        ("Notiz", a.note != b.note),
        ("Link", a.link != b.link),
        ("Symbole", a.icons != b.icons),
        ("Bild", a.image != b.image),
        ("Formel", a.formula != b.formula),
        ("Tabelle", a.table != b.table),
        ("Callout", a.callout != b.callout),
        ("Zusammenfassung", a.summary != b.summary),
        ("Tags", a.attr(TAGS) != b.attr(TAGS)),
        ("Aufgabe", TASK_KEYS.iter().any(|k| a.attr(k) != b.attr(k))),
        ("Kommentare", attrs(a, &|k| k == COMMENT) != attrs(b, &|k| k == COMMENT)),
        ("Attribute", attrs(a, &|k| !known(k)) != attrs(b, &|k| !known(k))),
        ("Format", look(a) != look(b) || bold(a) != bold(b) || a.boundary != b.boundary || props(a) != props(b)),
    ];
    checks.into_iter().filter(|c| c.1).map(|c| c.0).collect()
}

fn as_json(c: &Change) -> Json {
    json!({"kind": c.kind.id(), "page": c.page, "id": c.id, "text": c.text, "before": c.before, "fields": c.fields, "below": c.below})
}

pub fn specs() -> Vec<CommandSpec> {
    vec![cmd!(query "inspect.compare", "Mindmaps vergleichen", ["Überprüfen", "Vergleichen"], None, "{path: Datei mit der früheren Fassung (jedes lesbare Format)} – Unterschiede zur geöffneten Mindmap: {changes: [{kind: added|removed|changed|moved, page, id, text, before, fields, below}]}; id ist bei removed der Punkt, unter dem es stand", always, |s, p| {
        let path = str_param(p, "path").ok_or("`path` fehlt")?;
        #[cfg(not(target_arch = "wasm32"))]
        {
            let old = crate::import::import_file(std::path::Path::new(path))?;
            Ok(json!({"changes": compare(&old, &s.map).iter().map(as_json).collect::<Vec<_>>()}))
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = (s, path, as_json as fn(&Change) -> Json);
            Err("im Browser nicht möglich".into())
        }
    })]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::Session;

    fn sample() -> Session {
        let mut s = Session::new(Map::new("Projekt"));
        for (path, text) in [("", "Planung"), ("0", "Termine festlegen"), ("0", "Kosten"), ("", "Umsetzung"), ("1", "Bauen"), ("1.0", "Material")] {
            s.execute("node.addChild", json!({"path": path, "text": text})).unwrap();
        }
        s
    }

    fn brief(c: &[Change]) -> Vec<(Kind, &str, usize)> {
        c.iter().map(|c| (c.kind, c.text.as_str(), c.below)).collect()
    }

    #[test]
    fn the_same_map_has_no_differences() {
        let s = sample();
        assert!(compare(&s.map, &s.map.clone()).is_empty());
    }

    #[test]
    fn new_changed_moved_and_removed_topics_are_found() {
        let old = sample().map;
        let mut s = sample();
        let mut run = |id: &str, p: Json| s.execute(id, p).unwrap();
        run("node.edit", json!({"path": "0.0", "newText": "Termine neu festlegen"}));
        run("node.set", json!({"path": "0", "note": "wichtig"}));
        run("node.delete", json!({"path": "0.1"}));
        run("node.addChild", json!({"path": "", "text": "Abnahme"}));
        run("node.addChild", json!({"path": "2", "text": "Protokoll"}));
        run("node.reparent", json!({"path": "1.0.0", "parent": "0"}));
        let c = compare(&old, &s.map);
        assert_eq!(
            brief(&c),
            [(Kind::Changed, "Planung", 0), (Kind::Removed, "Kosten", 0), (Kind::Changed, "Termine neu festlegen", 0), (Kind::Moved, "Material", 0), (Kind::Added, "Abnahme", 1)]
        );
        assert_eq!((c[0].fields.as_slice(), c[2].before.as_deref(), c[3].before.as_deref()), (&["Notiz"][..], Some("Termine festlegen"), Some("Bauen")));
    }

    #[test]
    fn order_and_relations_count_too() {
        let old = sample().map;
        let mut s = sample();
        s.execute("node.moveUp", json!({"path": "0.1"})).unwrap();
        s.execute("arrow.add", json!({"from": 5, "to": 6, "label": "vor"})).unwrap();
        let c = compare(&old, &s.map);
        assert_eq!(brief(&c), [(Kind::Moved, "Kosten", 0), (Kind::Changed, "Bauen", 0)]);
        assert_eq!((c[0].before.as_deref(), c[1].fields.as_slice()), (None, &["Beziehungen"][..]));
        s.map = old.clone();
        s.map.nodes[1].summary = Some("Fazit".into());
        assert_eq!(compare(&old, &s.map)[0].fields, ["Zusammenfassung"]);
    }

    #[test]
    fn a_missing_page_counts_as_one_difference() {
        let one = sample().map;
        let mut s = sample();
        s.execute("page.add", json!({"title": "Zweite"})).unwrap();
        assert_eq!(compare(&one, &s.map).iter().map(|c| c.kind).collect::<Vec<_>>(), [Kind::Added]);
        assert_eq!(compare(&s.map, &one).iter().map(|c| c.kind).collect::<Vec<_>>(), [Kind::Removed]);
    }

    #[test]
    fn a_page_put_in_front_leaves_the_others_alone() {
        let one = sample().map;
        let mut s = sample();
        s.execute("page.add", json!({"title": "Vorne"})).unwrap();
        s.execute("page.move", json!({"index": 1, "to": 0})).unwrap();
        let c = compare(&one, &s.map);
        assert_eq!(c.iter().map(|c| (c.kind, c.page)).collect::<Vec<_>>(), [(Kind::Added, 0)]);
        assert_eq!(compare(&s.map, &one).iter().map(|c| c.kind).collect::<Vec<_>>(), [Kind::Removed]);
    }

    #[test]
    fn a_copy_stays_when_its_original_goes() {
        let mut s = sample();
        s.map.name_nodes();
        s.execute("page.add", json!({"copy": true, "title": "Kopie"})).unwrap();
        let id = s.map.nodes[s.map.root].children[0];
        s.execute("node.edit", json!({"id": id, "newText": "Ganz anders"})).unwrap();
        let old = s.map.clone();
        s.execute("page.move", json!({"to": 0})).unwrap();
        assert!(compare(&old, &s.map).is_empty(), "{:?}", compare(&old, &s.map));
        s.execute("page.delete", json!({"index": 1})).unwrap();
        assert_eq!(compare(&old, &s.map).iter().map(|c| c.kind).collect::<Vec<_>>(), [Kind::Removed]);
    }

    #[test]
    fn short_words_are_not_alike() {
        let a = |x: &str, y: &str| alike(&Node::new(x), &Node::new(y));
        assert!(a("Bericht", "Berichte") && a("Neuer Plan", "neuer Plan B"));
        assert!(!a("Haus", "Hase") && !a("", "x") && !a("Rot", "Grün"));
    }
}
