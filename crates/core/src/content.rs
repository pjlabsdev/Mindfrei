//! Inhalte am Punkt: eingebettete Anhänge, Tag-Gruppen (je Gruppe ein Tag), Klebezettel und
//! Formen, beidseitige Links, Erinnerungen.

use crate::engine::{always, str_param, CommandSpec};
#[cfg(test)]
use crate::engine::Session;
use crate::model::{NodeId, P_ATTACH, P_KIND, P_REMIND, TAGS};
use crate::tools::ids_param;
use serde_json::{json, Value as Json};

/// Formen freier Themen.
pub const KINDS: [&str; 6] = ["note", "rect", "ellipse", "diamond", "hexagon", "cloud"];
/// Größte Datei, die eingebettet wird (Bytes).
pub const MAX_ATTACH: usize = 25 * 1024 * 1024;
/// Tag-Gruppen der Map (am zentralen Thema)
pub const P_TAG_GROUPS: &str = "PJMIND_TAGGROUPS";

fn esc(s: &str) -> String {
    s.replace('%', "%25").replace('|', "%7C").replace(':', "%3A")
}
fn unesc(s: &str) -> String {
    s.replace("%3A", ":").replace("%7C", "|").replace("%25", "%")
}

/// Anhänge eines Punkts: Name und Inhalt (Base64).
pub fn attachments(n: &crate::model::Node) -> Vec<(String, String)> {
    n.prop(P_ATTACH)
        .map(|v| v.split('|').filter_map(|e| e.split_once(':')).map(|(a, b)| (unesc(a), b.to_string())).collect())
        .unwrap_or_default()
}

fn set_attachments(n: &mut crate::model::Node, list: &[(String, String)]) {
    let v = list.iter().map(|(a, b)| format!("{}:{}", esc(a), b)).collect::<Vec<_>>().join("|");
    n.set_prop(P_ATTACH, Some(v.as_str()).filter(|v| !v.is_empty()));
}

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
            id: "node.attachFile",
            label: "Anhang",
            menu: &["Einfügen", "Inhalt"],
            shortcut: None,
            params: "{id|path|find?, file?: Dateipfad, data?: Base64, name?: Dateiname} – Datei in die Map einbetten (höchstens 25 MB)",
            enabled: always,
            undoable: true,
            run: |s, p| {
                let id = s.target(p)?;
                let (name, b64) = match (str_param(p, "file"), str_param(p, "data")) {
                    (Some(f), _) => {
                        #[cfg(not(target_arch = "wasm32"))]
                        {
                            let path = std::path::Path::new(f);
                            let path = match (path.is_relative(), s.path.as_ref().and_then(|p| p.parent())) {
                                (true, Some(b)) => b.join(path),
                                _ => path.to_path_buf(),
                            };
                            let meta = std::fs::metadata(&path).map_err(|e| format!("{}: {e}", path.display()))?;
                            if meta.len() as usize > MAX_ATTACH {
                                return Err(format!("Datei zu groß ({} MB, höchstens 25 MB)", meta.len() / 1024 / 1024));
                            }
                            let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
                            let name = str_param(p, "name").map(String::from).unwrap_or_else(|| path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "Anhang".into()));
                            (name, crate::media::base64_encode(&bytes))
                        }
                        #[cfg(target_arch = "wasm32")]
                        {
                            let _ = f;
                            return Err("Dateien lassen sich hier nicht lesen".into());
                        }
                    }
                    (None, Some(d)) => {
                        let bytes = crate::media::base64_decode(d).ok_or("data: kein gültiges Base64")?;
                        if bytes.len() > MAX_ATTACH {
                            return Err("Datei zu groß (höchstens 25 MB)".into());
                        }
                        (str_param(p, "name").unwrap_or("Anhang").to_string(), crate::media::base64_encode(&bytes))
                    }
                    _ => return Err("`file` oder `data` fehlt".into()),
                };
                let mut list = attachments(&s.map.nodes[id]);
                list.push((name.clone(), b64));
                set_attachments(&mut s.map.nodes[id], &list);
                Ok(json!({"index": list.len() - 1, "name": name}))
            },
        },
        CommandSpec {
            id: "node.attachList",
            label: "Anhänge",
            menu: &[],
            shortcut: None,
            params: "{id|path|find?} – Namen und Größen der Anhänge",
            enabled: always,
            undoable: false,
            run: |s, p| {
                let id = s.target(p)?;
                let list: Vec<Json> = attachments(&s.map.nodes[id]).iter().map(|(n, b)| json!({"name": n, "bytes": b.len() / 4 * 3})).collect();
                Ok(json!(list))
            },
        },
        CommandSpec {
            id: "node.attachRemove",
            label: "Anhang entfernen",
            menu: &[],
            shortcut: None,
            params: "{id|path|find?, index: number}",
            enabled: always,
            undoable: true,
            run: |s, p| {
                let id = s.target(p)?;
                let i = p.get("index").and_then(Json::as_u64).ok_or("`index` fehlt")? as usize;
                let mut list = attachments(&s.map.nodes[id]);
                if i >= list.len() {
                    return Err("kein solcher Anhang".into());
                }
                list.remove(i);
                set_attachments(&mut s.map.nodes[id], &list);
                Ok(json!({}))
            },
        },
        CommandSpec {
            id: "node.attachSave",
            label: "Anhang speichern",
            menu: &[],
            shortcut: None,
            params: "{id|path|find?, index: number, to?: Dateipfad} – ohne to: Inhalt als Base64 zurück",
            enabled: always,
            undoable: false,
            run: |s, p| {
                let id = s.target(p)?;
                let i = p.get("index").and_then(Json::as_u64).ok_or("`index` fehlt")? as usize;
                let list = attachments(&s.map.nodes[id]);
                let (name, b64) = list.get(i).ok_or("kein solcher Anhang")?;
                match str_param(p, "to") {
                    None => Ok(json!({"name": name, "data": b64})),
                    Some(to) => {
                        let bytes = crate::media::base64_decode(b64).ok_or("Anhang beschädigt")?;
                        #[cfg(not(target_arch = "wasm32"))]
                        std::fs::write(to, &bytes).map_err(|e| format!("{to}: {e}"))?;
                        Ok(json!({"name": name, "path": to, "bytes": bytes.len()}))
                    }
                }
            },
        },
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
            id: "node.kind",
            label: "Form des Themas",
            menu: &[],
            shortcut: None,
            params: "{ids?: [Punkte], kind: note|rect|ellipse|diamond|hexagon|cloud|none} – Klebezettel oder Form",
            enabled: always,
            undoable: true,
            run: |s, p| {
                let k = str_param(p, "kind").ok_or("`kind` fehlt")?;
                let v = match k {
                    "none" | "" => None,
                    k if KINDS.contains(&k) => Some(k),
                    k => return Err(format!("unbekannte Form „{k}“ ({})", KINDS.join(", "))),
                };
                for id in ids_param(s, p)? {
                    s.map.nodes[id].set_prop(P_KIND, v);
                }
                Ok(json!({}))
            },
        },
        CommandSpec {
            id: "node.addSticky",
            label: "Klebezettel",
            menu: &["Einfügen", "Thema"],
            shortcut: None,
            params: "{text?: string, x?: number, y?: number, kind?: note|rect|ellipse|diamond|hexagon|cloud} – freier Klebezettel bzw. freie Form",
            enabled: always,
            undoable: true,
            run: |s, p| {
                let kind = str_param(p, "kind").unwrap_or("note");
                if !KINDS.contains(&kind) {
                    return Err(format!("unbekannte Form „{kind}“"));
                }
                let root = s.map.root;
                let n = s.map.nodes[root].children.iter().filter(|&&c| s.map.nodes[c].free.is_some()).count() as f32;
                let x = p.get("x").and_then(Json::as_f64).map(|v| v as f32).filter(|v| v.is_finite()).unwrap_or(-320.0 - 30.0 * n);
                let y = p.get("y").and_then(Json::as_f64).map(|v| v as f32).filter(|v| v.is_finite()).unwrap_or(-200.0 + 50.0 * n);
                let text = str_param(p, "text").unwrap_or(if kind == "note" { "Notiz" } else { "" });
                let id = s.map.add_child(root, text);
                s.map.nodes[id].free = Some((x, y));
                s.map.nodes[id].set_prop(P_KIND, Some(kind));
                s.sel = id;
                Ok(json!({"id": id}))
            },
        },
        CommandSpec {
            id: "node.linkMutual",
            label: "Beidseitiger Link",
            menu: &["Einfügen", "Link"],
            shortcut: None,
            params: "{id|path|find?: Punkt, target: id|path} – Link von beiden Punkten zum jeweils anderen",
            enabled: always,
            undoable: true,
            run: |s, p| {
                let a = s.target(p)?;
                let b = s.node_ref(p.get("target")).map_err(|e| format!("target: {e}"))?;
                if a == b {
                    return Err("ein Punkt kann nicht auf sich selbst verweisen".into());
                }
                let ua = s.map.ensure_uid(a);
                let ub = s.map.ensure_uid(b);
                s.map.nodes[a].link = Some(format!("#{ub}"));
                s.map.nodes[b].link = Some(format!("#{ua}"));
                Ok(json!({}))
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
    fn attachments_tags_kinds_links_reminders() {
        let mut s = Session::new(Map::new("M"));
        s.execute("node.addChild", json!({"text": "A"})).unwrap();
        let a = s.sel;
        s.execute("node.addChild", json!({"path": "", "text": "B"})).unwrap();
        let b = s.sel;
        let data = crate::media::base64_encode(b"Hallo|Welt:%");
        s.execute("node.attachFile", json!({"id": a, "data": data, "name": "a|b:c%.txt"})).unwrap();
        s.execute("node.attachFile", json!({"id": a, "data": crate::media::base64_encode(b"x"), "name": "zwei.bin"})).unwrap();
        let list = s.execute("node.attachList", json!({"id": a})).unwrap();
        assert_eq!(list[0]["name"], "a|b:c%.txt");
        s.execute("node.attachRemove", json!({"id": a, "index": 1})).unwrap();
        let m = crate::mm::parse(&crate::mm::write(&s.map)).unwrap();
        let ia = m.nodes[m.root].children[0];
        let at = attachments(&m.nodes[ia]);
        assert_eq!(at.len(), 1);
        assert_eq!(crate::media::base64_decode(&at[0].1).unwrap(), b"Hallo|Welt:%");
        let saved = s.execute("node.attachSave", json!({"id": a, "index": 0})).unwrap();
        assert_eq!(saved["name"], "a|b:c%.txt");

        // Tag-Gruppen: je Gruppe ein Tag
        s.execute("tags.groups", json!({"groups": [{"name": "Status", "tags": ["offen", "erledigt"]}]})).unwrap();
        s.execute("node.tag", json!({"ids": [a], "tag": "offen"})).unwrap();
        s.execute("node.tag", json!({"ids": [a], "tag": "wichtig"})).unwrap();
        s.execute("node.tag", json!({"ids": [a], "tag": "erledigt"})).unwrap();
        assert_eq!(s.map.nodes[a].tags(), vec!["wichtig".to_string(), "erledigt".to_string()]);
        let found = s.execute("select.tag", json!({"tag": "Erledigt"})).unwrap();
        assert_eq!(found["ids"], json!([a]));
        let g = s.execute("tags.groups", json!({})).unwrap();
        assert_eq!(g["groups"][0]["tags"], json!(["offen", "erledigt"]));

        // Klebezettel und Formen
        s.execute("node.addSticky", json!({"text": "Merken"})).unwrap();
        let st = s.sel;
        assert!(s.map.nodes[st].free.is_some());
        assert_eq!(s.map.nodes[st].prop(P_KIND), Some("note"));
        s.execute("node.kind", json!({"ids": [st], "kind": "hexagon"})).unwrap();
        assert!(s.execute("node.kind", json!({"ids": [st], "kind": "stern"})).is_err());

        // beidseitiger Link
        s.execute("node.linkMutual", json!({"id": a, "target": b})).unwrap();
        assert!(s.map.nodes[a].link.as_deref().unwrap().starts_with('#'));
        assert!(s.map.nodes[b].link.as_deref().unwrap().starts_with('#'));

        // Erinnerungen
        s.execute("node.remind", json!({"ids": [a], "at": "2026-12-24 18:00"})).unwrap();
        assert!(s.execute("node.remind", json!({"ids": [a], "at": "morgen"})).is_err());
        assert_eq!(s.execute("reminders.due", json!({"now": "2026-12-24 17:59"})).unwrap(), json!([]));
        assert_eq!(s.execute("reminders.due", json!({"now": "2026-12-24 18:00"})).unwrap()[0]["id"], json!(a));
        assert_eq!(s.execute("reminders.due", json!({"now": "2026-12-25 08:00", "after": "2026-12-24 18:00"})).unwrap(), json!([]));
        assert_eq!(parse_when("2026-1-5 9:5").as_deref(), Some("2026-01-05 09:05"));
    }
}
