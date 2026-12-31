//! Einlesen von XMind-Dateien (neu und alt).

use super::*;

/// Datei aus einem ZIP lesen (Name ohne Groß-/Kleinschreibung).
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn zip_read(bytes: &[u8], want: &dyn Fn(&str) -> bool) -> Result<Vec<(String, String)>, String> {
    use std::io::Read;
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|e| format!("kein gültiges Archiv: {e}"))?;
    const PER_FILE: u64 = 64 << 20;
    const TOTAL: u64 = 256 << 20;
    let mut out = Vec::new();
    let mut total = 0u64;
    for i in 0..z.len() {
        let f = z.by_index(i).map_err(|e| e.to_string())?;
        let name = f.name().map_or_else(|_| String::from_utf8_lossy(f.name_raw()).into_owned(), |n| n.into_owned());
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
pub(super) fn zip_names(bytes: &[u8]) -> Vec<String> {
    zip::ZipArchive::new(std::io::Cursor::new(bytes)).map(|z| z.file_names().flatten().map(|n| n.into_owned()).collect()).unwrap_or_default()
}

/// Bild eines Themas (`xap:resources/…`) aus dem Archiv, als eingebettetes Bild.
#[cfg(not(target_arch = "wasm32"))]
fn picture(bytes: &[u8], src: &str) -> Option<String> {
    crate::media::embed_bytes(&zip_bytes(bytes, src.strip_prefix("xap:")?)?).ok()
}

/// Links auf andere Themen (`xmind:#Kennung`) zeigen danach auf deren Punkt, auch auf einem anderen Blatt.
/// `ids`: Kennungen je Blatt
fn inner_links(pages: &mut [(String, Map)], ids: &[std::collections::HashMap<String, usize>]) {
    for p in 0..pages.len() {
        for i in 0..pages[p].1.nodes.len() {
            let Some(l) = pages[p].1.nodes[i].link.as_deref().and_then(|l| l.strip_prefix("xmind:#")) else { continue };
            let on = |q: usize| Some((q, *ids[q].get(l)?));
            if let Some((q, to)) = on(p).or_else(|| (0..ids.len()).find_map(on)) {
                let uid = pages[q].1.ensure_uid(to);
                pages[p].1.nodes[i].link = Some(format!("#{uid}"));
            }
        }
    }
}

/// XMind: neues Format (content.json) und altes (content.xml).
#[cfg(not(target_arch = "wasm32"))]
pub fn xmind(bytes: &[u8]) -> Result<Map, String> {
    let files = zip_read(bytes, &|n| matches!(n, "content.json" | "content.xml" | "styles.xml"))?;
    let s = match files.iter().find(|(n, _)| n == "content.json") {
        Some((_, s)) => s.clone(),
        None => {
            let of = |name: &str| files.iter().find(|f| f.0 == name).map(|f| f.1.as_str());
            let styles = of("styles.xml").and_then(|s| parse_xml(s).ok());
            return xmind_old(of("content.xml").ok_or("keine XMind-Inhalte gefunden")?, styles.as_ref(), &|src| picture(bytes, src));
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
    if sheets.is_empty() {
        return Err("leere XMind-Datei".into());
    }
    fn walk(m: &mut Map, parent: usize, t: &serde_json::Value, ids: &mut std::collections::HashMap<String, usize>, (bytes, sizes): (&[u8], [f32; 3])) {
        topic_look::xmind(m, parent, t, sizes);
        if let Some(i) = t["id"].as_str() {
            ids.insert(i.to_string(), parent);
        }
        if let Some(note) = t["notes"]["plain"]["content"].as_str() {
            m.nodes[parent].note = note.to_string();
        }
        if let Some(l) = t["href"].as_str() {
            m.nodes[parent].link = Some(l.to_string());
        }
        if let Some(p) = t["image"]["src"].as_str().and_then(|src| picture(bytes, src)) {
            m.nodes[parent].image = Some(p.into());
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
            let formula = ext.iter().filter(|e| e["provider"].as_str() == Some("org.xmind.ui.mathJax")).find_map(|e| e["content"]["content"].as_str());
            m.nodes[parent].formula = formula.map(|f| f.trim().to_string()).filter(|f| !f.is_empty() && crate::formula::parse(f).is_ok());
            for e in ext {
                super::xmind_task::read(&mut m.nodes[parent], e);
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
                    crate::model::deep(|| walk(m, id, k, ids, (bytes, sizes)));
                }
            }
        }
        if t["branch"].as_str() == Some("folded") && m.nodes[parent].parent.is_some() && !m.nodes[parent].children.is_empty() {
            m.nodes[parent].folded = true;
        }
    }
    let (mut pages, mut all_ids) = (Vec::new(), Vec::new());
    for sh in sheets {
        let root = &sh["rootTopic"];
        let mut m = Map::new(root["title"].as_str().unwrap_or("XMind"));
        let mut ids = std::collections::HashMap::new();
        let r = m.root;
        walk(&mut m, r, root, &mut ids, (bytes, topic_look::xmind_sizes(sh)));
        for rel in sh["relationships"].as_array().into_iter().flatten() {
            if let (Some(a), Some(b)) = (rel["end1Id"].as_str().and_then(|x| ids.get(x)), rel["end2Id"].as_str().and_then(|x| ids.get(x))) {
                m.arrows.push(crate::model::Arrow { from: *a, to: *b, label: rel["title"].as_str().unwrap_or("").to_string(), color: None, bend: None, look: None });
            }
        }
        pages.push((sh["title"].as_str().unwrap_or("").to_string(), m));
        all_ids.push(ids);
    }
    inner_links(&mut pages, &all_ids);
    let mut m = sheets_as_pages(pages);
    crate::carry::unpack(&mut m);
    Ok(m)
}

/// Jedes Blatt wird eine Seite. Den Namen eines einzigen Blatts („Map 1“) vergibt XMind selbst.
fn sheets_as_pages(mut pages: Vec<(String, Map)>) -> Map {
    if let [one] = &mut pages[..] {
        one.0.clear();
    }
    join_pages(pages)
}

/// XMind-Marker → Mindfrei-Symbol.
pub(super) fn pj_icon(marker: &str) -> Option<&'static str> {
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
        "flag-purple" => "flag-purple",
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
        // Symbole, die XMind nicht hat, stehen in unseren Dateien unter ihrem eigenen Namen
        own => return crate::model::icons().find(|i| *i == own),
    })
}

// ---------- altes XMind ----------

#[cfg(test)]
pub fn xmind_xml(xml: &str) -> Result<Map, String> {
    xmind_old(xml, None, &|_| None)
}

/// `picture` liefert ein Bild aus dem Archiv, siehe [`picture`].
fn xmind_old(xml: &str, styles: Option<&El>, picture: &dyn Fn(&str) -> Option<String>) -> Result<Map, String> {
    let doc = parse_xml(xml)?;
    let mut all = Vec::new();
    doc.descendants(&mut all);
    let sheets: Vec<&&El> = all.iter().filter(|e| e.local() == "sheet").collect();
    if sheets.is_empty() {
        return Err("kein Blatt".into());
    }
    fn title(t: &El) -> String {
        t.child("title").map(|x| x.all_text()).unwrap_or_default()
    }
    // Vorlagen nach ihrer Kennung
    let mut looks = std::collections::HashMap::new();
    let mut inside = Vec::new();
    if let Some(s) = styles {
        s.descendants(&mut inside);
    }
    for s in inside.iter().filter(|s| s.local() == "style") {
        if let Some((id, p)) = s.attr("id").zip(s.child("topic-properties")) {
            looks.insert(id, p);
        }
    }
    type Pictures<'a> = &'a dyn Fn(&str) -> Option<String>;
    type Looks<'a> = std::collections::HashMap<&'a str, &'a El>;
    fn walk(t: &El, m: &mut Map, id: usize, ids: &mut std::collections::HashMap<String, usize>, (picture, looks): (Pictures, &Looks)) {
        if let Some(p) = t.attr("style-id").and_then(|s| looks.get(s)) {
            topic_look::xmind_old(m, id, p);
        }
        if let Some(i) = t.attr("id") {
            ids.insert(i.to_string(), id);
        }
        if let Some(n) = t.child("notes").and_then(|n| n.child("plain")) {
            m.nodes[id].note = n.all_text();
        }
        if let Some(h) = t.attr("href") {
            m.nodes[id].link = Some(h.into());
        }
        if let Some(p) = t.child("img").and_then(|i| i.attr("xhtml:src").or(i.attr("src"))).and_then(picture) {
            m.nodes[id].image = Some(p.into());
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
        for e in t.child("extensions").iter().flat_map(|x| &x.children).filter(|e| e.attr("provider") == Some("org.xmind.ui.taskInfo")) {
            for v in e.child("content").iter().flat_map(|c| &c.children) {
                super::xmind_task::set(&mut m.nodes[id], v.local(), &v.all_text());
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
                    crate::model::deep(|| walk(c, m, k, ids, (picture, looks)));
                }
            }
        }
        // erst nach den Unterpunkten: Anlegen klappt den Elternpunkt sonst wieder auf
        if t.attr("branch") == Some("folded") && m.nodes[id].parent.is_some() && !m.nodes[id].children.is_empty() {
            m.nodes[id].folded = true;
        }
    }
    let (mut pages, mut all_ids) = (Vec::new(), Vec::new());
    for sh in sheets {
        let Some(root) = sh.child("topic") else { continue };
        let mut m = Map::new(&title(root));
        let r = m.root;
        let mut ids = std::collections::HashMap::new();
        walk(root, &mut m, r, &mut ids, (picture, &looks));
        let mut inside = Vec::new();
        sh.descendants(&mut inside);
        for rel in inside.iter().filter(|e| e.local() == "relationship") {
            if let (Some(a), Some(b)) = (rel.attr("end1").and_then(|x| ids.get(x)), rel.attr("end2").and_then(|x| ids.get(x))) {
                let label = rel.child("title").map(|x| x.all_text()).unwrap_or_default();
                m.arrows.push(crate::model::Arrow { from: *a, to: *b, label, color: None, bend: None, look: None });
            }
        }
        pages.push((title(sh), m));
        all_ids.push(ids);
    }
    if pages.is_empty() {
        return Err("kein Hauptthema".into());
    }
    inner_links(&mut pages, &all_ids);
    Ok(sheets_as_pages(pages))
}
