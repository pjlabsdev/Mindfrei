//! Kleiner XML-Leser und flache Listen zu Maps.

use super::*;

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
    pub(super) fn named(name: String) -> El {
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
pub(super) type FlatItem = (String, Option<String>, String, String, Option<String>);

pub(super) fn from_flat(items: Vec<FlatItem>, title: &str) -> Result<Map, String> {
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
pub(super) fn page_order(xml: &str) -> Vec<String> {
    let Ok(doc) = parse_xml(xml) else { return Vec::new() };
    let mut all = vec![&doc];
    doc.descendants(&mut all);
    all.iter().find(|e| e.local() == "Pages").and_then(|e| e.attr("V")).unwrap_or_default()
        .split([';', ',']).map(str::trim).filter(|s| !s.is_empty()).map(String::from).collect()
}
