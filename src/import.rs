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
        other => Err(format!("Dateityp „.{other}“ wird nicht unterstützt (mm, opml, md, txt, xmind)")),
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

/// XMind (ZIP mit content.json, ab XMind 8 Pro/Zen/2020).
#[cfg(not(target_arch = "wasm32"))]
pub fn xmind(bytes: &[u8]) -> Result<Map, String> {
    use std::io::Read;
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|e| e.to_string())?;
    let mut s = String::new();
    match z.by_name("content.json") {
        Ok(mut f) => {
            f.read_to_string(&mut s).map_err(|e| e.to_string())?;
        }
        Err(_) => return Err("ältere XMind-Datei (content.xml) – bitte in XMind als neuere Version speichern".into()),
    }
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
    fn markdown_import() {
        let m = outline("# Plan\n## Ziele\n- Umsatz\n## Risiken\n", "x");
        assert_eq!(m.nodes[m.root].text, "Plan");
        assert_eq!(m.count(), 4);
    }
}
