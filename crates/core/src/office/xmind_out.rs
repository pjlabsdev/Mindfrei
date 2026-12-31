//! Ausgabe im XMind-Format und Symbolzuordnung.

use super::*;
use crate::export::{CALLOUT, FORMULA, SUMMARY};
use crate::model::{TAGS, TASK_END as END, TASK_OWNER as OWNER, TASK_PROGRESS as PROGRESS, TASK_START as START};

// ---------- XMind ----------

/// XMind (ab XMind 8 Zen/2020): content.json, metadata.json, manifest.json.
pub fn xmind(map: &Map) -> R<Vec<u8>> {
    xmind_pages(&[("Blatt 1".to_string(), map)])
}

/// XMind mit einem Blatt je Seite.
pub fn xmind_pages(pages: &[(String, &Map)]) -> R<Vec<u8>> {
    // JSON-Baum: Aufbau, Ausgabe und Abbau sind rekursiv – bei tiefen Maps auf großem Stapel
    crate::model::deep_stack(|| xmind_inner(pages))
}

pub(super) fn xmind_inner(pages: &[(String, &Map)]) -> R<Vec<u8>> {
    let mut sheets = Vec::new();
    let maps: Vec<&Map> = pages.iter().map(|p| p.1).collect();
    for (k, (title, _)) in pages.iter().enumerate() {
        sheets.push(xmind_sheet(&maps, title, k));
    }
    let content = serde_json::Value::Array(sheets);
    let mut z = Zip::new();
    z.add("content.json", serde_json::to_string(&content).map_err(|e| e.to_string())?.as_bytes())?;
    z.add("metadata.json", format!(r#"{{"creator":{{"name":"Mindfrei","version":"{}"}}}}"#, env!("CARGO_PKG_VERSION")).as_bytes())?;
    let mut entries = serde_json::json!({"content.json": {}, "metadata.json": {}});
    for key in pages.iter().flat_map(|(_, m)| m.nodes.iter()).filter(|n| n.alive).filter_map(|n| n.image.as_deref()) {
        let Some((name, (bytes, _))) = picture_name(key).zip(crate::media::data_uri_bytes(key)) else { continue };
        if entries.get(&name).is_none() {
            z.add(&name, &bytes)?;
            entries[&name] = serde_json::json!({});
        }
    }
    z.add("manifest.json", serde_json::json!({"file-entries": entries}).to_string().as_bytes())?;
    z.finish()
}

/// Name eines eingebetteten Bilds im Archiv; gleiche Bilder teilen sich eine Datei.
fn picture_name(key: &str) -> Option<String> {
    let ext = key.strip_prefix("data:image/")?.split([';', ',', '+']).next()?;
    Some(format!("resources/{:016x}.{}", crate::merge::hash(&[key.as_bytes()]), if ext == "jpeg" { "jpg" } else { ext }))
}

/// Vorsatz der Kennungen auf dem Blatt `k`.
fn prefix(k: usize) -> String {
    if k == 0 { String::new() } else { format!("p{k}-") }
}

/// Ein XMind-Blatt; `k` macht die Kennungen über alle Blätter eindeutig.
pub(super) fn xmind_sheet(maps: &[&Map], title: &str, k: usize) -> serde_json::Value {
    let map = maps[k];
    let mut counter = 0u32;
    let pre = prefix(k);
    let maps = (maps, k);
    let tid = |id: NodeId| format!("mindfrei-{pre}{id}");
    fn topic((maps, k): (&[&Map], usize), id: NodeId, counter: &mut u32) -> serde_json::Value {
        let map = maps[k];
        *counter += 1;
        let n = &map.nodes[id];
        let mut t = serde_json::json!({"id": format!("mindfrei-{id}"), "class": "topic", "title": n.text});
        if let Some(style) = maps::xmind(map, id) {
            t["style"] = style;
        }
        // Symbole als Marker (Priorität/Fortschritt nach XMind-Namen, sonst eigener Name)
        let markers: Vec<serde_json::Value> = n.icons.iter().map(|i| serde_json::json!({"markerId": xmind_marker(i)})).collect();
        if !markers.is_empty() {
            t["markers"] = serde_json::json!(markers);
        }
        // Aufgabe als XMind-Aufgabeninformation
        let task: Vec<(&str, &str)> = [crate::model::TASK_START, crate::model::TASK_END, crate::model::TASK_OWNER, crate::model::TASK_PROGRESS]
            .iter()
            .filter_map(|k| n.attr(k).map(|v| (*k, v)))
            .collect();
        if !task.is_empty() {
            let mut info = serde_json::json!({});
            for (k, v) in &task {
                match *k {
                    crate::model::TASK_START => info["start"] = serde_json::json!(v),
                    crate::model::TASK_END => info["due"] = serde_json::json!(v),
                    crate::model::TASK_OWNER => info["assignee"] = serde_json::json!(v),
                    _ => info["progress"] = serde_json::json!(v.parse::<f64>().map(|p| p / 100.0).unwrap_or(0.0)),
                }
            }
            t["extensions"] = serde_json::json!([{"provider": "org.xmind.ui.task", "content": info}]);
        }
        if let Some(c) = &n.callout {
            t["children"] = serde_json::json!({"callout": [{"id": format!("mindfrei-callout-{id}"), "title": c}]});
        }
        if let Some((x, y)) = n.free {
            t["position"] = serde_json::json!({"x": x, "y": y});
        }
        if n.folded && !n.children.is_empty() {
            t["branch"] = serde_json::json!("folded");
        }
        if n.boundary.is_some() {
            t["boundaries"] = serde_json::json!([{"id": format!("mindfrei-boundary-{id}"), "range": "master"}]);
        }
        // eine Zusammenfassung braucht bei XMind Unterpunkte
        let spans = n.children.iter().any(|&c| map.nodes[c].free.is_none());
        let own = [START, END, OWNER, PROGRESS, TAGS, CALLOUT, FORMULA, SUMMARY];
        let note = crate::carry::note(n, if spans { &own } else { &own[..7] });
        if !note.is_empty() {
            t["notes"] = serde_json::json!({"plain": {"content": note}});
        }
        if let Some(l) = &n.link {
            // Link auf einen anderen Punkt, auch auf einem anderen Blatt
            let inner = l.strip_prefix('#').and_then(|uid| crate::links::topic_on(maps, k, uid));
            t["href"] = inner.map_or_else(|| serde_json::json!(l), |(page, to)| serde_json::json!(format!("xmind:#mindfrei-{}{to}", prefix(page))));
        }
        if let Some(name) = n.image.as_deref().and_then(picture_name) {
            t["image"] = serde_json::json!({"src": format!("xap:{name}")});
        }
        if let Some(f) = &n.formula {
            let math = serde_json::json!({"provider": "org.xmind.ui.mathJax", "content": {"content": f}});
            match t.get_mut("extensions").and_then(|e| e.as_array_mut()) {
                Some(e) => e.push(math),
                None => t["extensions"] = serde_json::json!([math]),
            }
        }
        let tags = n.tags();
        if !tags.is_empty() {
            t["labels"] = serde_json::json!(tags);
        }
        let attached: Vec<_> = n.children.iter().filter(|&&c| map.nodes[c].free.is_none()).map(|&c| crate::model::deep(|| topic((maps, k), c, counter))).collect();
        let detached: Vec<_> = n.children.iter().filter(|&&c| map.nodes[c].free.is_some()).map(|&c| crate::model::deep(|| topic((maps, k), c, counter))).collect();
        if let Some(sm) = n.summary.as_deref().filter(|_| !attached.is_empty()) {
            let sid = format!("mindfrei-summary-{id}");
            t["summaries"] = serde_json::json!([{"id": format!("mindfrei-sum-{id}"), "range": format!("(0,{})", attached.len() - 1), "topicId": sid}]);
            let mut ch = t.get("children").cloned().unwrap_or_else(|| serde_json::json!({}));
            ch["summary"] = serde_json::json!([{"id": sid, "title": sm}]);
            t["children"] = ch;
        }
        if !attached.is_empty() || !detached.is_empty() {
            let mut ch = t.get("children").cloned().unwrap_or_else(|| serde_json::json!({}));
            if !attached.is_empty() {
                ch["attached"] = serde_json::json!(attached);
            }
            if !detached.is_empty() {
                ch["detached"] = serde_json::json!(detached);
            }
            t["children"] = ch;
        }
        t
    }
    let mut root = topic(maps, map.root, &mut counter);
    if k > 0 {
        prefix_ids(&mut root, &pre);
    }
    let rels: Vec<serde_json::Value> = map
        .arrows
        .iter()
        .enumerate()
        .filter(|(_, a)| map.nodes.get(a.from).is_some_and(|n| n.alive) && map.nodes.get(a.to).is_some_and(|n| n.alive))
        .map(|(i, a)| serde_json::json!({"id": format!("mindfrei-rel-{i}"), "end1Id": tid(a.from), "end2Id": tid(a.to), "title": a.label}))
        .collect();
    let rels: Vec<serde_json::Value> = rels
        .into_iter()
        .map(|mut r| {
            if let Some(id) = r["id"].as_str().map(|i| i.replacen("mindfrei-", &format!("mindfrei-{pre}"), 1)) {
                r["id"] = serde_json::json!(id);
            }
            r
        })
        .collect();
    let sid = if k == 0 { "mindfrei-sheet".to_string() } else { format!("mindfrei-sheet-{k}") };
    let mut sheet = serde_json::json!({ "id": sid, "class": "sheet", "title": title, "rootTopic": root });
    if !rels.is_empty() {
        sheet["relationships"] = serde_json::json!(rels);
    }
    sheet
}

/// Alle Kennungen eines Themenbaums (`id`, `topicId`) mit einem Präfix versehen.
pub(super) fn prefix_ids(v: &mut serde_json::Value, pre: &str) {
    let mut stack = vec![v];
    while let Some(v) = stack.pop() {
        match v {
            serde_json::Value::Object(o) => {
                for key in ["id", "topicId"] {
                    if let Some(s) = o.get(key).and_then(|x| x.as_str()).and_then(|s| s.strip_prefix("mindfrei-")).map(|r| format!("mindfrei-{pre}{r}")) {
                        o.insert(key.into(), serde_json::json!(s));
                    }
                }
                stack.extend(o.values_mut());
            }
            serde_json::Value::Array(a) => stack.extend(a.iter_mut()),
            _ => {}
        }
    }
}

/// Mindfrei-Symbol → XMind-Marker (bekannte Namen übersetzen, sonst unverändert).
pub(super) fn xmind_marker(icon: &str) -> String {
    match icon {
        "full-1" | "prio1" => "priority-1",
        "full-2" | "prio2" => "priority-2",
        "full-3" | "prio3" => "priority-3",
        "full-4" => "priority-4",
        "full-5" => "priority-5",
        "full-6" => "priority-6",
        "full-7" => "priority-7",
        "full-8" => "priority-8",
        "full-9" => "priority-9",
        "bookmark" => "star-yellow",
        "heart" => "symbol-heart",
        "info" => "symbol-info",
        "0%" => "task-start",
        "25%" => "task-quarter",
        "50%" => "task-half",
        "75%" => "task-3quar",
        "100%" | "button_ok" => "task-done",
        "flag" => "flag-red",
        "flag-orange" => "flag-orange",
        "flag-yellow" => "flag-yellow",
        "flag-green" => "flag-green",
        "flag-blue" => "flag-blue",
        "flag-pink" => "flag-purple",
        "yes" => "symbol-right",
        "help" => "symbol-question",
        "idea" => "symbol-idea",
        "button_cancel" => "symbol-wrong",
        "messagebox_warning" => "symbol-attention",
        "stop-sign" => "symbol-exclam",
        "smiley-good" => "smiley-smile",
        "smiley-neutral" => "smiley-boring",
        "smily_bad" => "smiley-cry",
        other => other,
    }
    .to_string()
}

// ---------- MindManager ----------

/// Mindfrei-Symbol → MindManager-Standardsymbol.
pub(crate) fn mm_icon(icon: &str) -> Option<&'static str> {
    Some(match icon {
        "full-1" => "urn:mindjet:Prio1",
        "full-2" => "urn:mindjet:Prio2",
        "full-3" => "urn:mindjet:Prio3",
        "full-4" => "urn:mindjet:Prio4",
        "full-5" => "urn:mindjet:Prio5",
        "0%" => "urn:mindjet:Prc0",
        "25%" => "urn:mindjet:Prc25",
        "50%" => "urn:mindjet:Prc50",
        "75%" => "urn:mindjet:Prc75",
        "100%" | "button_ok" => "urn:mindjet:Prc100",
        "flag" => "urn:mindjet:FlagRed",
        "flag-orange" => "urn:mindjet:FlagOrange",
        "flag-yellow" => "urn:mindjet:FlagYellow",
        "flag-green" => "urn:mindjet:FlagGreen",
        "flag-blue" => "urn:mindjet:FlagBlue",
        "flag-purple" | "flag-pink" => "urn:mindjet:FlagPurple",
        "help" => "urn:mindjet:QuestionMark",
        "messagebox_warning" | "stop-sign" => "urn:mindjet:ExclamationMark",
        "smiley-good" => "urn:mindjet:SmileyHappy",
        "smiley-neutral" => "urn:mindjet:SmileyNeutral",
        "smily_bad" => "urn:mindjet:SmileySad",
        "idea" => "urn:mindjet:LightBulb",
        _ => return None,
    })
}
