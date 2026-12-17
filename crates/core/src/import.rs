//! Import aus OPML, Markdown/Text und XMind.

use crate::engine::{graft, parse_outline};
use crate::model::{Map, NodeId};
use quick_xml::events::Event;
use quick_xml::Reader;

/// Liest eine Datei anhand ihrer Endung in eine Map.
/// Alle lesbaren Endungen (für Dateidialoge und Startargumente).
pub const IMPORT_EXT: &[&str] = &["mm", "emmx", "xmind", "mmap", "itmz", "smmx", "mindnode", "mup", "opml", "md", "markdown", "txt", "km", "json", "html", "htm", "docx", "pdf"];

pub fn import_file(path: &std::path::Path) -> Result<Map, String> {
    // sehr tief verschachtelte Dateien: Einlesen (auch JSON-Bäume und ihr Abbau) auf großem Stapel
    let m = crate::model::deep_stack(|| import_file_inner(path))?;
    m.check_depth()?;
    Ok(m)
}

/// Liest eine Textdatei: UTF-8 (ohne BOM), sonst als Latin-1/Windows-1252 von älteren Programmen.
fn read_text(path: &std::path::Path) -> Result<String, String> {
    let b = std::fs::read(path).map_err(|e| e.to_string())?;
    let b = b.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&b);
    Ok(match std::str::from_utf8(b) {
        Ok(t) => t.to_string(),
        Err(_) => b.iter().map(|&c| c as char).collect(),
    })
}

fn import_file_inner(path: &std::path::Path) -> Result<Map, String> {
    let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    let name = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "Import".into());
    match ext.as_str() {
        "mm" => {
            let t = read_text(path)?;
            crate::mm::parse(&t).map_err(|e| e.0)
        }
        "opml" => opml(&read_text(path)?),
        "md" | "markdown" => Ok(markdown(&read_text(path)?, &name)),
        "txt" => Ok(outline(&read_text(path)?, &name)),
        #[cfg(not(target_arch = "wasm32"))]
        "xmind" => xmind(&std::fs::read(path).map_err(|e| e.to_string())?),
        #[cfg(not(target_arch = "wasm32"))]
        "emmx" | "emm" | "edmx" => emmx(&std::fs::read(path).map_err(|e| e.to_string())?, &name),
        #[cfg(not(target_arch = "wasm32"))]
        "mmap" => mmap(&std::fs::read(path).map_err(|e| e.to_string())?),
        #[cfg(not(target_arch = "wasm32"))]
        "itmz" => itmz(&std::fs::read(path).map_err(|e| e.to_string())?),
        #[cfg(not(target_arch = "wasm32"))]
        "smmx" => smmx(&std::fs::read(path).map_err(|e| e.to_string())?),
        "mup" | "mindmup" => mup(&read_text(path)?),
        "mindnode" => mindnode(path),
        "json" | "km" => {
            let t = read_text(path)?;
            let v = json_value(&t)?;
            // eigenes JSON, .km (root.data) oder MindMup
            if v["format"].as_str() == Some("mindfrei-json") {
                crate::more::from_json_tree(&v)
            } else if v["root"]["data"].is_object() {
                crate::more::from_km(&v)
            } else {
                mup(&t)
            }
        }
        "html" | "htm" => Ok(crate::more::from_html(&read_text(path)?, &name)),
        #[cfg(not(target_arch = "wasm32"))]
        "docx" => crate::more::from_docx(&std::fs::read(path).map_err(|e| e.to_string())?, &name),
        #[cfg(not(target_arch = "wasm32"))]
        "pdf" => crate::formats::pdf_bookmarks(&std::fs::read(path).map_err(|e| e.to_string())?, &name),
        #[cfg(not(target_arch = "wasm32"))]
        "" if path.is_dir() => crate::more::folder(path, 2000),
        other => Err(format!(
            "Dateityp „.{other}“ wird nicht unterstützt (mm, emmx, xmind, mmap, itmz, smmx, mindnode, mup, km, json, opml, md, txt, html, docx, pdf)"
        )),
    }
}

/// JSON ohne die Tiefengrenze von serde_json (läuft innerhalb von [`import_file`] auf großem Stapel).
fn json_value(s: &str) -> Result<serde_json::Value, String> {
    use serde::Deserialize;
    let mut de = serde_json::Deserializer::from_str(s);
    de.disable_recursion_limit();
    let v = serde_json::Value::deserialize(&mut de).map_err(|e| e.to_string())?;
    de.end().map_err(|e| e.to_string())?;
    Ok(v)
}

/// Eingerückter Text oder Markdown; mehrere oberste Punkte bekommen ein gemeinsames Thema.
/// Text eines Markdown-Punkts: Fett, Kursiv, Durchgestrichen und Link übernehmen, Maskierungen auflösen.
fn md_inline(raw: &str) -> (String, bool, bool, bool, Option<String>) {
    let mut t = raw.trim().to_string();
    let (mut bold, mut italic, mut strike, mut link) = (false, false, false, None);
    // ganzer Text als Link: [Text](Ziel) oder [Text](<Ziel mit Leerzeichen>)
    if t.starts_with('[') && t.ends_with(')') {
        if let Some(mid) = t.find("](") {
            let text = t[1..mid].to_string();
            let target = t[mid + 2..t.len() - 1].trim().trim_start_matches('<').trim_end_matches('>').to_string();
            if !text.contains("](") {
                link = Some(target);
                t = text;
            }
        }
    }
    loop {
        if t.len() > 4 && ((t.starts_with("**") && t.ends_with("**")) || (t.starts_with("__") && t.ends_with("__"))) {
            t = t[2..t.len() - 2].to_string();
            bold = true;
        } else if t.len() > 4 && t.starts_with("~~") && t.ends_with("~~") {
            t = t[2..t.len() - 2].to_string();
            strike = true;
        } else if t.len() > 2 && ((t.starts_with('*') && t.ends_with('*')) || (t.starts_with('_') && t.ends_with('_'))) && !t[1..t.len() - 1].contains(['*', '_']) {
            t = t[1..t.len() - 1].to_string();
            italic = true;
        } else {
            break;
        }
    }
    // Links mitten im Text: Text behalten, erstes Ziel merken
    let mut out = String::new();
    let mut rest = t.as_str();
    while let Some(open) = rest.find('[') {
        let Some(mid) = rest[open..].find("](").map(|m| open + m) else { break };
        let Some(close) = rest[mid..].find(')').map(|c| mid + c) else { break };
        out.push_str(&rest[..open]);
        out.push_str(&rest[open + 1..mid]);
        if link.is_none() {
            link = Some(rest[mid + 2..close].trim_start_matches('<').trim_end_matches('>').to_string());
        }
        rest = &rest[close + 1..];
    }
    out.push_str(rest);
    // Maskierungen \* \_ \[ … auflösen
    let mut plain = String::with_capacity(out.len());
    let mut esc = false;
    for c in out.chars() {
        if esc {
            plain.push(c);
            esc = false;
        } else if c == '\\' {
            esc = true;
        } else {
            plain.push(c);
        }
    }
    (plain, bold, italic, strike, link)
}

/// Zeilen für den Markdown-Import: unterstrichene Überschriften (`Titel` + `===`/`---`) werden zu
/// `#`/`##`; Codeblöcke bleiben unverändert.
fn md_normalize(text: &str) -> Vec<String> {
    let raw: Vec<&str> = text.lines().collect();
    let mut out: Vec<String> = Vec::with_capacity(raw.len());
    let mut fence = false;
    let mut i = 0;
    while i < raw.len() {
        let l = raw[i];
        let t = l.trim();
        if t.starts_with("```") || t.starts_with("~~~") {
            fence = !fence;
        }
        let under = raw.get(i + 1).map(|n| n.trim()).unwrap_or("");
        let level = if !under.is_empty() && under.chars().all(|c| c == '=') {
            Some(1)
        } else if under.len() >= 2 && under.chars().all(|c| c == '-') {
            Some(2)
        } else {
            None
        };
        // nur ein schlichter Absatz kann unterstrichen werden (kein Listenpunkt, keine Überschrift, kein Zitat)
        let plain = !fence
            && !t.is_empty()
            && l.len() - l.trim_start().len() < 4
            && !t.starts_with(['#', '>', '-', '*', '+', '|'])
            && !t.starts_with("```")
            && !{
                let d = t.chars().take_while(|c| c.is_ascii_digit()).count();
                d > 0 && (t[d..].starts_with(". ") || t[d..].starts_with(") "))
            }
            && out.last().is_none_or(|p| p.trim().is_empty() || p.trim_start().starts_with('#'));
        if let (Some(n), true) = (level, plain) {
            out.push(format!("{} {}", "#".repeat(n), t));
            i += 2;
            continue;
        }
        out.push(l.to_string());
        i += 1;
    }
    out
}

/// Markdown: Überschriften bilden die Ebenen, Listen hängen unter der Überschrift, Absätze und Zitate
/// werden zur Notiz des Punkts davor. Liest den eigenen Markdown-Export verlustfrei zurück.
pub fn markdown(text: &str, title: &str) -> Map {
    let lines = md_normalize(text);
    let heading = |l: &str| -> Option<(usize, String)> {
        let t = l.trim_start();
        let n = t.chars().take_while(|&c| c == '#').count();
        (l.len() - t.len() < 4 && (1..=6).contains(&n) && (t[n..].starts_with(' ') || t.len() == n))
            .then(|| {
                // schließende # nur entfernen, wenn sie durch ein Leerzeichen abgesetzt sind („C#“ bleibt)
                let body = t[n..].trim();
                let cut = body.trim_end_matches('#');
                let text = if cut.is_empty() { "" } else if cut.ends_with(' ') { cut.trim() } else { body };
                (n, text.to_string())
            })
    };
    // Überschriften außerhalb von Codeblöcken – `# Kommentar` in einem Codeblock ist keine Ebene
    let mut fence = false;
    let headings_seen: Vec<usize> = lines
        .iter()
        .filter_map(|l| {
            let t = l.trim();
            if t.starts_with("```") || t.starts_with("~~~") {
                fence = !fence;
                return None;
            }
            if fence { None } else { heading(l).map(|(n, _)| n) }
        })
        .collect();
    let min_level = headings_seen.iter().copied().min();
    let top_count = headings_seen.iter().filter(|&&n| Some(n) == min_level).count();
    // genau eine oberste Überschrift, und sie steht als erste: sie ist das zentrale Thema
    let single_top = top_count == 1 && headings_seen.first().copied() == min_level;
    let mut m = Map::new(title);
    let root = m.root;
    let mut headings: Vec<crate::model::NodeId> = vec![root]; // Index = Tiefe
    let mut list: Vec<(usize, crate::model::NodeId)> = Vec::new(); // (Einrückung, Punkt)
    let mut last = root;
    let mut in_code = false;
    let add_note = |m: &mut Map, id: crate::model::NodeId, l: &str| {
        let n = &mut m.nodes[id].note;
        if !n.is_empty() {
            n.push('\n');
        }
        n.push_str(l);
    };
    let apply = |m: &mut Map, id: crate::model::NodeId, raw: &str| {
        let (t, b, i, st, link) = md_inline(raw);
        let n = &mut m.nodes[id];
        n.text = t;
        n.bold = b;
        n.italic = i;
        n.strike = st;
        if link.is_some() {
            n.link = link;
        }
    };
    for raw in &lines {
        let expanded = raw.replace('\t', "    ");
        let t = expanded.trim();
        if t.starts_with("```") || t.starts_with("~~~") {
            in_code = !in_code;
            continue;
        }
        if in_code {
            add_note(&mut m, last, expanded.trim_end());
            continue;
        }
        if t.is_empty() || t == "---" || t == "***" {
            continue;
        }
        if let Some((n, h)) = heading(&expanded) {
            let base = min_level.unwrap_or(1);
            let depth = if single_top { n - base } else { n - base + 1 };
            list.clear();
            if depth == 0 {
                apply(&mut m, root, &h);
                last = root;
                headings.truncate(1);
                continue;
            }
            headings.truncate(depth.min(headings.len()));
            let parent = *headings.last().unwrap_or(&root);
            let id = m.add_child(parent, "");
            apply(&mut m, id, &h);
            headings.push(id);
            last = id;
            continue;
        }
        let indent = expanded.len() - expanded.trim_start().len();
        if let Some(q) = t.strip_prefix('>') {
            add_note(&mut m, last, q.strip_prefix(' ').unwrap_or(q));
            continue;
        }
        // Listenpunkt: -, *, +, •, 1. oder 1)
        let item = ["- ", "* ", "+ ", "• "].iter().find_map(|p| t.strip_prefix(p)).or_else(|| {
            let digits = t.chars().take_while(|c| c.is_ascii_digit()).count();
            (digits > 0 && digits < 10).then(|| t[digits..].strip_prefix(". ").or_else(|| t[digits..].strip_prefix(") "))).flatten()
        });
        if let Some(body) = item {
            let (body, done) = match body.strip_prefix("[ ] ").map(|b| (b, false)).or_else(|| body.strip_prefix("[x] ").or_else(|| body.strip_prefix("[X] ")).map(|b| (b, true))) {
                Some((b, d)) => (b, Some(d)),
                None => (body, None),
            };
            while list.last().is_some_and(|&(i, _)| i >= indent) {
                list.pop();
            }
            let parent = list.last().map(|&(_, id)| id).unwrap_or_else(|| *headings.last().unwrap_or(&root));
            let id = m.add_child(parent, "");
            apply(&mut m, id, body);
            if let Some(d) = done {
                m.nodes[id].set_attr(crate::model::TASK_PROGRESS, Some(if d { "100" } else { "0" }));
            }
            list.push((indent, id));
            last = id;
            continue;
        }
        // Absatz: Notiz des letzten Punkts
        add_note(&mut m, last, t);
    }
    if m.nodes[root].text.is_empty() {
        m.nodes[root].text = title.to_string();
    }
    m
}

pub fn outline(text: &str, title: &str) -> Map {
    let mut subs = parse_outline(text);
    if subs.len() == 1 {
        return subs.remove(0);
    }
    let mut m = Map::new(title);
    for s in &subs {
        let r = m.root;
        graft(&mut m, r, s, None);
    }
    m
}

pub fn opml(xml: &str) -> Result<Map, String> {
    let mut r = Reader::from_str(xml);
    let mut map: Option<Map> = None;
    let mut stack: Vec<usize> = Vec::new();
    let mut title = String::from("Import");
    let mut in_title = false;
    loop {
        match r.read_event().map_err(|e| e.to_string())? {
            Event::Start(e) if e.name().as_ref() == "title" => {
                in_title = true;
            }
            Event::Empty(e) if e.name().as_ref() == "title" => {}
            Event::Text(t) if in_title => {
                if title == "Import" {
                    title.clear();
                }
                title.push_str(&crate::mm::unescape(t.as_ref()));
            }
            Event::GeneralRef(g) if in_title => {
                if title == "Import" {
                    title.clear();
                }
                title.push_str(&crate::mm::unescape(&format!("&{};", g.as_ref())));
            }
            Event::End(e) if e.name().as_ref() == "title" => {
                in_title = false;
            }
            ev @ (Event::Start(_) | Event::Empty(_)) => {
                let (e, empty) = match &ev {
                    Event::Start(e) => (e.clone(), false),
                    Event::Empty(e) => (e.clone(), true),
                    _ => unreachable!(),
                };
                if e.name().as_ref() != "outline" {
                    continue;
                }
                let mut text = String::new();
                let mut note = String::new();
                let mut link = None;
                for a in e.attributes().flatten() {
                    let v = crate::mm::unescape(&a.value);
                    match a.key.as_ref() {
                        "text" | "title" if text.is_empty() => text = v,
                        "_note" => note = v,
                        "url" | "htmlUrl" | "xmlUrl" if link.is_none() && !v.is_empty() => link = Some(v),
                        _ => {}
                    }
                }
                let m = map.get_or_insert_with(|| Map::new(&title));
                let parent = stack.last().copied().unwrap_or(m.root);
                let id = m.add_child(parent, &text);
                m.nodes[id].note = note;
                m.nodes[id].link = link;
                if !empty {
                    stack.push(id);
                    if stack.len() > crate::model::MAX_DEPTH + 2 {
                        return Err(format!("Die Gliederung ist zu tief verschachtelt – Mindfrei verarbeitet höchstens {} Ebenen.", crate::model::MAX_DEPTH));
                    }
                }
            }
            Event::End(e) if e.name().as_ref() == "outline" => {
                stack.pop();
            }
            Event::Eof => break,
            _ => {}
        }
    }
    let mut m = map.ok_or("keine Gliederung gefunden")?;
    // nur ein oberster Punkt: der wird zum zentralen Thema
    let top = m.nodes[m.root].children.clone();
    if top.len() == 1 {
        let sub = crate::engine::subtree(&m, top[0]);
        m = sub;
    }
    Ok(m)
}

/// Datei aus einem ZIP lesen (Name ohne Groß-/Kleinschreibung).
#[cfg(not(target_arch = "wasm32"))]
fn zip_read(bytes: &[u8], want: &dyn Fn(&str) -> bool) -> Result<Vec<(String, String)>, String> {
    use std::io::Read;
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|e| format!("kein gültiges Archiv: {e}"))?;
    const PER_FILE: u64 = 64 << 20;
    const TOTAL: u64 = 256 << 20;
    let mut out = Vec::new();
    let mut total = 0u64;
    for i in 0..z.len() {
        let f = z.by_index(i).map_err(|e| e.to_string())?;
        let name = f.name().to_string();
        if f.is_file() && want(&name) {
            // Schutz vor ZIP-Bomben: höchstens 64 MB je Datei, 256 MB insgesamt entpacken
            let mut buf = Vec::new();
            f.take(PER_FILE + 1).read_to_end(&mut buf).map_err(|e| e.to_string())?;
            if buf.len() as u64 > PER_FILE {
                return Err(format!("{name}: zu groß"));
            }
            total += buf.len() as u64;
            if total > TOTAL {
                return Err("Archiv zu groß".into());
            }
            out.push((name, String::from_utf8_lossy(&buf).into_owned()));
        }
    }
    Ok(out)
}

/// Namen aller Einträge eines ZIP-Archivs.
#[cfg(not(target_arch = "wasm32"))]
fn zip_names(bytes: &[u8]) -> Vec<String> {
    zip::ZipArchive::new(std::io::Cursor::new(bytes)).map(|z| z.file_names().map(String::from).collect()).unwrap_or_default()
}

/// XMind: neues Format (content.json) und altes (content.xml).
#[cfg(not(target_arch = "wasm32"))]
pub fn xmind(bytes: &[u8]) -> Result<Map, String> {
    let files = zip_read(bytes, &|n| n == "content.json" || n == "content.xml")?;
    let s = match files.iter().find(|(n, _)| n == "content.json") {
        Some((_, s)) => s.clone(),
        None => {
            let (_, xml) = files.into_iter().next().ok_or("keine XMind-Inhalte gefunden")?;
            return xmind_xml(&xml);
        }
    };
    // XMind verschachtelt je Ebene vier JSON-Stufen: Tiefe vorab prüfen, dann ohne Grenze einlesen
    let mut depth = 0usize;
    let mut max = 0usize;
    let mut in_str = false;
    let mut esc = false;
    for b in s.bytes() {
        if in_str {
            if esc {
                esc = false;
            } else if b == b'\\' {
                esc = true;
            } else if b == b'"' {
                in_str = false;
            }
            continue;
        }
        match b {
            b'"' => in_str = true,
            b'{' | b'[' => {
                depth += 1;
                max = max.max(depth);
            }
            b'}' | b']' => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    if max > 4 * crate::model::MAX_DEPTH + 16 {
        return Err(format!("Die Map ist zu tief verschachtelt – Mindfrei verarbeitet höchstens {} Ebenen.", crate::model::MAX_DEPTH));
    }
    let v = json_value(&s)?;
    let sheets = v.as_array().ok_or("leere XMind-Datei")?;
    let sheet = sheets.first().ok_or("leere XMind-Datei")?;
    let root = &sheet["rootTopic"];
    let mut m = Map::new(root["title"].as_str().unwrap_or("XMind"));
    let mut ids: std::collections::HashMap<String, usize> = Default::default();
    fn walk(m: &mut Map, parent: usize, t: &serde_json::Value, ids: &mut std::collections::HashMap<String, usize>) {
        if let Some(i) = t["id"].as_str() {
            ids.insert(i.to_string(), parent);
        }
        if let Some(note) = t["notes"]["plain"]["content"].as_str() {
            m.nodes[parent].note = note.to_string();
        }
        if let Some(l) = t["href"].as_str() {
            m.nodes[parent].link = Some(l.to_string());
        }
        if let Some(labels) = t["labels"].as_array() {
            let tags: Vec<&str> = labels.iter().filter_map(|l| l.as_str()).collect();
            m.nodes[parent].set_attr(crate::model::TAGS, Some(&tags.join(", ")));
        }
        if let Some(mk) = t["markers"].as_array() {
            for x in mk.iter().filter_map(|x| x["markerId"].as_str()) {
                if let Some(icon) = pj_icon(x) {
                    m.nodes[parent].icons.push(icon.to_string());
                }
            }
        }
        if let Some(ext) = t["extensions"].as_array() {
            for e in ext.iter().filter(|e| e["provider"].as_str() == Some("org.xmind.ui.task")) {
                let c = &e["content"];
                let n = &mut m.nodes[parent];
                if let Some(v) = c["start"].as_str() {
                    n.set_attr(crate::model::TASK_START, Some(v));
                }
                if let Some(v) = c["due"].as_str() {
                    n.set_attr(crate::model::TASK_END, Some(v));
                }
                if let Some(v) = c["assignee"].as_str() {
                    n.set_attr(crate::model::TASK_OWNER, Some(v));
                }
                if let Some(v) = c["progress"].as_f64() {
                    n.set_attr(crate::model::TASK_PROGRESS, Some(&((v * 100.0).round() as i64).to_string()));
                }
            }
        }
        if let Some(c) = t["children"]["callout"].as_array().and_then(|a| a.first()).and_then(|c| c["title"].as_str()) {
            m.nodes[parent].callout = Some(c.to_string());
        }
        // Zusammenfassung über alle Unterpunkte (XMind fasst Bereiche zusammen; Mindfrei den ganzen Ast)
        if let Some(sm) = t["children"]["summary"].as_array().and_then(|a| a.first()).and_then(|c| c["title"].as_str()) {
            m.nodes[parent].summary = Some(sm.to_string());
        }
        // Umrandung: Mindfrei speichert nur die Farbe – Standardfarbe, der Titel kommt in die Notiz-freie Zusammenfassung nicht hinein
        if t["boundaries"].as_array().is_some_and(|a| !a.is_empty()) {
            m.nodes[parent].boundary = Some("#d8e7f8".into());
        }
        for key in ["attached", "detached"] {
            if let Some(kids) = t["children"][key].as_array() {
                for k in kids {
                    let id = m.add_child(parent, k["title"].as_str().unwrap_or(""));
                    if key == "detached" {
                        let pos = &k["position"];
                        let n = m.nodes[parent].children.len() as f32;
                        let at = match (pos["x"].as_f64(), pos["y"].as_f64()) {
                            (Some(x), Some(y)) => (x as f32, y as f32),
                            _ => (320.0 + (n % 3.0) * 180.0, -260.0 + n * 70.0),
                        };
                        m.nodes[id].free = Some(at);
                    }
                    crate::model::deep(|| walk(m, id, k, ids));
                }
            }
        }
        if t["branch"].as_str() == Some("folded") && m.nodes[parent].parent.is_some() && !m.nodes[parent].children.is_empty() {
            m.nodes[parent].folded = true;
        }
    }
    let r = m.root;
    walk(&mut m, r, root, &mut ids);
    // weitere Blätter: je ein freies Thema mit dem ganzen Blatt darunter
    for (i, sh) in sheets.iter().enumerate().skip(1) {
        let t = &sh["rootTopic"];
        let title = sh["title"].as_str().filter(|s| !s.is_empty()).or(t["title"].as_str()).unwrap_or("Blatt");
        let id = m.add_child(r, title);
        m.nodes[id].free = Some((0.0, 420.0 + 360.0 * (i - 1) as f32));
        walk(&mut m, id, t, &mut ids);
    }
    for sh in sheets {
        for rel in sh["relationships"].as_array().into_iter().flatten() {
            if let (Some(a), Some(b)) = (rel["end1Id"].as_str().and_then(|x| ids.get(x)), rel["end2Id"].as_str().and_then(|x| ids.get(x))) {
                m.arrows.push(crate::model::Arrow { from: *a, to: *b, label: rel["title"].as_str().unwrap_or("").to_string(), color: None, bend: None, look: None });
            }
        }
    }
    Ok(m)
}

/// XMind-Marker → Mindfrei-Symbol.
fn pj_icon(marker: &str) -> Option<&'static str> {
    Some(match marker {
        "priority-1" => "full-1",
        "priority-2" => "full-2",
        "priority-3" => "full-3",
        "priority-4" => "full-4",
        "priority-5" => "full-5",
        "priority-6" => "full-6",
        "priority-7" => "full-7",
        "priority-8" => "full-8",
        "priority-9" => "full-9",
        "arrow-up" => "arrow-up",
        "arrow-up-right" => "arrow-up-right",
        "arrow-right" => "arrow-right",
        "arrow-down-right" => "arrow-down-right",
        "arrow-down" => "arrow-down",
        "star-red" => "star-red",
        "star-orange" => "star-orange",
        "star-yellow" => "bookmark",
        "star-green" => "star-green",
        "star-blue" => "star-blue",
        "star-purple" => "star-purple",
        "symbol-info" => "info",
        "symbol-heart" => "heart",
        "task-start" => "0%",
        "task-oct" | "task-quarter" => "25%",
        "task-3oct" | "task-half" => "50%",
        "task-5oct" | "task-3quar" | "task-7oct" => "75%",
        "task-done" => "100%",
        "flag-red" => "flag",
        "flag-orange" => "flag-orange",
        "flag-yellow" => "flag-yellow",
        "flag-green" => "flag-green",
        "flag-blue" => "flag-blue",
        "flag-purple" => "flag-pink",
        "symbol-right" => "yes",
        "symbol-question" => "help",
        "symbol-idea" => "idea",
        "symbol-wrong" => "button_cancel",
        "symbol-attention" => "messagebox_warning",
        "symbol-exclam" => "stop-sign",
        "smiley-smile" => "smiley-good",
        "smiley-laugh" => "smiley-laugh",
        "smiley-boring" => "smiley-neutral",
        "smiley-surprise" => "smiley-surprise",
        "smiley-cry" => "smily_bad",
        "smiley-angry" => "smiley-angry",
        _ => return None,
    })
}

// ---------- einfacher XML-Baum ----------

#[derive(Debug, Default, Clone)]
pub struct El {
    pub name: String,
    pub attrs: Vec<(String, String)>,
    pub children: Vec<El>,
    pub text: String,
}

/// Abbau ohne Rekursion: sehr tief verschachtelte Dateien würden sonst den Stapel sprengen.
impl Drop for El {
    fn drop(&mut self) {
        let mut stack = std::mem::take(&mut self.children);
        while let Some(mut e) = stack.pop() {
            stack.append(&mut e.children);
        }
    }
}

impl El {
    fn named(name: String) -> El {
        El { name, attrs: Vec::new(), children: Vec::new(), text: String::new() }
    }
    /// Name ohne Namensraum-Präfix
    pub fn local(&self) -> &str {
        self.name.rsplit(':').next().unwrap_or(&self.name)
    }
    pub fn attr(&self, k: &str) -> Option<&str> {
        self.attrs.iter().find(|(a, _)| a.eq_ignore_ascii_case(k) || a.rsplit(':').next() == Some(k)).map(|(_, v)| v.as_str())
    }
    pub fn child(&self, local: &str) -> Option<&El> {
        self.children.iter().find(|c| c.local().eq_ignore_ascii_case(local))
    }
    pub fn all_text(&self) -> String {
        let mut s = self.text.clone();
        for c in &self.children {
            let t = crate::model::deep(|| c.all_text());
            if !t.is_empty() {
                if !s.is_empty() && matches!(c.local(), "p" | "P" | "br" | "div" | "pp" | "Para" | "TextBlock") {
                    s.push('\n');
                }
                s.push_str(&t);
            }
        }
        s
    }
    pub fn descendants<'a>(&'a self, out: &mut Vec<&'a El>) {
        for c in &self.children {
            out.push(c);
            crate::model::deep(|| c.descendants(out));
        }
    }
}

pub fn parse_xml(xml: &str) -> Result<El, String> {
    let mut r = Reader::from_str(xml);
    let mut stack: Vec<El> = vec![El::named("#doc".into())];
    loop {
        match r.read_event().map_err(|e| format!("XML-Fehler: {e}"))? {
            Event::Start(e) => {
                let mut el = El::named(e.name().as_ref().to_string());
                for a in e.attributes().flatten() {
                    el.attrs.push((a.key.as_ref().to_string(), crate::mm::unescape(&a.value)));
                }
                stack.push(el);
                // Schutz vor extrem tiefen Dateien (Rekursion beim Auswerten und Aufräumen)
                if stack.len() > 8 * crate::model::MAX_DEPTH + 64 {
                    return Err(format!("Die Datei ist zu tief verschachtelt – Mindfrei verarbeitet höchstens {} Ebenen.", crate::model::MAX_DEPTH));
                }
            }
            Event::Empty(e) => {
                let mut el = El::named(e.name().as_ref().to_string());
                for a in e.attributes().flatten() {
                    el.attrs.push((a.key.as_ref().to_string(), crate::mm::unescape(&a.value)));
                }
                if let Some(p) = stack.last_mut() {
                    p.children.push(el);
                }
            }
            Event::Text(t) => {
                if let Some(p) = stack.last_mut() {
                    p.text.push_str(&crate::mm::unescape(t.as_ref()));
                }
            }
            Event::CData(t) => {
                if let Some(p) = stack.last_mut() {
                    p.text.push_str(t.as_ref());
                }
            }
            Event::GeneralRef(r) => {
                if let Some(p) = stack.last_mut() {
                    p.text.push_str(&crate::mm::unescape(&format!("&{};", r.as_ref())));
                }
            }
            Event::End(_) => {
                if stack.len() > 1 {
                    let el = stack.pop().unwrap();
                    if let Some(p) = stack.last_mut() {
                        p.children.push(el);
                    }
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }
    while stack.len() > 1 {
        let el = stack.pop().unwrap();
        stack.last_mut().unwrap().children.push(el);
    }
    Ok(stack.pop().unwrap())
}

/// Baut eine Map aus einer flachen Liste (id, Eltern-id, Text, Notiz, Link).
/// (id, Elternid, Text, Notiz, Link)
type FlatItem = (String, Option<String>, String, String, Option<String>);

fn from_flat(items: Vec<FlatItem>, title: &str) -> Result<Map, String> {
    if items.is_empty() {
        return Err("keine Themen gefunden".into());
    }
    let ids: std::collections::HashSet<&str> = items.iter().map(|i| i.0.as_str()).collect();
    let roots: Vec<usize> = (0..items.len()).filter(|&i| items[i].1.as_deref().is_none_or(|p| !ids.contains(p))).collect();
    let mut m = if roots.len() == 1 { Map::new(&items[roots[0]].2) } else { Map::new(title) };
    let mut idx: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    if roots.len() == 1 {
        idx.insert(items[roots[0]].0.clone(), m.root);
        m.nodes[m.root].note = items[roots[0]].3.clone();
        m.nodes[m.root].link = items[roots[0]].4.clone();
    }
    // mehrfach durchgehen, bis alle Eltern bekannt sind
    let mut pending: Vec<usize> = (0..items.len()).filter(|i| !(roots.len() == 1 && *i == roots[0])).collect();
    while !pending.is_empty() {
        let before = pending.len();
        pending.retain(|&i| {
            let (id, parent, text, note, link) = &items[i];
            let p = match parent.as_ref().and_then(|p| idx.get(p)) {
                Some(&p) => p,
                None if parent.as_deref().is_none_or(|p| !ids.contains(p)) => m.root,
                None => return true,
            };
            let n = m.add_child(p, text);
            m.nodes[n].note = note.clone();
            m.nodes[n].link = link.clone();
            idx.insert(id.clone(), n);
            false
        });
        if pending.len() == before {
            break;
        }
    }
    Ok(m)
}

// ---------- EdrawMind ----------

#[cfg(not(target_arch = "wasm32"))]
fn page_order(xml: &str) -> Vec<String> {
    let Ok(doc) = parse_xml(xml) else { return Vec::new() };
    let mut all = vec![&doc];
    doc.descendants(&mut all);
    all.iter().find(|e| e.local() == "Pages").and_then(|e| e.attr("V")).unwrap_or_default()
        .split([';', ',']).map(str::trim).filter(|s| !s.is_empty()).map(String::from).collect()
}

/// EdrawMind / MindMaster (.emmx) mit Binär- oder XML-Seiten.
#[cfg(not(target_arch = "wasm32"))]
pub fn emmx(bytes: &[u8], title: &str) -> Result<Map, String> {
    let names = zip_names(bytes);
    let has_xml_pages = names.iter().any(|n| n.to_lowercase().starts_with("page/") && n.to_lowercase().ends_with(".xml"));
    let has_bin = names.iter().any(|n| n.starts_with("mmpage/"));
    // neues Binärformat (seit EdrawMind 11): Schema `mm.bkiwi` plus Seiten `mmpage/*.bin`
    if has_bin && names.iter().any(|n| n == "mm.bkiwi") {
        match emmx_binary(bytes, &names, title) {
            Ok(m) => return Ok(m),
            Err(e) if !has_xml_pages => return Err(format!("EdrawMind-Datei (Binärformat): {e}")),
            Err(_) => {}
        }
    }
    if !has_xml_pages && has_bin {
        return Err("Diese EdrawMind-Datei enthält kein lesbares Schema. Bitte in EdrawMind neu speichern oder als .xmind exportieren.".into());
    }
    let files = zip_read(bytes, &|n| n.to_lowercase().ends_with(".xml"))?;
    let order = files.iter().find(|(n, _)| n.eq_ignore_ascii_case("document.xml"))
        .map(|(_, xml)| page_order(xml)).unwrap_or_default();
    let mut pages = Vec::new();
    let mut best: Option<Map> = None;
    for (name, xml) in &files {
        let lname = name.to_lowercase();
        if lname.contains("content_types") || lname.ends_with(".rels") || lname.contains("docprops") || lname.contains("theme") {
            continue;
        }
        let Ok(doc) = parse_xml(xml) else { continue };
        if let Ok(m) = edraw_from_doc(&doc, title) {
            if lname.starts_with("page/") {
                let pt = doc.attr("Name").or_else(|| doc.child("Page").and_then(|p| p.attr("Name"))).map(String::from).unwrap_or_default();
                let file = lname.trim_start_matches("page/");
                let stem = file.strip_suffix(".xml").unwrap_or(file);
                let rank = order.iter().position(|v| {
                    v.eq_ignore_ascii_case(stem) || v.eq_ignore_ascii_case(file) || v.eq_ignore_ascii_case(name)
                });
                pages.push((rank.unwrap_or(usize::MAX), (pt, m)));
                continue;
            }
            if best.as_ref().is_none_or(|b| m.count() > b.count()) {
                best = Some(m);
            }
        }
    }
    if !pages.is_empty() {
        // Stabile Sortierung erhält bei fehlendem Eintrag die Archivfolge.
        pages.sort_by_key(|(rank, _)| *rank);
        return Ok(join_pages(pages.into_iter().map(|(_, page)| page).collect()));
    }
    best.ok_or_else(|| "in der EdrawMind-Datei wurden keine Themen erkannt – bitte in EdrawMind als .xmind, .mm oder .opml exportieren".into())
}

/// Mehrere Seiten zu einer Map: die erste ist aktuell, die übrigen hängen als Seiten daran.
fn join_pages(pages: Vec<(String, Map)>) -> Map {
    let mut it = pages.into_iter();
    let Some((t0, mut first)) = it.next() else { return Map::new("") };
    first.page_title = t0;
    for (i, (t, m)) in it.enumerate() {
        let title = if t.trim().is_empty() { format!("Seite {}", i + 2) } else { t };
        first.pages.push(crate::model::Page { title, map: m });
    }
    first
}

/// Schlüssel, mit dem EdrawMind das Schema `mm.bkiwi` verschleiert (XOR, wiederholt).
/// Nötig, um eigene Dateien der Nutzer lesen zu können (Interoperabilität).
const EMMX_SCHEMA_KEY: &[u8; 384] = b"MIIBIjANBgkqhkiG9w0BAQEFAAOCAQ8AMIIBCgKCAQEAy8Dbv8prpJ/0kKhlGeJYozo2t60EG8L0561g13R29LvMR5hyvGZlGJpmn65+A4xHXInJYiPuKzrKUnApeLZ+vw1HocOAZtWK0z3r26uA8kQYOKX9Qt/DbCdvsF9wF8gRK0ptx9M6R13NvBxvVQApfc9jB9nTzphOgM4JiEYvlV8FLhg9yZovMYd6Wwf3aoXK891VQxTr/kQYoq1Yp+68i6T4nNq7NWC+UNVjQHxNQMQMzU6lWCX8zyg3yH88OAQkUXIXKfQ+NkvYQ1cxaMoVPpY72+eVthKzpMeyHkBn7ciumk5qgLTEJAfWZpe4f4eFZj/Rc8Y8Jj2IS5kVPjUy";

/// Datei aus einem ZIP als Bytes.
#[cfg(not(target_arch = "wasm32"))]
fn zip_bytes(bytes: &[u8], name: &str) -> Option<Vec<u8>> {
    use std::io::Read;
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes)).ok()?;
    let f = z.by_name(name).ok()?;
    let mut buf = Vec::new();
    f.take(64 << 20).read_to_end(&mut buf).ok()?;
    Some(buf)
}

#[cfg(not(target_arch = "wasm32"))]
fn emmx_binary(bytes: &[u8], names: &[String], title: &str) -> Result<Map, String> {
    let raw = zip_bytes(bytes, "mm.bkiwi").ok_or("Schema fehlt")?;
    let plain: Vec<u8> = raw.iter().enumerate().map(|(i, c)| c ^ EMMX_SCHEMA_KEY[i % EMMX_SCHEMA_KEY.len()]).collect();
    let defs = crate::kiwi::parse_schema(&plain)?;
    let root = defs.iter().position(|d| d.name == "KWObject").ok_or("Schema ohne Seitenobjekt")?;
    // Bilder: rels/page_formats.xml ordnet Ressourcennummern Dateien zu
    let mut res: std::collections::HashMap<u64, String> = Default::default();
    if let Some(x) = zip_bytes(bytes, "rels/page_formats.xml") {
        if let Ok(doc) = parse_xml(&String::from_utf8_lossy(&x)) {
            let mut all = Vec::new();
            doc.descendants(&mut all);
            for e in all.into_iter().filter(|e| e.local() == "Relationship") {
                if let (Some(ix), Some(t)) = (e.attr("IX").and_then(|v| v.parse().ok()), e.attr("Target")) {
                    res.insert(ix, t.trim_start_matches("../").to_string());
                }
            }
        }
    }
    // Reihenfolge der Seiten aus document.xml, sonst alphabetisch
    let order = zip_bytes(bytes, "document.xml").map(|x| page_order(&String::from_utf8_lossy(&x))).unwrap_or_default();
    let mut bins: Vec<&String> = names.iter().filter(|n| n.starts_with("mmpage/") && n.ends_with(".bin")).collect();
    bins.sort_by_key(|n| {
        let stem = n.trim_start_matches("mmpage/").trim_end_matches(".bin");
        (order.iter().position(|o| o == stem).unwrap_or(usize::MAX), n.to_string())
    });
    let mut pages = Vec::new();
    for name in bins {
        let data = zip_bytes(bytes, name).ok_or("Seite nicht lesbar")?;
        let page = crate::kiwi::decode(&defs, root, &data)?;
        let ptitle = page.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let m = emmx_page(&page, title, &|idx| res.get(&idx).and_then(|f| zip_bytes(bytes, f)))?;
        pages.push((ptitle, m));
    }
    if pages.is_empty() {
        return Err("keine Seite gefunden".into());
    }
    Ok(join_pages(pages))
}

/// Text eines Kiwi-Textobjekts: Absätze aus Fragmenten.
fn kw_text(t: &serde_json::Value) -> String {
    let paras = t.get("paragraphs").and_then(|p| p.as_array());
    let Some(paras) = paras else { return String::new() };
    paras
        .iter()
        .map(|p| p.get("fragments").and_then(|f| f.as_array()).map(|f| f.iter().filter_map(|x| x.get("content").and_then(|c| c.as_str())).collect::<String>()).unwrap_or_default())
        .collect::<Vec<_>>()
        .join("\n")
        .trim()
        .to_string()
}

fn kw_date(secs: u64) -> String {
    let days = (secs / 86400) as i64;
    // Tage seit 1970 → Datum (Algorithmus nach H. Hinnant)
    let z = days + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    format!("{y:04}-{m:02}-{d:02}")
}

#[cfg(not(target_arch = "wasm32"))]
fn emmx_page(page: &serde_json::Value, title: &str, resource: &dyn Fn(u64) -> Option<Vec<u8>>) -> Result<Map, String> {
    use serde_json::Value;
    let empty = Vec::new();
    let objs: &Vec<Value> = page.get("children").and_then(|c| c.as_array()).unwrap_or(&empty);
    let id_of = |o: &Value| o.get("id").and_then(Value::as_u64).unwrap_or(0);
    let ty = |o: &Value| o.get("type").and_then(Value::as_u64).unwrap_or(0);
    let by_id: std::collections::HashMap<u64, &Value> = objs.iter().map(|o| (id_of(o), o)).collect();
    // Themen: 27 = zentrales Thema, 28 = Hauptthema, 29 = Unterthema, 30 = freies Thema, 31 = Zusammenfassung, 32 = Callout
    let is_topic = |o: &Value| matches!(ty(o), 27..=30);
    let main = objs.iter().find(|o| ty(o) == 27).or_else(|| objs.iter().find(|o| is_topic(o))).ok_or("keine Themen auf der Seite")?;
    let mut m = Map::new(&{
        let t = o_text(main);
        if t.is_empty() { title.to_string() } else { t }
    });
    let mut map_id: std::collections::HashMap<u64, NodeId> = Default::default();
    map_id.insert(id_of(main), m.root);
    let r = m.root;
    fill_node(&mut m, r, main, resource);
    // Kinder in Dateireihenfolge (subShapeIDs), sonst über superID
    let kids_of = |o: &Value| -> Vec<u64> {
        let mut v: Vec<u64> = o.get("subShapeIDs").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_u64).collect()).unwrap_or_default();
        let me = id_of(o);
        for x in objs {
            if is_topic(x) && x.get("superID").and_then(Value::as_u64) == Some(me) && !v.contains(&id_of(x)) {
                v.push(id_of(x));
            }
        }
        v.retain(|k| by_id.get(k).is_some_and(|x| is_topic(x)));
        v
    };
    let mut stack = vec![(id_of(main), m.root, 0usize)];
    let mut floating = 0;
    loop {
        while let Some((oid, nid, depth)) = stack.pop() {
            if depth >= crate::model::MAX_DEPTH - 1 {
                continue;
            }
            let Some(o) = by_id.get(&oid) else { continue };
            let kids = kids_of(o);
            for k in kids.iter().rev() {
                if map_id.contains_key(k) {
                    continue;
                }
                let Some(ko) = by_id.get(k) else { continue };
                let n = m.add_child(nid, &o_text(ko));
                map_id.insert(*k, n);
                fill_node(&mut m, n, ko, resource);
                stack.push((*k, n, depth + 1));
            }
            // add_child hängt hinten an; wir sind rückwärts gelaufen → umdrehen
            let added: Vec<NodeId> = kids.iter().filter_map(|k| map_id.get(k).copied()).filter(|&n| m.nodes[n].parent == Some(nid)).collect();
            if !added.is_empty() {
                let others: Vec<NodeId> = m.nodes[nid].children.iter().copied().filter(|c| !added.contains(c)).collect();
                m.nodes[nid].children = others.into_iter().chain(added).collect();
            }
        }
        // freie Themen (ohne Elternteil) neben die Mitte
        // leere freie Themen ohne Unterthemen sind in EdrawMind meist Zierformen
        let Some(f) = objs.iter().find(|o| ty(o) == 30 && !map_id.contains_key(&id_of(o)) && (!o_text(o).is_empty() || !kids_of(o).is_empty())) else { break };
        let n = m.add_child(m.root, &o_text(f));
        // EdrawMind ordnet anders an: freie Themen rechts neben der Map untereinander, damit nichts überlappt
        m.nodes[n].free = Some((0.0, floating as f32));
        floating += 1;
        map_id.insert(id_of(f), n);
        fill_node(&mut m, n, f, resource);
        stack.push((id_of(f), n, 1));
    }
    // freie Themen: rechts außerhalb der geschätzten Breite der Map, nach Größe gestapelt
    let free: Vec<NodeId> = m.nodes[m.root].children.iter().copied().filter(|&k| m.nodes[k].free.is_some()).collect();
    if !free.is_empty() {
        let x = 260.0 + m.max_depth() as f32 * 250.0;
        let size = |m: &Map, k: NodeId| -> f32 {
            let mut c = 0;
            let mut st = vec![k];
            while let Some(x) = st.pop() {
                c += 1;
                st.extend(m.nodes[x].children.iter().copied());
            }
            c as f32 * 34.0 + 30.0
        };
        let total: f32 = free.iter().map(|&k| size(&m, k)).sum();
        let mut y = -total / 2.0;
        for k in free {
            let h = size(&m, k);
            m.nodes[k].free = Some((x, y + h / 2.0));
            y += h + 20.0;
        }
    }
    // Hauptäste abwechselnd auf beide Seiten, wie EdrawMind es zeigt
    let kids: Vec<NodeId> = m.nodes[m.root].children.iter().copied().filter(|&k| m.nodes[k].free.is_none()).collect();
    for (i, k) in kids.iter().enumerate() {
        m.nodes[*k].side = if i % 2 == 0 { crate::model::Side::Right } else { crate::model::Side::Left };
    }
    for o in objs {
        match ty(o) {
            // Umrandung: oberster Punkt der eingeschlossenen Menge
            33 => {
                let set: Vec<NodeId> = o.get("boundSubIDs").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_u64).filter_map(|k| map_id.get(&k).copied()).collect()).unwrap_or_default();
                let tops: Vec<NodeId> = set.iter().copied().filter(|&n| m.nodes[n].parent.is_none_or(|p| !set.contains(&p))).collect();
                if let [top] = tops.as_slice() {
                    m.nodes[*top].boundary = Some("#5e84ff".into());
                }
            }
            // Zusammenfassung: Text des Zusammenfassungsthemas am Elternpunkt der eingeschlossenen Punkte
            34 => {
                let first = o.get("boundSubIDs").and_then(Value::as_array).and_then(|a| a.iter().filter_map(Value::as_u64).find_map(|k| map_id.get(&k).copied()));
                let text: String = o.get("subShapeIDs").and_then(Value::as_array).and_then(|a| a.first()).and_then(Value::as_u64).and_then(|k| by_id.get(&k)).map(|x| o_text(x)).unwrap_or_default();
                if let Some(p) = first.and_then(|f| m.nodes[f].parent) {
                    m.nodes[p].summary = Some(if text.is_empty() { "Zusammenfassung".into() } else { text });
                }
            }
            // Callout am Thema
            32 => {
                if let Some(n) = o.get("calloutFromID").and_then(Value::as_u64).and_then(|k| map_id.get(&k)) {
                    let t = o_text(o);
                    if !t.is_empty() {
                        m.nodes[*n].callout = Some(t);
                    }
                }
            }
            // Beziehung
            37 => {
                let a = o.get("fromShapeID").and_then(Value::as_u64).and_then(|k| map_id.get(&k));
                let b = o.get("toShapeID").and_then(Value::as_u64).and_then(|k| map_id.get(&k));
                if let (Some(&from), Some(&to)) = (a, b) {
                    // die vorgegebene Beschriftung („Label“) zeigt EdrawMind nur als Platzhalter
                    let label = o_text(o);
                    let label = if ["标签", "Label", "Etikett", "Beschriftung", "Étiquette", "Etiqueta", "Etichetta", "ラベル", "레이블"].contains(&label.as_str()) { String::new() } else { label };
                    m.arrows.push(crate::model::Arrow { from, to, label, color: None, bend: None, look: None });
                }
            }
            _ => {}
        }
    }
    Ok(m)
}

fn o_text(o: &serde_json::Value) -> String {
    o.get("text").map(kw_text).unwrap_or_default()
}

/// Notiz, Link, Aufgabe, Tabelle, Formel, Bild und Marker eines Themas übernehmen.
#[cfg(not(target_arch = "wasm32"))]
fn fill_node(m: &mut Map, n: NodeId, o: &serde_json::Value, resource: &dyn Fn(u64) -> Option<Vec<u8>>) {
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
            node.set_attr(crate::model::TASK_PROGRESS, Some(&format!("{}", (p * 100.0).round() as u32)));
        }
    }
    if let Some(tb) = o.get("table") {
        let cells = tb.get("cells").and_then(Value::as_array).cloned().unwrap_or_default();
        let rows = cells.iter().filter_map(|c| c.get("rowNum").and_then(Value::as_i64)).max().unwrap_or(-1) + 1;
        let cols = cells.iter().filter_map(|c| c.get("colNum").and_then(Value::as_i64)).max().unwrap_or(-1) + 1;
        if rows > 0 && cols > 0 && rows <= 50 && cols <= 20 {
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
                    node.image = Some(uri);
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

const TOPIC_NAMES: [&str; 8] = ["Shape", "Topic", "Node", "MainIdea", "MainTopic", "SubTopic", "FloatingTopic", "Item"];
const PARENT_KEYS: [&str; 7] = ["ParentID", "ParentId", "Parent", "parentId", "Pid", "PID", "SuperID"];

fn el_text(e: &El) -> String {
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

fn el_note(e: &El) -> String {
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

fn el_link(e: &El) -> Option<String> {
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
fn edraw_sublevel(doc: &El, title: &str) -> Option<Map> {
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

fn edraw_from_doc(doc: &El, title: &str) -> Result<Map, String> {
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

// ---------- MindManager ----------

#[cfg(not(target_arch = "wasm32"))]
pub fn mmap(bytes: &[u8]) -> Result<Map, String> {
    let files = zip_read(bytes, &|n| n.eq_ignore_ascii_case("Document.xml"))?;
    let (_, xml) = files.into_iter().next().ok_or("Document.xml fehlt")?;
    let doc = parse_xml(&xml)?;
    let mut all = Vec::new();
    doc.descendants(&mut all);
    let one = all.iter().find(|e| e.local() == "OneTopic").ok_or("kein Hauptthema")?;
    let root = one.child("Topic").ok_or("kein Hauptthema")?;
    fn text(t: &El) -> String {
        t.child("Text").and_then(|x| x.attr("PlainText")).unwrap_or("").to_string()
    }
    fn walk(t: &El, m: &mut Map, id: usize, oids: &mut std::collections::HashMap<String, usize>) {
        if let Some(o) = t.attr("OId") {
            oids.insert(o.to_string(), id);
        }
        if let Some(n) = t.child("NotesGroup").and_then(|g| g.child("NotesXhtmlData")) {
            m.nodes[id].note = n.attr("PreviewPlainText").map(String::from).unwrap_or_else(|| n.all_text());
        }
        if let Some(h) = t.child("Hyperlink").and_then(|h| h.attr("Url")) {
            m.nodes[id].link = Some(h.to_string());
        }
        if let Some(task) = t.child("Task") {
            let date = |k: &str| task.attr(k).map(|d| d.split('T').next().unwrap_or(d).to_string());
            if let Some(p) = task.attr("TaskPercentage") {
                m.nodes[id].set_attr(crate::model::TASK_PROGRESS, Some(p));
            }
            if let Some(d) = date("StartDate") {
                m.nodes[id].set_attr(crate::model::TASK_START, Some(&d));
            }
            if let Some(d) = date("DeadlineDate").or_else(|| date("DueDate")) {
                m.nodes[id].set_attr(crate::model::TASK_END, Some(&d));
            }
        }
        if let Some(ig) = t.child("IconsGroup").and_then(|g| g.child("Icons")) {
            for ic in ig.children.iter().filter_map(|c| c.attr("IconType")) {
                if let Some(pj) = crate::model::icons().find(|i| crate::office::mm_icon(i) == Some(ic)) {
                    if !m.nodes[id].icons.iter().any(|x| x == pj) {
                        m.nodes[id].icons.push(pj.to_string());
                    }
                }
            }
        }
        if let Some(r) = t.child("Resources").and_then(|r| r.child("Resource")).and_then(|r| r.attr("Name")) {
            m.nodes[id].set_attr(crate::model::TASK_OWNER, Some(r));
        }
        if let Some(c) = t.child("Callouts").or_else(|| t.child("CalloutTopics")).and_then(|c| c.children.iter().find(|x| x.local() == "Topic")) {
            m.nodes[id].callout = Some(text(c));
        }
        for sub in ["SubTopics", "FloatingTopics"] {
            if let Some(st) = t.child(sub) {
                for c in st.children.iter().filter(|c| c.local() == "Topic") {
                    let n = m.add_child(id, &text(c));
                    if sub == "FloatingTopics" {
                        let k = m.nodes[id].children.len() as f32;
                        let at = match c.child("Offset").map(|o| (o.attr("CX").and_then(|v| v.parse::<f32>().ok()), o.attr("CY").and_then(|v| v.parse::<f32>().ok()))) {
                            Some((Some(x), Some(y))) => (x * 2.835, y * 2.835),
                            _ => (300.0 + (k % 3.0) * 180.0, -240.0 + 70.0 * k),
                        };
                        m.nodes[n].free = Some(at);
                    }
                    crate::model::deep(|| walk(c, m, n, oids));
                }
            }
        }
    }
    let mut m = Map::new(&text(root));
    let r = m.root;
    let mut oids = std::collections::HashMap::new();
    walk(root, &mut m, r, &mut oids);
    // Beziehungen: zwei Verbindungsgruppen mit Verweis auf die Themen-OId
    for rel in all.iter().filter(|e| e.local() == "Relationship") {
        let ends: Vec<usize> = rel
            .children
            .iter()
            .filter(|g| g.local() == "ConnectionGroup")
            .filter_map(|g| {
                let mut d = Vec::new();
                g.descendants(&mut d);
                d.into_iter().find(|x| x.local() == "ObjectReference").and_then(|o| o.attr("OIdRef")).and_then(|o| oids.get(o).copied())
            })
            .collect();
        if let [a, b] = ends[..] {
            let label = rel.child("Text").and_then(|x| x.attr("PlainText")).unwrap_or("").to_string();
            m.arrows.push(crate::model::Arrow { from: a, to: b, label, color: None, bend: None, look: None });
        }
    }
    Ok(m)
}

// ---------- iThoughts ----------

#[cfg(not(target_arch = "wasm32"))]
pub fn itmz(bytes: &[u8]) -> Result<Map, String> {
    let files = zip_read(bytes, &|n| n.eq_ignore_ascii_case("mapdata.xml"))?;
    let (_, xml) = files.into_iter().next().ok_or("mapdata.xml fehlt")?;
    let doc = parse_xml(&xml)?;
    // Hierarchie steckt in der Verschachtelung der topic-Elemente
    fn first_topics(e: &El) -> Vec<&El> {
        let mut v: Vec<&El> = e.children.iter().filter(|c| c.local() == "topic").collect();
        if v.is_empty() {
            for c in &e.children {
                v = crate::model::deep(|| first_topics(c));
                if !v.is_empty() {
                    break;
                }
            }
        }
        v
    }
    fn fill(m: &mut Map, id: usize, t: &El) {
        m.nodes[id].note = t.attr("note").unwrap_or("").to_string();
        m.nodes[id].link = t.attr("link").filter(|l| !l.is_empty()).map(String::from);
        for c in t.children.iter().filter(|c| c.local() == "topic") {
            let k = m.add_child(id, c.attr("text").unwrap_or(""));
            crate::model::deep(|| fill(m, k, c));
        }
    }
    let tops = first_topics(&doc);
    let first = tops.first().ok_or("keine Themen gefunden")?;
    let mut m = Map::new(first.attr("text").unwrap_or("iThoughts"));
    let r = m.root;
    fill(&mut m, r, first);
    // weitere oberste Themen: frei schwebend
    for (i, t) in tops.iter().skip(1).enumerate() {
        let k = m.add_child(r, t.attr("text").unwrap_or(""));
        m.nodes[k].free = Some((360.0, -240.0 + 80.0 * i as f32));
        fill(&mut m, k, t);
    }
    Ok(m)
}

// ---------- SimpleMind ----------

#[cfg(not(target_arch = "wasm32"))]
pub fn smmx(bytes: &[u8]) -> Result<Map, String> {
    let files = zip_read(bytes, &|n| n.to_lowercase().ends_with("mindmap.xml"))?;
    let (_, xml) = files.into_iter().next().ok_or("mindmap.xml fehlt")?;
    let doc = parse_xml(&xml)?;
    let mut all = Vec::new();
    doc.descendants(&mut all);
    let fix = |s: &str| s.replace("\\N", "\n").replace("\\n", "\n");
    let flat: Vec<_> = all
        .iter()
        .filter(|e| e.local() == "topic")
        .filter_map(|e| {
            Some((
                e.attr("id")?.to_string(),
                e.attr("parent").map(String::from).filter(|p| p != "-1"),
                fix(e.attr("text").unwrap_or("")),
                e.child("note").map(|n| fix(&n.all_text())).unwrap_or_default(),
                e.child("link").and_then(|l| l.attr("urllink")).map(String::from),
            ))
        })
        .collect();
    from_flat(flat, "SimpleMind")
}

// ---------- MindMup ----------

pub fn mup(json: &str) -> Result<Map, String> {
    let v = json_value(json)?;
    let title = v["title"].as_str().unwrap_or("MindMup");
    let mut m = Map::new(title);
    fn walk(m: &mut Map, parent: usize, ideas: &serde_json::Value) {
        let Some(obj) = ideas.as_object() else { return };
        let mut keys: Vec<(&String, &serde_json::Value)> = obj.iter().collect();
        keys.sort_by(|a, b| a.0.parse::<f64>().unwrap_or(0.0).partial_cmp(&b.0.parse::<f64>().unwrap_or(0.0)).unwrap_or(std::cmp::Ordering::Equal));
        for (k, idea) in keys {
            let id = m.add_child(parent, idea["title"].as_str().unwrap_or(""));
            if parent == m.root {
                m.nodes[id].side = if k.starts_with('-') { crate::model::Side::Left } else { crate::model::Side::Right };
            }
            if let Some(n) = idea["attr"]["note"]["text"].as_str() {
                m.nodes[id].note = n.into();
            }
            crate::model::deep(|| walk(m, id, &idea["ideas"]));
        }
    }
    let r = m.root;
    // neues Format: {"ideas": {"1": {wurzel}}}, altes: Wurzel direkt
    let ideas = &v["ideas"];
    if v["formatVersion"].as_u64().unwrap_or(1) >= 3 {
        if let Some((_, root)) = ideas.as_object().and_then(|o| o.iter().next()) {
            m.nodes[r].text = root["title"].as_str().unwrap_or(title).into();
            walk(&mut m, r, &root["ideas"]);
            return Ok(m);
        }
    }
    walk(&mut m, r, ideas);
    Ok(m)
}

// ---------- MindNode ----------

/// MindNode-Paket (Ordner mit contents.xml als Plist) bzw. die contents.xml direkt.
pub fn mindnode(path: &std::path::Path) -> Result<Map, String> {
    let file = if path.is_dir() { path.join("contents.xml") } else { path.to_path_buf() };
    let bytes = std::fs::read(&file).map_err(|e| format!("{}: {e}", file.display()))?;
    if bytes.starts_with(b"PK") {
        return Err("Dieses MindNode-Format (ab 2026) ist nicht offen beschrieben – bitte in MindNode als OPML oder FreeMind exportieren.".into());
    }
    let v = if bytes.starts_with(b"bplist00") {
        bplist(&bytes).ok_or("MindNode-Datei (Binär-Plist) konnte nicht gelesen werden")?
    } else {
        let xml = String::from_utf8_lossy(&bytes).into_owned();
        xml_plist(&parse_xml(&xml)?)?
    };
    mindnode_value(&v)
}

fn xml_plist(doc: &El) -> Result<serde_json::Value, String> {
    fn plist(e: &El) -> serde_json::Value {
        match e.local() {
            "dict" => {
                let mut o = serde_json::Map::new();
                let mut key = None;
                for c in &e.children {
                    if c.local() == "key" {
                        key = Some(c.text.clone());
                    } else if let Some(k) = key.take() {
                        o.insert(k, crate::model::deep(|| plist(c)));
                    }
                }
                serde_json::Value::Object(o)
            }
            "array" => serde_json::Value::Array(e.children.iter().map(plist).collect()),
            "true" => true.into(),
            "false" => false.into(),
            _ => e.text.clone().into(),
        }
    }
    let mut all = Vec::new();
    doc.descendants(&mut all);
    let top = all.iter().find(|e| e.local() == "dict").ok_or("keine Plist")?;
    Ok(plist(top))
}

fn mindnode_value(v: &serde_json::Value) -> Result<Map, String> {
    let main = if v["canvas"]["mindMaps"][0]["mainNode"].is_object() {
        v["canvas"]["mindMaps"][0]["mainNode"].clone()
    } else {
        v["mindMaps"][0]["mainNode"].clone()
    };
    let strip = |s: &str| {
        let mut out = String::new();
        let mut tag = false;
        for c in s.chars() {
            match c {
                '<' => tag = true,
                '>' => tag = false,
                _ if !tag => out.push(c),
                _ => {}
            }
        }
        crate::mm::unescape(out.trim())
    };
    fn walk(m: &mut Map, id: usize, n: &serde_json::Value, strip: &dyn Fn(&str) -> String) {
        if let Some(sub) = n["subnodes"].as_array() {
            for c in sub {
                let t = strip(c["title"]["text"].as_str().or(c["title"].as_str()).unwrap_or(""));
                let k = m.add_child(id, &t);
                if let Some(note) = c["note"]["text"].as_str() {
                    m.nodes[k].note = strip(note);
                }
                crate::model::deep(|| walk(m, k, c, strip));
            }
        }
    }
    let mut m = Map::new(&strip(main["title"]["text"].as_str().or(main["title"].as_str()).unwrap_or("MindNode")));
    let r = m.root;
    walk(&mut m, r, &main, &strip);
    if m.count() < 2 {
        return Err("keine Themen erkannt (MindNode 2019+ bitte als OPML oder FreeMind exportieren)".into());
    }
    Ok(m)
}

/// Kleiner Leser für Apples Binär-Plist (bplist00) → JSON-Wert.
pub fn bplist(b: &[u8]) -> Option<serde_json::Value> {
    use serde_json::Value;
    if b.len() < 40 || !b.starts_with(b"bplist00") {
        return None;
    }
    let t = &b[b.len() - 32..];
    let off_size = t[6] as usize;
    let ref_size = t[7] as usize;
    let be = |s: &[u8]| s.iter().fold(0u64, |a, &x| (a << 8) | x as u64);
    let num = be(&t[8..16]) as usize;
    let top = be(&t[16..24]) as usize;
    let table = be(&t[24..32]) as usize;
    if num > 10_000_000 || num.checked_mul(off_size).and_then(|x| x.checked_add(table)).is_none_or(|e| e > b.len()) {
        return None;
    }
    let offset = |i: usize| -> Option<usize> { Some(be(b.get(table + i * off_size..table + (i + 1) * off_size)?) as usize) };
    fn obj(b: &[u8], i: usize, depth: usize, count: &std::cell::Cell<usize>, ref_size: usize, offset: &dyn Fn(usize) -> Option<usize>, be: &dyn Fn(&[u8]) -> u64) -> Option<Value> {
        // geteilte Verweise können exponentiell viele Objekte ergeben: Gesamtzahl begrenzen
        if depth > 200 || count.get() > 2_000_000 {
            return None;
        }
        count.set(count.get() + 1);
        let o = offset(i)?;
        let m = *b.get(o)?;
        let (hi, lo) = (m >> 4, (m & 0x0f) as usize);
        // Länge: kleiner Wert direkt, sonst folgt eine Ganzzahl
        let len = |p: usize| -> Option<(usize, usize)> {
            if lo != 0x0f {
                return Some((lo, p + 1));
            }
            let im = *b.get(p + 1)?;
            let n = 1usize << (im & 0x0f);
            Some((be(b.get(p + 2..p + 2 + n)?) as usize, p + 2 + n))
        };
        Some(match hi {
            0x0 => match m {
                0x08 => Value::Bool(false),
                0x09 => Value::Bool(true),
                _ => Value::Null,
            },
            0x1 => {
                let n = 1usize << lo;
                Value::from(be(b.get(o + 1..o + 1 + n)?) as i64)
            }
            0x2 => {
                let n = 1usize << lo;
                let raw = b.get(o + 1..o + 1 + n)?;
                let f = if n == 4 { f32::from_be_bytes(raw.try_into().ok()?) as f64 } else { f64::from_be_bytes(raw.try_into().ok()?) };
                serde_json::Number::from_f64(f).map(Value::Number).unwrap_or(Value::Null)
            }
            0x3 => Value::Null,
            0x4 => Value::Null,
            0x5 => {
                let (n, p) = len(o)?;
                Value::String(String::from_utf8_lossy(b.get(p..p + n)?).into_owned())
            }
            0x6 => {
                let (n, p) = len(o)?;
                let raw = b.get(p..p + 2 * n)?;
                let u: Vec<u16> = raw.chunks(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect();
                Value::String(String::from_utf16_lossy(&u))
            }
            0x8 => Value::from(be(b.get(o + 1..o + 2 + lo)?) as i64),
            0xA | 0xC => {
                let (n, p) = len(o)?;
                let mut v = Vec::with_capacity(n.min(4096));
                for k in 0..n {
                    let r = be(b.get(p + k * ref_size..p + (k + 1) * ref_size)?) as usize;
                    v.push(crate::model::deep(|| obj(b, r, depth + 1, count, ref_size, offset, be))?);
                }
                Value::Array(v)
            }
            0xD => {
                let (n, p) = len(o)?;
                let mut map = serde_json::Map::new();
                for k in 0..n {
                    let kr = be(b.get(p + k * ref_size..p + (k + 1) * ref_size)?) as usize;
                    let vr = be(b.get(p + (n + k) * ref_size..p + (n + k + 1) * ref_size)?) as usize;
                    let key = match crate::model::deep(|| obj(b, kr, depth + 1, count, ref_size, offset, be))? {
                        Value::String(s) => s,
                        other => other.to_string(),
                    };
                    map.insert(key, crate::model::deep(|| obj(b, vr, depth + 1, count, ref_size, offset, be))?);
                }
                Value::Object(map)
            }
            _ => Value::Null,
        })
    }
    obj(b, top, 0, &std::cell::Cell::new(0), ref_size, &offset, &be)
}

// ---------- altes XMind ----------

pub fn xmind_xml(xml: &str) -> Result<Map, String> {
    let doc = parse_xml(xml)?;
    let mut all = Vec::new();
    doc.descendants(&mut all);
    let sheets: Vec<&&El> = all.iter().filter(|e| e.local() == "sheet").collect();
    let sheet = *sheets.first().ok_or("kein Blatt")?;
    let root = sheet.child("topic").ok_or("kein Hauptthema")?;
    fn title(t: &El) -> String {
        t.child("title").map(|x| x.all_text()).unwrap_or_default()
    }
    fn walk(t: &El, m: &mut Map, id: usize, ids: &mut std::collections::HashMap<String, usize>) {
        if let Some(i) = t.attr("id") {
            ids.insert(i.to_string(), id);
        }
        if let Some(n) = t.child("notes").and_then(|n| n.child("plain")) {
            m.nodes[id].note = n.all_text();
        }
        if let Some(h) = t.attr("href") {
            m.nodes[id].link = Some(h.into());
        }
        if let Some(mr) = t.child("marker-refs") {
            for x in mr.children.iter().filter_map(|c| c.attr("marker-id")) {
                if let Some(icon) = pj_icon(x) {
                    m.nodes[id].icons.push(icon.to_string());
                }
            }
        }
        if let Some(l) = t.child("labels") {
            let tags: Vec<String> = l.children.iter().map(|c| c.all_text()).filter(|t| !t.is_empty()).collect();
            if !tags.is_empty() {
                m.nodes[id].set_attr(crate::model::TAGS, Some(&tags.join(", ")));
            }
        }
        if let Some(ch) = t.child("children") {
            for tops in ch.children.iter().filter(|c| c.local() == "topics") {
                let detached = tops.attr("type") == Some("detached");
                for c in tops.children.iter().filter(|c| c.local() == "topic") {
                    let k = m.add_child(id, &title(c));
                    if detached {
                        let n = m.nodes[id].children.len() as f32;
                        let pos = c.child("position");
                        let at = match pos.map(|p| (p.attr("svg:x").or(p.attr("x")).and_then(|v| v.parse::<f32>().ok()), p.attr("svg:y").or(p.attr("y")).and_then(|v| v.parse::<f32>().ok()))) {
                            Some((Some(x), Some(y))) => (x, y),
                            _ => (300.0 + (n % 3.0) * 180.0, -240.0 + 70.0 * n),
                        };
                        m.nodes[k].free = Some(at);
                    }
                    crate::model::deep(|| walk(c, m, k, ids));
                }
            }
        }
        // erst nach den Unterpunkten: Anlegen klappt den Elternpunkt sonst wieder auf
        if t.attr("branch") == Some("folded") && m.nodes[id].parent.is_some() && !m.nodes[id].children.is_empty() {
            m.nodes[id].folded = true;
        }
    }
    let mut m = Map::new(&title(root));
    let r = m.root;
    let mut ids = std::collections::HashMap::new();
    walk(root, &mut m, r, &mut ids);
    // weitere Blätter als freie Themen
    for (i, sh) in sheets.iter().enumerate().skip(1) {
        if let Some(t) = sh.child("topic") {
            let name = sh.child("title").map(|x| x.all_text()).filter(|s| !s.is_empty()).unwrap_or_else(|| title(t));
            let id = m.add_child(r, &name);
            m.nodes[id].free = Some((0.0, 420.0 + 360.0 * (i - 1) as f32));
            walk(t, &mut m, id, &mut ids);
        }
    }
    // Beziehungen
    for rel in all.iter().filter(|e| e.local() == "relationship") {
        if let (Some(a), Some(b)) = (rel.attr("end1").and_then(|x| ids.get(x)), rel.attr("end2").and_then(|x| ids.get(x))) {
            let label = rel.child("title").map(|x| x.all_text()).unwrap_or_default();
            m.arrows.push(crate::model::Arrow { from: *a, to: *b, label, color: None, bend: None, look: None });
        }
    }
    Ok(m)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opml_import() {
        let m = opml(r#"<opml><head><title>T</title></head><body><outline text="A" _note="n"><outline text="A1"/></outline><outline text="B"/></body></opml>"#).unwrap();
        assert_eq!(m.nodes[m.root].text, "T");
        assert_eq!(m.count(), 4);
        assert_eq!(m.nodes[m.nodes[m.root].children[0]].note, "n");
    }

    #[test]
    fn emmx_xml_uses_document_order_then_archive_order() {
        use std::io::Write;
        for (order, expected) in [("2;1", vec!["Z", "B", "A"]), ("", vec!["B", "A", "Z"])] {
            let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
            let opts = zip::write::SimpleFileOptions::default();
            z.start_file("document.xml", opts).unwrap();
            write!(z, r#"<Document><Pages V="{order}"/></Document>"#).unwrap();
            for (id, name) in [(1, "B"), (3, "A"), (2, "Z")] {
                z.start_file(format!("Page/{id}.xml"), opts).unwrap();
                write!(z, r#"<Page Name="{name}"><Topic Text="Mitte"><Topic Text="Ast"/></Topic></Page>"#).unwrap();
            }
            let m = emmx(&z.finish().unwrap().into_inner(), "Test").unwrap();
            let titles: Vec<_> = std::iter::once(m.page_title.as_str()).chain(m.pages.iter().map(|p| p.title.as_str())).collect();
            assert_eq!(titles, expected);
        }
    }

    #[test]
    fn emmx_keeps_first_nonempty_link() {
        let mut m = Map::new("Test");
        let root = m.root;
        let obj = serde_json::json!({"Hyper":{"hypers":[{"addr":" "},{"addr":"https://example.org"}]}});
        fill_node(&mut m, root, &obj, &|_| None);
        assert_eq!(m.nodes[root].link.as_deref(), Some("https://example.org"));
    }

    #[test]
    fn foreign_formats() {
        // MindManager
        let mm = mmap_doc(r#"<ap:Map xmlns:ap="x"><ap:OneTopic><ap:Topic><ap:Text PlainText="Zentrale"/><ap:SubTopics><ap:Topic><ap:Text PlainText="A"/><ap:Hyperlink Url="https://a"/></ap:Topic></ap:SubTopics></ap:Topic></ap:OneTopic></ap:Map>"#);
        assert_eq!(mm.count(), 2);
        // EdrawMind-artig: flach mit ParentID
        let doc = parse_xml(r#"<Page><Shape ID="1"><Text><TextBlock>Mitte</TextBlock></Text></Shape><Shape ID="2" ParentID="1"><Text><TextBlock>Ast</TextBlock></Text></Shape><Shape ID="3" ParentID="2"><Text>Blatt</Text></Shape></Page>"#).unwrap();
        let e = edraw_from_doc(&doc, "x").unwrap();
        assert_eq!(e.nodes[e.root].text, "Mitte");
        assert_eq!(e.count(), 3);
        // EdrawMind-artig: verschachtelt
        let doc = parse_xml(r#"<Doc><Topic Text="Mitte"><Topic Text="A"><Topic Text="A1"/></Topic><Topic Text="B"/></Topic></Doc>"#).unwrap();
        assert_eq!(edraw_from_doc(&doc, "x").unwrap().count(), 4);
        // MindMup
        let m = mup(r#"{"formatVersion":3,"id":"root","ideas":{"1":{"title":"Mitte","ideas":{"1":{"title":"A"},"-1":{"title":"B"}}}}}"#).unwrap();
        assert_eq!(m.count(), 3);
        // altes XMind
        let x = xmind_xml(r#"<xmap-content><sheet><topic><title>M</title><children><topics type="attached"><topic><title>A</title></topic></topics></children></topic></sheet></xmap-content>"#).unwrap();
        assert_eq!(x.count(), 2);
    }

    fn mmap_doc(xml: &str) -> Map {
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        use std::io::Write;
        z.start_file("Document.xml", zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(xml.as_bytes()).unwrap();
        mmap(&z.finish().unwrap().into_inner()).unwrap()
    }

    #[test]
    fn edraw_sublevel_and_ithoughts() {
        let doc = parse_xml(r#"<Page><Shape ID="1" Type="MainIdea"><SubLevel V="2;3"/><Text><tp>Mitte</tp></Text></Shape><Shape ID="2" Type="MainTopic"><SubLevel V="4"/><Text><tp>Ast A</tp></Text></Shape><Shape ID="3" Type="MainTopic"><Text><tp>Ast B</tp></Text></Shape><Shape ID="4" Type="SubTopic"><Text><tp>Blatt A1</tp></Text></Shape><Shape ID="9" Type="MMConnector"><Text><tp>Linie</tp></Text></Shape></Page>"#).unwrap();
        let m = edraw_from_doc(&doc, "x").unwrap();
        assert_eq!(m.nodes[m.root].text, "Mitte");
        assert_eq!(m.count(), 4);
        let a = m.nodes[m.root].children[0];
        assert_eq!(m.nodes[m.nodes[a].children[0]].text, "Blatt A1");

        let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        use std::io::Write;
        z.start_file("mapdata.xml", zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(br#"<iThoughts><topics><topic uuid="a" text="Mitte"><topic uuid="b" text="A"><topic uuid="c" text="A1"/></topic></topic></topics></iThoughts>"#).unwrap();
        let m = itmz(&z.finish().unwrap().into_inner()).unwrap();
        assert_eq!(m.nodes[m.root].text, "Mitte");
        assert_eq!(m.count(), 3);
    }

    #[test]
    fn extremely_deep_files_are_refused() {
        // tiefer als jede Grenze (Gliederung: MAX_DEPTH, XML-Elemente: 8 je Ebene)
        let n = 8 * crate::model::MAX_DEPTH + 100;
        let opml = format!("<opml><body>{}{}</body></opml>", "<outline text=\"x\">".repeat(n), "</outline>".repeat(n));
        assert!(opml_text_guard(&opml));
        let xml = format!("<a>{}{}</a>", "<b>".repeat(n), "</b>".repeat(n));
        assert!(parse_xml(&xml).is_err());
    }

    fn opml_text_guard(t: &str) -> bool {
        opml(t).is_err()
    }

    #[test]
    fn xmind8_xml_details() {
        let xml = r#"<xmap-content><sheet id="s1"><topic id="r"><title>Mitte</title><children><topics type="attached"><topic id="a" branch="folded"><title>A</title><marker-refs><marker-ref marker-id="priority-2"/></marker-refs><children><topics type="attached"><topic id="a1"><title>A1</title></topic></topics></children></topic><topic id="b"><title>B</title></topic></topics></children></topic><relationships><relationship end1="a" end2="b"><title>hängt ab</title></relationship></relationships></sheet><sheet id="s2"><title>Zweites</title><topic id="z"><title>Z</title></topic></sheet></xmap-content>"#;
        let m = xmind_xml(xml).unwrap();
        let a = m.nodes[m.root].children[0];
        assert!(m.nodes[a].folded);
        assert_eq!(m.nodes[a].icons, vec!["full-2".to_string()]);
        assert_eq!(m.arrows.len(), 1);
        let z = *m.nodes[m.root].children.last().unwrap();
        assert_eq!(m.nodes[z].text, "Zweites");
        assert!(m.nodes[z].free.is_some());
    }

    #[test]
    fn opml_title_entity() {
        let m = opml(r#"<opml><head><title>A &amp; B</title></head><body><outline text="x"/><outline text="y"/></body></opml>"#).unwrap();
        assert_eq!(m.nodes[m.root].text, "A & B");
    }

    #[test]
    fn binary_plist() {
        // {"canvas": {"mindMaps": [{"mainNode": {"title": "M", "subnodes": [{"title": "A"}]}}]}} – von Hand kodiert
        let mut objs: Vec<Vec<u8>> = Vec::new();
        let s = |t: &str| { let mut v = vec![0x50 | t.len() as u8]; v.extend(t.as_bytes()); v };
        // 0 root dict {canvas:1}
        objs.push(vec![0xD1, 2, 1]);
        objs.push(vec![0xD1, 3, 4]); // 1 canvas dict {mindMaps:4}
        objs.push(s("canvas")); // 2
        objs.push(s("mindMaps")); // 3
        objs.push(vec![0xA1, 5]); // 4 array [5]
        objs.push(vec![0xD1, 6, 7]); // 5 {mainNode:7}
        objs.push(s("mainNode")); // 6
        objs.push(vec![0xD2, 8, 9, 10, 11]); // 7 {title:10, subnodes:11}
        objs.push(s("title")); // 8
        objs.push(s("subnodes")); // 9
        objs.push(s("M")); // 10
        objs.push(vec![0xA1, 12]); // 11 [12]
        objs.push(vec![0xD1, 8, 13]); // 12 {title:13}
        objs.push(s("A")); // 13
        let mut b = b"bplist00".to_vec();
        let mut offs = Vec::new();
        for o in &objs { offs.push(b.len() as u8); b.extend(o); }
        let table = b.len();
        b.extend(&offs);
        let mut trailer = vec![0u8; 6];
        trailer.push(1); trailer.push(1);
        trailer.extend((objs.len() as u64).to_be_bytes());
        trailer.extend(0u64.to_be_bytes());
        trailer.extend((table as u64).to_be_bytes());
        b.extend(trailer);
        let v = bplist(&b).unwrap();
        let m = mindnode_value(&v).unwrap();
        assert_eq!(m.nodes[m.root].text, "M");
        assert_eq!(m.count(), 2);
    }

    #[test]
    fn markdown_roundtrip_and_structure() {
        let md = "# Titel\n\nEinleitung als Notiz.\n\n## Kapitel 1\n\n- Punkt **a**\n  - Unter\n1. Nummer\n+ Plus\n\n### Unterkapitel\n\n- [Link](https://x.org)\n- **fett**\n\n## Kapitel 2\n";
        let m = markdown(md, "x");
        assert_eq!(m.nodes[m.root].text, "Titel");
        assert_eq!(m.nodes[m.root].note, "Einleitung als Notiz.");
        let k: Vec<_> = m.nodes[m.root].children.iter().map(|&c| m.nodes[c].text.clone()).collect();
        assert_eq!(k, vec!["Kapitel 1", "Kapitel 2"]);
        let k1 = m.nodes[m.root].children[0];
        let names: Vec<_> = m.nodes[k1].children.iter().map(|&c| m.nodes[c].text.clone()).collect();
        assert_eq!(names, vec!["Punkt **a**", "Nummer", "Plus", "Unterkapitel"]);
        let uk = *m.nodes[k1].children.last().unwrap();
        let l = m.nodes[uk].children[0];
        assert_eq!((m.nodes[l].text.as_str(), m.nodes[l].link.as_deref()), ("Link", Some("https://x.org")));
        assert!(m.nodes[m.nodes[uk].children[1]].bold);

        // eigener Export zurück
        let mut src = Map::new("Plan");
        let a = src.add_child(src.root, "A *wichtig*");
        src.nodes[a].note = "Notiz A".into();
        let a1 = src.add_child(a, "A1");
        src.nodes[a1].link = Some("https://example.com/a b".into());
        src.nodes[a1].note = "zwei\nZeilen".into();
        src.add_child(a1, "A1a");
        src.add_child(src.root, "B");
        let back = markdown(&crate::export::markdown(&src), "x");
        assert_eq!(back.count(), src.count());
        let a = back.nodes[back.root].children[0];
        assert_eq!(back.nodes[a].text, "A *wichtig*");
        assert_eq!(back.nodes[a].note, "Notiz A");
        let a1 = back.nodes[a].children[0];
        assert_eq!(back.nodes[a1].link.as_deref(), Some("https://example.com/a b"));
        assert_eq!(back.nodes[a1].note, "zwei\nZeilen");
    }

    #[test]
    fn markdown_code_and_underlined_headings() {
        // `#` im Codeblock ist keine Überschrift: die eine oberste Überschrift bleibt das zentrale Thema
        let m = markdown("# Plan\n\n## A\n- a1\n\n```sh\n# Kommentar\n- keine Liste\n```\n## B\n", "x");
        assert_eq!(m.nodes[m.root].text, "Plan");
        let k: Vec<_> = m.nodes[m.root].children.iter().map(|&c| m.nodes[c].text.clone()).collect();
        assert_eq!(k, vec!["A", "B"]);
        let a = m.nodes[m.root].children[0];
        assert_eq!(m.nodes[a].children.len(), 1);
        // Code wird zur Notiz des Punkts davor
        assert!(m.nodes[m.nodes[a].children[0]].note.contains("# Kommentar"));

        // unterstrichene Überschriften
        let m = markdown("Titel\n=====\n\nEinleitung\n\nKapitel\n-------\n- Punkt\n\n2024 Rückblick\n--------------\n", "x");
        assert_eq!(m.nodes[m.root].text, "Titel");
        assert_eq!(m.nodes[m.root].note, "Einleitung");
        let k: Vec<_> = m.nodes[m.root].children.iter().map(|&c| m.nodes[c].text.clone()).collect();
        assert_eq!(k, vec!["Kapitel", "2024 Rückblick"]);
        assert_eq!(m.nodes[m.nodes[m.root].children[0]].children.len(), 1);
    }

    #[test]
    fn markdown_import() {
        let m = outline("# Plan\n## Ziele\n- Umsatz\n## Risiken\n", "x");
        assert_eq!(m.nodes[m.root].text, "Plan");
        assert_eq!(m.count(), 4);
    }
}
