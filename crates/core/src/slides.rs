//! Folien: eigene Folienfolge aus Themen der Map für Präsentation und PowerPoint-Export.
//!
//! Eine Folie zeigt ein Thema mit seinen Unterpunkten (auf Wunsch nur bis zu einer Tiefe). Die
//! Folien stehen als eigene Eigenschaft [`P_SLIDES`] am zentralen Thema der Seite (JSON mit den
//! Kennungen der Themen); ohne eigene Folien gilt die automatische Folge: Übersicht, dann eine
//! Folie je Hauptast.

use crate::engine::{always, str_param, CommandSpec, Result, Session};
use crate::model::{Map, NodeId};
use serde_json::{json, Value as Json};

/// Folienfolge am zentralen Thema
pub const P_SLIDES: &str = "MINDFREI_SLIDES";
pub const MAX_SLIDES: usize = 200;

/// Eine Folie: Thema (Kennung in der Datei), Titel und angezeigte Tiefe.
#[derive(Clone, Debug, PartialEq)]
pub struct Slide {
    pub node: String,
    pub title: String,
    /// Ebenen unter dem Thema, die die Folie zeigt (None = alle; 0 = nur das Thema)
    pub levels: Option<u32>,
}

/// Folie, wie sie gezeigt wird: Thema in der Map, Titel, Tiefe.
#[derive(Clone, Debug, PartialEq)]
pub struct Shown {
    pub node: NodeId,
    pub title: String,
    pub levels: Option<u32>,
}

/// Eigene Folien der Map (leer, wenn keine angelegt sind).
pub fn slides(map: &Map) -> Vec<Slide> {
    let Some(v) = map.nodes[map.root].prop(P_SLIDES).and_then(|s| serde_json::from_str::<Json>(s).ok()) else { return Vec::new() };
    v.as_array()
        .map(|a| {
            a.iter()
                .filter_map(|e| {
                    Some(Slide {
                        node: e.get("n")?.as_str()?.to_string(),
                        title: e.get("t").and_then(Json::as_str).unwrap_or("").to_string(),
                        levels: e.get("l").and_then(Json::as_u64).map(|l| l.min(99) as u32),
                    })
                })
                .take(MAX_SLIDES)
                .collect()
        })
        .unwrap_or_default()
}

pub fn set_slides(map: &mut Map, v: &[Slide]) {
    let root = map.root;
    if v.is_empty() {
        map.nodes[root].set_prop(P_SLIDES, None);
        return;
    }
    let a: Vec<Json> = v
        .iter()
        .map(|s| {
            let mut o = json!({"n": s.node, "t": s.title});
            if let Some(l) = s.levels {
                o["l"] = json!(l);
            }
            o
        })
        .collect();
    let text = Json::Array(a).to_string();
    map.nodes[root].set_prop(P_SLIDES, Some(&text));
}

/// Thema mit dieser Kennung (lebend).
pub fn node_of(map: &Map, uid: &str) -> Option<NodeId> {
    if uid.is_empty() {
        return None;
    }
    map.nodes.iter().position(|n| n.alive && n.uid == uid)
}

fn one_line(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Folien, wie die Präsentation sie zeigt: die eigenen (deren Thema es noch gibt), sonst die
/// automatische Folge (Übersicht mit allem, dann jeder Hauptast).
pub fn shown(map: &Map) -> Vec<Shown> {
    let own = slides(map);
    if !own.is_empty() {
        let v: Vec<Shown> = own
            .iter()
            .filter_map(|s| {
                let node = node_of(map, &s.node)?;
                let title = if s.title.trim().is_empty() { one_line(&map.nodes[node].text) } else { s.title.clone() };
                Some(Shown { node, title, levels: s.levels })
            })
            .collect();
        if !v.is_empty() {
            return v;
        }
    }
    std::iter::once(map.root).chain(map.attached_children(map.root)).map(|n| Shown { node: n, title: one_line(&map.nodes[n].text), levels: None }).collect()
}

/// Folie, auf der ein Thema zu sehen ist: die erste, deren Thema es selbst oder sein nächster
/// Vorfahr ist (und die tief genug reicht).
pub fn slide_of(map: &Map, list: &[Shown], id: NodeId) -> Option<usize> {
    let mut best: Option<(usize, usize)> = None; // (Abstand, Folie)
    for (i, s) in list.iter().enumerate() {
        let mut cur = Some(id);
        let mut dist = 0usize;
        while let Some(c) = cur {
            if c == s.node {
                if s.levels.is_none_or(|l| dist <= l as usize) && best.is_none_or(|(d, _)| dist < d) {
                    best = Some((dist, i));
                }
                break;
            }
            cur = map.nodes[c].parent;
            dist += 1;
        }
    }
    best.map(|(_, i)| i)
}

/// Automatische Folge: Titelfolie (nur die Hauptäste), dann je Hauptast eine Folie.
pub fn auto(map: &mut Map, levels: Option<u32>) -> Vec<Slide> {
    let root = map.root;
    let mut v = vec![Slide { node: map.ensure_uid(root), title: String::new(), levels: Some(1) }];
    for c in map.attached_children(root).into_iter().take(MAX_SLIDES - 1) {
        v.push(Slide { node: map.ensure_uid(c), title: String::new(), levels });
    }
    v
}

fn index_param(p: &Json, n: usize) -> Result<usize> {
    let i = p.get("index").and_then(Json::as_u64).ok_or("`index` fehlt (Nummer der Folie ab 0)")? as usize;
    if i >= n {
        return Err(format!("Folie {i} gibt es nicht ({n} Folien)"));
    }
    Ok(i)
}

fn levels_param(p: &Json) -> Result<Option<Option<u32>>> {
    match p.get("levels") {
        None => Ok(None),
        Some(Json::Null) => Ok(Some(None)),
        Some(v) => v.as_u64().map(|l| Some(Some(l.min(99) as u32))).ok_or_else(|| "`levels` muss eine Zahl oder null sein".into()),
    }
}

/// Eigene Folien; gibt es keine, erst die automatische Folge übernehmen, damit Ändern nichts
/// Sichtbares verliert. Folien, deren Thema gelöscht ist, fallen weg: Die Nummern in den Befehlen
/// zählen, was [`shown`] zeigt.
fn own_or_auto(s: &mut Session) -> Vec<Slide> {
    let v = living(&s.map);
    if v.is_empty() {
        auto(&mut s.map, None)
    } else {
        v
    }
}

/// Eigene Folien, deren Thema es noch gibt.
fn living(map: &Map) -> Vec<Slide> {
    let mut v = slides(map);
    v.retain(|s| node_of(map, &s.node).is_some());
    v
}

fn list_json(map: &Map) -> Json {
    let own = !living(map).is_empty();
    json!({
        "own": own,
        "slides": shown(map).iter().map(|s| json!({"id": s.node, "title": s.title, "levels": s.levels})).collect::<Vec<_>>(),
    })
}

/// Reihenfolge der Präsentation „Ast für Ast“: Wurzel, dann jeder Punkt in Leserichtung
/// (zuerst in die Tiefe); eingeklappte Unterpunkte bleiben verborgen.
pub fn traverse(map: &Map, root: NodeId) -> Vec<NodeId> {
    let mut out = Vec::new();
    let mut stack = vec![root];
    while let Some(id) = stack.pop() {
        let n = &map.nodes[id];
        if !n.alive {
            continue;
        }
        out.push(id);
        if !n.folded || id == root {
            stack.extend(n.children.iter().rev().copied());
        }
    }
    out
}

pub fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec {
            id: "slide.add",
            label: "Folie erstellen",
            menu: &["Folien"],
            shortcut: None,
            params: "{id|path|find?: Thema, title?: Text, levels?: n (Tiefe, sonst alle), at?: n (Stelle, sonst hinten)} – Folie mit dem Thema und seinen Unterpunkten",
            enabled: always,
            undoable: true,
            run: |s, p| {
                let id = s.target(p)?;
                let mut v = living(&s.map);
                if v.len() >= MAX_SLIDES {
                    return Err(format!("höchstens {MAX_SLIDES} Folien"));
                }
                let slide = Slide { node: s.map.ensure_uid(id), title: str_param(p, "title").map(one_line).unwrap_or_default(), levels: levels_param(p)?.flatten() };
                let at = p.get("at").and_then(Json::as_u64).map_or(v.len(), |a| (a as usize).min(v.len()));
                v.insert(at, slide);
                set_slides(&mut s.map, &v);
                Ok(json!({"index": at, "count": v.len()}))
            },
        },
        CommandSpec {
            id: "slide.auto",
            label: "Folien automatisch erstellen",
            menu: &["Folien"],
            shortcut: None,
            params: "{levels?: n (Tiefe je Hauptast-Folie, sonst alle)} – ersetzt die Folien: Übersicht, dann je Hauptast eine Folie",
            enabled: always,
            undoable: true,
            run: |s, p| {
                let levels = levels_param(p)?.flatten();
                let v = auto(&mut s.map, levels);
                set_slides(&mut s.map, &v);
                Ok(json!({"count": v.len()}))
            },
        },
        CommandSpec {
            id: "slide.remove",
            label: "Folie löschen",
            menu: &["Folien"],
            shortcut: None,
            params: "{index: n}",
            enabled: always,
            undoable: true,
            run: |s, p| {
                let mut v = own_or_auto(s);
                let i = index_param(p, v.len())?;
                v.remove(i);
                set_slides(&mut s.map, &v);
                Ok(json!({"count": v.len()}))
            },
        },
        CommandSpec {
            id: "slide.set",
            label: "Folie ändern",
            menu: &["Folien"],
            shortcut: None,
            params: "{index: n, title?: Text (leer = Text des Themas), levels?: n|null, node?: id|path (anderes Thema)}",
            enabled: always,
            undoable: true,
            run: |s, p| {
                let mut v = own_or_auto(s);
                let i = index_param(p, v.len())?;
                if let Some(t) = str_param(p, "title") {
                    v[i].title = one_line(t);
                }
                if let Some(l) = levels_param(p)? {
                    v[i].levels = l;
                }
                if p.get("node").is_some() {
                    let n = s.node_ref(p.get("node")).map_err(|e| format!("node: {e}"))?;
                    v[i].node = s.map.ensure_uid(n);
                }
                set_slides(&mut s.map, &v);
                Ok(json!({}))
            },
        },
        CommandSpec {
            id: "slide.move",
            label: "Folie verschieben",
            menu: &["Folien"],
            shortcut: None,
            params: "{index: n, to: n}",
            enabled: always,
            undoable: true,
            run: |s, p| {
                let mut v = own_or_auto(s);
                let i = index_param(p, v.len())?;
                let to = (p.get("to").and_then(Json::as_u64).ok_or("`to` fehlt")? as usize).min(v.len() - 1);
                let x = v.remove(i);
                v.insert(to, x);
                set_slides(&mut s.map, &v);
                Ok(json!({}))
            },
        },
        CommandSpec {
            id: "slide.clear",
            label: "Alle Folien löschen",
            menu: &["Folien"],
            shortcut: None,
            params: "{} – zurück zur automatischen Folge",
            enabled: always,
            undoable: true,
            run: |s, _| {
                set_slides(&mut s.map, &[]);
                Ok(json!({}))
            },
        },
        CommandSpec {
            id: "inspect.slides",
            label: "Folien",
            menu: &[],
            shortcut: None,
            params: "{} – Folien der Präsentation (own: false = automatische Folge)",
            enabled: always,
            undoable: false,
            run: |s, _| Ok(list_json(&s.map)),
        },
    ]
}

#[cfg(test)]
mod traverse_tests {
    use super::*;

    #[test]
    fn traverse_in_reading_order() {
        let mut m = Map::new("W");
        let r = m.root;
        let a = m.add_child(r, "A");
        let a1 = m.add_child(a, "A1");
        let b = m.add_child(r, "B");
        let b1 = m.add_child(b, "B1");
        assert_eq!(traverse(&m, r), vec![r, a, a1, b, b1]);
        m.nodes[b].folded = true;
        assert_eq!(traverse(&m, r), vec![r, a, a1, b]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Session {
        let mut s = Session::new(Map::new("Plan"));
        for t in ["Ziele", "Team", "Zeit"] {
            s.execute("node.addMain", json!({"text": t})).unwrap();
            s.execute("node.addChild", json!({"text": format!("{t} 1")})).unwrap();
            s.execute("node.addChild", json!({"text": format!("{t} 1a")})).unwrap();
        }
        s
    }

    fn titles(s: &Session) -> Vec<String> {
        shown(&s.map).into_iter().map(|x| x.title).collect()
    }

    #[test]
    fn automatic_until_own_slides_exist() {
        let mut s = sample();
        assert_eq!(titles(&s), ["Plan", "Ziele", "Team", "Zeit"]);
        assert_eq!(s.execute("inspect.slides", json!({})).unwrap()["own"], false);
        s.execute("slide.add", json!({"find": "Team 1", "title": "Mitarbeit", "levels": 0})).unwrap();
        s.execute("slide.add", json!({"find": "Zeit", "at": 0})).unwrap();
        assert_eq!(titles(&s), ["Zeit", "Mitarbeit"]);
        s.execute("slide.move", json!({"index": 1, "to": 0})).unwrap();
        s.execute("slide.set", json!({"index": 1, "title": "Zeitplan", "levels": 1})).unwrap();
        let v = shown(&s.map);
        assert_eq!(v[0].levels, Some(0));
        assert_eq!((v[1].title.as_str(), v[1].levels), ("Zeitplan", Some(1)));
        // gelöschtes Thema: Folie fällt aus der Präsentation
        let team1 = v[0].node;
        s.execute("node.delete", json!({"id": team1})).unwrap();
        assert_eq!(titles(&s), ["Zeitplan"]);
        // und die Nummern zählen ab der ersten gezeigten
        s.execute("slide.set", json!({"index": 0, "title": "Termine"})).unwrap();
        assert_eq!(titles(&s), ["Termine"]);
        assert!(s.execute("slide.remove", json!({"index": 1})).is_err());
        s.execute("slide.clear", json!({})).unwrap();
        assert_eq!(titles(&s).len(), 4);
    }

    #[test]
    fn auto_saves_and_finds_slide_of_topic() {
        let mut s = sample();
        s.execute("slide.auto", json!({"levels": 1})).unwrap();
        let xml = crate::mm::write(&s.map);
        let m = crate::mm::parse(&xml).unwrap();
        let v = shown(&m);
        assert_eq!(v.len(), 4);
        assert_eq!(v[0].levels, Some(1));
        let deep = m.preorder().into_iter().find(|&i| m.nodes[i].text == "Team 1a").unwrap();
        let team1 = m.nodes[deep].parent.unwrap();
        // Team 1 liegt eine Ebene unter „Team“ (Folie 2); Team 1a zu tief für Tiefe 1
        assert_eq!(slide_of(&m, &v, team1), Some(2));
        assert_eq!(slide_of(&m, &v, deep), None);
        assert_eq!(slide_of(&m, &v, m.root), Some(0));
        // Ändern ohne eigene Folien übernimmt zuerst die automatische Folge
        let mut s = sample();
        s.execute("slide.remove", json!({"index": 0})).unwrap();
        assert_eq!(titles(&s), ["Ziele", "Team", "Zeit"]);
        assert!(s.execute("slide.remove", json!({"index": 7})).is_err());
    }
}
