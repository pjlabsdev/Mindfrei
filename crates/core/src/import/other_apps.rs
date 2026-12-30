//! Einlesen weiterer Mindmap-Formate und Property-Listen.

use super::*;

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
    // Bilder liegen unter Nummern im Archiv: <OneImage><Image><ImageData><Uri>mmarch://bin/….bin
    let picture = |t: &El| {
        let mut inside = Vec::new();
        t.child("OneImage")?.descendants(&mut inside);
        let name = inside.iter().find(|e| e.local() == "Uri")?.all_text();
        crate::media::embed_bytes(&zip_bytes(bytes, name.trim().strip_prefix("mmarch://")?)?).ok()
    };
    type Pictures<'a> = &'a dyn Fn(&El) -> Option<String>;
    fn walk(t: &El, m: &mut Map, id: usize, oids: &mut std::collections::HashMap<String, usize>, (picture, sizes): (Pictures, [f32; 3])) {
        topic_look::manager(m, id, t, sizes);
        m.nodes[id].image = picture(t).map(Into::into);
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
                if let Some(pj) = crate::model::icons().find(|i| crate::office::mm_icon(i) == Some(ic) && *i != "flag-pink") {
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
                    crate::model::deep(|| walk(c, m, n, oids, (picture, sizes)));
                }
            }
        }
    }
    let mut m = Map::new(&text(root));
    let r = m.root;
    let mut oids = std::collections::HashMap::new();
    walk(root, &mut m, r, &mut oids, (&picture, topic_look::manager_sizes(&all)));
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
    crate::carry::unpack(&mut m);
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
        // total_cmp: Ein Schlüssel „NaN“ in einer fremden Datei brächte das Sortieren zum Absturz
        keys.sort_by(|a, b| a.0.parse::<f64>().unwrap_or(0.0).total_cmp(&b.0.parse::<f64>().unwrap_or(0.0)));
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
    let bytes = crate::disk::read(&file).map_err(|e| format!("{}: {e}", file.display()))?;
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

pub(super) fn xml_plist(doc: &El) -> Result<serde_json::Value, String> {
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

pub(super) fn mindnode_value(v: &serde_json::Value) -> Result<Map, String> {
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
