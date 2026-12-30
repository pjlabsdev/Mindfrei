//! Befehle für eigene Designs, Kanban, Gantt und Auswählen.

use super::*;

pub(super) fn specs() -> Vec<CommandSpec> {
    vec![
    cmd!("style.apply", "Eigenes Design übernehmen", ["Design", "Design"], None, "{name: eigenes Design (inspect.ownDesigns) | style: Gestaltung wie in der Datei (layout=…;shape=…;line=…;theme=…)} – ein gespeichertes eigenes Design auf die Map anwenden; mit name bleiben Papier, Raster, Wasserzeichen und Nummerierung", always, |s, p| {
        if let Some(name) = str_param(p, "name") {
            return crate::designs::apply_named(s, name);
        }
        let st = str_param(p, "style").ok_or("`style` fehlt")?;
        if !st.contains('=') {
            return Err("`style`: Einträge wie layout=mindmap;shape=rounded".into());
        }
        s.map.style = crate::model::MapStyle::decode(st);
        Ok(json!({"style": s.map.style.encode()}))
    }),
    // ----- Kanban und Gantt -----
    cmd!("kanban.sort", "Karten sortieren", ["Ansicht", "Kanban"], None, "{by: text|due|progress|priority, column?: Name|id (sonst alle Spalten), desc?: bool} – Karten jeder Spalte ordnen", always, |s, p| {
        let by = str_param(p, "by").unwrap_or("text").to_string();
        let desc = p.get("desc").and_then(Json::as_bool).unwrap_or(false);
        let cols: Vec<NodeId> = match p.get("column") {
            Some(v) if !v.is_null() => {
                let c = match v.as_str() {
                    Some(name) => s.map.nodes[s.map.root].children.iter().copied().find(|&c| s.map.nodes[c].text == name).ok_or_else(|| format!("Spalte „{name}“ gibt es nicht"))?,
                    None => s.node_ref(Some(v))?,
                };
                vec![c]
            }
            _ => s.map.attached_children(s.map.root),
        };
        // ohne Datum, Fortschritt oder Priorität: immer ans Ende, auch absteigend
        let key = |m: &Map, id: NodeId| -> (Option<i64>, crate::sorting::Key) {
            let n = &m.nodes[id];
            let num = match by.as_str() {
                "due" => n.attr(crate::model::TASK_END).or(n.attr(crate::model::TASK_START)).and_then(crate::model::date_day),
                "progress" => crate::condition::progress(n).map(|v| v as i64),
                "priority" => n.icons.iter().find_map(|i| i.strip_prefix("full-").and_then(|x| x.parse::<i64>().ok())),
                _ => Some(0),
            };
            (num, crate::sorting::key(&n.text))
        };
        if !matches!(by.as_str(), "text" | "due" | "progress" | "priority") {
            return Err("by: text, due, progress oder priority".into());
        }
        let mut moved = 0;
        for c in cols {
            let before = s.map.nodes[c].children.clone();
            let mut keyed: Vec<_> = before.iter().map(|&k| (key(&s.map, k), k)).collect();
            keyed.sort_by(|(a, _), (b, _)| {
                let o = if desc { b.cmp(a) } else { a.cmp(b) };
                a.0.is_none().cmp(&b.0.is_none()).then(o)
            });
            let kids: Vec<NodeId> = keyed.into_iter().map(|k| k.1).collect();
            if kids != before {
                moved += 1;
                s.map.nodes[c].children = kids;
            }
        }
        Ok(json!({"columns": moved}))
    }),
    cmd!("task.milestone", "Meilenstein", ["Einfügen", "Aufgabe"], None, "{id|path?, on?: bool} – Aufgabe als Meilenstein (Raute in der Gantt-Ansicht) markieren oder wieder als Balken führen", not_root, |s, p| {
        let id = s.target(p)?;
        let on = p.get("on").and_then(Json::as_bool).unwrap_or(!is_milestone(&s.map.nodes[id]));
        let n = &mut s.map.nodes[id];
        // ein einzelner Tag gilt von selbst als Meilenstein, der Balken muss vermerkt werden
        let mark = if on { Some("true") } else { one_day(n).then_some("false") };
        n.set_prop(P_MILESTONE, mark);
        Ok(json!({"milestone": on}))
    }),
    cmd!(query "inspect.tasks", "Aufgaben auflisten", ["Ansicht", "Gantt"], None, "{} – Aufgaben mit Start, Ende, Arbeitstagen, Fortschritt, Meilenstein, Vorgängern (`after`), Puffer in Arbeitstagen (`slack`) ob sie kritisch sind, sowie ursprünglichem Plan (`planned`) und Verzug in Arbeitstagen (`delay`)", always, |s, _p| {
        let links = crate::plan::links(&s.map);
        let slack = crate::plan::slack(&crate::plan::tasks(&s.map), &links);
        let rows: Vec<Json> = s
            .map
            .preorder()
            .into_iter()
            .filter_map(|id| {
                let n = &s.map.nodes[id];
                let st = n.attr(crate::model::TASK_START).and_then(crate::model::normalize_date);
                let en = n.attr(crate::model::TASK_END).and_then(crate::model::normalize_date);
                if st.is_none() && en.is_none() {
                    return None;
                }
                let wd = st.as_deref().and_then(day_number).zip(en.as_deref().and_then(day_number)).map(|(a, b)| workdays(a, b));
                let after: Vec<Json> = links.iter().filter(|l| l.to == id).map(|l| json!({"id": l.from, "lag": l.lag})).collect();
                Some(json!({"id": id, "path": s.path_of(id), "text": n.text, "start": st, "end": en, "workdays": wd, "progress": n.attr(crate::model::TASK_PROGRESS), "owner": n.attr(crate::model::TASK_OWNER), "milestone": is_milestone(n), "after": after, "slack": slack.get(&id), "critical": slack.get(&id) == Some(&0), "planned": crate::plan::baseline(n).map(|(a, b)| json!({"start": crate::plan::day_iso(a), "end": crate::plan::day_iso(b)})), "delay": crate::plan::delay(n)}))
            })
            .collect();
        Ok(json!({"tasks": rows}))
    }),
    // ----- Auswählen -----
    cmd!(query "select.sameLevel", "Gleiche Ebene auswählen", ["Start", "Auswählen"], Some("Cmd+Shift+A"), "{id|path|find?} – alle Punkte auf derselben Ebene (ohne freie Themen); Ergebnis ids", always, |s, p| {
        let id = s.target(p)?;
        let d = s.map.depth(id);
        let k = kind_of(&s.map, id).starts_with("floating");
        let ids: Vec<NodeId> = s.map.preorder().into_iter().filter(|&i| s.map.depth(i) == d && kind_of(&s.map, i).starts_with("floating") == k).collect();
        selection(s, ids)
    }),
    cmd!(query "select.nextLevel", "Nächste Ebene auswählen", ["Start", "Auswählen"], Some("Cmd+Alt+A"), "{ids?: Punkte (sonst id|path|find)} – die Unterpunkte der Punkte", always, |s, p| {
        let from = ids_param(s, p)?;
        let ids: Vec<NodeId> = from.iter().flat_map(|&i| s.map.nodes[i].children.clone()).collect();
        selection(s, ids)
    }),
    cmd!(query "select.sameType", "Gleichen Typ auswählen", ["Start", "Auswählen"], Some("Alt+A"), "{id|path|find?} – Hauptthemen, Unterthemen oder freie Themen wie der Punkt", always, |s, p| {
        let id = s.target(p)?;
        let k = kind_of(&s.map, id);
        let ids: Vec<NodeId> = s.map.preorder().into_iter().filter(|&i| kind_of(&s.map, i) == k).collect();
        selection(s, ids)
    }),
    cmd!(query "select.branch", "Ast auswählen", ["Start", "Auswählen"], None, "{id|path|find?} – der Punkt mit allen Unterpunkten", always, |s, p| {
        let id = s.target(p)?;
        let ids = subtree_ids(&s.map, id);
        selection(s, ids)
    }),
    cmd!(query "select.invert", "Auswahl umkehren", ["Start", "Auswählen"], None, "{ids?: bisherige Auswahl} – alle anderen Punkte", always, |s, p| {
        let from = ids_param(s, p)?;
        let ids: Vec<NodeId> = s.map.preorder().into_iter().filter(|i| !from.contains(i)).collect();
        selection(s, ids)
    }),
    cmd!(query "select.with", "Punkte mit … auswählen", ["Start", "Auswählen"], None, "{what: boundary|summary|callout|floating|note|link|image|task|comment|icon|attachment|locked|arrow|tag:<Name>} – alle Punkte mit dieser Eigenschaft", always, |s, p| {
        let what = str_param(p, "what").ok_or("`what` fehlt")?.to_string();
        let m = &s.map;
        let has = |i: NodeId| -> bool {
            let n = &m.nodes[i];
            match what.as_str() {
                "boundary" => n.boundary.is_some(),
                "summary" => n.summary.is_some(),
                "callout" => n.callout.is_some(),
                "floating" => n.free.is_some(),
                "note" => !n.note.trim().is_empty(),
                "link" => n.link.is_some(),
                "image" => n.image.is_some(),
                "task" => n.has_task(),
                "comment" => n.has_comments(),
                "icon" => !n.icons.is_empty(),
                "attachment" => n.prop(P_ATTACH).is_some(),
                "locked" => n.locked(),
                "arrow" => m.arrows.iter().any(|a| a.from == i || a.to == i),
                t => t.strip_prefix("tag:").is_some_and(|tag| n.tags().iter().any(|x| crate::condition::same(x, tag.trim()))),
            }
        };
        let ids: Vec<NodeId> = m.preorder().into_iter().filter(|&i| has(i)).collect();
        selection(s, ids)
    }),
    ]
}
