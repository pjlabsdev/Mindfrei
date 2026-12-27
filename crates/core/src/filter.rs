//! Filter der Mindmap: Punkte, die nicht passen, treten zurück. Er steht an der Wurzel der Seite,
//! bleibt also mit der Datei erhalten.

use crate::condition::{own_attributes, people, Condition, STATES};
use crate::engine::{always, cmd, CommandSpec, Session};
use crate::model::{today_day, Map, NodeId, TASK_OWNER};
use serde_json::{json, Value as Json};
use std::collections::HashMap;

/// Filter der Seite als JSON (am zentralen Thema)
pub const P_FILTER: &str = "MINDFREI_FILTER";

/// So blass wird, was nicht passt, und was nur zu einem passenden Punkt hinführt.
const AWAY: f32 = 0.16;
const PATH: f32 = 0.45;

pub fn of(m: &Map) -> Option<Condition> {
    let c: Condition = serde_json::from_str(m.nodes.get(m.root)?.prop(P_FILTER)?).ok()?;
    (!c.is_empty()).then_some(c)
}

pub fn set(m: &mut Map, c: Option<&Condition>) {
    let t = c.filter(|c| !c.is_empty()).and_then(|c| serde_json::to_string(c).ok());
    let root = m.root;
    m.nodes[root].set_prop(P_FILTER, t.as_deref());
}

/// Punkte, auf die der Filter passt, in der Reihenfolge der Gliederung.
pub fn matches(m: &Map, c: &Condition, today: i64) -> Vec<NodeId> {
    m.preorder().into_iter().filter(|&i| c.holds(&m.nodes[i], today)).collect()
}

/// Wie deutlich ein Punkt zu sehen ist (0 bis 1). Passende fehlen: Sie stehen da wie immer.
pub fn faded(m: &Map, c: &Condition, today: i64) -> HashMap<NodeId, f32> {
    let hits = matches(m, c, today);
    let mut out: HashMap<NodeId, f32> = m.preorder().into_iter().map(|i| (i, AWAY)).collect();
    for &id in &hits {
        let mut up = m.nodes[id].parent;
        while let Some(p) = up {
            // weiter oben hat schon ein anderer Treffer den Weg gezeigt
            if out.insert(p, PATH) == Some(PATH) {
                break;
            }
            up = m.nodes[p].parent;
        }
    }
    for id in hits {
        out.remove(&id);
    }
    out
}

/// Was sich in der Map zum Filtern anbietet, jeweils mit Anzahl.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Choices {
    pub tags: Vec<(String, usize)>,
    pub icons: Vec<(String, usize)>,
    pub owners: Vec<(String, usize)>,
    /// Attribute, in denen Zahlen stehen
    pub numbers: Vec<(String, usize)>,
}

pub fn choices(m: &Map) -> Choices {
    fn count(list: &mut Vec<(String, usize)>, name: &str) {
        match list.iter_mut().find(|x| x.0.to_lowercase() == name.to_lowercase()) {
            Some(x) => x.1 += 1,
            None => list.push((name.to_string(), 1)),
        }
    }
    let mut out = Choices::default();
    for id in m.preorder() {
        let n = &m.nodes[id];
        n.tags().iter().for_each(|t| count(&mut out.tags, t));
        n.icons.iter().for_each(|i| count(&mut out.icons, i));
        n.attr(TASK_OWNER).into_iter().flat_map(people).for_each(|p| count(&mut out.owners, p));
        own_attributes(n).filter(|(_, v)| crate::table::parse_number(v).is_some()).for_each(|(k, _)| count(&mut out.numbers, k));
    }
    for l in [&mut out.tags, &mut out.owners, &mut out.numbers] {
        l.sort_by(|a, b| crate::sorting::compare(&a.0, &b.0));
    }
    out
}

fn active(s: &Session, _: NodeId) -> Result<(), String> {
    of(&s.map).map(|_| ()).ok_or_else(|| NONE.to_string())
}

pub const NONE: &str = "es ist kein Filter gesetzt";

fn json_of(s: &Session) -> Json {
    let c = of(&s.map);
    let hits = c.as_ref().map(|c| matches(&s.map, c, today_day())).unwrap_or_default();
    json!({"filter": c, "matches": hits.len(), "ids": hits})
}

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!("filter.set", "Filtern", ["Ansicht", "Filtern"], None, "{tags?: [string], icons?: [Symbol], owners?: [string], states?: [open|started|done|overdue|due], text?: string, number?: {name: Attribut, op: \">\"|\">=\"|\"<\"|\"<=\"|\"=\"|\"!=\", value: number}} – alles, was nicht passt, tritt zurück; innerhalb einer Art reicht eine Angabe, verschiedene Arten müssen alle zutreffen; ersetzt den bisherigen Filter; Auswahl: inspect.filter", always, |s, p| {
            let c = Condition::from_params(p)?;
            if c.is_empty() {
                return Err("mindestens eine Angabe fehlt; aufheben mit filter.clear".into());
            }
            set(&mut s.map, Some(&c));
            Ok(json_of(s))
        }),
        cmd!("filter.clear", "Filter aufheben", ["Ansicht", "Filtern"], None, "{}", active, |s, _| {
            set(&mut s.map, None);
            Ok(json!({}))
        }),
        cmd!(query "inspect.filter", "Filter lesen", [], None, "{} – {filter, matches, ids: passende Punkte, choices: Tags, Symbole, Verantwortliche und Attribute mit Zahlen, die in der Map vorkommen, states}", always, |s, _| {
            let mut v = json_of(s);
            let c = choices(&s.map);
            let list = |l: Vec<(String, usize)>| l.into_iter().map(|(name, count)| json!({"name": name, "count": count})).collect::<Vec<_>>();
            v["choices"] = json!({"tags": list(c.tags), "icons": list(c.icons), "owners": list(c.owners), "numbers": list(c.numbers), "states": STATES.map(|s| json!({"state": s.1, "label": s.2}))});
            Ok(v)
        }),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_does_not_match_steps_back_and_the_way_stays_visible() {
        let mut s = Session::new(Map::new("Plan"));
        for (path, text) in [("", "A"), ("", "B"), ("0", "A1"), ("0", "A2")] {
            s.execute("node.addChild", json!({"path": path, "text": text})).unwrap();
        }
        s.execute("node.tag", json!({"ids": ["0/1"], "tag": "wichtig"})).unwrap();
        assert!(!s.can("filter.clear"));
        let r = s.execute("filter.set", json!({"tags": ["Wichtig"]})).unwrap();
        assert_eq!(r["matches"], 1);
        let id = |p: &str| s.resolve_path(p).unwrap();
        let f = faded(&s.map, &of(&s.map).unwrap(), 0);
        assert_eq!([f.get(&id("0/1")), f.get(&id("0")), f.get(&id("")), f.get(&id("1")), f.get(&id("0/0"))], [None, Some(&PATH), Some(&PATH), Some(&AWAY), Some(&AWAY)]);
        let again = crate::mm::parse(&crate::mm::write(&s.map)).unwrap();
        assert_eq!(of(&again), of(&s.map), "bleibt mit der Datei erhalten");
        assert_eq!(s.execute("inspect.filter", json!({})).unwrap()["choices"]["tags"][0]["name"], "wichtig");
        assert!(s.execute("filter.set", json!({})).is_err() && s.execute("filter.set", json!({"tag": "x"})).is_err());
        s.execute("filter.clear", json!({})).unwrap();
        assert!(of(&s.map).is_none());
        s.execute("edit.undo", json!({})).unwrap();
        assert!(of(&s.map).is_some());
    }

    #[test]
    fn what_can_be_filtered_comes_with_its_number() {
        let mut m = Map::new("Plan");
        for (tags, owner, cost) in [("wichtig, neu", "Kim", "800 €"), ("Wichtig", "Kim, Ada", "1.200 €"), ("wichtig", "", "offen")] {
            let i = m.add_child(m.root, "x");
            m.nodes[i].set_attr(crate::model::TAGS, Some(tags));
            m.nodes[i].set_attr(TASK_OWNER, Some(owner).filter(|o| !o.is_empty()));
            m.nodes[i].set_attr("Kosten", Some(cost));
            m.nodes[i].icons.push("idea".into());
        }
        let c = choices(&m);
        let named = |v: &[(String, usize)]| v.iter().map(|(n, k)| format!("{n} {k}")).collect::<Vec<_>>();
        assert_eq!((named(&c.tags), named(&c.icons)), (vec!["neu 1".to_string(), "wichtig 3".into()], vec!["idea 3".to_string()]));
        assert_eq!((named(&c.owners), named(&c.numbers)), (vec!["Ada 1".to_string(), "Kim 2".into()], vec!["Kosten 2".to_string()]));
    }
}
