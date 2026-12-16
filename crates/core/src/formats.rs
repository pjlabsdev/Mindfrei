//! Weitere Dateiformate: Import aus HTML, Word (.docx), Baidu-Mindmaps (.km), PDF-Lesezeichen und
//! Ordnerstrukturen; Export als JSON-Gliederung, .km, Evernote (.enex) und Kalender (.ics).

use crate::model::{Map, NodeId, P_REMIND};
use serde_json::{json, Value as Json};

// ---------- HTML ----------

/// Wandelt HTML grob in Markdown um: Überschriften, Listen (verschachtelt), Absätze.
pub fn html_to_markdown(html: &str) -> String {
    let mut out = String::new();
    let mut line = String::new();
    let mut list_depth: usize = 0;
    let mut skip = 0usize; // in <script>/<style>/<head>
    let mut i = 0;
    let b = html.as_bytes();
    let flush = |out: &mut String, line: &mut String| {
        // Einrückung der Listen behalten, sonst Leerraum zusammenziehen
        let lead = line.len() - line.trim_start_matches(' ').len();
        let t = line.split_whitespace().collect::<Vec<_>>().join(" ");
        if !t.is_empty() {
            out.push_str(&" ".repeat(lead));
            out.push_str(&t);
            out.push('\n');
        }
        line.clear();
    };
    while i < b.len() {
        if b[i] == b'<' {
            let Some(end) = html[i..].find('>') else { break };
            let tag = &html[i + 1..i + end];
            i += end + 1;
            if tag.starts_with("!--") {
                if let Some(e) = html[i - end - 1..].find("-->") {
                    i = i - end - 1 + e + 3;
                }
                continue;
            }
            let closing = tag.starts_with('/');
            let name: String = tag.trim_start_matches('/').chars().take_while(|c| c.is_ascii_alphanumeric()).collect::<String>().to_ascii_lowercase();
            match name.as_str() {
                "script" | "style" | "head" | "title" => {
                    if closing {
                        skip = skip.saturating_sub(1);
                    } else if !tag.ends_with('/') {
                        skip += 1;
                    }
                }
                "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                    flush(&mut out, &mut line);
                    if !closing {
                        let n = name[1..].parse::<usize>().unwrap_or(1);
                        line.push_str(&"#".repeat(n));
                        line.push(' ');
                    }
                }
                "ul" | "ol" => {
                    flush(&mut out, &mut line);
                    list_depth = if closing { list_depth.saturating_sub(1) } else { list_depth + 1 };
                }
                "li" => {
                    flush(&mut out, &mut line);
                    if !closing {
                        line.push_str(&"  ".repeat(list_depth.saturating_sub(1)));
                        line.push_str("- ");
                    }
                }
                "p" | "div" | "br" | "tr" | "section" | "article" | "blockquote" | "dt" | "dd" => flush(&mut out, &mut line),
                "td" | "th" if !closing => line.push(' '),
                _ => {}
            }
            continue;
        }
        let next = html[i..].find('<').map(|n| i + n).unwrap_or(b.len());
        if skip == 0 {
            let raw = crate::mm::unescape(&html[i..next]).replace(['\n', '\r', '\t'], " ");
            if line.trim().is_empty() {
                // Text am Zeilenanfang: Leerraum aus dem Quelltext nicht als Einrückung werten
                line.push_str(raw.trim_start());
            } else {
                line.push_str(&raw);
            }
        }
        i = next;
    }
    flush(&mut out, &mut line);
    out
}

/// HTML-Dokument oder -Ausschnitt als Map.
pub fn html(text: &str, title: &str) -> Map {
    crate::import::markdown(&html_to_markdown(text), title)
}

// ---------- Word ----------

/// Word-Dokument: Überschriften werden Ebenen, Aufzählungen Unterpunkte, Absätze Punkte.
#[cfg(not(target_arch = "wasm32"))]
pub fn docx(bytes: &[u8], title: &str) -> Result<Map, String> {
    let files = crate::import::zip_read(bytes, &|n| n == "word/document.xml")?;
    let (_, xml) = files.into_iter().next().ok_or("kein Word-Dokument (word/document.xml fehlt)")?;
    let doc = crate::import::parse_xml(&xml)?;
    let mut paras = Vec::new();
    doc.descendants(&mut paras);
    let mut md = String::new();
    for p in paras.into_iter().filter(|e| e.local() == "p") {
        let mut runs = Vec::new();
        p.descendants(&mut runs);
        let text: String = runs.iter().filter(|e| e.local() == "t").map(|e| e.text.as_str()).collect::<Vec<_>>().join("");
        let text = text.trim();
        if text.is_empty() {
            continue;
        }
        let style = runs.iter().find(|e| e.local() == "pStyle").and_then(|e| e.attr("val")).unwrap_or("").to_ascii_lowercase();
        let level = runs.iter().find(|e| e.local() == "ilvl").and_then(|e| e.attr("val")).and_then(|v| v.parse::<usize>().ok());
        let numbered = runs.iter().any(|e| e.local() == "numPr");
        if let Some(n) = style.strip_prefix("heading").or_else(|| style.strip_prefix("berschrift")).or_else(|| style.strip_prefix("überschrift")).and_then(|n| n.trim().parse::<usize>().ok()) {
            md.push_str(&format!("{} {text}\n", "#".repeat(n.clamp(1, 6))));
        } else if style == "title" || style == "titel" {
            md.push_str(&format!("# {text}\n"));
        } else if numbered || style.contains("list") {
            md.push_str(&format!("{}- {text}\n", "  ".repeat(level.unwrap_or(0))));
        } else {
            md.push_str(&format!("- {text}\n"));
        }
    }
    if md.trim().is_empty() {
        return Err("das Dokument enthält keinen Text".into());
    }
    Ok(crate::import::markdown(&md, title))
}

// ---------- Baidu .km ----------

/// Baidu-Mindmap (.km, JSON: `root.data.text`, `children`).
pub fn km(text: &str) -> Result<Map, String> {
    let v: Json = serde_json::from_str(text).map_err(|e| format!("keine gültige .km-Datei: {e}"))?;
    let root = v.get("root").ok_or("keine gültige .km-Datei (root fehlt)")?;
    let mut m = Map::new(&km_text(root));
    let r = m.root;
    fill_km(&mut m, r, root, 0)?;
    if let Some(l) = v.get("template").and_then(Json::as_str) {
        let kind = match l {
            "right" => Some(crate::model::LayoutKind::Logic),
            "structure" | "filetree" => Some(crate::model::LayoutKind::OrgChart),
            "fish-bone" => Some(crate::model::LayoutKind::Fishbone),
            "tianpan" | "default" => Some(crate::model::LayoutKind::Mindmap),
            _ => None,
        };
        if let Some(k) = kind {
            m.style.layout = k;
        }
    }
    Ok(m)
}

fn km_text(n: &Json) -> String {
    n.pointer("/data/text").and_then(Json::as_str).unwrap_or("").to_string()
}

fn fill_km(m: &mut Map, id: NodeId, n: &Json, depth: usize) -> Result<(), String> {
    if depth > crate::model::MAX_DEPTH {
        return Err("zu tief verschachtelt".into());
    }
    let d = n.get("data");
    if let Some(d) = d {
        let node = &mut m.nodes[id];
        if let Some(note) = d.get("note").and_then(Json::as_str) {
            node.note = note.to_string();
        }
        if let Some(l) = d.get("hyperlink").and_then(Json::as_str) {
            node.link = Some(l.to_string());
        }
        if let Some(p) = d.get("priority").and_then(Json::as_u64).filter(|p| (1..=9).contains(p)) {
            node.icons.push(format!("full-{p}"));
        }
        if let Some(p) = d.get("progress").and_then(Json::as_u64).filter(|p| (1..=9).contains(p)) {
            node.set_attr(crate::model::TASK_PROGRESS, Some(&((p - 1) * 100 / 8).to_string()));
        }
        if let Some(r) = d.get("resource").and_then(Json::as_array) {
            let tags: Vec<&str> = r.iter().filter_map(Json::as_str).collect();
            if !tags.is_empty() {
                node.set_attr(crate::model::TAGS, Some(&tags.join(", ")));
            }
        }
        if let Some(img) = d.get("image").and_then(Json::as_str).filter(|s| s.starts_with("http")) {
            node.image = Some(img.to_string());
        }
    }
    for c in n.get("children").and_then(Json::as_array).into_iter().flatten() {
        let cid = m.add_child(id, &km_text(c));
        crate::model::deep(|| fill_km(m, cid, c, depth + 1))?;
    }
    Ok(())
}

/// Map als Baidu-Mindmap (.km).
pub fn to_km(map: &Map) -> String {
    fn node(map: &Map, id: NodeId) -> Json {
        let n = &map.nodes[id];
        let mut data = json!({"text": n.text});
        if !n.note.is_empty() {
            data["note"] = json!(n.note);
        }
        if let Some(l) = &n.link {
            data["hyperlink"] = json!(l);
        }
        if let Some(p) = n.icons.iter().find_map(|i| i.strip_prefix("full-").and_then(|d| d.parse::<u64>().ok())) {
            data["priority"] = json!(p);
        }
        let tags = n.tags();
        if !tags.is_empty() {
            data["resource"] = json!(tags);
        }
        let kids: Vec<Json> = n.children.iter().map(|&c| crate::model::deep(|| node(map, c))).collect();
        json!({"data": data, "children": kids})
    }
    let tpl = match map.style.layout {
        crate::model::LayoutKind::Logic => "right",
        crate::model::LayoutKind::OrgChart | crate::model::LayoutKind::Tree => "structure",
        crate::model::LayoutKind::Fishbone | crate::model::LayoutKind::FishboneLeft => "fish-bone",
        _ => "default",
    };
    serde_json::to_string_pretty(&json!({"root": node(map, map.root), "template": tpl, "theme": "fresh-blue", "version": "1.4.43"})).unwrap_or_default()
}

// ---------- JSON-Gliederung ----------

/// Map als JSON-Gliederung (Text, Notiz, Link, Symbole, Tags, Aufgabe, Unterpunkte).
pub fn to_json(map: &Map) -> String {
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
        if !n.attributes.is_empty() {
            o.insert("attributes".into(), json!(n.attributes.iter().map(|(k, v)| json!({"name": k, "value": v})).collect::<Vec<_>>()));
        }
        if let Some(c) = &n.callout {
            o.insert("callout".into(), json!(c));
        }
        if let Some(s) = &n.summary {
            o.insert("summary".into(), json!(s));
        }
        if !n.children.is_empty() {
            o.insert("children".into(), json!(n.children.iter().map(|&c| crate::model::deep(|| node(map, c))).collect::<Vec<_>>()));
        }
        Json::Object(o)
    }
    let arrows: Vec<Json> = map.arrows.iter().map(|a| json!({"from": map.nodes[a.from].text, "to": map.nodes[a.to].text, "label": a.label})).collect();
    serde_json::to_string_pretty(&json!({"title": map.nodes[map.root].text, "root": node(map, map.root), "relationships": arrows})).unwrap_or_default()
}

/// Liest die eigene JSON-Gliederung wieder ein (Gegenstück zu [`to_json`]).
pub fn from_json(v: &Json) -> Option<Map> {
    let root = v.get("root")?;
    root.get("text")?;
    fn fill(m: &mut Map, id: NodeId, n: &Json, depth: usize) {
        if depth > crate::model::MAX_DEPTH {
            return;
        }
        let node = &mut m.nodes[id];
        if let Some(t) = n.get("note").and_then(Json::as_str) {
            node.note = t.into();
        }
        node.link = n.get("link").and_then(Json::as_str).map(String::from);
        if let Some(i) = n.get("icons").and_then(Json::as_array) {
            node.icons = i.iter().filter_map(Json::as_str).map(String::from).collect();
        }
        for a in n.get("attributes").and_then(Json::as_array).into_iter().flatten() {
            if let (Some(k), Some(v)) = (a.get("name").and_then(Json::as_str), a.get("value").and_then(Json::as_str)) {
                node.attributes.push((k.into(), v.into()));
            }
        }
        node.callout = n.get("callout").and_then(Json::as_str).map(String::from);
        node.summary = n.get("summary").and_then(Json::as_str).map(String::from);
        for c in n.get("children").and_then(Json::as_array).into_iter().flatten() {
            let cid = m.add_child(id, c.get("text").and_then(Json::as_str).unwrap_or(""));
            crate::model::deep(|| fill(m, cid, c, depth + 1));
        }
    }
    let mut m = Map::new(root.get("text").and_then(Json::as_str).unwrap_or(""));
    let r = m.root;
    fill(&mut m, r, root, 0);
    Some(m)
}

// ---------- Evernote ----------

/// Map als Evernote-Notiz (.enex): Gliederung als verschachtelte Liste.
pub fn to_enex(map: &Map) -> String {
    fn list(map: &Map, id: NodeId, out: &mut String) {
        let kids = &map.nodes[id].children;
        if kids.is_empty() {
            return;
        }
        out.push_str("<ul>");
        for &c in kids {
            out.push_str("<li>");
            out.push_str(&crate::mm::escape(&map.nodes[c].text));
            if !map.nodes[c].note.is_empty() {
                out.push_str(&format!("<br/><i>{}</i>", crate::mm::escape(&map.nodes[c].note)));
            }
            crate::model::deep(|| list(map, c, out));
            out.push_str("</li>");
        }
        out.push_str("</ul>");
    }
    let title = &map.nodes[map.root].text;
    let mut body = String::new();
    list(map, map.root, &mut body);
    let content = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><!DOCTYPE en-note SYSTEM \"http://xml.evernote.com/pub/enml2.dtd\"><en-note><h1>{}</h1>{body}</en-note>",
        crate::mm::escape(title)
    );
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE en-export SYSTEM \"http://xml.evernote.com/pub/evernote-export4.dtd\">\n<en-export application=\"Mindfrei\">\n<note><title>{}</title><content><![CDATA[{}]]></content></note>\n</en-export>\n",
        crate::mm::escape(title),
        content.replace("]]>", "]]&gt;")
    )
}

// ---------- Kalender ----------

/// Erinnerungen und Aufgabentermine als iCalendar (.ics).
pub fn to_ics(map: &Map) -> String {
    let mut s = String::from("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Mindfrei//Mindmap//DE\r\nCALSCALE:GREGORIAN\r\n");
    let esc = |t: &str| t.replace('\\', "\\\\").replace(';', "\\;").replace(',', "\\,").replace('\n', "\\n");
    let date = |d: &str| -> Option<String> {
        let d = d.trim();
        let (day, time) = d.split_once(' ').map(|(a, b)| (a, Some(b))).unwrap_or((d, None));
        let mut parts = day.split('-');
        let (y, m, dd) = (parts.next()?.parse::<u32>().ok()?, parts.next()?.parse::<u32>().ok()?, parts.next()?.parse::<u32>().ok()?);
        Some(match time.and_then(|t| t.split_once(':')).and_then(|(h, mi)| Some((h.parse::<u32>().ok()?, mi.parse::<u32>().ok()?))) {
            Some((h, mi)) => format!("{y:04}{m:02}{dd:02}T{h:02}{mi:02}00"),
            None => format!("{y:04}{m:02}{dd:02}"),
        })
    };
    let mut n = 0;
    for id in map.preorder() {
        let node = &map.nodes[id];
        let remind = node.prop(P_REMIND).and_then(date);
        let end = node.attr(crate::model::TASK_END).and_then(date);
        let start = node.attr(crate::model::TASK_START).and_then(date);
        let Some(when) = remind.clone().or(end.clone()).or(start.clone()) else { continue };
        n += 1;
        let kind = if when.contains('T') { "" } else { ";VALUE=DATE" };
        s.push_str("BEGIN:VEVENT\r\n");
        s.push_str(&format!("UID:mindfrei-{n}-{}@mindfrei\r\n", when));
        s.push_str(&format!("DTSTAMP:{}\r\n", if when.contains('T') { when.clone() } else { format!("{when}T000000") }));
        match (start.as_ref().filter(|_| remind.is_none()), end.as_ref().filter(|_| remind.is_none())) {
            (Some(a), Some(b)) => s.push_str(&format!("DTSTART;VALUE=DATE:{a}\r\nDTEND;VALUE=DATE:{b}\r\n")),
            _ => s.push_str(&format!("DTSTART{kind}:{when}\r\n")),
        }
        s.push_str(&format!("SUMMARY:{}\r\n", esc(&node.text)));
        if !node.note.is_empty() {
            s.push_str(&format!("DESCRIPTION:{}\r\n", esc(&node.note)));
        }
        if remind.is_some() {
            s.push_str("BEGIN:VALARM\r\nACTION:DISPLAY\r\nTRIGGER:PT0S\r\n");
            s.push_str(&format!("DESCRIPTION:{}\r\nEND:VALARM\r\n", esc(&node.text)));
        }
        s.push_str("END:VEVENT\r\n");
    }
    s.push_str("END:VCALENDAR\r\n");
    s
}

// ---------- Ordner ----------

/// Ordnerstruktur als Map (höchstens `limit` Ordner, Dateien als Unterpunkte mit Link).
#[cfg(not(target_arch = "wasm32"))]
pub fn folder(path: &std::path::Path, with_files: bool, limit: usize) -> Result<Map, String> {
    let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| path.display().to_string());
    let mut m = Map::new(&name);
    m.nodes[m.root].link = Some(path.display().to_string());
    let mut count = 0usize;
    fn walk(m: &mut Map, id: NodeId, dir: &std::path::Path, files: bool, limit: usize, count: &mut usize, depth: usize) -> Result<(), String> {
        let mut entries: Vec<_> = std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?.flatten().collect();
        entries.sort_by_key(|e| e.file_name().to_string_lossy().to_lowercase());
        for e in entries {
            let name = e.file_name().to_string_lossy().to_string();
            if name.starts_with('.') {
                continue;
            }
            let Ok(ft) = e.file_type() else { continue };
            if ft.is_dir() {
                *count += 1;
                if *count > limit {
                    return Err(format!("mehr als {limit} Ordner"));
                }
                let c = m.add_child(id, &name);
                m.nodes[c].link = Some(e.path().display().to_string());
                if depth < 64 {
                    walk(m, c, &e.path(), files, limit, count, depth + 1)?;
                }
            } else if files && ft.is_file() {
                let c = m.add_child(id, &name);
                m.nodes[c].link = Some(e.path().display().to_string());
            }
        }
        Ok(())
    }
    let r = m.root;
    walk(&mut m, r, path, with_files, limit, &mut count, 0)?;
    Ok(m)
}

// ---------- PDF ----------

/// Lesezeichen (Inhaltsverzeichnis) einer PDF-Datei als Map.
#[cfg(not(target_arch = "wasm32"))]
pub fn pdf_bookmarks(bytes: &[u8], title: &str) -> Result<Map, String> {
    let doc = lopdf::Document::load_mem(bytes).map_err(|e| format!("PDF nicht lesbar: {e}"))?;
    let toc = doc.get_toc().map_err(|_| "Die PDF-Datei hat keine Lesezeichen".to_string())?;
    if toc.toc.is_empty() {
        return Err("Die PDF-Datei hat keine Lesezeichen".into());
    }
    let mut md = String::new();
    for e in &toc.toc {
        md.push_str(&format!("{}- {} (S. {})\n", "  ".repeat(e.level.saturating_sub(1)), e.title.trim(), e.page));
    }
    Ok(crate::import::markdown(&md, title))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn html_lists_and_headings() {
        let m = html("<html><head><title>x</title></head><body><h1>Plan</h1><h2>Ziele</h2><ul><li>Eins<ul><li>Eins a</li></ul></li><li>Zwei &amp; drei</li></ul></body></html>", "t");
        assert_eq!(m.nodes[m.root].text, "Plan");
        let ziele = m.nodes[m.root].children[0];
        assert_eq!(m.nodes[ziele].text, "Ziele");
        let texts: Vec<&str> = m.nodes[ziele].children.iter().map(|&c| m.nodes[c].text.as_str()).collect();
        assert_eq!(texts, vec!["Eins", "Zwei & drei"]);
        let eins = m.nodes[ziele].children[0];
        assert_eq!(m.nodes[m.nodes[eins].children[0]].text, "Eins a");
    }

    #[test]
    fn km_roundtrip() {
        let mut m = Map::new("Mitte");
        let a = m.add_child(m.root, "A");
        m.nodes[a].note = "Notiz".into();
        m.add_child(a, "A1");
        let back = km(&to_km(&m)).unwrap();
        assert_eq!(back.count(), 3);
        assert_eq!(back.nodes[back.nodes[back.root].children[0]].note, "Notiz");
    }

    #[test]
    fn json_roundtrip_and_ics() {
        let mut m = Map::new("Mitte");
        let a = m.add_child(m.root, "Treffen");
        m.nodes[a].set_prop(P_REMIND, Some("2026-12-24 18:30"));
        let b = m.add_child(m.root, "Bau");
        m.nodes[b].set_attr(crate::model::TASK_START, Some("2026-03-01"));
        m.nodes[b].set_attr(crate::model::TASK_END, Some("2026-04-01"));
        let v: Json = serde_json::from_str(&to_json(&m)).unwrap();
        let back = from_json(&v).unwrap();
        assert_eq!(back.count(), 3);
        let ics = to_ics(&m);
        assert!(ics.contains("DTSTART:20261224T183000"));
        assert!(ics.contains("DTSTART;VALUE=DATE:20260301"));
        assert!(ics.contains("BEGIN:VALARM"));
        assert!(to_enex(&m).contains("<li>Treffen"));
    }

    #[test]
    fn folder_tree() {
        let dir = std::env::temp_dir().join(format!("mf-folder-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("a/b")).unwrap();
        std::fs::write(dir.join("a/x.txt"), "x").unwrap();
        let m = folder(&dir, true, 100).unwrap();
        assert_eq!(m.count(), 4);
        let m = folder(&dir, false, 100).unwrap();
        assert_eq!(m.count(), 3);
        assert!(folder(&dir, false, 1).is_err());
        let _ = std::fs::remove_dir_all(dir);
    }
}
