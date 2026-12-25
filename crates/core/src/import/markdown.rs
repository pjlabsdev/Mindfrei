//! Einlesen von Markdown, Gliederungstext und OPML.

use super::*;

/// Eingerückter Text oder Markdown; mehrere oberste Punkte bekommen ein gemeinsames Thema.
/// Text eines Markdown-Punkts: Fett, Kursiv, Durchgestrichen und Link übernehmen, Maskierungen auflösen.
pub(super) fn md_inline(raw: &str) -> (String, bool, bool, bool, Option<String>) {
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
            // nur Satzzeichen lassen sich maskieren: in „C:\Daten“ gehört der Strich zum Text
            if !c.is_ascii_punctuation() {
                plain.push('\\');
            }
            plain.push(c);
            esc = false;
        } else if c == '\\' {
            esc = true;
        } else {
            plain.push(c);
        }
    }
    if esc {
        plain.push('\\');
    }
    (plain, bold, italic, strike, link)
}

/// Zeilen für den Markdown-Import: unterstrichene Überschriften (`Titel` + `===`/`---`) werden zu
/// `#`/`##`; Codeblöcke bleiben unverändert.
pub(super) fn md_normalize(text: &str) -> Vec<String> {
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
            if fence { None } else { heading(&l.replace('\t', "    ")).map(|(n, _)| n) }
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
        // Listenpunkt: -, *, +, •, 1. oder 1); ein Zeichen allein ist ein leerer Punkt
        let item = if matches!(t, "-" | "*" | "+" | "•") { Some("") } else { None };
        let item = item.or_else(|| ["- ", "* ", "+ ", "• "].iter().find_map(|p| t.strip_prefix(p))).or_else(|| {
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
