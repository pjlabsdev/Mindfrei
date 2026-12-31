//! Einlesen von Markdown und Gliederungstext.

use super::*;

/// Link im Text: `[Text](Ziel)` oder als Bild `![Text](Ziel)`.
struct Found<'a> {
    from: usize,
    to: usize,
    text: &'a str,
    target: String,
}

/// Erster Link ab `start`. Maskierte Klammern gehören zum Text, Klammern im Ziel zählen paarweise.
fn first_link(t: &str, start: usize) -> Option<Found<'_>> {
    // offene Klammern, die ein Link sein können
    let mut open: Vec<usize> = Vec::new();
    let mut esc = false;
    for (i, c) in t[start..].char_indices().map(|(i, c)| (start + i, c)) {
        match c {
            _ if esc => esc = false,
            '\\' => esc = true,
            '[' => open.push(i),
            ']' => {
                let Some(from) = open.pop() else { continue };
                let Some((target, len)) = t[i + 1..].strip_prefix('(').and_then(link_target) else { continue };
                let image = t[start..from].ends_with('!');
                return Some(Found { from: from - image as usize, to: i + 2 + len, text: &t[from + 1..i], target });
            }
            _ => {}
        }
    }
    None
}

/// Ziel eines Links nach der öffnenden Klammer und wie viele Bytes es samt der schließenden belegt.
fn link_target(rest: &str) -> Option<(String, usize)> {
    if let Some(inner) = rest.strip_prefix('<') {
        let end = inner.find(">)")?;
        return Some((inner[..end].to_string(), end + 3));
    }
    let mut depth = 0;
    for (i, c) in rest.char_indices() {
        match c {
            '(' => depth += 1,
            ')' if depth == 0 => {
                // hinter dem Ziel kann in Anführungszeichen ein Hinweis stehen
                let all = rest[..i].trim();
                let goal = all.split_once([' ', '\t']).filter(|(_, t)| t.trim_start().starts_with(['"', '\'']) && all.ends_with(['"', '\''])).map_or(all, |p| p.0);
                return Some((goal.to_string(), i + 1));
            }
            ')' => depth -= 1,
            _ => {}
        }
    }
    None
}

/// Inhalt, wenn `mark` den ganzen Text umschließt und darin nicht noch einmal vorkommt: In
/// „**a** und **b**“ ist nicht alles fett.
fn wrapped<'a>(t: &'a str, mark: &str) -> Option<&'a str> {
    let inner = t.strip_prefix(mark)?.strip_suffix(mark).filter(|i| !i.is_empty())?;
    let mut esc = false;
    for (i, c) in inner.char_indices() {
        if esc {
            esc = false;
        } else if c == '\\' {
            esc = true;
        } else if inner[i..].starts_with(mark) {
            return None;
        }
    }
    // das letzte Zeichen ist maskiert und damit Text
    (!esc).then_some(inner)
}

#[cfg(not(target_arch = "wasm32"))]
fn embedded(uri: &str) -> Option<String> {
    crate::media::embed_bytes(&crate::media::data_uri_bytes(uri)?.0).ok()
}

#[cfg(target_arch = "wasm32")]
fn embedded(uri: &str) -> Option<String> {
    uri.starts_with("data:image/").then(|| uri.to_string())
}

/// Formel, die für sich in einer Zeile steht: `$x^2$` oder `$$x^2$$`.
fn formula(t: &str) -> Option<String> {
    let inner = t.strip_prefix("$$").and_then(|r| r.strip_suffix("$$")).or_else(|| t.strip_prefix('$')?.strip_suffix('$'))?;
    let tex = inner.replace("\\$", "$").trim().to_string();
    (!tex.is_empty() && crate::formula::parse(&tex).is_ok()).then_some(tex)
}

/// Bilddatei neben der Markdown-Datei, wenn der erste Link in `t` ein Bild ist. Bilder im Netz bleiben Links.
fn picture(t: &str) -> Option<String> {
    let target = match t.split_once("![[") {
        Some((_, r)) => r.split([']', '|']).next()?.trim().to_string(),
        None => first_link(t, 0).filter(|l| t[l.from..].starts_with('!'))?.target,
    };
    // in der Datei selbst, etwa aus einer Webseite
    if crate::media::is_embedded(&target) {
        return embedded(&target);
    }
    let ext = std::path::Path::new(&target).extension()?.to_str()?.to_ascii_lowercase();
    let local = !target.contains("://") && matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp");
    local.then(|| crate::mm::picture_from_uri(target))
}

/// Verweise wie `[[Seite|Anzeige]]` durch das ersetzen, was dort zu lesen ist.
fn wiki(t: &str) -> String {
    let mut out = String::new();
    let mut rest = t;
    while let Some((from, end)) = rest.find("[[").and_then(|i| rest[i..].find("]]").map(|e| (i, i + e))) {
        let inner = &rest[from + 2..end];
        let image = rest[..from].ends_with('!');
        if inner.is_empty() || inner.contains(['[', ']', '\\']) || rest[end + 2..].starts_with('(') {
            out.push_str(&rest[..from + 2]);
            rest = &rest[from + 2..];
            continue;
        }
        out.push_str(&rest[..from - usize::from(image)]);
        if !image {
            out.push_str(inner.rsplit('|').next().unwrap_or(inner));
        }
        rest = &rest[end + 2..];
    }
    out + rest
}

/// Sprungziel `<a id="…"></a>` vor dem Text, auf das ein Link im Dokument zeigt, und der Rest.
fn goal(raw: &str) -> (String, &str) {
    let found = raw.trim_start().strip_prefix("<a id=\"").and_then(|r| r.split_once("\"></a>")).filter(|(id, _)| !id.is_empty() && !id.contains(['"', '<', '>']));
    found.map_or_else(|| (String::new(), raw), |(id, rest)| (id.to_string(), rest))
}

/// Text eines Markdown-Punkts: Fett, Kursiv, Durchgestrichen und Link übernehmen, wenn sie für
/// den ganzen Punkt gelten.
pub(super) fn md_inline(raw: &str) -> (String, bool, bool, bool, Option<String>) {
    let mut t = wiki(raw.trim()).trim().to_string();
    let (mut bold, mut italic, mut strike, mut link) = (false, false, false, None);
    // ganzer Text als Link: [Text](Ziel) oder [Text](<Ziel mit Leerzeichen>)
    if let Some(l) = first_link(&t, 0).filter(|l| l.from == 0 && l.to == t.len()) {
        link = Some(l.target);
        t = l.text.to_string();
    }
    loop {
        t = if let Some(x) = wrapped(&t, "**").or_else(|| wrapped(&t, "__")) {
            bold = true;
            x.to_string()
        } else if let Some(x) = wrapped(&t, "~~") {
            strike = true;
            x.to_string()
        } else if let Some(x) = wrapped(&t, "*").or_else(|| wrapped(&t, "_")) {
            italic = true;
            x.to_string()
        } else {
            break;
        };
    }
    // Links mitten im Text: Text behalten, erstes Ziel merken
    let mut out = String::new();
    let mut at = 0;
    while let Some(l) = first_link(&t, at) {
        out.push_str(&t[at..l.from]);
        out.push_str(l.text);
        link.get_or_insert(l.target);
        at = l.to;
    }
    out.push_str(&t[at..]);
    (marks::plain(&out), bold, italic, strike, link)
}

/// Trennlinie: mindestens drei `-`, `*` oder `_`, auch mit Leerzeichen dazwischen.
fn rule(t: &str) -> bool {
    ['-', '*', '_'].iter().any(|m| t.chars().filter(|c| c == m).count() >= 3 && t.chars().all(|c| c == *m || c == ' '))
}

/// Zeilen für den Markdown-Import: unterstrichene Überschriften (`Titel` + `===`/`---`) werden zu
/// `#`/`##`; Codeblöcke bleiben unverändert.
pub(super) fn md_normalize(text: &str) -> Vec<String> {
    let raw: Vec<&str> = text.lines().collect();
    let mut out: Vec<String> = Vec::with_capacity(raw.len());
    let mut fence = false;
    let mut i = 0;
    // Angaben am Anfang (`---` … `---`, etwa aus Obsidian) gehören als Notiz zum zentralen Thema
    if raw.first().is_some_and(|l| l.trim_end() == "---") {
        if let Some(end) = raw.iter().skip(1).position(|l| matches!(l.trim_end(), "---" | "...")) {
            out.extend(raw[1..end + 1].iter().map(|l| format!("> {l}")));
            out.push(String::new());
            i = end + 2;
        }
    }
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
            && out.last().is_none_or(|p| p.trim().is_empty() || p.trim_start().starts_with('#') || rule(p.trim()));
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

/// Endet die Zeile mit einem gewollten Umbruch (zwei Leerzeichen oder `\\`)?
fn breaks(raw: &str) -> bool {
    raw.ends_with("  ") || raw.ends_with('\\')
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
    // Punkt der Zeile davor, solange sein Satz weitergehen kann, und ob sie mit einem Umbruch endet
    let mut flowing: Option<(crate::model::NodeId, bool)> = None;
    let mut rows: Vec<&str> = Vec::new();
    let add_note = |m: &mut Map, id: crate::model::NodeId, l: &str| {
        let n = &mut m.nodes[id].note;
        if !n.is_empty() {
            n.push('\n');
        }
        n.push_str(l);
    };
    let apply = |m: &mut Map, id: crate::model::NodeId, raw: &str| {
        let (uid, raw) = goal(raw);
        let (t, b, i, st, link) = md_inline(raw);
        let n = &mut m.nodes[id];
        n.uid = uid;
        n.text = t;
        n.bold = b;
        n.italic = i;
        n.strike = st;
        n.image = picture(raw).map(Into::into);
        if link.is_some() && n.image.is_none() {
            n.link = link;
        }
    };
    for raw in lines.iter().map(String::as_str).chain([""]) {
        let expanded = raw.replace('\t', "    ");
        let t = expanded.trim();
        let flow = flowing.take();
        if !in_code && t.starts_with('|') {
            rows.push(raw.trim());
            continue;
        }
        if !rows.is_empty() {
            let n = &mut m.nodes[last];
            match marks::table(&rows).filter(|_| n.table.is_none()) {
                Some(t) => n.table = Some(t),
                None => rows.iter().for_each(|r| add_note(&mut m, last, r)),
            }
            rows.clear();
        }
        if t.starts_with("```") || t.starts_with("~~~") {
            in_code = !in_code;
            continue;
        }
        if in_code {
            add_note(&mut m, last, expanded.trim_end());
            continue;
        }
        if t.is_empty() || rule(t) {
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
            let q = q.strip_prefix(' ').unwrap_or(q);
            // Aufgabe, Tags und Kommentare schreibt der eigene Export unter die Notiz
            let n = &mut m.nodes[last];
            if !super::details::take(n, q) && !super::details::go_on(n, q) {
                add_note(&mut m, last, q);
            }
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
            flowing = Some((id, breaks(raw)));
            continue;
        }
        // ein umbrochener Satz geht im Punkt weiter
        if let Some((id, new_line)) = flow.filter(|_| !t.starts_with(['$', '!', '<'])) {
            let more = marks::plain(t.trim_end_matches('\\'));
            let n = &mut m.nodes[id].text;
            if new_line && n.ends_with('\\') {
                n.pop();
            }
            n.push(if new_line { '\n' } else { ' ' });
            n.push_str(&more);
            flowing = Some((id, breaks(raw)));
            continue;
        }
        // ein Bild für sich gehört an den Punkt davor
        let alone = t.starts_with('!') && t.ends_with([')', ']']) && m.nodes[last].image.is_none();
        if let Some(p) = alone.then(|| picture(t)).flatten() {
            m.nodes[last].image = Some(p.into());
            continue;
        }
        if let Some(f) = formula(t).filter(|_| m.nodes[last].formula.is_none()) {
            m.nodes[last].formula = Some(f);
            continue;
        }
        // Absatz: Notiz des letzten Punkts
        add_note(&mut m, last, &marks::plain(t));
    }
    if m.nodes[root].text.is_empty() {
        m.nodes[root].text = title.to_string();
    }
    m
}

/// Eingerückter Text; mehrere oberste Punkte bekommen ein gemeinsames Thema.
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
