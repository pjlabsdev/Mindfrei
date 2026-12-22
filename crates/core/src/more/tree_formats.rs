//! Austauschformate: JSON-Baum, km, Ordner, HTML und Word.

use super::*;

/// Map als JSON-Baum (eigenes, lesbares Austauschformat).
pub fn json_tree(map: &Map) -> Json {
    fn node(map: &Map, id: NodeId) -> Json {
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
        if n.folded {
            o.insert("folded".into(), json!(true));
        }
        let kids: Vec<Json> = n.children.iter().map(|&c| crate::model::deep(|| node(map, c))).collect();
        if !kids.is_empty() {
            o.insert("children".into(), Json::Array(kids));
        }
        Json::Object(o)
    }
    json!({"format": "mindfrei-json", "version": 1, "root": node(map, map.root)})
}

/// Map aus dem eigenen JSON-Baum.
pub fn from_json_tree(v: &Json) -> Result<Map> {
    let root = v.get("root").ok_or("kein `root` im JSON")?;
    let mut m = Map::new(root["text"].as_str().unwrap_or(""));
    fn fill(m: &mut Map, id: NodeId, v: &Json) {
        let n = &mut m.nodes[id];
        n.note = v["note"].as_str().unwrap_or("").into();
        n.link = v["link"].as_str().map(String::from);
        n.icons = v["icons"]
            .as_array()
            .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())
            .unwrap_or_default();
        if let Some(o) = v["attributes"].as_object() {
            n.attributes = o.iter().map(|(k, x)| (k.clone(), x.as_str().unwrap_or("").to_string())).collect();
        }
        n.attributes.extend(v["comments"].as_array().into_iter().flatten().filter_map(|c| Some((crate::model::COMMENT.to_string(), c.as_str()?.to_string()))));
        n.color = v["color"].as_str().and_then(crate::theme::valid_color);
        n.folded = v["folded"].as_bool().unwrap_or(false);
        for c in v["children"].as_array().into_iter().flatten() {
            let k = m.add_child(id, c["text"].as_str().unwrap_or(""));
            crate::model::deep(|| fill(m, k, c));
        }
    }
    let r = m.root;
    fill(&mut m, r, root);
    Ok(m)
}

/// Map im Format der Mindmap-Webanwendung „kityminder“ (.km, JSON).
pub fn km(map: &Map) -> String {
    fn node(map: &Map, id: NodeId) -> Json {
        let n = &map.nodes[id];
        let mut data = serde_json::Map::new();
        data.insert("text".into(), json!(n.text));
        if !n.note.is_empty() {
            data.insert("note".into(), json!(n.note));
        }
        if let Some(l) = &n.link {
            data.insert("hyperlink".into(), json!(l));
        }
        if let Some(c) = &n.background {
            data.insert("background".into(), json!(c));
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
        for c in v["children"].as_array().into_iter().flatten() {
            let k = m.add_child(id, c["data"]["text"].as_str().unwrap_or(""));
            crate::model::deep(|| fill(m, k, c));
        }
    }
    let r = m.root;
    fill(&mut m, r, root);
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
        entries.sort_by_key(|e| (!e.path().is_dir(), e.file_name()));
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

/// Text in eine Map: Überschriften und Listen aus HTML.
pub fn from_html(html: &str, title: &str) -> Map {
    // Überschriften und Listenpunkte als eingerückte Gliederung, dann wie Markdown
    let mut out = String::new();
    let mut depth_list = 0usize;
    let mut i = 0;
    let b = html.as_bytes();
    let mut text = String::new();
    let mut prefix: Option<String> = None;
    let lower = html.to_ascii_lowercase();
    let flush = |out: &mut String, prefix: &mut Option<String>, text: &mut String| {
        let t = decode_entities(text.split_whitespace().collect::<Vec<_>>().join(" ").trim());
        if let (Some(p), false) = (prefix.take(), t.is_empty()) {
            out.push_str(&p);
            out.push_str(&t);
            out.push('\n');
        }
        text.clear();
    };
    while i < b.len() {
        if b[i] == b'<' {
            let end = lower[i..].find('>').map_or(b.len(), |e| i + e + 1);
            let tag = &lower[i + 1..end.saturating_sub(1).max(i + 1)];
            let name: String = tag.trim_start_matches('/').chars().take_while(|c| c.is_ascii_alphanumeric()).collect();
            let closing = tag.starts_with('/');
            if name == "script" || name == "style" {
                if !closing {
                    let close = format!("</{name}");
                    i = lower[end..].find(&close).map_or(b.len(), |e| end + e);
                    continue;
                }
            } else if let Some(level) = name.strip_prefix('h').and_then(|l| l.parse::<usize>().ok()).filter(|l| (1..=6).contains(l)) {
                flush(&mut out, &mut prefix, &mut text);
                if !closing {
                    prefix = Some(format!("{} ", "#".repeat(level)));
                }
            } else if name == "ul" || name == "ol" {
                flush(&mut out, &mut prefix, &mut text);
                depth_list = if closing { depth_list.saturating_sub(1) } else { depth_list + 1 };
            } else if name == "li" {
                flush(&mut out, &mut prefix, &mut text);
                if !closing {
                    prefix = Some(format!("{}- ", "  ".repeat(depth_list.saturating_sub(1))));
                }
            } else if name == "title" && !closing {
                flush(&mut out, &mut prefix, &mut text);
            } else if matches!(name.as_str(), "p" | "br" | "div" | "tr") {
                if prefix.is_some() && name != "br" && !closing {
                    flush(&mut out, &mut prefix, &mut text);
                }
                text.push(' ');
            }
            i = end;
        } else {
            let next = lower[i..].find('<').map_or(b.len(), |e| i + e);
            text.push_str(&html[i..next]);
            i = next;
        }
    }
    flush(&mut out, &mut prefix, &mut text);
    crate::import::markdown(&out, title)
}

pub(super) fn decode_entities(t: &str) -> String {
    let mut s = t
        .replace("&nbsp;", " ")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'");
    // Zahlenzeichen &#123; und &#x1F;
    while let Some(a) = s.find("&#") {
        let Some(len) = s[a..].find(';') else { break };
        let code = &s[a + 2..a + len];
        let c = if let Some(h) = code.strip_prefix(['x', 'X']) { u32::from_str_radix(h, 16).ok() } else { code.parse().ok() };
        let rep = c.and_then(char::from_u32).map(String::from).unwrap_or_default();
        s.replace_range(a..a + len + 1, &rep);
    }
    s.replace("&amp;", "&")
}

/// Word-Dokument: Überschriften werden Ebenen, Listenabsätze Unterpunkte, Text Notizen.
#[cfg(not(target_arch = "wasm32"))]
pub fn from_docx(bytes: &[u8], title: &str) -> Result<Map> {
    use std::io::Read;
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|e| e.to_string())?;
    let mut xml = String::new();
    z.by_name("word/document.xml")
        .map_err(|e| e.to_string())?
        .take(200_000_000)
        .read_to_string(&mut xml)
        .map_err(|e| e.to_string())?;
    let root = crate::import::parse_xml(&xml)?;
    let mut paras = Vec::new();
    root.descendants(&mut paras);
    let mut out = String::new();
    for p in paras.into_iter().filter(|e| e.local() == "p") {
        let mut els = Vec::new();
        p.descendants(&mut els);
        let style = els.iter().find(|e| e.local() == "pStyle").and_then(|e| e.attr("val")).unwrap_or("").to_lowercase();
        let ilvl = els
            .iter()
            .find(|e| e.local() == "ilvl")
            .and_then(|e| e.attr("val"))
            .and_then(|v| v.parse::<usize>().ok());
        let text: String = els.iter().filter(|e| e.local() == "t").map(|e| e.all_text()).collect();
        let text = text.trim();
        if text.is_empty() {
            continue;
        }
        let heading = style
            .strip_prefix("heading")
            .or_else(|| style.strip_prefix("berschrift"))
            .or_else(|| style.strip_prefix("überschrift"))
            .and_then(|n| n.trim().parse::<usize>().ok());
        if style == "title" || style == "titel" {
            out.push_str(&format!("# {text}\n"));
        } else if let Some(h) = heading {
            out.push_str(&format!("{} {text}\n", "#".repeat((h + 1).min(6))));
        } else if let Some(l) = ilvl.or(if style.contains("list") || style.contains("liste") { Some(0) } else { None }) {
            out.push_str(&format!("{}- {text}\n", "  ".repeat(l.min(8))));
        } else {
            out.push_str(&format!("- {text}\n"));
        }
    }
    Ok(crate::import::markdown(&out, title))
}
