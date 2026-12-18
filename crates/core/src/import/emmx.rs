//! Einlesen von EdrawMind-Dateien (emmx).

use super::*;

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
pub(super) fn join_pages(pages: Vec<(String, Map)>) -> Map {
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
pub(super) const EMMX_SCHEMA_KEY: &[u8; 384] = b"MIIBIjANBgkqhkiG9w0BAQEFAAOCAQ8AMIIBCgKCAQEAy8Dbv8prpJ/0kKhlGeJYozo2t60EG8L0561g13R29LvMR5hyvGZlGJpmn65+A4xHXInJYiPuKzrKUnApeLZ+vw1HocOAZtWK0z3r26uA8kQYOKX9Qt/DbCdvsF9wF8gRK0ptx9M6R13NvBxvVQApfc9jB9nTzphOgM4JiEYvlV8FLhg9yZovMYd6Wwf3aoXK891VQxTr/kQYoq1Yp+68i6T4nNq7NWC+UNVjQHxNQMQMzU6lWCX8zyg3yH88OAQkUXIXKfQ+NkvYQ1cxaMoVPpY72+eVthKzpMeyHkBn7ciumk5qgLTEJAfWZpe4f4eFZj/Rc8Y8Jj2IS5kVPjUy";

/// Datei aus einem ZIP als Bytes.
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn zip_bytes(bytes: &[u8], name: &str) -> Option<Vec<u8>> {
    use std::io::Read;
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes)).ok()?;
    let f = z.by_name(name).ok()?;
    let mut buf = Vec::new();
    f.take(64 << 20).read_to_end(&mut buf).ok()?;
    Some(buf)
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn emmx_binary(bytes: &[u8], names: &[String], title: &str) -> Result<Map, String> {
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
pub(super) fn kw_text(t: &serde_json::Value) -> String {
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

pub(super) fn kw_date(secs: u64) -> String {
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
pub(super) fn emmx_page(page: &serde_json::Value, title: &str, resource: &dyn Fn(u64) -> Option<Vec<u8>>) -> Result<Map, String> {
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
