//! Doppelte Punkte finden und zusammenführen, und nachsehen, was auf einen Punkt verweist.

use crate::engine::{always, cmd, CommandSpec, Result, Session, LOCKED};
use crate::model::{Map, Node, NodeId, COMMENT, P_AFTER, P_ATTACH, TAGS};
use serde_json::{json, Value as Json};
use std::collections::HashMap;

/// Satzzeichen und Klammern am Rand ändern nichts am Sinn, andere Zeichen schon: „C“, „C++“ und
/// „C#“ sind dreierlei, ebenso „50 %“ und „50 €“ oder „5“ und „-5“.
fn around(c: char) -> bool {
    c.is_whitespace() || ".,;:!?…\"'„“”‚‘’«»‹›()[]{}*•·–—".contains(c)
}

/// Text zum Vergleichen: ohne Groß- und Kleinschreibung, Leerraum und Satzzeichen am Rand. Leer,
/// wenn weder Buchstabe noch Ziffer darin steht.
fn plain(t: &str) -> String {
    if !t.contains(char::is_alphanumeric) {
        return String::new();
    }
    let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
    let t = t.trim_matches(around);
    // der Strich einer Aufzählung, nicht das Vorzeichen
    t.strip_prefix("- ").unwrap_or(t).trim_end_matches(" -").to_lowercase()
}

/// Gruppen gleicher Punkte in der Reihenfolge der Gliederung. `siblings`: nur unter demselben Punkt.
pub fn find(m: &Map, siblings: bool) -> Vec<Vec<NodeId>> {
    let mut at: HashMap<(String, Option<NodeId>), usize> = HashMap::new();
    let mut out: Vec<Vec<NodeId>> = Vec::new();
    for id in m.preorder().into_iter().filter(|&i| i != m.root && !m.marked_deleted(i)) {
        let n = &m.nodes[id];
        let t = plain(&n.text);
        // Einträge des Literaturverzeichnisses gehören Mindfrei
        if t.is_empty() || n.parent.is_some_and(|p| m.nodes[p].prop(crate::sources::P_LIST).is_some()) {
            continue;
        }
        let i = *at.entry((t, n.parent.filter(|_| siblings))).or_insert_with(|| {
            out.push(Vec::new());
            out.len() - 1
        });
        out[i].push(id);
    }
    out.retain(|g| g.len() > 1);
    out
}

/// Führt der Link dieses Punkts zum Punkt mit der Kennung `uid`?
fn points_to(n: &Node, uid: &str) -> bool {
    n.link.as_deref().and_then(|l| l.trim().strip_prefix('#')) == Some(uid)
}

/// Was zu einem Bild gehört: Größe, Lage, Korrekturen, Rahmen und Alternativtext.
const PICTURE: [&str; 5] = [
    crate::imaging::P_IMG_SCALE,
    crate::imaging::P_IMG_POS,
    crate::imaging::P_IMG_FX,
    crate::imaging::P_IMG_FRAME,
    crate::imaging::P_IMG_ALT,
];

/// Führt `other` in `keep` zusammen: Unterpunkte, Tags, Symbole, Notiz, Kommentare, Angaben,
/// Beziehungen und Links wandern mit, der Text bleibt einmal stehen. Haben beide ein Bild, eine
/// Tabelle, eine Formel, einen Link oder Anhänge, bekommt `keep` das zweite als Unterpunkt.
pub(crate) fn join(m: &mut Map, keep: NodeId, other: NodeId) {
    let from = m.nodes[other].clone();
    for c in from.children.clone() {
        m.reparent(c, keep);
    }
    // was der gebliebene Punkt nur einmal tragen kann, kommt sonst in einen Unterpunkt mit dem alten Text
    let mut left = Node::new(from.text.clone());
    {
        let to = &mut m.nodes[keep];
        let mut tags = to.tags();
        tags.extend(from.tags().into_iter().filter(|t| !to.tags().iter().any(|x| crate::condition::same(x, t))));
        if !tags.is_empty() {
            to.set_attr(TAGS, Some(&tags.join(", ")));
        }
        for i in from.icons.iter() {
            // von einer Skala trägt ein Punkt nur eins: das eigene bleibt
            let scale = crate::model::icon_group(i).filter(|g| g.exclusive);
            let taken = scale.is_some_and(|g| to.icons.iter().any(|x| g.icons.iter().any(|(n, _)| n == x)));
            if !to.icons.contains(i) && !taken {
                to.icons.push(i.clone());
            }
        }
        if !from.note.trim().is_empty() && !to.note.contains(from.note.trim()) {
            to.note = if to.note.trim().is_empty() { from.note.clone() } else { format!("{}\n{}", to.note.trim_end(), from.note) };
        }
        for (k, v) in &from.attributes {
            let new = if k == COMMENT { !to.attributes.contains(&(k.clone(), v.clone())) } else { k != TAGS && to.attr(k).is_none() };
            if new {
                to.attributes.push((k.clone(), v.clone()));
            }
        }
        macro_rules! fill {
            ($($f:ident with $props:expr),*) => { $(if from.$f.is_some() && from.$f != to.$f {
                let at = if to.$f.is_none() { &mut *to } else { &mut left };
                at.$f = from.$f.clone();
                // Zuschnitt des Bilds, Rahmen und Rechenformeln der Tabelle
                for k in $props {
                    at.set_prop(k, from.prop(k));
                }
            })* };
        }
        fill!(link with [""; 0], image with PICTURE, formula with [""; 0], table with [crate::table::P_TABLE_FMT]);
        for (mine, other, fmt) in [(&mut to.callout, &from.callout, crate::textfmt::P_CALLOUT_FMT), (&mut to.summary, &from.summary, crate::textfmt::P_SUMMARY_FMT)] {
            match (mine.as_mut(), other) {
                (Some(a), Some(b)) if !a.contains(b.trim()) => a.push_str(&format!("\n{b}")),
                (None, Some(b)) => {
                    *mine = Some(b.clone());
                    if let Some(v) = from.prop(fmt) {
                        to.extra_attrs.push((fmt.into(), v.into()));
                    }
                }
                _ => {}
            }
        }
        for (k, v) in &from.extra_attrs {
            if to.prop(k).is_none() && [P_ATTACH, crate::model::P_REMIND, P_AFTER, crate::sources::P_CITE].contains(&k.as_str()) {
                to.set_prop(k, Some(v));
            }
        }
        if from.prop(P_ATTACH) != to.prop(P_ATTACH) {
            left.set_prop(P_ATTACH, from.prop(P_ATTACH));
        }
    }
    if left != Node::new(from.text.clone()) {
        let id = m.add_child(keep, "");
        let own = &mut m.nodes[id];
        (own.text, own.link, own.image, own.formula, own.table) = (left.text, left.link, left.image, left.formula, left.table);
        own.extra_attrs.append(&mut left.extra_attrs);
    }
    for a in m.arrows.iter_mut() {
        for end in [&mut a.from, &mut a.to] {
            if *end == other {
                *end = keep;
            }
        }
    }
    m.arrows.retain(|a| a.from != a.to);
    // Links und Vorgänger auf den verschwundenen Punkt führen jetzt zum gebliebenen
    if !from.uid.is_empty() {
        let new = m.ensure_uid(keep);
        let renamed = HashMap::from([(from.uid.clone(), new.clone())]);
        m.nodes.change(|n| points_to(n, &from.uid) || n.prop(P_AFTER).is_some_and(|v| v.contains(&from.uid)), |n| {
            if points_to(n, &from.uid) {
                n.link = Some(format!("#{new}"));
            }
            crate::plan::rename_uids(n, &renamed);
        });
        // auch Links von anderen Seiten, außer dort trägt ein eigener Punkt dieselbe Kennung
        for p in m.pages.iter_mut().filter(|p| !p.map.nodes.iter().any(|n| n.alive && n.uid == from.uid)) {
            p.map.nodes.change(|n| points_to(n, &from.uid), |n| n.link = Some(format!("#{new}")));
        }
    }
    m.remove(other);
}

/// Führt eine Gruppe in ihrem ersten Punkt zusammen. Ein Punkt, unter dem der erste liegt, bleibt.
fn merge(s: &mut Session, group: &[NodeId]) -> Result<usize> {
    let (&keep, rest) = group.split_first().ok_or("mindestens zwei Punkte")?;
    if group.iter().any(|&i| crate::more::locked_in(&s.map, i, false)) {
        return Err(LOCKED.into());
    }
    let mut n = 0;
    for &o in rest {
        if s.map.nodes[o].alive && o != keep && o != s.map.root && !s.map.is_ancestor(o, keep) {
            join(&mut s.map, keep, o);
            n += 1;
        }
    }
    crate::plan::settle(&mut s.map, keep);
    if n == 0 {
        return Err("die Punkte liegen untereinander und lassen sich so nicht zusammenführen".into());
    }
    Ok(n)
}

/// Verweis auf einen Punkt.
#[derive(Clone, Debug, PartialEq)]
pub struct Backlink {
    /// Seite, auf der er steht
    pub page: usize,
    pub id: NodeId,
    pub kind: Kind,
    /// Beschriftung einer Beziehung
    pub label: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Link,
    /// eine Beziehung führt hierher
    ArrowIn,
    /// eine Beziehung beginnt hier
    ArrowOut,
    /// eine Aufgabe wartet auf diese
    After,
}

impl Kind {
    pub fn id(self) -> &'static str {
        match self {
            Kind::Link => "link",
            Kind::ArrowIn => "arrowFrom",
            Kind::ArrowOut => "arrowTo",
            Kind::After => "after",
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Kind::Link => "Link",
            Kind::ArrowIn => "Beziehung von",
            Kind::ArrowOut => "Beziehung zu",
            Kind::After => "Aufgabe danach",
        }
    }
}

/// Alles, was auf den Punkt der aktuellen Seite zeigt: Links aus allen Seiten, Beziehungen und
/// Aufgaben, die auf ihn warten.
pub fn backlinks(m: &Map, id: NodeId) -> Vec<Backlink> {
    let mut out = Vec::new();
    let uid = m.nodes[id].uid.as_str();
    if !uid.is_empty() {
        for (i, page) in crate::compare::pages(m).into_iter().enumerate() {
            // auf einer anderen Seite kann dieselbe Kennung einen eigenen Punkt meinen
            let here = i == m.page_index;
            if !here && page.nodes.iter().any(|n| n.alive && n.uid == uid) {
                continue;
            }
            for o in page.preorder() {
                let n = &page.nodes[o];
                if points_to(n, uid) {
                    out.push(Backlink { page: i, id: o, kind: Kind::Link, label: String::new() });
                }
                if here && crate::plan::after_uids(n).iter().any(|u| u == uid) {
                    out.push(Backlink { page: i, id: o, kind: Kind::After, label: String::new() });
                }
            }
        }
    }
    let live = |i: NodeId| m.nodes.get(i).is_some_and(|n| n.alive);
    for a in m.arrows.iter().filter(|a| live(a.from) && live(a.to)) {
        let (other, kind) = if a.to == id { (a.from, Kind::ArrowIn) } else if a.from == id { (a.to, Kind::ArrowOut) } else { continue };
        out.push(Backlink { page: m.page_index, id: other, kind, label: a.label.clone() });
    }
    out
}

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(query "inspect.duplicates", "Doppelte Punkte suchen", ["Überprüfen", "Prüfung"], None, "{siblings?: bool (nur unter demselben Punkt)} – {groups: [[{id, path, text}]]}: Punkte mit demselben Text, ohne Groß- und Kleinschreibung; zusammenführen mit node.mergeDuplicates, löschen mit node.delete", always, |s, p| {
            let g = find(&s.map, p.get("siblings").and_then(Json::as_bool) == Some(true));
            let show = |&id: &NodeId| json!({"id": id, "path": s.path_of(id), "text": s.map.nodes[id].text});
            Ok(json!({"groups": g.iter().map(|g| g.iter().map(show).collect::<Vec<_>>()).collect::<Vec<_>>()}))
        }),
        cmd!("node.mergeDuplicates", "Doppelte zusammenführen", [], None, "{ids?: [bleibt, weitere …] (sonst alle Gruppen aus inspect.duplicates), siblings?: bool} – der Text bleibt einmal stehen; Unterpunkte, Tags, Symbole, Notizen, Kommentare, Beziehungen und Links wandern zum ersten", always, |s, p| {
            if p.get("ids").is_some() {
                let ids = crate::more::ids_param(s, p)?;
                if ids.len() < 2 {
                    return Err("mindestens zwei Punkte".into());
                }
                let n = merge(s, &ids)?;
                s.sel = ids[0];
                return Ok(json!({"merged": n, "id": ids[0]}));
            }
            let siblings = p.get("siblings").and_then(Json::as_bool) == Some(true);
            let (mut n, mut left) = (0, 0);
            // was unter zusammengeführten Punkten lag, kann danach selbst doppelt sein
            for _ in 0..100 {
                let mut done = 0;
                left = 0;
                for g in find(&s.map, siblings) {
                    let g: Vec<NodeId> = g.into_iter().filter(|&i| s.map.nodes[i].alive).collect();
                    match merge(s, &g) {
                        Ok(k) => done += k,
                        Err(_) => left += 1,
                    }
                }
                n += done;
                if done == 0 {
                    break;
                }
            }
            Ok(json!({"merged": n, "left": left}))
        }),
        cmd!(query "inspect.backlinks", "Was verweist hierher?", ["Überprüfen", "Prüfung"], None, "{id|path|find?} – alles, was auf den Punkt zeigt: {backlinks: [{kind: link|arrowFrom|arrowTo|after, page, id, text, label}]} (Links aus allen Seiten, Beziehungen, wartende Aufgaben)", always, |s, p| {
            let id = s.target(p)?;
            let pages = crate::compare::pages(&s.map);
            let list: Vec<Json> = backlinks(&s.map, id).into_iter().map(|b| json!({"kind": b.kind.id(), "page": b.page, "id": b.id, "text": pages.get(b.page).map_or("", |m| m.nodes[b.id].text.as_str()), "label": b.label})).collect();
            Ok(json!({"backlinks": list}))
        }),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Session {
        let mut s = Session::new(Map::new("Plan"));
        for (path, text) in [("", "Kosten"), ("", "Zeit"), ("1", " kosten: "), ("0", "Miete"), ("1/0", "Strom"), ("1/0", "Miete")] {
            s.execute("node.addChild", json!({"path": path, "text": text})).unwrap();
        }
        s
    }

    #[test]
    fn same_text_is_found_and_merged_with_all_it_carries() {
        let mut s = sample();
        let at = |s: &Session, p: &str| s.resolve_path(p).unwrap();
        let (a, b, z) = (at(&s, "0"), at(&s, "1/0"), at(&s, "1"));
        assert_eq!(find(&s.map, false), [vec![a, b], vec![at(&s, "0/0"), at(&s, "1/0/1")]]);
        assert!(find(&s.map, true).is_empty());
        s.execute("node.tag", json!({"ids": [b], "tag": "wichtig"})).unwrap();
        s.execute("node.linkTo", json!({"id": z, "target": b})).unwrap();
        s.execute("arrow.add", json!({"from": z, "to": b})).unwrap();
        let r = s.execute("node.mergeDuplicates", json!({})).unwrap();
        assert_eq!((r["merged"].as_u64(), r["left"].as_u64()), (Some(2), Some(0)));
        let texts: Vec<&str> = s.map.nodes[a].children.iter().map(|&c| s.map.nodes[c].text.as_str()).collect();
        assert_eq!((texts, s.map.nodes[a].tags()), (vec!["Miete", "Strom"], vec!["wichtig".to_string()]));
        assert_eq!(s.map.nodes[z].link.as_deref(), Some(format!("#{}", s.map.nodes[a].uid).as_str()));
        assert_eq!((s.map.arrows.len(), s.map.arrows[0].to), (1, a));
        s.execute("edit.undo", json!({})).unwrap();
        assert_eq!(find(&s.map, false).len(), 2);
    }

    /// Beide tragen etwas, das ein Punkt nur einmal haben kann: Das zweite wird ein Unterpunkt.
    #[test]
    fn nothing_is_lost_when_both_carry_the_same_kind() {
        let mut s = Session::new(Map::new("M"));
        for t in ["A", "B"] {
            s.execute("node.addMain", json!({"text": t})).unwrap();
        }
        let ids = s.map.nodes[0].children.clone();
        s.execute("table.create", json!({"id": ids[1], "rows": 2, "cols": 2})).unwrap();
        s.map.nodes[ids[1]].set_prop(crate::table::P_TABLE_FMT, Some("c 1 0 b=1"));
        s.map.nodes[ids[1]].summary = Some("Fazit".into());
        for (id, x) in [(ids[0], "1"), (ids[1], "2")] {
            let n = &mut s.map.nodes[id];
            n.callout = Some(format!("Ruf {x}"));
            n.link = Some(format!("https://beispiel.de/{x}"));
        }
        let mut twice = s.map.clone();
        s.execute("node.merge", json!({"ids": ids})).unwrap();
        let n = &s.map.nodes[ids[0]];
        assert_eq!((n.callout.as_deref(), n.summary.as_deref(), n.link.as_deref()), (Some("Ruf 1\nRuf 2"), Some("Fazit"), Some("https://beispiel.de/1")));
        assert!(n.table.is_some() && n.prop(crate::table::P_TABLE_FMT) == Some("c 1 0 b=1"));
        let extra = &s.map.nodes[n.children[0]];
        assert_eq!((n.children.len(), extra.text.as_str(), extra.link.as_deref()), (1, "B", Some("https://beispiel.de/2")));
        // tragen beide dasselbe, gibt es keinen Unterpunkt
        twice.nodes[ids[1]].link = twice.nodes[ids[0]].link.clone();
        join(&mut twice, ids[0], ids[1]);
        assert!(twice.nodes[ids[0]].children.is_empty());
    }

    #[test]
    fn signs_that_mean_something_are_no_punctuation() {
        for (a, b) in [("Kosten", " „kosten“: "), ("- Miete", "Miete!"), ("(Strom)", "strom …"), ("50 %", "50  %.")] {
            assert_eq!(plain(a), plain(b), "{a}|{b}");
        }
        for (a, b) in [("C", "C++"), ("C#", "C++"), ("Note A+", "Note A-"), ("50 %", "50 €"), ("5", "-5"), ("5", "5°")] {
            assert_ne!(plain(a), plain(b), "{a}|{b}");
        }
        assert_eq!((plain("👍"), plain("--")), (String::new(), String::new()));
    }

    #[test]
    fn links_from_other_pages_follow_the_merged_topic() {
        let mut s = sample();
        let (a, b) = (s.resolve_path("0").unwrap(), s.resolve_path("1/0").unwrap());
        let uid = s.map.ensure_uid(b);
        s.execute("page.add", json!({"title": "Zwei"})).unwrap();
        s.execute("node.set", json!({"path": "", "link": format!("#{uid}")})).unwrap();
        s.execute("page.switch", json!({"index": 0})).unwrap();
        s.execute("node.mergeDuplicates", json!({"ids": [a, b]})).unwrap();
        assert_eq!(backlinks(&s.map, a).iter().map(|l| (l.page, l.kind)).collect::<Vec<_>>(), [(1, Kind::Link)]);
    }

    #[test]
    fn a_topic_never_swallows_its_own_parent() {
        let mut s = Session::new(Map::new("Plan"));
        s.execute("node.addMain", json!({"text": "A"})).unwrap();
        s.execute("node.addChild", json!({"path": "0", "text": "A"})).unwrap();
        s.execute("node.mergeDuplicates", json!({"ids": ["0", "0/0"]})).unwrap();
        assert_eq!(s.map.count(), 2);
        s.execute("node.addChild", json!({"path": "0", "text": "A"})).unwrap();
        assert!(s.execute("node.mergeDuplicates", json!({"ids": ["0/0", "0"]})).is_err());
        assert_eq!(s.map.count(), 3);
    }

    #[test]
    fn everything_that_points_here_is_listed() {
        let mut s = sample();
        let id = s.resolve_path("0").unwrap();
        assert!(backlinks(&s.map, id).is_empty());
        s.execute("node.linkTo", json!({"path": "1", "target": id})).unwrap();
        s.execute("arrow.add", json!({"from": id, "to": "1/0", "label": "siehe"})).unwrap();
        let uid = s.map.nodes[id].uid.clone();
        s.execute("page.add", json!({"title": "Zwei"})).unwrap();
        s.execute("node.set", json!({"path": "", "link": format!("#{uid}")})).unwrap();
        s.execute("page.switch", json!({"index": 0})).unwrap();
        let r = s.execute("inspect.backlinks", json!({"path": "0"})).unwrap();
        let kinds: Vec<(&str, u64, &str)> = r["backlinks"].as_array().unwrap().iter().map(|b| (b["kind"].as_str().unwrap(), b["page"].as_u64().unwrap(), b["text"].as_str().unwrap())).collect();
        assert_eq!(kinds, [("link", 0, "Zeit"), ("link", 1, "Zwei"), ("arrowTo", 0, " kosten: ")]);
        // Aufgaben, die warten, zählen dazu, Beziehungen zu Gelöschtem nicht
        let (other, wait) = (s.resolve_path("1/0").unwrap(), s.resolve_path("0/0").unwrap());
        s.map.nodes[wait].set_prop(P_AFTER, Some(&uid));
        s.map.nodes[other].alive = false;
        assert_eq!(backlinks(&s.map, id).iter().map(|b| (b.page, b.kind)).collect::<Vec<_>>(), [(0, Kind::After), (0, Kind::Link), (1, Kind::Link)]);
    }
}
