//! Punkte aus EdrawMind-Daten und deren XML-Dokumenten.

use super::*;

pub(super) fn o_text(o: &serde_json::Value) -> String {
    o.get("text").map(kw_text).unwrap_or_default()
}

/// Notiz, Link, Aufgabe, Tabelle, Formel, Bild und Marker eines Themas übernehmen.
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn fill_node(m: &mut Map, n: NodeId, o: &serde_json::Value, resource: &dyn Fn(u64) -> Option<Vec<u8>>) {
    use serde_json::Value;
    let node = &mut m.nodes[n];
    if let Some(t) = o.get("note").and_then(|x| x.get("text")) {
        node.note = kw_text(t);
    }
    if let Some(links) = o.get("Hyper").and_then(|x| x.get("hypers")).and_then(Value::as_array) {
        node.link = links.iter().filter_map(|h| h.get("addr")?.as_str()).map(str::trim)
            .find(|addr| !addr.is_empty()).map(String::from);
    }
    if let Some(cs) = o.get("comment").and_then(|x| x.get("comments")).and_then(Value::as_array) {
        for c in cs {
            let who = c.get("name").and_then(Value::as_str).unwrap_or("");
            let text = c.get("text").and_then(Value::as_str).unwrap_or("");
            if !text.is_empty() {
                node.attributes.push((crate::model::COMMENT.into(), format!("{who}: {text}")));
            }
        }
    }
    if let Some(t) = o.get("taskInfo") {
        if let Some(r) = t.get("res").and_then(Value::as_str).filter(|r| !r.is_empty()) {
            node.set_attr(crate::model::TASK_OWNER, Some(r));
        }
        if let Some(s) = t.get("startDate").and_then(Value::as_u64).filter(|&s| s > 0) {
            node.set_attr(crate::model::TASK_START, Some(&kw_date(s)));
        }
        if let Some(s) = t.get("finishDate").and_then(Value::as_u64).filter(|&s| s > 0) {
            node.set_attr(crate::model::TASK_END, Some(&kw_date(s)));
        }
        if let Some(p) = t.get("percent").and_then(Value::as_f64).filter(|p| *p > 0.0) {
            node.set_attr(crate::model::TASK_PROGRESS, Some(&format!("{}", (p.min(1.0) * 100.0).round() as u32)));
        }
    }
    if let Some(tb) = o.get("table") {
        let cells = tb.get("cells").and_then(Value::as_array).cloned().unwrap_or_default();
        let rows = cells.iter().filter_map(|c| c.get("rowNum").and_then(Value::as_i64)).max().map_or(0, |n| n.saturating_add(1));
        let cols = cells.iter().filter_map(|c| c.get("colNum").and_then(Value::as_i64)).max().map_or(0, |n| n.saturating_add(1));
        if rows > 0 && cols > 0 && rows <= crate::table::MAX_ROWS as i64 && cols <= crate::table::MAX_COLS as i64 {
            let mut t = vec![vec![String::new(); cols as usize]; rows as usize];
            for c in &cells {
                if let (Some(r), Some(k)) = (c.get("rowNum").and_then(Value::as_i64), c.get("colNum").and_then(Value::as_i64)) {
                    let Some(cell) = usize::try_from(r).ok().zip(usize::try_from(k).ok()).and_then(|(r, k)| t.get_mut(r)?.get_mut(k)) else { continue };
                    *cell = c.get("text").and_then(Value::as_str).unwrap_or("").replace(['\t', '\n'], " ");
                }
            }
            node.table = Some(t);
        }
    }
    if let Some(f) = o.get("formula").and_then(Value::as_str).filter(|f| !f.trim().is_empty()) {
        node.formula = Some(f.trim().to_string());
    }
    for c in o.get("children").and_then(Value::as_array).into_iter().flatten() {
        let t = c.get("type").and_then(Value::as_u64).unwrap_or(0);
        if let Some(f) = c.get("formula").and_then(Value::as_str).filter(|f| !f.trim().is_empty()) {
            node.formula = Some(f.trim().to_string());
        }
        if matches!(t, 24 | 25) && node.image.is_none() {
            if let Some(b) = c.get("resIdx").and_then(Value::as_u64).and_then(resource) {
                if let Ok(uri) = crate::media::embed_bytes(&b) {
                    node.image = Some(uri.into());
                }
            }
        }
        if t == 26 {
            let group = c.get("markGroup").and_then(Value::as_str).unwrap_or("");
            let name = c.get("markName").and_then(Value::as_str).unwrap_or("");
            let num = |p: &str| name.strip_prefix(p).and_then(|x| x.parse::<u32>().ok());
            let icon = match group {
                "priority" => num("priority").map(|k| format!("full-{}", k.clamp(1, 9))),
                "progress" => match name {
                    "nostart" => Some("0%".to_string()),
                    "finished" => Some("100%".to_string()),
                    v => v.parse::<u32>().ok().map(|p| format!("{}%", (p / 10 + 12) / 25 * 25)),
                },
                "star" => Some("bookmark".into()),
                "flag" => Some(["flag", "flag-orange", "flag-yellow", "flag-green", "flag-blue", "flag-pink"][(num("flag").unwrap_or(1) as usize).saturating_sub(1) % 6].to_string()),
                "symbol" | "daibanGrpFuncUsed" | "portrait" => None,
                // eigene Markergruppen (Ressourcen, Etiketten) werden zu Tags
                _ if !name.is_empty() => {
                    let mut tags = node.tags();
                    if !tags.iter().any(|x| x == name) {
                        tags.push(name.to_string());
                    }
                    node.set_attr(crate::model::TAGS, Some(&tags.join(", ")));
                    None
                }
                _ => None,
            };
            if let Some(i) = icon {
                if !node.icons.contains(&i) {
                    node.icons.push(i);
                }
            }
        }
    }
}

pub(super) const TOPIC_NAMES: [&str; 8] = ["Shape", "Topic", "Node", "MainIdea", "MainTopic", "SubTopic", "FloatingTopic", "Item"];

pub(super) const PARENT_KEYS: [&str; 7] = ["ParentID", "ParentId", "Parent", "parentId", "Pid", "PID", "SuperID"];

pub(super) fn el_text(e: &El) -> String {
    // bevorzugt eigene Text-Kinder, nicht die der Unterthemen
    for k in ["Text", "Title", "TextBlock", "Label", "Content", "RichText"] {
        if let Some(c) = e.child(k) {
            let t = c.all_text().trim().to_string();
            if !t.is_empty() {
                return t;
            }
        }
    }
    for k in ["Text", "Title", "Name", "Label", "Caption", "Value"] {
        if let Some(v) = e.attr(k) {
            if !v.trim().is_empty() {
                return v.trim().to_string();
            }
        }
    }
    e.text.trim().to_string()
}

pub(super) fn el_note(e: &El) -> String {
    for k in ["Note", "Notes", "Comment"] {
        if let Some(c) = e.child(k) {
            let t = c.all_text().trim().to_string();
            if !t.is_empty() {
                return t;
            }
            if let Some(v) = c.attr("Text").or(c.attr("Value")) {
                return v.to_string();
            }
        }
    }
    String::new()
}

pub(super) fn el_link(e: &El) -> Option<String> {
    for k in ["Hyperlink", "HyperLink", "Link"] {
        if let Some(c) = e.child(k) {
            if let Some(v) = c.attr("Url").or(c.attr("Href")).or(c.attr("Address")).or(c.attr("Value")) {
                return Some(v.to_string());
            }
        }
        if let Some(v) = e.attr(k) {
            return Some(v.to_string());
        }
    }
    None
}

/// EdrawMind-Seite (belegter Aufbau): flache `Shape`-Liste mit `ID`/`Type`,
/// Kinder als `SubLevel V="id;id"`, Text in `tp`-Elementen.
pub(super) fn edraw_sublevel(doc: &El, title: &str) -> Option<Map> {
    let mut all = Vec::new();
    doc.descendants(&mut all);
    const KEEP: [&str; 5] = ["MainIdea", "MainTopic", "SubTopic", "Floating", "FloatingTopic"];
    let shapes: Vec<&El> = all
        .iter()
        .copied()
        .filter(|e| e.local().eq_ignore_ascii_case("Shape") && e.attr("ID").is_some())
        .filter(|e| e.attr("Type").is_none_or(|t| KEEP.iter().any(|k| t.eq_ignore_ascii_case(k))))
        .collect();
    let sub_of = |e: &El| -> Vec<String> {
        let mut out = Vec::new();
        let mut d = Vec::new();
        e.descendants(&mut d);
        for x in d.into_iter().filter(|x| x.local().eq_ignore_ascii_case("SubLevel")) {
            if let Some(v) = x.attr("V") {
                out.extend(v.split(';').map(str::trim).filter(|s| !s.is_empty()).map(String::from));
            }
        }
        out
    };
    let kids: Vec<(String, Vec<String>)> = shapes.iter().map(|e| (e.attr("ID").unwrap().to_string(), sub_of(e))).collect();
    if !kids.iter().any(|(_, k)| !k.is_empty()) {
        return None;
    }
    let text = |e: &El| -> String {
        let mut d = Vec::new();
        e.descendants(&mut d);
        let parts: Vec<String> = d.iter().filter(|x| x.local() == "tp").map(|x| x.all_text().trim().to_string()).filter(|t| !t.is_empty()).collect();
        if parts.is_empty() { el_text(e) } else { parts.join("\n") }
    };
    let by_id: std::collections::HashMap<&str, &El> = shapes.iter().map(|e| (e.attr("ID").unwrap(), *e)).collect();
    let mut parent: std::collections::HashMap<String, String> = Default::default();
    for (id, ks) in &kids {
        for k in ks {
            parent.insert(k.clone(), id.clone());
        }
    }
    let flat: Vec<FlatItem> = shapes
        .iter()
        .map(|e| {
            let id = e.attr("ID").unwrap().to_string();
            let p = parent.get(&id).filter(|p| by_id.contains_key(p.as_str())).cloned();
            (id, p, text(e), el_note(e), el_link(e))
        })
        .collect();
    let main = shapes.iter().find(|e| e.attr("Type").is_some_and(|t| t.eq_ignore_ascii_case("MainIdea"))).and_then(|e| e.attr("ID"));
    let mut m = from_flat(flat.clone(), title).ok()?;
    // mehrere Wurzeln: die Hauptidee wird zum zentralen Thema, der Rest schwebt frei
    if let Some(main) = main {
        if m.nodes[m.root].text != text(by_id[main]) {
            let roots: Vec<_> = flat.iter().filter(|f| f.1.is_none()).collect();
            if roots.len() > 1 {
                let only_main: Vec<FlatItem> = flat.iter().filter(|f| f.1.is_some() || f.0 == main).cloned().collect();
                let mut mm = from_flat(only_main, title).ok()?;
                for (i, f) in roots.iter().filter(|f| f.0 != main).enumerate() {
                    let n = mm.add_child(mm.root, &f.2);
                    mm.nodes[n].free = Some((360.0, -240.0 + 80.0 * i as f32));
                }
                m = mm;
            }
        }
    }
    Some(m)
}

pub(super) fn edraw_from_doc(doc: &El, title: &str) -> Result<Map, String> {
    if let Some(m) = edraw_sublevel(doc, title) {
        return Ok(m);
    }
    let mut all = Vec::new();
    doc.descendants(&mut all);
    let topics: Vec<&El> = all.iter().copied().filter(|e| TOPIC_NAMES.iter().any(|n| e.local().eq_ignore_ascii_case(n)) && !el_text(e).is_empty()).collect();
    // 1) flach mit Elternverweis
    let flat: Vec<_> = topics
        .iter()
        .filter_map(|e| {
            let id = e.attr("ID").or(e.attr("Id")).or(e.attr("id"))?.to_string();
            let parent = PARENT_KEYS.iter().find_map(|k| e.attr(k)).map(String::from).filter(|p| !p.is_empty() && p != "0" && p != "-1");
            Some((id, parent, el_text(e), el_note(e), el_link(e)))
        })
        .collect();
    if flat.len() >= 2 && flat.iter().any(|f| f.1.is_some()) {
        return from_flat(flat, title);
    }
    // 2) verschachtelte Themen
    fn nested(e: &El, m: &mut Map, parent: usize) {
        for c in &e.children {
            if TOPIC_NAMES.iter().any(|n| c.local().eq_ignore_ascii_case(n)) && !el_text(c).is_empty() {
                let id = m.add_child(parent, &el_text(c));
                m.nodes[id].note = el_note(c);
                m.nodes[id].link = el_link(c);
                crate::model::deep(|| nested(c, m, id));
            } else {
                crate::model::deep(|| nested(c, m, parent));
            }
        }
    }
    let mut m = Map::new(title);
    let r = m.root;
    nested(doc, &mut m, r);
    if m.count() < 2 {
        return Err("keine Themen".into());
    }
    // genau ein oberstes Thema wird zum zentralen Thema
    let top = m.nodes[m.root].children.clone();
    if top.len() == 1 {
        return Ok(crate::engine::subtree(&m, top[0]));
    }
    Ok(m)
}
