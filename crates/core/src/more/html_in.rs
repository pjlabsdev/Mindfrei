//! Einlesen von HTML: Überschriften, Listen, Tabellen und Lesezeichen des Browsers.

use super::*;

/// Wert einer Angabe in einem Tag, mit oder ohne Anführungszeichen.
fn tag_value<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let lower = tag.to_ascii_lowercase();
    let mut at = 0;
    while let Some(i) = lower[at..].find(name).map(|i| at + i) {
        at = i + name.len();
        let rest = tag[at..].trim_start();
        // „data-href“ ist eine andere Angabe
        if let Some(v) = rest.strip_prefix('=').map(str::trim_start).filter(|_| tag[..i].ends_with(char::is_whitespace)) {
            return match v.chars().next().filter(|c| matches!(c, '"' | '\'')) {
                Some(q) => v[1..].split(q).next(),
                None => v.split(|c: char| c.is_whitespace() || c == '>').next(),
            };
        }
    }
    None
}

/// Zeilen einer Tabelle mit Daten, die am Anfang von `html` steht, und ihre Länge. Eine Tabelle, die nur
/// die Seite einteilt (mit Listen, Überschriften oder weiteren Tabellen darin), ist keine.
fn data_table(html: &str, lower: &str) -> Option<(Vec<Vec<String>>, usize)> {
    let end = lower.find("</table")?;
    let inner = lower.get(6..end)?;
    if ["<table", "<li", "<h1", "<h2", "<h3", "<h4", "<h5", "<h6", "<form"].iter().any(|t| inner.contains(t)) {
        return None;
    }
    let mut rows: Vec<Vec<String>> = Vec::new();
    let (mut open, mut span) = (false, 1);
    let mut at = 0;
    while at < end {
        let next = lower[at..end].find('<').map_or(end, |e| at + e);
        if let Some(cell) = rows.last_mut().and_then(|r| r.last_mut()).filter(|_| open) {
            for c in html[at..next].chars() {
                match c.is_whitespace() {
                    true if cell.is_empty() || cell.ends_with([' ', '\n']) => {}
                    true => cell.push(' '),
                    false => cell.push(c),
                }
            }
        }
        let Some(close) = lower[next..end].find('>') else { break };
        let tag = &lower[next + 1..next + close];
        let name: String = tag.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '/').collect();
        match name.as_str() {
            "tr" => {
                rows.push(Vec::new());
                (open, span) = (false, 1);
            }
            "td" | "th" => {
                let row = rows.last_mut()?;
                row.extend((1..span).map(|_| String::new()));
                row.push(String::new());
                open = true;
                // verbundene Zellen: der Text steht in der ersten
                span = tag_value(&html[next..next + close + 1], "colspan").and_then(|v| v.parse::<usize>().ok()).unwrap_or(1).clamp(1, crate::table::MAX_COLS);
            }
            "/td" | "/th" | "/tr" => open = false,
            "br" | "br/" | "/p" | "/div" => {
                if let Some(c) = rows.last_mut().and_then(|r| r.last_mut()).filter(|_| open) {
                    c.push('\n');
                }
            }
            _ => {}
        }
        at = next + close + 1;
    }
    rows.retain(|r| !r.is_empty());
    let width = rows.iter().map(Vec::len).max()?;
    if !(2..=crate::table::MAX_COLS).contains(&width) || rows.len() > crate::table::MAX_ROWS {
        return None;
    }
    for r in &mut rows {
        r.iter_mut().for_each(|c| *c = decode_entities(c.trim()));
        r.resize(width, String::new());
    }
    let len = lower[end..].find('>').map_or(lower.len(), |e| end + e + 1);
    Some((rows, len))
}

/// Text in eine Map: Überschriften und Listen aus HTML; Absätze werden zur Notiz des
/// Punkts davor, eine Tabelle zu seiner.
pub fn from_html(html: &str, title: &str) -> Map {
    const NOTE: &str = "> ";
    // Trennzeichen vor Aufgabe und Tags, in keinem Text aus einer Datei enthalten
    const EXTRA: char = '\u{1}';
    const EXTRA_TAG: char = '\u{2}';
    // Überschriften und Listenpunkte als eingerückte Gliederung, dann wie Markdown
    let mut out = String::new();
    // Tiefe in Listen und in aufklappbaren Abschnitten (<details>, so exportiert auch Mindfrei)
    let mut depth_list = 0usize;
    let mut depth_details = 0usize;
    let mut i = 0;
    let b = html.as_bytes();
    let mut text = String::new();
    let mut prefix: Option<String> = None;
    let lower = html.to_ascii_lowercase();
    // Ziel, wenn der Punkt mit einem Link beginnt
    let link = std::cell::RefCell::new(None::<String>);
    // eingebettete Bilder, sie kommen unter ihren Punkt
    let pictures = std::cell::RefCell::new(Vec::<String>::new());
    let flush = |out: &mut String, prefix: &mut Option<String>, text: &mut String| {
        let link = link.take();
        if prefix.is_none() {
            // Absatz: gehört zur Notiz des Punkts davor
            let t = text.split_whitespace().collect::<Vec<_>>().join(" ");
            let t = decode_entities(t.trim_matches(['|', ' ']));
            // die Fußzeile des eigenen Exports gehört zu keinem Punkt
            if !t.trim().is_empty() && !crate::office::NAMES[6].contains(&t.as_str()) {
                out.push_str(&format!("{NOTE}{t}\n"));
            }
        }
        if let Some(p) = prefix.take() {
            // Notizen behalten ihre Zeilen, alles andere ist eine Zeile
            if p == NOTE {
                decode_entities(text.trim()).lines().for_each(|l| out.push_str(&format!("{p}{}\n", l.trim_end())));
            } else {
                // Tags und Aufgabe stehen im eigenen Export hinter dem Text
                let mut parts = text.split(EXTRA);
                let t = decode_entities(&parts.next().unwrap_or_default().split_whitespace().collect::<Vec<_>>().join(" "));
                if !t.is_empty() {
                    // Sternchen und Klammern sind hier Text, keine Auszeichnung
                    let t = crate::export::md_escape(&t);
                    out.push_str(&match link.filter(|l| !l.contains(['<', '>', '\n'])) {
                        Some(l) => format!("{p}[{t}](<{l}>)\n"),
                        None => format!("{p}{t}\n"),
                    });
                    let mut tags = Vec::new();
                    for x in parts {
                        let x = decode_entities(&x.split_whitespace().collect::<Vec<_>>().join(" "));
                        match x.strip_prefix(EXTRA_TAG) {
                            Some(tag) => tags.push(tag.to_string()),
                            None => x.split(" · ").for_each(|l| {
                                // Bezeichnungen stehen im Export in der Sprache der Oberfläche
                                let own = l.split_once(": ").and_then(|(k, v)| Some(format!("{}: {v}", crate::office::known(k)?)));
                                out.push_str(&format!("{NOTE}{}\n", own.as_deref().unwrap_or(l)));
                            }),
                        }
                    }
                    if !tags.is_empty() {
                        out.push_str(&format!("{NOTE}{}: {}\n", crate::model::TAGS, tags.join(", ")));
                    }
                }
            }
        }
        pictures.take().iter().for_each(|p| out.push_str(&format!("![]({p})\n")));
        text.clear();
    };
    while i < b.len() {
        if b[i] == b'<' {
            if lower[i..].starts_with("<!--") {
                i = lower[i..].find("-->").map_or(b.len(), |e| i + e + 3);
                continue;
            }
            // abgeschnittene Datei: das letzte Tag hat kein Ende
            let (end, tag) = lower[i..].find('>').map_or((b.len(), &lower[i + 1..]), |e| (i + e + 1, &lower[i + 1..i + e]));
            let name: String = tag.trim_start_matches('/').chars().take_while(|c| c.is_ascii_alphanumeric()).collect();
            let closing = tag.starts_with('/');
            if matches!(name.as_str(), "script" | "style" | "title" | "template" | "noscript") {
                if !closing {
                    let close = format!("</{name}");
                    i = lower[end..].find(&close).map_or(b.len(), |e| end + e);
                    continue;
                }
            } else if name == "table" && !closing && data_table(&html[i..], &lower[i..]).is_some() {
                flush(&mut out, &mut prefix, &mut text);
                let (rows, len) = data_table(&html[i..], &lower[i..]).unwrap_or_default();
                out.push('\n');
                for (n, row) in rows.iter().enumerate() {
                    out.push_str(&format!("|{}\n", row.iter().map(|c| format!(" {} |", crate::export::md_cell(c))).collect::<String>()));
                    if n == 0 {
                        out.push_str(&format!("|{}\n", "---|".repeat(row.len())));
                    }
                }
                out.push('\n');
                i += len;
                continue;
            } else if name.starts_with('h') && depth_list > 0 && prefix.as_deref().is_some_and(|p| p.ends_with("- ")) {
                // Überschrift im Listenpunkt, etwa ein Ordner der Lesezeichen: Text des Punkts
            } else if let Some(level) = name.strip_prefix('h').and_then(|l| l.parse::<usize>().ok()).filter(|l| (1..=6).contains(l)) {
                flush(&mut out, &mut prefix, &mut text);
                if !closing {
                    prefix = Some(format!("{} ", "#".repeat(level)));
                }
            } else if matches!(name.as_str(), "ul" | "ol" | "dl") {
                flush(&mut out, &mut prefix, &mut text);
                depth_list = if closing { depth_list.saturating_sub(1) } else { depth_list + 1 };
            } else if matches!(name.as_str(), "li" | "dt") {
                flush(&mut out, &mut prefix, &mut text);
                if !closing {
                    prefix = Some(format!("{}- ", "  ".repeat(depth_details + depth_list.saturating_sub(1))));
                }
            } else if name == "a" && !closing {
                if prefix.is_some() && text.trim().is_empty() {
                    let target = tag_value(&html[i..end], "href").map(decode_entities);
                    *link.borrow_mut() = target.filter(|l| crate::export::safe_link(l).is_some());
                }
            } else if name == "img" {
                let source = tag_value(&html[i..end], "src").filter(|s| s.starts_with("data:image/") && !s.contains([')', '\n']));
                pictures.borrow_mut().extend(source.map(String::from));
            } else if name == "div" && tag.contains("class=\"leaf\"") && !tag.contains(" title=") {
                flush(&mut out, &mut prefix, &mut text);
                prefix = Some(format!("{}- ", "  ".repeat(depth_details + depth_list)));
            } else if name == "div" && tag.contains("class=\"leaf\"") {
                // so schreibt der eigene Export eine Formel, lesbar und im Titel als TeX
                flush(&mut out, &mut prefix, &mut text);
                if let Some(f) = tag_value(&html[i..end], "title").map(decode_entities).filter(|f| !f.contains('\n')) {
                    out.push_str(&format!("${}$\n", f.replace('$', "\\$")));
                }
                i = lower[end..].find("</div").map_or(b.len(), |e| end + e);
                continue;
            } else if name == "details" {
                flush(&mut out, &mut prefix, &mut text);
                depth_details = if closing { depth_details.saturating_sub(1) } else { depth_details + 1 };
            } else if name == "summary" {
                flush(&mut out, &mut prefix, &mut text);
                if !closing {
                    prefix = Some(format!("{}- ", "  ".repeat(depth_details.saturating_sub(1) + depth_list)));
                }
            } else if tag.contains("class=\"note\"") {
                flush(&mut out, &mut prefix, &mut text);
                prefix = Some(NOTE.into());
                // „<b>Comment:</b> …“ aus dem eigenen Export
                if let Some((k, _)) = html[end..].strip_prefix("<b>").and_then(|t| t.split_once(":</b>")) {
                    if let Some(own) = crate::office::known(k) {
                        text.push_str(&format!("{own}:"));
                        i = end + "<b>:</b>".len() + k.len();
                        continue;
                    }
                }
            } else if name == "span" && (tag.contains("\"tag\"") || tag.contains("\"task\"")) {
                // in einem Punkt eine eigene Angabe, sonst nur ein Wort
                if prefix.as_deref().is_some_and(|p| p != NOTE) && !closing {
                    text.push(EXTRA);
                    text.extend(tag.contains("\"tag\"").then_some(EXTRA_TAG));
                } else {
                    text.push(' ');
                }
            } else if matches!(name.as_str(), "p" | "div" | "tr" | "table" | "blockquote" | "pre" | "section" | "article" | "dd") {
                // „<li><p>Text</p></li>“: solange noch nichts dasteht, gehört der Absatz zum Punkt
                if !text.trim().is_empty() {
                    flush(&mut out, &mut prefix, &mut text);
                }
            } else if name == "br" {
                text.push(' ');
            } else if matches!(name.as_str(), "td" | "th") && !closing && !text.trim().is_empty() {
                text.push_str(" | ");
            }
            i = end;
        } else {
            let next = lower[i..].find('<').map_or(b.len(), |e| i + e);
            text.push_str(&html[i..next]);
            i = next;
        }
    }
    flush(&mut out, &mut prefix, &mut text);
    crate::import::markdown(&out, title)
}

pub(crate) fn decode_entities(t: &str) -> String {
    let mut out = String::with_capacity(t.len());
    let mut rest = t;
    while let Some(a) = rest.find('&') {
        out.push_str(&rest[..a]);
        rest = &rest[a..];
        // ein Zeichen wird nur einmal ersetzt: „&amp;lt;“ ist der Text „&lt;“
        match rest.char_indices().take(12).find(|(_, c)| *c == ';').and_then(|(e, _)| Some((e, entity(&rest[1..e])?))) {
            Some((e, c)) => {
                out.push(c);
                rest = &rest[e + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// Zeichen zu einem HTML-Kürzel ohne `&` und `;`.
fn entity(name: &str) -> Option<char> {
    if let Some(code) = name.strip_prefix('#') {
        let n = match code.strip_prefix(['x', 'X']) {
            Some(h) => u32::from_str_radix(h, 16),
            None => code.parse(),
        };
        return n.ok().and_then(char::from_u32);
    }
    const NAMES: &[(&str, char)] = &[
        ("amp", '&'), ("lt", '<'), ("gt", '>'), ("quot", '"'), ("apos", '\''), ("nbsp", ' '),
        ("auml", 'ä'), ("ouml", 'ö'), ("uuml", 'ü'), ("Auml", 'Ä'), ("Ouml", 'Ö'), ("Uuml", 'Ü'), ("szlig", 'ß'),
        ("eacute", 'é'), ("egrave", 'è'), ("ecirc", 'ê'), ("agrave", 'à'), ("aacute", 'á'), ("acirc", 'â'), ("ccedil", 'ç'),
        ("iacute", 'í'), ("oacute", 'ó'), ("ocirc", 'ô'), ("uacute", 'ú'), ("ugrave", 'ù'), ("ntilde", 'ñ'), ("atilde", 'ã'), ("otilde", 'õ'),
        ("ndash", '–'), ("mdash", '—'), ("hellip", '…'), ("bdquo", '„'), ("ldquo", '“'), ("rdquo", '”'), ("lsquo", '‘'), ("rsquo", '’'),
        ("sbquo", '‚'), ("laquo", '«'), ("raquo", '»'), ("bull", '•'), ("middot", '·'), ("deg", '°'), ("sect", '§'), ("euro", '€'),
        ("copy", '©'), ("reg", '®'), ("trade", '™'), ("times", '×'), ("rarr", '→'), ("larr", '←'),
    ];
    NAMES.iter().find(|(n, _)| *n == name).map(|(_, c)| *c)
}
