//! Einlesen von OPML.

use super::*;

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
                let mut done = false;
                for a in e.attributes().flatten() {
                    let v = crate::mm::unescape(&a.value);
                    match a.key.as_ref() {
                        "text" | "title" if text.is_empty() => text = v,
                        "_note" => note = marks::from_markup(&v).0,
                        "_complete" | "complete" => done = v == "true",
                        "url" | "htmlUrl" | "xmlUrl" if link.is_none() && !v.is_empty() => link = Some(v),
                        _ => {}
                    }
                }
                let m = map.get_or_insert_with(|| Map::new(&title));
                let parent = stack.last().copied().unwrap_or(m.root);
                let (text, inner) = marks::from_markup(&text);
                let id = m.add_child(parent, &text);
                m.nodes[id].note = note;
                m.nodes[id].link = link.or(inner);
                if done {
                    m.nodes[id].set_attr(crate::model::TASK_PROGRESS, Some("100"));
                }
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
    crate::carry::unpack(&mut m);
    // nur ein oberster Punkt: der wird zum zentralen Thema
    let top = m.nodes[m.root].children.clone();
    if top.len() == 1 {
        let sub = crate::engine::subtree(&m, top[0]);
        m = sub;
    }
    Ok(m)
}
