//! Tag-Gruppen (je Gruppe ein Tag), Suche nach Tags und Erinnerungen.

use crate::engine::{always, str_param, CommandSpec};
#[cfg(test)]
use crate::engine::Session;
use crate::model::{NodeId, P_REMIND, TAGS};
use crate::more::ids_param;
use serde_json::{json, Value as Json};

/// Tag-Gruppen der Map (am zentralen Thema)
pub const P_TAG_GROUPS: &str = "MINDFREI_TAGGROUPS";

/// Tag-Gruppen: Name und Tags; ein Punkt trägt aus jeder Gruppe höchstens ein Tag.
pub fn tag_groups(map: &crate::model::Map) -> Vec<(String, Vec<String>)> {
    map.nodes[map.root]
        .prop(P_TAG_GROUPS)
        .map(|v| {
            v.split(';')
                .filter_map(|g| g.split_once('='))
                .map(|(n, t)| (n.trim().to_string(), t.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect()))
                .collect()
        })
        .unwrap_or_default()
}

fn clean(s: &str) -> String {
    s.replace([';', '=', ','], " ").trim().to_string()
}

fn set_tags(s: &mut crate::engine::Session, id: NodeId, tags: &[String]) {
    let v = tags.join(", ");
    s.map.nodes[id].set_attr(TAGS, Some(&v));
}

/// Alle Tags der Map (sortiert), mit Anzahl.
pub fn all_tags(map: &crate::model::Map) -> Vec<(String, usize)> {
    let mut m: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    for n in map.nodes.iter().filter(|n| n.alive) {
        for t in n.tags() {
            *m.entry(t).or_default() += 1;
        }
    }
    for (_, ts) in tag_groups(map) {
        for t in ts {
            m.entry(t).or_default();
        }
    }
    m.into_iter().collect()
}

/// Zeitpunkt JJJJ-MM-TT HH:MM prüfen und einheitlich schreiben.
pub fn parse_when(s: &str) -> Option<String> {
    let s = s.trim().replace('T', " ");
    let (d, t) = s.split_once(' ').unwrap_or((&s, "09:00"));
    let dp: Vec<u32> = d.split('-').map(|x| x.parse().ok()).collect::<Option<_>>()?;
    let tp: Vec<u32> = t.split(':').take(2).map(|x| x.parse().ok()).collect::<Option<_>>()?;
    match (dp.as_slice(), tp.as_slice()) {
        ([y, m, d], [h, mi]) if (1..=12).contains(m) && (1..=31).contains(d) && *h < 24 && *mi < 60 && *y > 1900 => Some(format!("{y:04}-{m:02}-{d:02} {h:02}:{mi:02}")),
        ([y, m, d], [h]) if (1..=12).contains(m) && (1..=31).contains(d) && *h < 24 && *y > 1900 => Some(format!("{y:04}-{m:02}-{d:02} {h:02}:00")),
        _ => None,
    }
}

pub fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec {
            id: "tags.groups",
            label: "Tag-Gruppen",
            menu: &["Einfügen", "Inhalt"],
            shortcut: None,
            params: "{groups?: [{name: string, tags: [string]}]} – ohne groups: Gruppen und alle Tags der Map abfragen; je Gruppe trägt ein Punkt höchstens ein Tag",
            enabled: always,
            undoable: true,
            run: |s, p| {
                if let Some(Json::Array(gs)) = p.get("groups") {
                    let mut out = Vec::new();
                    for g in gs {
                        let name = clean(g.get("name").and_then(Json::as_str).ok_or("Gruppe ohne name")?);
                        if name.is_empty() {
                            return Err("Gruppe ohne Namen".into());
                        }
                        let tags: Vec<String> = g.get("tags").and_then(Json::as_array).map(|a| a.iter().filter_map(Json::as_str).map(clean).filter(|t| !t.is_empty()).collect()).unwrap_or_default();
                        out.push(format!("{name}={}", tags.join(",")));
                    }
                    let r = s.map.root;
                    let v = out.join(";");
                    s.map.nodes[r].set_prop(P_TAG_GROUPS, Some(v.as_str()).filter(|v| !v.is_empty()));
                }
                let groups: Vec<Json> = tag_groups(&s.map).into_iter().map(|(n, t)| json!({"name": n, "tags": t})).collect();
                let tags: Vec<Json> = all_tags(&s.map).into_iter().map(|(t, c)| json!({"tag": t, "count": c})).collect();
                Ok(json!({"groups": groups, "tags": tags}))
            },
        },
        CommandSpec {
            id: "node.tag",
            label: "Tag setzen",
            menu: &[],
            shortcut: None,
            params: "{ids?: [Punkte], tag: string, on?: bool (ohne: umschalten)} – ein Tag aus einer Tag-Gruppe ersetzt das andere Tag derselben Gruppe",
            enabled: always,
            undoable: true,
            run: |s, p| {
                let tag = clean(str_param(p, "tag").ok_or("`tag` fehlt")?);
                if tag.is_empty() {
                    return Err("leeres Tag".into());
                }
                let group: Vec<String> = tag_groups(&s.map).into_iter().find(|(_, ts)| ts.contains(&tag)).map(|(_, ts)| ts).unwrap_or_default();
                for id in ids_param(s, p)? {
                    let mut tags = s.map.nodes[id].tags();
                    let has = tags.contains(&tag);
                    let on = p.get("on").and_then(Json::as_bool).unwrap_or(!has);
                    tags.retain(|t| *t != tag && !(on && group.contains(t)));
                    if on {
                        tags.push(tag.clone());
                    }
                    set_tags(s, id, &tags);
                }
                Ok(json!({}))
            },
        },
        CommandSpec {
            id: "select.tag",
            label: "Tag suchen",
            menu: &["Start", "Bearbeiten"],
            shortcut: None,
            params: "{tag: string} – liefert ids aller Punkte mit diesem Tag",
            enabled: always,
            undoable: false,
            run: |s, p| {
                let tag = str_param(p, "tag").ok_or("`tag` fehlt")?.trim().to_lowercase();
                let ids: Vec<NodeId> = (0..s.map.nodes.len()).filter(|&i| s.map.nodes[i].alive && s.map.nodes[i].tags().iter().any(|t| t.to_lowercase() == tag)).collect();
                Ok(json!({"ids": ids}))
            },
        },
        CommandSpec {
            id: "node.remind",
            label: "Erinnerung",
            menu: &["Einfügen", "Inhalt"],
            shortcut: None,
            params: "{ids?: [Punkte], at: \"JJJJ-MM-TT HH:MM\"|null} – Erinnerung, die die Oberfläche zur Zeit meldet und in den Kalender-Export übernimmt",
            enabled: always,
            undoable: true,
            run: |s, p| {
                let at = match p.get("at") {
                    Some(Json::String(t)) if !t.trim().is_empty() => Some(parse_when(t).ok_or_else(|| format!("Zeit „{t}“: JJJJ-MM-TT HH:MM erwartet"))?),
                    _ => None,
                };
                for id in ids_param(s, p)? {
                    s.map.nodes[id].set_prop(P_REMIND, at.as_deref());
                }
                Ok(json!({"at": at}))
            },
        },
        CommandSpec {
            id: "reminders.due",
            label: "Fällige Erinnerungen",
            menu: &[],
            shortcut: None,
            params: "{now: \"JJJJ-MM-TT HH:MM\", after?: \"JJJJ-MM-TT HH:MM\"} – Punkte mit Erinnerung bis now (und nach after)",
            enabled: always,
            undoable: false,
            run: |s, p| {
                let now = parse_when(str_param(p, "now").ok_or("`now` fehlt")?).ok_or("now: JJJJ-MM-TT HH:MM")?;
                let after = str_param(p, "after").and_then(parse_when);
                let due: Vec<Json> = (0..s.map.nodes.len())
                    .filter(|&i| s.map.nodes[i].alive)
                    .filter_map(|i| s.map.nodes[i].prop(P_REMIND).map(|t| (i, t.to_string())))
                    .filter(|(_, t)| *t <= now && after.as_ref().is_none_or(|a| t > a))
                    .map(|(i, t)| json!({"id": i, "at": t, "text": s.map.nodes[i].text}))
                    .collect();
                Ok(json!(due))
            },
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Map;

    #[test]
    fn command_ids_are_unique() {
        let mut seen = std::collections::HashSet::new();
        for c in crate::engine::command_specs() {
            assert!(seen.insert(c.id), "Befehl {} doppelt", c.id);
        }
    }

    #[test]
    fn tag_groups_search_and_reminders() {
        let mut s = Session::new(Map::new("M"));
        s.execute("node.addChild", json!({"text": "A"})).unwrap();
        let a = s.sel;
        s.execute("tags.groups", json!({"groups": [{"name": "Status", "tags": ["offen", "erledigt"]}]})).unwrap();
        s.execute("node.tag", json!({"ids": [a], "tag": "offen"})).unwrap();
        s.execute("node.tag", json!({"ids": [a], "tag": "wichtig"})).unwrap();
        s.execute("node.tag", json!({"ids": [a], "tag": "erledigt"})).unwrap();
        assert_eq!(s.map.nodes[a].tags(), vec!["wichtig".to_string(), "erledigt".to_string()]);
        let found = s.execute("select.tag", json!({"tag": "Erledigt"})).unwrap();
        assert_eq!(found["ids"], json!([a]));
        let g = s.execute("tags.groups", json!({})).unwrap();
        assert_eq!(g["groups"][0]["tags"], json!(["offen", "erledigt"]));
        let m = crate::mm::parse(&crate::mm::write(&s.map)).unwrap();
        assert_eq!(tag_groups(&m)[0].1, vec!["offen".to_string(), "erledigt".to_string()]);

        s.execute("node.remind", json!({"ids": [a], "at": "2026-12-24 18:00"})).unwrap();
        assert!(s.execute("node.remind", json!({"ids": [a], "at": "morgen"})).is_err());
        assert_eq!(s.execute("reminders.due", json!({"now": "2026-12-24 17:59"})).unwrap(), json!([]));
        assert_eq!(s.execute("reminders.due", json!({"now": "2026-12-24 18:00"})).unwrap()[0]["id"], json!(a));
        assert_eq!(s.execute("reminders.due", json!({"now": "2026-12-25 08:00", "after": "2026-12-24 18:00"})).unwrap(), json!([]));
        assert_eq!(parse_when("2026-1-5 9:5").as_deref(), Some("2026-01-05 09:05"));
    }
}
