//! Austauschformate: JSON-Baum, km, Ordner und HTML.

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

/// JSON-Datei: der Baum der einzigen Seite oder alle Seiten mit ihren Namen.
pub fn json_pages(pages: &[(String, &Map)]) -> String {
    let v = match pages {
        [(_, map)] => json_tree(map),
        _ => {
            let all = pages.iter().map(|(title, map)| {
                let mut page = json_tree(map);
                page["title"] = json!(title);
                page
            });
            json!({"format": "mindfrei-json", "version": 1, "pages": all.collect::<Vec<_>>()})
        }
    };
    serde_json::to_string_pretty(&v).unwrap_or_default()
}

/// Map aus dem eigenen JSON-Baum.
pub fn from_json_tree(v: &Json) -> Result<Map> {
    if let Some(pages) = v["pages"].as_array().filter(|p| !p.is_empty()) {
        let read = |p: &Json| Ok((p["title"].as_str().unwrap_or("").to_string(), from_one_page(p)?));
        return Ok(crate::import::join_pages(pages.iter().map(read).collect::<Result<_>>()?));
    }
    from_one_page(v)
}

fn from_one_page(v: &Json) -> Result<Map> {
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

/// Wert einer Angabe in einem Tag, mit oder ohne Anführungszeichen.
fn tag_value<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let lower = tag.to_ascii_lowercase();
    let mut at = 0;
    while let Some(i) = lower[at..].find(name).map(|i| at + i) {
        at = i + name.len();
        let rest = tag[at..].trim_start();
        // „data-href“ ist eine andere Angabe
        if let Some(v) = rest.strip_prefix('=').map(str::trim_start).filter(|_| tag[..i].ends_with(char::is_whitespace)) {
            return match v.chars().next().filter(|c| matches!(c, '"' | '\'')) {
                Some(q) => v[1..].split(q).next(),
                None => v.split(|c: char| c.is_whitespace() || c == '>').next(),
            };
        }
    }
    None
}

/// Text in eine Map: Überschriften und Listen aus HTML; Absätze und Tabellen werden zur Notiz des
/// Punkts davor.
pub fn from_html(html: &str, title: &str) -> Map {
    const NOTE: &str = "> ";
    // Überschriften und Listenpunkte als eingerückte Gliederung, dann wie Markdown
    let mut out = String::new();
    // Tiefe in Listen und in aufklappbaren Abschnitten (<details>, so exportiert auch Mindfrei)
    let mut depth_list = 0usize;
    let mut depth_details = 0usize;
    let mut i = 0;
    let b = html.as_bytes();
    let mut text = String::new();
    let mut prefix: Option<String> = None;
    let lower = html.to_ascii_lowercase();
    // Ziel, wenn der Punkt mit einem Link beginnt
    let link = std::cell::RefCell::new(None::<String>);
    let flush = |out: &mut String, prefix: &mut Option<String>, text: &mut String| {
        let link = link.take();
        if prefix.is_none() {
            // Absatz: gehört zur Notiz des Punkts davor
            let t = text.split_whitespace().collect::<Vec<_>>().join(" ");
            let t = decode_entities(t.trim_matches(['|', ' ']));
            // die Fußzeile des eigenen Exports gehört zu keinem Punkt
            if !t.trim().is_empty() && t != crate::export::HTML_FOOT {
                out.push_str(&format!("{NOTE}{t}\n"));
            }
        }
        if let Some(p) = prefix.take() {
            // Notizen behalten ihre Zeilen, alles andere ist eine Zeile
            if p == NOTE {
                decode_entities(text.trim()).lines().for_each(|l| out.push_str(&format!("{p}{}\n", l.trim_end())));
            } else {
                let t = decode_entities(&text.split_whitespace().collect::<Vec<_>>().join(" "));
                if !t.is_empty() {
                    // Sternchen und Klammern sind hier Text, keine Auszeichnung
                    let t = crate::export::md_escape(&t);
                    out.push_str(&match link.filter(|l| !l.contains(['<', '>', '\n', ')'])) {
                        Some(l) => format!("{p}[{t}](<{l}>)\n"),
                        None => format!("{p}{t}\n"),
                    });
                }
            }
        }
        text.clear();
    };
    while i < b.len() {
        if b[i] == b'<' {
            if lower[i..].starts_with("<!--") {
                i = lower[i..].find("-->").map_or(b.len(), |e| i + e + 3);
                continue;
            }
            // abgeschnittene Datei: das letzte Tag hat kein Ende
            let (end, tag) = lower[i..].find('>').map_or((b.len(), &lower[i + 1..]), |e| (i + e + 1, &lower[i + 1..i + e]));
            let name: String = tag.trim_start_matches('/').chars().take_while(|c| c.is_ascii_alphanumeric()).collect();
            let closing = tag.starts_with('/');
            if matches!(name.as_str(), "script" | "style" | "title" | "template" | "noscript") {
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
                    prefix = Some(format!("{}- ", "  ".repeat(depth_details + depth_list.saturating_sub(1))));
                }
            } else if name == "a" && !closing {
                if prefix.is_some() && text.trim().is_empty() {
                    let target = tag_value(&html[i..end], "href").map(decode_entities);
                    *link.borrow_mut() = target.filter(|l| crate::export::safe_link(l).is_some());
                }
            } else if name == "details" {
                flush(&mut out, &mut prefix, &mut text);
                depth_details = if closing { depth_details.saturating_sub(1) } else { depth_details + 1 };
            } else if name == "summary" {
                flush(&mut out, &mut prefix, &mut text);
                if !closing {
                    prefix = Some(format!("{}- ", "  ".repeat(depth_details.saturating_sub(1) + depth_list)));
                }
            } else if name == "div" && tag.contains("class=\"leaf\"") && !tag.contains(" title=") {
                flush(&mut out, &mut prefix, &mut text);
                prefix = Some(format!("{}- ", "  ".repeat(depth_details + depth_list)));
            } else if tag.contains("class=\"note\"") {
                flush(&mut out, &mut prefix, &mut text);
                prefix = Some(NOTE.into());
            } else if name == "span" && (tag.contains("\"tag\"") || tag.contains("\"task\"")) {
                text.push(' ');
            } else if matches!(name.as_str(), "p" | "div" | "tr" | "table" | "blockquote" | "pre" | "section" | "article" | "dt" | "dd") {
                // „<li><p>Text</p></li>“: solange noch nichts dasteht, gehört der Absatz zum Punkt
                if !text.trim().is_empty() {
                    flush(&mut out, &mut prefix, &mut text);
                }
            } else if name == "br" {
                text.push(' ');
            } else if matches!(name.as_str(), "td" | "th") && !closing && !text.trim().is_empty() {
                text.push_str(" | ");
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

pub(crate) fn decode_entities(t: &str) -> String {
    let mut out = String::with_capacity(t.len());
    let mut rest = t;
    while let Some(a) = rest.find('&') {
        out.push_str(&rest[..a]);
        rest = &rest[a..];
        // ein Zeichen wird nur einmal ersetzt: „&amp;lt;“ ist der Text „&lt;“
        match rest.char_indices().take(12).find(|(_, c)| *c == ';').and_then(|(e, _)| Some((e, entity(&rest[1..e])?))) {
            Some((e, c)) => {
                out.push(c);
                rest = &rest[e + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// Zeichen zu einem HTML-Kürzel ohne `&` und `;`.
fn entity(name: &str) -> Option<char> {
    if let Some(code) = name.strip_prefix('#') {
        let n = match code.strip_prefix(['x', 'X']) {
            Some(h) => u32::from_str_radix(h, 16),
            None => code.parse(),
        };
        return n.ok().and_then(char::from_u32);
    }
    const NAMES: &[(&str, char)] = &[
        ("amp", '&'), ("lt", '<'), ("gt", '>'), ("quot", '"'), ("apos", '\''), ("nbsp", ' '),
        ("auml", 'ä'), ("ouml", 'ö'), ("uuml", 'ü'), ("Auml", 'Ä'), ("Ouml", 'Ö'), ("Uuml", 'Ü'), ("szlig", 'ß'),
        ("eacute", 'é'), ("egrave", 'è'), ("ecirc", 'ê'), ("agrave", 'à'), ("aacute", 'á'), ("acirc", 'â'), ("ccedil", 'ç'),
        ("iacute", 'í'), ("oacute", 'ó'), ("ocirc", 'ô'), ("uacute", 'ú'), ("ugrave", 'ù'), ("ntilde", 'ñ'), ("atilde", 'ã'), ("otilde", 'õ'),
        ("ndash", '–'), ("mdash", '—'), ("hellip", '…'), ("bdquo", '„'), ("ldquo", '“'), ("rdquo", '”'), ("lsquo", '‘'), ("rsquo", '’'),
        ("sbquo", '‚'), ("laquo", '«'), ("raquo", '»'), ("bull", '•'), ("middot", '·'), ("deg", '°'), ("sect", '§'), ("euro", '€'),
        ("copy", '©'), ("reg", '®'), ("trade", '™'), ("times", '×'), ("rarr", '→'), ("larr", '←'),
    ];
    NAMES.iter().find(|(n, _)| *n == name).map(|(_, c)| *c)
}
