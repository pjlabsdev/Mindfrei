//! Austauschformate: JSON-Baum, km, Ordner und HTML.

use super::*;
use crate::model::{TAGS, TASK_PROGRESS};

type Ids = std::collections::HashMap<NodeId, String>;

/// Kennungen der Punkte, auf die eine Beziehung oder ein Link zeigt; alle anderen brauchen keine.
fn targets(pages: &[&Map], page: usize) -> Ids {
    let map = pages[page];
    let alive = |id: NodeId| map.nodes.get(id).is_some_and(|n| n.alive);
    let ends = map.arrows.iter().filter(|a| alive(a.from) && alive(a.to)).flat_map(|a| [a.from, a.to]);
    // Links kommen auch von anderen Seiten
    let links = pages.iter().enumerate().flat_map(|(i, m)| m.nodes.iter().filter(|n| n.alive).filter_map(move |n| Some((i, n.link.as_deref()?.trim().strip_prefix('#')?))));
    let goals = links.filter_map(|(i, uid)| crate::links::topic_on(pages, i, uid)).filter(|t| t.0 == page).map(|t| t.1);
    ends.chain(goals).map(|id| (id, if map.nodes[id].uid.is_empty() { format!("n{id}") } else { map.nodes[id].uid.clone() })).collect()
}

/// Map als JSON-Baum (eigenes, lesbares Austauschformat).
pub fn json_tree(map: &Map) -> Json {
    json_page(&[map], 0)
}

fn json_page(pages: &[&Map], page: usize) -> Json {
    let map = pages[page];
    fn node(map: &Map, id: NodeId, ids: &Ids) -> Json {
        let n = &map.nodes[id];
        let mut o = serde_json::Map::new();
        o.insert("text".into(), json!(n.text));
        if !n.note.is_empty() {
            o.insert("note".into(), json!(n.note));
        }
        if let Some(l) = &n.link {
            o.insert("link".into(), json!(l));
        }
        if !n.icons.is_empty() {
            o.insert("icons".into(), json!(n.icons));
        }
        let is_comment = |k: &str| k == crate::model::COMMENT;
        if n.attributes.iter().any(|(k, _)| !is_comment(k)) {
            o.insert("attributes".into(), Json::Object(n.attributes.iter().filter(|(k, _)| !is_comment(k)).map(|(k, v)| (k.clone(), json!(v))).collect()));
        }
        // ein Punkt kann mehrere Kommentare haben, deshalb eine Liste
        let comments: Vec<&str> = n.attributes.iter().filter(|(k, _)| is_comment(k)).map(|(_, v)| v.as_str()).collect();
        if !comments.is_empty() {
            o.insert("comments".into(), json!(comments));
        }
        if let Some(c) = &n.color {
            o.insert("color".into(), json!(c));
        }
        for (key, value) in [("background", &n.background), ("callout", &n.callout), ("summary", &n.summary), ("boundary", &n.boundary), ("formula", &n.formula)] {
            if let Some(v) = value {
                o.insert(key.into(), json!(v));
            }
        }
        if let Some(t) = &n.table {
            o.insert("table".into(), json!(t));
        }
        if let Some(i) = &n.image {
            o.insert("image".into(), json!(&**i));
        }
        if let Some(id) = ids.get(&id) {
            o.insert("id".into(), json!(id));
        }
        if n.folded {
            o.insert("folded".into(), json!(true));
        }
        let kids: Vec<Json> = n.children.iter().map(|&c| crate::model::deep(|| node(map, c, ids))).collect();
        if !kids.is_empty() {
            o.insert("children".into(), Json::Array(kids));
        }
        Json::Object(o)
    }
    let ids = targets(pages, page);
    let mut page = json!({"format": "mindfrei-json", "version": 1, "root": node(map, map.root, &ids)});
    let relations: Vec<Json> = map
        .arrows
        .iter()
        .filter_map(|a| {
            let mut r = json!({"from": ids.get(&a.from)?, "to": ids.get(&a.to)?});
            if !a.label.is_empty() {
                r["label"] = json!(a.label);
            }
            if let Some(c) = &a.color {
                r["color"] = json!(c);
            }
            Some(r)
        })
        .collect();
    if !relations.is_empty() {
        page["relations"] = json!(relations);
    }
    page
}

/// JSON-Datei: der Baum der einzigen Seite oder alle Seiten mit ihren Namen.
pub fn json_pages(pages: &[(String, &Map)]) -> String {
    let v = match pages {
        [(_, map)] => json_tree(map),
        _ => {
            let maps: Vec<&Map> = pages.iter().map(|p| p.1).collect();
            let all = pages.iter().enumerate().map(|(i, (title, _))| {
                let mut page = json_page(&maps, i);
                page["title"] = json!(title);
                page
            });
            json!({"format": "mindfrei-json", "version": 1, "pages": all.collect::<Vec<_>>()})
        }
    };
    serde_json::to_string_pretty(&v).unwrap_or_default()
}

/// Wert einer Angabe: Von Hand oder von Programmen geschrieben steht dort oft eine Zahl ohne Anführungszeichen.
fn plain(v: &Json) -> String {
    match v {
        Json::String(s) => s.clone(),
        Json::Null => String::new(),
        v => v.to_string(),
    }
}

/// Map aus dem eigenen JSON-Baum.
pub fn from_json_tree(v: &Json) -> Result<Map> {
    if let Some(pages) = v["pages"].as_array().filter(|p| !p.is_empty()) {
        let read = |p: &Json| Ok((p["title"].as_str().unwrap_or("").to_string(), from_one_page(p)?));
        return Ok(crate::import::join_pages(pages.iter().map(read).collect::<Result<_>>()?));
    }
    from_one_page(v)
}

/// Tabelle mit gleich vielen Zellen in jeder Zeile; ohne Zellen keine.
fn even(mut t: Vec<Vec<String>>) -> Option<Vec<Vec<String>>> {
    let width = t.iter().map(Vec::len).max().filter(|w| *w > 0)?;
    t.iter_mut().for_each(|r| r.resize(width, String::new()));
    Some(t)
}

fn from_one_page(v: &Json) -> Result<Map> {
    let root = v.get("root").ok_or("kein `root` im JSON")?;
    let mut m = Map::new(&plain(&root["text"]));
    fn fill(m: &mut Map, id: NodeId, v: &Json) {
        let n = &mut m.nodes[id];
        n.note = v["note"].as_str().unwrap_or("").into();
        n.link = v["link"].as_str().map(String::from);
        n.icons = v["icons"]
            .as_array()
            .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())
            .unwrap_or_default();
        if let Some(o) = v["attributes"].as_object() {
            n.attributes = o.iter().map(|(k, x)| (k.clone(), plain(x))).collect();
        }
        n.attributes.extend(v["comments"].as_array().into_iter().flatten().filter_map(|c| Some((crate::model::COMMENT.to_string(), c.as_str()?.to_string()))));
        let words = |key: &str| v[key].as_str().filter(|t| !t.trim().is_empty()).map(String::from);
        (n.callout, n.summary, n.formula) = (words("callout"), words("summary"), words("formula"));
        n.background = v["background"].as_str().and_then(crate::theme::valid_color);
        n.boundary = v["boundary"].as_str().and_then(crate::theme::valid_color);
        n.image = words("image").map(Into::into);
        n.uid = plain(&v["id"]);
        n.table = v["table"].as_array().map(|rows| rows.iter().map(|r| r.as_array().into_iter().flatten().map(plain).collect()).collect()).and_then(even);
        n.color = v["color"].as_str().and_then(crate::theme::valid_color);
        for c in v["children"].as_array().into_iter().flatten() {
            let k = m.add_child(id, &plain(&c["text"]));
            crate::model::deep(|| fill(m, k, c));
        }
        // erst jetzt: Ein neuer Unterpunkt klappt den Punkt darüber auf
        m.nodes[id].folded = v["folded"].as_bool().unwrap_or(false);
    }
    let r = m.root;
    fill(&mut m, r, root);
    let at: std::collections::HashMap<String, NodeId> = m.nodes.iter().enumerate().filter(|(_, n)| !n.uid.is_empty()).map(|(id, n)| (n.uid.clone(), id)).collect();
    for r in v["relations"].as_array().into_iter().flatten() {
        if let (Some(&from), Some(&to)) = (at.get(&plain(&r["from"])), at.get(&plain(&r["to"]))) {
            m.arrows.push(crate::model::Arrow { from, to, label: plain(&r["label"]), color: r["color"].as_str().and_then(crate::theme::valid_color), bend: None, look: None });
        }
    }
    Ok(m)
}

/// Fortschritt in Prozent aus der Anzahl der Achtel
fn eighths(n: f64) -> f64 {
    (n * 12.5).round()
}

/// Map im Format der Mindmap-Webanwendung „kityminder“ (.km, JSON).
pub fn km(map: &Map) -> String {
    fn node(map: &Map, id: NodeId) -> Json {
        let n = &map.nodes[id];
        let mut data = serde_json::Map::new();
        data.insert("text".into(), json!(n.text));
        let progress = n.attr(TASK_PROGRESS).and_then(|p| p.trim_end_matches('%').trim().parse::<f64>().ok()).map(|p| p.clamp(0.0, 100.0));
        // Fortschritt gibt es nur in Achteln: Alles dazwischen steht genau in der Notiz
        let exact = progress.is_some_and(|p| eighths((p / 12.5).round()) == p);
        let note = crate::carry::note(n, if exact { &[TAGS, TASK_PROGRESS] } else { &[TAGS] });
        if !note.is_empty() {
            data.insert("note".into(), json!(note));
        }
        if let Some(l) = &n.link {
            data.insert("hyperlink".into(), json!(l));
        }
        if let Some(c) = &n.background {
            data.insert("background".into(), json!(c));
        }
        // Wichtigkeit 1 bis 9, Fortschritt in Achteln (1 = nichts, 9 = fertig), Tags
        if let Some(p) = n.icons.iter().find_map(|i| i.strip_prefix("full-")?.parse::<u8>().ok()) {
            data.insert("priority".into(), json!(p));
        }
        if let Some(p) = progress {
            data.insert("progress".into(), json!((p / 12.5).round() as u8 + 1));
        }
        let tags = n.tags();
        if !tags.is_empty() {
            data.insert("resource".into(), json!(tags));
        }
        if n.folded && !n.children.is_empty() {
            data.insert("expandState".into(), json!("collapse"));
        }
        let kids: Vec<Json> = n.children.iter().map(|&c| crate::model::deep(|| node(map, c))).collect();
        json!({"data": data, "children": kids})
    }
    let layout = match map.style.layout {
        crate::model::LayoutKind::Logic => "right",
        crate::model::LayoutKind::OrgChart => "bottom",
        k if k.fishbone() => "fish-bone",
        crate::model::LayoutKind::Tree => "filetree",
        _ => "mind",
    };
    serde_json::to_string_pretty(&json!({"root": node(map, map.root), "template": layout, "theme": "fresh-blue", "version": "1.4.43"})).unwrap_or_default()
}

/// Map aus einer .km-Datei.
pub fn from_km(v: &Json) -> Result<Map> {
    let root = v.get("root").ok_or("kein `root` im JSON")?;
    let mut m = Map::new(root["data"]["text"].as_str().unwrap_or(""));
    fn fill(m: &mut Map, id: NodeId, v: &Json) {
        let d = &v["data"];
        let n = &mut m.nodes[id];
        n.note = d["note"].as_str().unwrap_or("").into();
        n.link = d["hyperlink"].as_str().map(String::from);
        n.background = d["background"].as_str().and_then(crate::theme::valid_color);
        if let Some(pr) = d["priority"].as_u64().filter(|p| (1..=9).contains(p)) {
            n.icons.push(format!("full-{pr}"));
        }
        if let Some(p) = d["progress"].as_u64().filter(|p| (1..=9).contains(p)) {
            n.set_attr(crate::model::TASK_PROGRESS, Some(&eighths((p - 1) as f64).to_string()));
        }
        let tags: Vec<&str> = d["resource"].as_array().into_iter().flatten().filter_map(Json::as_str).filter(|t| !t.trim().is_empty()).collect();
        if !tags.is_empty() {
            n.set_attr(crate::model::TAGS, Some(&tags.join(", ")));
        }
        n.image = d["image"].as_str().filter(|i| i.starts_with("data:image/")).map(Into::into);
        for c in v["children"].as_array().into_iter().flatten() {
            let k = m.add_child(id, c["data"]["text"].as_str().unwrap_or(""));
            crate::model::deep(|| fill(m, k, c));
        }
        m.nodes[id].folded = d["expandState"].as_str() == Some("collapse") && id != m.root && !m.nodes[id].children.is_empty();
    }
    let r = m.root;
    fill(&mut m, r, root);
    crate::carry::unpack(&mut m);
    Ok(m)
}

/// Ordnerstruktur als Map (Ordner und Dateien, bis `max` Einträge).
#[cfg(not(target_arch = "wasm32"))]
pub fn folder(path: &std::path::Path, max: usize) -> Result<Map> {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| path.display().to_string());
    let mut m = Map::new(&name);
    let mut count = 0usize;
    fn walk(m: &mut Map, id: NodeId, dir: &std::path::Path, count: &mut usize, max: usize, depth: usize) {
        let Ok(rd) = std::fs::read_dir(dir) else {
            return;
        };
        let mut entries: Vec<_> = rd.flatten().filter(|e| !e.file_name().to_string_lossy().starts_with('.')).collect();
        entries.sort_by_cached_key(|e| (!e.path().is_dir(), crate::sorting::key(&crate::model::composed(&e.file_name().to_string_lossy()))));
        for e in entries {
            if *count >= max {
                return;
            }
            *count += 1;
            let p = e.path();
            let k = m.add_child(id, &e.file_name().to_string_lossy());
            // symbolische Links nicht verfolgen (keine Schleifen)
            let is_dir = e.file_type().is_ok_and(|t| t.is_dir());
            if is_dir && depth < 40 {
                m.nodes[k].folded = depth >= 1;
                walk(m, k, &p, count, max, depth + 1);
                if m.nodes[k].children.is_empty() {
                    m.nodes[k].folded = false;
                }
            } else {
                m.nodes[k].link = Some(format!("file://{}", p.display()));
            }
        }
    }
    let r = m.root;
    walk(&mut m, r, path, &mut count, max, 0);
    Ok(m)
}
