//! Import aus OPML, Markdown/Text und XMind.

use crate::engine::{graft, parse_outline};
use crate::model::Map;
use quick_xml::events::Event;
use quick_xml::Reader;

/// Liest eine Datei anhand ihrer Endung in eine Map.
pub fn import_file(path: &std::path::Path) -> Result<Map, String> {
    let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    let name = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "Import".into());
    match ext.as_str() {
        "mm" => {
            let t = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
            crate::mm::parse(&t).map_err(|e| e.0)
        }
        "opml" => opml(&std::fs::read_to_string(path).map_err(|e| e.to_string())?),
        "md" | "markdown" | "txt" => Ok(outline(&std::fs::read_to_string(path).map_err(|e| e.to_string())?, &name)),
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
        "mup" | "mindmup" => mup(&std::fs::read_to_string(path).map_err(|e| e.to_string())?),
        "mindnode" => mindnode(path),
        "json" => mup(&std::fs::read_to_string(path).map_err(|e| e.to_string())?),
        other => Err(format!(
            "Dateityp „.{other}“ wird nicht unterstützt (mm, emmx, xmind, mmap, itmz, smmx, mindnode, mup, opml, md, txt)"
        )),
    }
}

/// Eingerückter Text oder Markdown; mehrere oberste Punkte bekommen ein gemeinsames Thema.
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
            Event::Start(e) | Event::Empty(e) if e.name().as_ref() == "title" => {
                in_title = true;
            }
            Event::Text(t) if in_title => {
                title = crate::mm::unescape(t.as_ref());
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
                for a in e.attributes().flatten() {
                    let v = crate::mm::unescape(&a.value);
                    match a.key.as_ref() {
                        "text" | "title" if text.is_empty() => text = v,
                        "_note" => note = v,
                        _ => {}
                    }
                }
                let m = map.get_or_insert_with(|| Map::new(&title));
                let parent = stack.last().copied().unwrap_or(m.root);
                let id = m.add_child(parent, &text);
                m.nodes[id].note = note;
                if !empty {
                    stack.push(id);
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
    let mut out = Vec::new();
    for i in 0..z.len() {
        let mut f = z.by_index(i).map_err(|e| e.to_string())?;
        let name = f.name().to_string();
        if f.is_file() && want(&name) {
            let mut buf = Vec::new();
            f.read_to_end(&mut buf).map_err(|e| e.to_string())?;
            out.push((name, String::from_utf8_lossy(&buf).into_owned()));
        }
    }
    Ok(out)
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
    let v: serde_json::Value = serde_json::from_str(&s).map_err(|e| e.to_string())?;
    let sheet = v.as_array().and_then(|a| a.first()).ok_or("leere XMind-Datei")?;
    let root = &sheet["rootTopic"];
    let mut m = Map::new(root["title"].as_str().unwrap_or("XMind"));
    fn walk(m: &mut Map, parent: usize, t: &serde_json::Value) {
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
        for key in ["attached", "detached"] {
            if let Some(kids) = t["children"][key].as_array() {
                for k in kids {
                    let id = m.add_child(parent, k["title"].as_str().unwrap_or(""));
                    if key == "detached" {
                        m.nodes[id].free = Some((0.0, 220.0 + 60.0 * id as f32 % 300.0));
                    }
                    walk(m, id, k);
                }
            }
        }
    }
    let r = m.root;
    walk(&mut m, r, root);
    Ok(m)
}

// ---------- einfacher XML-Baum ----------

#[derive(Debug, Default, Clone)]
pub struct El {
    pub name: String,
    pub attrs: Vec<(String, String)>,
    pub children: Vec<El>,
    pub text: String,
}

impl El {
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
            let t = c.all_text();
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
            c.descendants(out);
        }
    }
}

pub fn parse_xml(xml: &str) -> Result<El, String> {
    let mut r = Reader::from_str(xml);
    let mut stack: Vec<El> = vec![El { name: "#doc".into(), ..Default::default() }];
    loop {
        match r.read_event().map_err(|e| format!("XML-Fehler: {e}"))? {
            Event::Start(e) => {
                let mut el = El { name: e.name().as_ref().to_string(), ..Default::default() };
                for a in e.attributes().flatten() {
                    el.attrs.push((a.key.as_ref().to_string(), crate::mm::unescape(&a.value)));
                }
                stack.push(el);
            }
            Event::Empty(e) => {
                let mut el = El { name: e.name().as_ref().to_string(), ..Default::default() };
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
fn from_flat(items: Vec<(String, Option<String>, String, String, Option<String>)>, title: &str) -> Result<Map, String> {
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

/// EdrawMind / MindMaster (.emmx): ZIP mit XML-Seiten. Das Schema ist nicht veröffentlicht;
/// gelesen werden Themen-Elemente mit ID und Elternverweis bzw. ihre Verschachtelung.
#[cfg(not(target_arch = "wasm32"))]
pub fn emmx(bytes: &[u8], title: &str) -> Result<Map, String> {
    let files = zip_read(bytes, &|n| n.to_lowercase().ends_with(".xml"))?;
    let mut best: Option<Map> = None;
    for (name, xml) in &files {
        let lname = name.to_lowercase();
        if lname.contains("content_types") || lname.ends_with(".rels") || lname.contains("docprops") || lname.contains("theme") {
            continue;
        }
        let Ok(doc) = parse_xml(xml) else { continue };
        if let Ok(m) = edraw_from_doc(&doc, title) {
            if best.as_ref().is_none_or(|b| m.count() > b.count()) {
                best = Some(m);
            }
        }
    }
    best.ok_or_else(|| "in der EdrawMind-Datei wurden keine Themen erkannt – bitte in EdrawMind als .xmind, .mm oder .opml exportieren".into())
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

fn edraw_from_doc(doc: &El, title: &str) -> Result<Map, String> {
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
                nested(c, m, id);
            } else {
                nested(c, m, parent);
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
    fn walk(t: &El, m: &mut Map, id: usize) {
        if let Some(n) = t.child("NotesGroup").and_then(|g| g.child("NotesXhtmlData")) {
            m.nodes[id].note = n.attr("PreviewPlainText").map(String::from).unwrap_or_else(|| n.all_text());
        }
        if let Some(h) = t.child("Hyperlink").and_then(|h| h.attr("Url")) {
            m.nodes[id].link = Some(h.to_string());
        }
        for sub in ["SubTopics", "FloatingTopics"] {
            if let Some(st) = t.child(sub) {
                for c in st.children.iter().filter(|c| c.local() == "Topic") {
                    let n = m.add_child(id, &text(c));
                    if sub == "FloatingTopics" {
                        m.nodes[n].free = Some((260.0, -200.0 - 60.0 * m.nodes[id].children.len() as f32));
                    }
                    walk(c, m, n);
                }
            }
        }
    }
    let mut m = Map::new(&text(root));
    let r = m.root;
    walk(root, &mut m, r);
    Ok(m)
}

// ---------- iThoughts ----------

#[cfg(not(target_arch = "wasm32"))]
pub fn itmz(bytes: &[u8]) -> Result<Map, String> {
    let files = zip_read(bytes, &|n| n.eq_ignore_ascii_case("mapdata.xml"))?;
    let (_, xml) = files.into_iter().next().ok_or("mapdata.xml fehlt")?;
    let doc = parse_xml(&xml)?;
    let mut all = Vec::new();
    doc.descendants(&mut all);
    let flat: Vec<_> = all
        .iter()
        .filter(|e| e.local() == "topic")
        .filter_map(|e| Some((e.attr("uuid")?.to_string(), e.attr("parent").map(String::from), e.attr("text").unwrap_or("").to_string(), e.attr("note").unwrap_or("").to_string(), e.attr("link").map(String::from))))
        .collect();
    from_flat(flat, "iThoughts")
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
    let v: serde_json::Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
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
            walk(m, id, &idea["ideas"]);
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
    let xml = std::fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
    let doc = parse_xml(&xml)?;
    fn plist(e: &El) -> serde_json::Value {
        match e.local() {
            "dict" => {
                let mut o = serde_json::Map::new();
                let mut key = None;
                for c in &e.children {
                    if c.local() == "key" {
                        key = Some(c.text.clone());
                    } else if let Some(k) = key.take() {
                        o.insert(k, plist(c));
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
    let v = plist(top);
    let main = v["mindMaps"][0]["mainNode"].clone();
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
                walk(m, k, c, strip);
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

// ---------- altes XMind ----------

pub fn xmind_xml(xml: &str) -> Result<Map, String> {
    let doc = parse_xml(xml)?;
    let mut all = Vec::new();
    doc.descendants(&mut all);
    let sheet = all.iter().find(|e| e.local() == "sheet").ok_or("kein Blatt")?;
    let root = sheet.child("topic").ok_or("kein Hauptthema")?;
    fn title(t: &El) -> String {
        t.child("title").map(|x| x.all_text()).unwrap_or_default()
    }
    fn walk(t: &El, m: &mut Map, id: usize) {
        if let Some(n) = t.child("notes").and_then(|n| n.child("plain")) {
            m.nodes[id].note = n.all_text();
        }
        if let Some(h) = t.attr("href") {
            m.nodes[id].link = Some(h.into());
        }
        if let Some(ch) = t.child("children") {
            for tops in ch.children.iter().filter(|c| c.local() == "topics") {
                let detached = tops.attr("type") == Some("detached");
                for c in tops.children.iter().filter(|c| c.local() == "topic") {
                    let k = m.add_child(id, &title(c));
                    if detached {
                        m.nodes[k].free = Some((280.0, 200.0));
                    }
                    walk(c, m, k);
                }
            }
        }
    }
    let mut m = Map::new(&title(root));
    let r = m.root;
    walk(root, &mut m, r);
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
    fn markdown_import() {
        let m = outline("# Plan\n## Ziele\n- Umsatz\n## Risiken\n", "x");
        assert_eq!(m.nodes[m.root].text, "Plan");
        assert_eq!(m.count(), 4);
    }
}
