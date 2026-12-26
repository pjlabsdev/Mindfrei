//! Die Angaben eines Punkts zusammenführen.

use super::*;
use crate::model::COMMENT;
use crate::track::{Change, Kind};
use serde_json::Value as Json;

/// Trägt in `out` ein, was `theirs` gegenüber `base` geändert hat. `mine` ist `out`, wie es in der
/// Datei steht. Liefert, ob sich etwas änderte und wie viele Widersprüche es gab.
pub(super) fn merge(out: &mut Node, mine: &Node, base: Option<&Node>, theirs: &Node, how: &How) -> (bool, usize) {
    let newer = how.mine_newer;
    let mut changed = false;
    let mut clashes: Vec<Change> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    let found = crate::track::differences(mine, theirs);
    let mut groups: Vec<(Kind, String, Vec<String>)> = Vec::new();
    for (kind, group, key) in found {
        seen.insert(key.clone());
        // Aussehen einzeln, Inhalt mit allem, was zu ihm gehört (Tabelle und ihr Aufbau)
        match groups.iter_mut().find(|g| kind != Kind::Format && g.0 == kind && g.1 == group) {
            Some(g) => g.2.push(key),
            None => groups.push((kind, group, vec![key])),
        }
    }
    let (done, some) = named::merge(out, mine, base, theirs, newer);
    changed |= some;
    seen.extend(done.into_iter().map(|k| format!("prop:{k}")));
    for n in [mine, theirs] {
        for (k, _) in &n.extra_attrs {
            let key = format!("prop:{k}");
            if mine.prop(k) != theirs.prop(k) && seen.insert(key.clone()) {
                groups.push((Kind::Format, String::new(), vec![key]));
            }
        }
    }
    for (kind, group, keys) in groups {
        let read = |n: &Node| keys.iter().map(|k| crate::track::read_field(n, k)).collect::<Vec<Json>>();
        let (m, t, b) = (read(mine), read(theirs), base.map(read));
        let clash = b.as_ref().is_none_or(|b| *b != m && *b != t);
        let take = takes_theirs(b.as_ref(), &m, &t, newer);
        if take {
            keys.iter().zip(&t).for_each(|(k, v)| crate::track::write_field(out, k, v));
            changed = true;
        }
        if clash && how.mark && kind != Kind::Format {
            let (by, lost) = if take { (&how.theirs, m) } else { (&how.mine, t) };
            let old = keys.into_iter().zip(lost).collect();
            clashes.push(Change { kind, field: group, author: by.author.clone(), date: by.date.clone(), old });
        }
    }
    if mine.raw_xml != theirs.raw_xml && takes_theirs(base.map(|b| &b.raw_xml), &mine.raw_xml, &theirs.raw_xml, newer) {
        out.raw_xml.clone_from(&theirs.raw_xml);
        changed = true;
    }
    changed |= comments(out, mine, base, theirs, newer);
    let count = clashes.len();
    if mine.changes != theirs.changes || count > 0 {
        let name = |c: &Change| format!("{:?} {} {}", c.kind, c.field, c.author);
        let mut list = list::entries(base.map(|b| b.changes.as_slice()), &mine.changes, &theirs.changes, newer, name);
        // der Widerspruch ersetzt, was die neuere Seite für dieses Feld selbst aufgezeichnet hat
        let winner = if newer { mine } else { theirs };
        let fresh = |c: &Change| winner.changes.contains(c) && !base.is_some_and(|b| b.changes.contains(c));
        list.retain(|c| !(fresh(c) && clashes.iter().any(|x| x.kind == c.kind && x.field == c.field)));
        list.extend(clashes);
        if out.changes != list {
            out.changes = list;
            changed = true;
        }
    }
    (changed, count)
}

/// Kommentare beider Seiten bleiben. Erkannt wird einer an Verfasser und Datum: So bleibt es
/// derselbe, wenn ihn jemand auflöst oder ändert. Antworten bleiben bei ihrem Kommentar.
fn comments(out: &mut Node, mine: &Node, base: Option<&Node>, theirs: &Node, newer: bool) -> bool {
    let (m, t) = (threaded(mine), threaded(theirs));
    if m == t {
        return false;
    }
    let b = base.map(threaded);
    let list = list::entries(b.as_deref(), &m, &t, newer, |(head, v)| format!("{head} {}", crate::comments::identity(v)));
    // auf einen Kommentar, den die andere Seite gelöscht hat, ist inzwischen geantwortet: er bleibt
    let mut heads: Vec<&(String, String)> = Vec::new();
    for (head, _) in &list {
        if !heads.iter().any(|h| h.0 == *head) {
            let own = |v: &&(String, String)| v.0 == *head && !crate::comments::Comment::parse(&v.1).reply;
            heads.extend(list.iter().find(own).or_else(|| m.iter().chain(&t).find(own)));
        }
    }
    let mut sorted: Vec<String> = Vec::new();
    for h in heads {
        sorted.push(h.1.clone());
        sorted.extend(list.iter().filter(|v| v.0 == h.0 && *v != h).map(|v| v.1.clone()));
    }
    if sorted.iter().eq(m.iter().map(|v| &v.1)) {
        return false;
    }
    out.attributes.retain(|(k, _)| k != COMMENT);
    out.attributes.extend(sorted.into_iter().map(|v| (COMMENT.to_string(), v)));
    true
}

/// Die Kommentare eines Punkts, jeder mit dem Kennzeichen des Threads, zu dem er gehört.
fn threaded(n: &Node) -> Vec<(String, String)> {
    let mut count: HashMap<String, usize> = HashMap::new();
    let mut head = String::new();
    let mut out = Vec::new();
    for (_, v) in n.attributes.iter().filter(|(k, _)| k == COMMENT) {
        if out.is_empty() || !crate::comments::Comment::parse(v).reply {
            let name = crate::comments::identity(v);
            let nth = count.entry(name.clone()).or_default();
            *nth += 1;
            head = format!("{nth} {name}");
        }
        out.push((head.clone(), v.clone()));
    }
    out
}

/// Dieselben Angaben, ohne Lage, Klappen und Platz im Baum?
pub(super) fn same(a: &Node, b: &Node) -> bool {
    let plain = |n: &Node| {
        let mut n = n.clone();
        (n.parent, n.side, n.free, n.offset, n.bend, n.folded) = (None, crate::model::Side::Right, None, None, None, false);
        n.children.clear();
        n
    };
    plain(a) == plain(b)
}
