//! Lesen und Schreiben des FreeMind-/Freeplane-Formats (.mm).

use crate::model::{Map, Node, NodeId, Side};
use quick_xml::events::{BytesStart, Event};
use quick_xml::Reader;

#[derive(Debug)]
pub struct MmError(pub String);

impl std::fmt::Display for MmError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

const KNOWN: &[&str] = &[
    "TEXT", "POSITION", "FOLDED", "COLOR", "BACKGROUND_COLOR", "LINK", "ID", "FREE", "HGAP_QUANTITY",
    "VSHIFT_QUANTITY", "MINDFREI_SUMMARY", "MINDFREI_STYLE", "MINDFREI_CALLOUT", "MINDFREI_ALIGN", "MINDFREI_BEND",
];

/// Ziehpunkte einer gebogenen Linie als „x1;y1;x2;y2“.
fn encode_bend(b: [(f32, f32); 2]) -> String {
    format!("{:.1};{:.1};{:.1};{:.1}", b[0].0, b[0].1, b[1].0, b[1].1)
}

fn decode_bend(s: &str) -> Option<[(f32, f32); 2]> {
    let v: Vec<f32> = s.split(';').filter(|x| !x.trim().is_empty()).map(|x| x.trim().parse::<f32>().ok().filter(|f| f.is_finite() && f.abs() < 1.0e6)).collect::<Option<_>>()?;
    match v.as_slice() {
        [a, b, c, d] => Some([(*a, *b), (*c, *d)]),
        _ => None,
    }
}

/// Lesehilfe für Dateien aus Versionen vor dem Namen Mindfrei: dort hießen die eigenen
/// Attribute `PJMIND_…` und weitere Seiten `<pjmind_page>`. Sie werden beim Lesen auf die
/// heutigen Namen abgebildet; gespeichert wird nur noch unter `MINDFREI_…`/`<mindfrei_page>`.
const LEGACY_ATTR: &str = "PJMIND_";
const LEGACY_PAGE: &str = "pjmind_page";

fn current_key(k: String) -> String {
    match k.strip_prefix(LEGACY_ATTR) {
        Some(rest) => format!("MINDFREI_{rest}"),
        None => k,
    }
}

fn current_pages(xml: &str) -> std::borrow::Cow<'_, str> {
    if xml.contains(LEGACY_PAGE) {
        xml.replace(&format!("<{LEGACY_PAGE}"), "<mindfrei_page").replace(&format!("</{LEGACY_PAGE}>"), "</mindfrei_page>").into()
    } else {
        xml.into()
    }
}

fn attrs(e: &BytesStart) -> Vec<(String, String)> {
    e.attributes()
        .flatten()
        .map(|a| {
            let k = current_key(a.key.as_ref().to_string());
            let raw = a.value.to_string();
            (k, unescape(&raw))
        })
        .collect()
}

/// Entschlüsselt XML-Entitäten inklusive numerischer Zeichenreferenzen.
pub fn unescape(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        // Entitäten sind kurz: nur in den nächsten Zeichen nach „;“ suchen (sonst quadratische Laufzeit)
        let window = rest.get(..rest.len().min(16)).unwrap_or(rest);
        if let Some(j) = window.find(';') {
            let ent = &rest[1..j];
            if let Some(c) = entity(ent) {
                out.push_str(&c);
                rest = &rest[j + 1..];
                continue;
            }
        }
        out.push('&');
        rest = &rest[1..];
    }
    out.push_str(rest);
    out
}

fn entity(ent: &str) -> Option<String> {
    Some(match ent {
        "amp" => "&".into(),
        "lt" => "<".into(),
        "gt" => ">".into(),
        "quot" => "\"".into(),
        "apos" => "'".into(),
        "nbsp" => "\u{a0}".into(),
        _ if ent.starts_with("#x") || ent.starts_with("#X") => {
            char::from_u32(u32::from_str_radix(&ent[2..], 16).ok()?)?.to_string()
        }
        _ if ent.starts_with('#') => char::from_u32(ent[1..].parse().ok()?)?.to_string(),
        _ => return None,
    })
}

pub fn escape(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => o.push_str("&amp;"),
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '"' => o.push_str("&quot;"),
            '\n' | '\u{b}' | '\u{c}' => o.push_str("&#xa;"),
            '\t' => o.push_str("&#x9;"),
            '\r' => {}
            c if (c as u32) < 0x20 => {}
            c => o.push(c),
        }
    }
    o
}

fn apply_node_attrs(n: &mut Node, list: Vec<(String, String)>) {
    for (k, v) in list {
        match k.as_str() {
            "TEXT" => n.text = v,
            "POSITION" => n.side = if v == "left" { Side::Left } else { Side::Right },
            "FOLDED" => n.folded = v == "true",
            "BACKGROUND_COLOR" => n.background = Some(v),
            // „Keine Farbe“ in eigenen Attributen, damit andere Programme keinen ungültigen Farbwert sehen
            "MINDFREI_BACKGROUND" if crate::theme::is_no_color(Some(&v)) => n.background = Some(crate::theme::NO_COLOR.into()),
            "MINDFREI_BRANCH" if crate::theme::is_no_color(Some(&v)) => n.color = Some(crate::theme::NO_COLOR.into()),
            "LINK" => n.link = Some(v),
            "ID" => n.uid = v,
            "FREE" if v == "true" => n.free = Some(n.free.unwrap_or((0.0, 0.0))),
            "HGAP_QUANTITY" | "VSHIFT_QUANTITY" => {
                let num: f32 = v.trim_end_matches("pt").trim().parse().ok().filter(|x: &f32| x.is_finite()).unwrap_or(0.0);
                let mut f = n.free.unwrap_or((0.0, 0.0));
                if k == "HGAP_QUANTITY" {
                    f.0 = num;
                } else {
                    f.1 = num;
                }
                // erst mit FREE wirklich frei; vorerst merken
                n.extra_attrs.push((format!("__{k}"), num.to_string()));
                let _ = f;
            }
            "MINDFREI_SUMMARY" => n.summary = Some(v),
            "MINDFREI_STYLE" => n.extra_attrs.push((k, v)),
            "COLOR" => n.text_color = Some(v),
            "MINDFREI_CALLOUT" => n.callout = Some(v),
            "MINDFREI_FORMULA" => n.formula = Some(v).filter(|f| !f.trim().is_empty()),
            "MINDFREI_TABLE" => n.table = crate::model::decode_table(&v),
            "MINDFREI_BEND" => n.bend = decode_bend(&v),
            "MINDFREI_ALIGN" => n.align = Some(v.to_lowercase()).filter(|a| matches!(a.as_str(), "left" | "center" | "right")),
            _ if KNOWN.contains(&k.as_str()) => {}
            _ => n.extra_attrs.push((k, v)),
        }
    }
}

/// Wandelt HTML-Inhalt einer Notiz grob in Text um.
fn html_to_text(html: &str) -> String {
    let mut out = String::new();
    let mut in_tag = false;
    let mut tag = String::new();
    // Zeilenumbrüche im HTML sind nur Formatierung: samt folgender Einrückung überspringen
    let mut skip_ws = false;
    for c in html.chars() {
        if skip_ws && !in_tag && (c == ' ' || c == '\t' || c == '\n' || c == '\r') {
            continue;
        }
        skip_ws = false;
        match c {
            '\n' | '\r' if !in_tag => skip_ws = true,
            '<' => {
                in_tag = true;
                tag.clear();
            }
            '>' => {
                in_tag = false;
                let t = tag.to_lowercase();
                if t.starts_with("/p") || t.starts_with("br") || t.starts_with("/li") || t.starts_with("/div") {
                    out.push('\n');
                }
            }
            _ if in_tag => tag.push(c),
            _ => out.push(c),
        }
    }
    let text = unescape(&out);
    // Leerzeilen und Einrückung innerhalb der Notiz bleiben erhalten, nur Ränder fallen weg
    let lines: Vec<&str> = text.lines().map(|l| l.trim_end()).collect();
    let first = lines.iter().position(|l| !l.trim().is_empty()).unwrap_or(lines.len());
    let last = lines.iter().rposition(|l| !l.trim().is_empty()).map_or(first, |i| i + 1);
    lines[first..last.max(first)].join("\n")
}

/// Beziehung beim Lesen: Quelle, Ziel-Kennung, Beschriftung, Farbe, Biegung, Aussehen.
type PendingArrow = (NodeId, String, String, Option<String>, Option<[(f32, f32); 2]>, Option<String>);

pub fn parse(xml: &str) -> Result<Map, MmError> {
    // weitere Seiten herauslösen und einzeln lesen
    const OPEN: &str = "<mindfrei_page";
    const CLOSE: &str = "</mindfrei_page>";
    let xml = &*current_pages(xml);
    if !xml.contains(OPEN) {
        let mut m = parse_page(xml)?;
        // Seitenindex aus der Datei ohne weitere Seiten ist bedeutungslos
        m.page_index = 0;
        return Ok(m);
    }
    let mut main = String::with_capacity(xml.len());
    let mut pages = Vec::new();
    let mut rest = xml;
    while let Some(a) = rest.find(OPEN) {
        main.push_str(&rest[..a]);
        let after = &rest[a..];
        let Some(end) = after.find(CLOSE) else {
            return Err(MmError("Eine Seite der Datei ist unvollständig.".into()));
        };
        let Some(gt) = after[..end].find('>') else {
            return Err(MmError("Eine Seite der Datei ist beschädigt.".into()));
        };
        let head = &after[..gt + 1];
        let title = head.split("TITLE=\"").nth(1).and_then(|t| t.split('"').next()).map(unescape).unwrap_or_default();
        let inner = &after[gt + 1..end];
        let mut pm = parse_page(&format!("<map>{inner}</map>"))?;
        pm.pages.clear();
        pages.push(crate::model::Page { title, map: pm });
        rest = &after[end + CLOSE.len()..];
    }
    main.push_str(rest);
    let mut m = parse_page(&main)?;
    m.page_index = m.page_index.min(pages.len());
    m.pages = pages;
    Ok(m)
}

fn parse_page(xml: &str) -> Result<Map, MmError> {
    let mut reader = Reader::from_str(xml);
    let mut map = Map { nodes: Vec::new(), root: 0, arrows: Vec::new(), style: Default::default(), page_title: String::new(), pages: Vec::new(), page_index: 0 };
    // Beziehungen: (Quelle, Ziel-ID, Beschriftung, Farbe)
    #[allow(clippy::type_complexity)]
    let mut pending_arrows: Vec<PendingArrow> = Vec::new();
    let mut stack: Vec<NodeId> = Vec::new();
    // Für richcontent: Rohtext sammeln
    let mut rich: Option<(String, usize, String)> = None; // (TYPE, depth, html)
    let mut rich_depth = 0usize;
    // unbekannte Container (Stilvorlagen, hook, properties …) roh übernehmen
    let mut skip: Option<(usize, usize, Option<NodeId>)> = None; // (Start-Byte, Tiefe, Besitzer)
    let mut saw_position = false;
    let mut skip_discard = false;
    let mut map_raw: Vec<String> = Vec::new();

    loop {
        let before = reader.buffer_position() as usize;
        let ev = reader.read_event().map_err(|e| MmError(format!("XML-Fehler: {e}")))?;
        if let Some((start, depth, owner)) = skip.as_mut() {
            match &ev {
                Event::Start(_) => *depth += 1,
                Event::End(_) if *depth > 0 => *depth -= 1,
                Event::End(_) => {
                    let end = reader.buffer_position() as usize;
                    let raw = xml.get(*start..end).unwrap_or("").to_string();
                    if !std::mem::take(&mut skip_discard) {
                        match owner.and_then(|o| map.nodes.get_mut(o)) {
                            Some(n) => n.raw_xml.push(raw),
                            None => map_raw.push(raw),
                        }
                    }
                    skip = None;
                }
                Event::Eof => return Err(MmError("Die Datei ist unvollständig (abgeschnitten) – bitte eine Sicherung öffnen.".into())),
                _ => {}
            }
            continue;
        }
        if let Some((_, _, buf)) = rich.as_mut() {
            match &ev {
                Event::Start(e) => {
                    rich_depth += 1;
                    buf.push('<');
                    buf.push_str(e.name().as_ref());
                    buf.push('>');
                    continue;
                }
                Event::Empty(e) => {
                    buf.push('<');
                    buf.push_str(e.name().as_ref());
                    buf.push_str("/>");
                    continue;
                }
                Event::Text(t) => {
                    buf.push_str(t.as_ref());
                    continue;
                }
                Event::End(e) => {
                    if e.name().as_ref() == "richcontent" && rich_depth == 0 {
                        let (kind, _, html) = rich.take().unwrap();
                        if let Some(&cur) = stack.last() {
                            let text = html_to_text(&html);
                            match kind.as_str() {
                                "NODE" => {
                                    if map.nodes[cur].text.is_empty() {
                                        map.nodes[cur].text = text;
                                    }
                                }
                                _ => {
                                    let n = &mut map.nodes[cur].note;
                                    if !n.is_empty() {
                                        n.push('\n');
                                    }
                                    n.push_str(&text);
                                }
                            }
                        }
                        continue;
                    }
                    rich_depth = rich_depth.saturating_sub(1);
                    buf.push_str("</");
                    buf.push_str(e.name().as_ref());
                    buf.push('>');
                    continue;
                }
                Event::Eof => return Err(MmError("Die Datei ist unvollständig (abgeschnitten) – bitte eine Sicherung öffnen.".into())),
                _ => {
                    // Entitätsreferenzen u. Ä. als Text übernehmen
                    if let Event::GeneralRef(r) = &ev {
                        buf.push('&');
                        buf.push_str(r.as_ref());
                        buf.push(';');
                    }
                    continue;
                }
            }
        }

        match ev {
            Event::Start(ref e) | Event::Empty(ref e) => {
                let empty = matches!(ev, Event::Empty(_));
                let name = e.name();
                match name.as_ref() {
                    "node" => {
                        let mut n = Node::new("");
                        let a = attrs(e);
                        if stack.len() == 1 && a.iter().any(|(k, _)| k == "POSITION") {
                            saw_position = true;
                        }
                        apply_node_attrs(&mut n, a);
                        let id = map.nodes.len();
                        if let Some(&p) = stack.last() {
                            n.parent = Some(p);
                            map.nodes.push(n);
                            map.nodes[p].children.push(id);
                        } else if map.nodes.is_empty() {
                            map.nodes.push(n);
                            map.root = id;
                        } else {
                            // weitere Wurzeln: als freies Thema neben die erste
                            n.parent = Some(map.root);
                            let k = map.nodes[map.root].children.iter().filter(|&&c| map.nodes[c].free.is_some()).count() as f32;
                            n.free = Some((0.0, 360.0 + 240.0 * k));
                            map.nodes.push(n);
                            map.nodes[map.root].children.push(id);
                        }
                        if !empty {
                            stack.push(id);
                        }
                    }
                    "edge" => {
                        if let Some(&cur) = stack.last() {
                            for (k, v) in attrs(e) {
                                if k == "COLOR" {
                                    map.nodes[cur].color = Some(v);
                                } else {
                                    map.nodes[cur].extra_attrs.push((format!("edge:{k}"), v));
                                }
                            }
                        }
                    }
                    "font" => {
                        if let Some(&cur) = stack.last() {
                            for (k, v) in attrs(e) {
                                match k.as_str() {
                                    "BOLD" if v == "true" => map.nodes[cur].bold = true,
                                    "ITALIC" if v == "true" => map.nodes[cur].italic = true,
                                    "NAME" if !v.is_empty() => map.nodes[cur].font = Some(v),
                                    "UNDERLINE" | "UNDERLINED" if v == "true" => map.nodes[cur].underline = true,
                                    "STRIKETHROUGH" if v == "true" => map.nodes[cur].strike = true,
                                    "SIZE" if cur != map.root => {
                                        if let Ok(sz) = v.parse::<f32>() {
                                            // Freeplane-Standard 12 pt → Faktor
                                            if (sz - 12.0).abs() > 0.5 {
                                                map.nodes[cur].font_scale = Some((sz / 12.0).clamp(crate::model::FONT_SCALE_MIN, crate::model::FONT_SCALE_MAX));
                                            }
                                        }
                                    }
                                    "MINDFREI_SCALE" => {
                                        if let Ok(f) = v.parse::<f32>() {
                                            map.nodes[cur].font_scale = ((f - 1.0).abs() > 0.001).then_some(f.clamp(crate::model::FONT_SCALE_MIN, crate::model::FONT_SCALE_MAX));
                                        }
                                    }
                                    _ => {}
                                }
                            }
                        }
                    }
                    "hook" => {
                        let a = attrs(e);
                        if a.iter().any(|(k, v)| k == "NAME" && v == "ExternalObject") {
                            if let Some(&cur) = stack.last() {
                                if let Some((_, uri)) = a.iter().find(|(k, _)| k == "URI") {
                                    map.nodes[cur].image = Some(uri.trim_start_matches("file:").to_string());
                                }
                            }
                            if !empty {
                                skip = Some((before, 0, None));
                                // Inhalt eines Bild-Hooks verwerfen
                                skip_discard = true;
                            }
                        } else if empty {
                            let raw = xml.get(before..reader.buffer_position() as usize).unwrap_or("").to_string();
                            let owner = stack.last().copied().unwrap_or(map.root);
                            if let Some(n) = map.nodes.get_mut(owner) {
                                n.raw_xml.push(raw);
                            }
                        } else {
                            skip = Some((before, 0, stack.last().copied()));
                        }
                    }
                    "arrowlink" => {
                        if let Some(&cur) = stack.last() {
                            let a = attrs(e);
                            let get = |k: &str| a.iter().find(|(x, _)| x == k).map(|(_, v)| v.clone());
                            if let Some(dest) = get("DESTINATION") {
                                let label = get("MIDDLE_LABEL").or_else(|| get("SOURCE_LABEL")).unwrap_or_default();
                                let look = get("MINDFREI_LOOK").or_else(|| crate::look::from_freeplane(get("SHAPE").as_deref(), get("DASH").as_deref(), get("WIDTH").as_deref(), get("STARTARROW").as_deref(), get("ENDARROW").as_deref()));
                                pending_arrows.push((cur, dest, label, get("COLOR"), get("MINDFREI_BEND").and_then(|b| decode_bend(&b)), look));
                            }
                        }
                    }
                    "cloud" => {
                        if let Some(&cur) = stack.last() {
                            let c = attrs(e).into_iter().find(|(k, _)| k == "COLOR").map(|(_, v)| v);
                            map.nodes[cur].boundary = Some(c.unwrap_or_else(|| "#d8e7f8".into()));
                        }
                    }
                    "attribute" => {
                        if let Some(&cur) = stack.last() {
                            let a = attrs(e);
                            let name = a.iter().find(|(k, _)| k == "NAME").map(|(_, v)| v.clone());
                            let value = a.iter().find(|(k, _)| k == "VALUE").map(|(_, v)| v.clone()).unwrap_or_default();
                            if let Some(name) = name {
                                map.nodes[cur].attributes.push((name, value));
                            }
                        }
                    }
                    "icon" => {
                        if let Some(&cur) = stack.last() {
                            for (k, v) in attrs(e) {
                                if k == "BUILTIN" {
                                    map.nodes[cur].icons.push(v);
                                }
                            }
                        }
                    }
                    "richcontent" => {
                        let kind = attrs(e)
                            .into_iter()
                            .find(|(k, _)| k == "TYPE")
                            .map(|(_, v)| v)
                            .unwrap_or_else(|| "NOTE".into());
                        if kind == "DETAILS" && !empty {
                            skip = Some((before, 0, stack.last().copied()));
                        } else if !empty {
                            rich = Some((kind, 0, String::new()));
                            rich_depth = 0;
                        }
                    }
                    "map" => {}
                    // alles Unbekannte (map_styles, properties, attribute_registry, text, …) roh behalten
                    _ => {
                        if empty {
                            let raw = xml.get(before..reader.buffer_position() as usize).unwrap_or("").to_string();
                            let owner = stack.last().copied().unwrap_or(usize::MAX);
                            if let Some(n) = map.nodes.get_mut(owner) {
                                n.raw_xml.push(raw);
                            } else {
                                map_raw.push(raw);
                            }
                        } else {
                            skip = Some((before, 0, stack.last().copied()));
                        }
                    }
                }
            }
            Event::End(ref e) => {
                if e.name().as_ref() == "node" {
                    stack.pop();
                }
            }
            Event::Eof => {
                if !stack.is_empty() {
                    return Err(MmError("Die Datei ist unvollständig (abgeschnitten) – bitte eine Sicherung öffnen.".into()));
                }
                break;
            }
            _ => {}
        }
    }

    if map.nodes.is_empty() {
        return Err(MmError("Die Datei enthält keine Knoten.".into()));
    }
    // Freie Themen: Abstand aus HGAP/VSHIFT übernehmen; Map-Stil vom zentralen Thema
    for n in map.nodes.iter_mut() {
        let hv = n.extra_attrs.iter().find(|(k, _)| k == "__HGAP_QUANTITY").and_then(|(_, v)| v.parse::<f32>().ok());
        let vv = n.extra_attrs.iter().find(|(k, _)| k == "__VSHIFT_QUANTITY").and_then(|(_, v)| v.parse::<f32>().ok());
        let (h, v) = (hv.unwrap_or(0.0), vv.unwrap_or(0.0));
        if let Some((fx, fy)) = n.free {
            // ohne Angaben in der Datei bleibt die beim Lesen gesetzte Lage (z. B. zweite Wurzel)
            n.free = Some((hv.unwrap_or(fx), vv.unwrap_or(fy)));
            n.extra_attrs.retain(|(k, _)| !k.starts_with("__"));
        } else {
            // nicht freie Punkte: Freeplane-Verschiebung = freie Lage im Layout
            if h != 0.0 || v != 0.0 {
                n.offset = Some((h, v));
            }
            n.extra_attrs.retain(|(k, _)| !k.starts_with("__"));
        }
    }
    let root = map.root;
    // frei liegen nur Hauptthemen; tiefer liegende „freie“ Punkte (z. B. aus Freeplane) als Verschiebung behandeln
    for n in map.nodes.iter_mut() {
        if n.parent.is_some_and(|p| p != root) {
            if let Some(f) = n.free.take() {
                n.offset = Some(f).filter(|&(x, y)| x != 0.0 || y != 0.0);
            }
        }
    }
    if let Some(pos) = map.nodes[root].extra_attrs.iter().position(|(k, _)| k == "MINDFREI_STYLE") {
        let (_, v) = map.nodes[root].extra_attrs.remove(pos);
        map.style = crate::model::MapStyle::decode(&v);
    }
    if let Some(pos) = map.nodes[root].extra_attrs.iter().position(|(k, _)| k == "MINDFREI_PAGE") {
        map.page_title = map.nodes[root].extra_attrs.remove(pos).1;
    }
    if let Some(pos) = map.nodes[root].extra_attrs.iter().position(|(k, _)| k == "MINDFREI_PAGE_INDEX") {
        map.page_index = map.nodes[root].extra_attrs.remove(pos).1.parse().unwrap_or(0);
    }
    // Elemente außerhalb des zentralen Themas (z. B. Stilvorlagen vor dem ersten Knoten) beim Wurzelknoten merken
    if !map_raw.is_empty() {
        let r = map.root;
        let mut raw = map_raw;
        raw.append(&mut map.nodes[r].raw_xml);
        map.nodes[r].raw_xml = raw;
    }
    map.check_depth().map_err(MmError)?;
    // eingeklapptes zentrales Thema ergibt keinen Sinn
    let r = map.root;
    map.nodes[r].folded = false;
    for (from, dest, label, color, bend, look) in pending_arrows {
        if let Some(to) = map.nodes.iter().position(|n| n.uid == dest) {
            map.arrows.push(crate::model::Arrow { from, to, label, color, bend, look });
        }
    }
    // Seiten der Hauptäste: fehlt POSITION, abwechselnd verteilen
    let root = map.root;
    let kids = map.nodes[root].children.clone();
    if !saw_position {
        for (i, &k) in kids.iter().enumerate() {
            map.nodes[k].side = if i % 2 == 0 { Side::Right } else { Side::Left };
        }
    }
    Ok(map)
}

pub fn write(map: &Map) -> String {
    // Kennungen für alle Punkte, auf die Beziehungen zeigen
    let mut map = map.clone();
    for a in map.arrows.clone() {
        map.ensure_uid(a.to);
        map.ensure_uid(a.from);
    }
    let map = &map;
    let mut s = String::from("<map version=\"freeplane 1.9.13\">\n");
    s.push_str("<!--Erstellt mit Mindfrei. Zum Ansehen in Freeplane oder Mindfrei öffnen.-->\n");
    write_node(map, map.root, 0, &mut s);
    // weitere Seiten: eigene Bäume in einem Element, das Freeplane überspringt
    for p in &map.pages {
        let mut pm = p.map.clone();
        pm.pages.clear();
        for a in pm.arrows.clone() {
            pm.ensure_uid(a.to);
            pm.ensure_uid(a.from);
        }
        s.push_str(&format!("<mindfrei_page TITLE=\"{}\">\n", escape(&p.title)));
        write_node(&pm, pm.root, 0, &mut s);
        s.push_str("</mindfrei_page>\n");
    }
    s.push_str("</map>\n");
    s
}

fn write_node(map: &Map, id: NodeId, depth: usize, s: &mut String) {
    let n = &map.nodes[id];
    let ind = "  ".repeat(depth);
    s.push_str(&ind);
    s.push_str("<node TEXT=\"");
    s.push_str(&escape(&n.text));
    s.push('"');
    if !n.uid.is_empty() {
        s.push_str(&format!(" ID=\"{}\"", escape(&n.uid)));
    }
    if depth == 1 {
        s.push_str(if n.side == Side::Left { " POSITION=\"left\"" } else { " POSITION=\"right\"" });
    }
    if let Some((x, y)) = n.free {
        s.push_str(&format!(" FREE=\"true\" HGAP_QUANTITY=\"{x:.1} pt\" VSHIFT_QUANTITY=\"{y:.1} pt\""));
    }
    if let (None, Some((x, y))) = (n.free, n.offset) {
        s.push_str(&format!(" HGAP_QUANTITY=\"{x:.1} pt\" VSHIFT_QUANTITY=\"{y:.1} pt\""));
    }
    if let Some(b) = n.bend {
        s.push_str(&format!(" MINDFREI_BEND=\"{}\"", encode_bend(b)));
    }
    if let Some(sm) = &n.summary {
        s.push_str(&format!(" MINDFREI_SUMMARY=\"{}\"", escape(sm)));
    }
    if let Some(c) = &n.callout {
        s.push_str(&format!(" MINDFREI_CALLOUT=\"{}\"", escape(c)));
    }
    if let Some(a) = &n.align {
        s.push_str(&format!(" MINDFREI_ALIGN=\"{}\"", escape(a)));
    }
    if let Some(f) = &n.formula {
        s.push_str(&format!(" MINDFREI_FORMULA=\"{}\"", escape(f)));
    }
    if let Some(t) = &n.table {
        s.push_str(&format!(" MINDFREI_TABLE=\"{}\"", escape(&crate::model::encode_table(t))));
    }
    if depth == 0 && (!map.page_title.is_empty() || !map.pages.is_empty()) {
        s.push_str(&format!(" MINDFREI_PAGE=\"{}\"", escape(&map.page_title)));
        if map.page_index > 0 {
            s.push_str(&format!(" MINDFREI_PAGE_INDEX=\"{}\"", map.page_index));
        }
    }
    if let Some(c) = &n.text_color {
        s.push_str(&format!(" COLOR=\"{}\"", escape(c)));
    }
    if depth == 0 && map.style != crate::model::MapStyle::default() {
        s.push_str(&format!(" MINDFREI_STYLE=\"{}\"", escape(&map.style.encode())));
    }
    if n.folded && !n.children.is_empty() {
        s.push_str(" FOLDED=\"true\"");
    }
    if crate::theme::is_no_color(n.background.as_deref()) {
        s.push_str(" MINDFREI_BACKGROUND=\"none\"");
    } else if let Some(b) = &n.background {
        s.push_str(&format!(" BACKGROUND_COLOR=\"{}\"", escape(b)));
    }
    if crate::theme::is_no_color(n.color.as_deref()) {
        s.push_str(" MINDFREI_BRANCH=\"none\"");
    }
    if let Some(l) = &n.link {
        s.push_str(&format!(" LINK=\"{}\"", escape(l)));
    }
    for (k, v) in &n.extra_attrs {
        if k == "COLOR" || k == "POSITION" || k.contains(':') {
            continue;
        }
        s.push_str(&format!(" {}=\"{}\"", k, escape(v)));
    }
    s.push_str(">\n");
    let edge_extra: Vec<_> = n.extra_attrs.iter().filter_map(|(k, v)| k.strip_prefix("edge:").map(|k| (k, v))).collect();
    let edge_color = n.color.as_deref().filter(|c| !crate::theme::is_no_color(Some(c)));
    if edge_color.is_some() || !edge_extra.is_empty() {
        s.push_str(&format!("{ind}  <edge"));
        if let Some(c) = edge_color {
            s.push_str(&format!(" COLOR=\"{}\"", escape(c)));
        }
        for (k, v) in edge_extra {
            s.push_str(&format!(" {k}=\"{}\"", escape(v)));
        }
        s.push_str("/>\n");
    }
    if n.bold || n.italic || n.font_scale.is_some() || n.font.is_some() || n.underline || n.strike {
        s.push_str(&format!("{ind}  <font"));
        if let Some(f) = &n.font {
            s.push_str(&format!(" NAME=\"{}\"", escape(f)));
        }
        if n.bold {
            s.push_str(" BOLD=\"true\"");
        }
        if n.italic {
            s.push_str(" ITALIC=\"true\"");
        }
        if n.underline {
            s.push_str(" UNDERLINE=\"true\"");
        }
        if n.strike {
            s.push_str(" STRIKETHROUGH=\"true\"");
        }
        if let Some(f) = n.font_scale {
            s.push_str(&format!(" SIZE=\"{:.0}\"", 12.0 * f));
            // genaue Größe für Mindfrei (Freeplane kennt nur ganze Punkte)
            s.push_str(&format!(" MINDFREI_SCALE=\"{f:.4}\""));
        }
        s.push_str("/>\n");
    }
    if let Some(img) = &n.image {
        let uri = if img.contains("://") || crate::media::is_embedded(img) || crate::media::is_clipart(img) { img.clone() } else { format!("file:{img}") };
        s.push_str(&format!("{ind}  <hook NAME=\"ExternalObject\" URI=\"{}\" SIZE=\"1.0\"/>\n", escape(&uri)));
    }
    for i in &n.icons {
        s.push_str(&format!("{ind}  <icon BUILTIN=\"{}\"/>\n", escape(i)));
    }
    if let Some(c) = &n.boundary {
        s.push_str(&format!("{ind}  <cloud COLOR=\"{}\" SHAPE=\"ROUND_RECT\"/>\n", escape(c)));
    }
    for (k, v) in &n.attributes {
        s.push_str(&format!("{ind}  <attribute NAME=\"{}\" VALUE=\"{}\"/>\n", escape(k), escape(v)));
    }
    for a in map.arrows.iter().filter(|a| a.from == id) {
        let lk = crate::look::ArrowLook::of(a);
        s.push_str(&format!(
            "{ind}  <arrowlink DESTINATION=\"{}\" STARTARROW=\"{}\" ENDARROW=\"{}\"",
            escape(&map.nodes[a.to].uid),
            if lk.start { "DEFAULT" } else { "NONE" },
            if lk.end { "DEFAULT" } else { "NONE" }
        ));
        if let Some(l) = &a.look {
            s.push_str(&format!(" MINDFREI_LOOK=\"{}\"", escape(l)));
            if lk.shape == crate::look::LineShape::Straight {
                s.push_str(" SHAPE=\"LINE\"");
            }
            if let Some(d) = lk.dash.freeplane() {
                s.push_str(&format!(" DASH=\"{d}\""));
            }
            s.push_str(&format!(" WIDTH=\"{}\"", lk.width.round().max(1.0)));
        }
        if !a.label.is_empty() {
            s.push_str(&format!(" MIDDLE_LABEL=\"{}\"", escape(&a.label)));
        }
        if let Some(c) = &a.color {
            s.push_str(&format!(" COLOR=\"{}\"", escape(c)));
        }
        if let Some(b) = a.bend {
            s.push_str(&format!(" MINDFREI_BEND=\"{}\"", encode_bend(b)));
        }
        s.push_str("/>\n");
    }
    if !n.note.is_empty() {
        s.push_str(&format!("{ind}  <richcontent TYPE=\"NOTE\"><html><head></head><body>"));
        for line in n.note.lines() {
            s.push_str("<p>");
            s.push_str(&escape(line));
            s.push_str("</p>");
        }
        s.push_str("</body></html></richcontent>\n");
    }
    for raw in &n.raw_xml {
        s.push_str(&ind);
        s.push_str("  ");
        s.push_str(raw.trim());
        s.push('\n');
    }
    for &c in &n.children {
        crate::model::deep(|| write_node(map, c, depth + 1, s));
    }
    s.push_str(&ind);
    s.push_str("</node>\n");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn styles_and_unknown_kept() {
        let xml = r#"<map version="freeplane 1.9.13"><node TEXT="Wurzel" ID="r" CREATED="1"><hook NAME="MapStyle"><map_styles><stylenode LOCALIZED_TEXT="x"><font BOLD="true"/><icon BUILTIN="idea"/></stylenode></map_styles></hook><richcontent TYPE="DETAILS"><html><body><p>d</p></body></html></richcontent><node TEXT="A" POSITION="right"/><node TEXT="B" POSITION="right"/></node></map>"#;
        let m = parse(xml).unwrap();
        let r = &m.nodes[m.root];
        assert!(!r.bold && r.icons.is_empty() && r.note.is_empty());
        assert_eq!(r.raw_xml.len(), 2);
        assert!(m.nodes.iter().filter(|n| n.parent == Some(m.root)).all(|n| n.side == Side::Right));
        let out = write(&m);
        assert!(out.contains("<map_styles>") && out.contains("TYPE=\"DETAILS\"") && out.contains("CREATED=\"1\""));
        let m2 = parse(&out).unwrap();
        assert_eq!(m2.nodes[m2.root].raw_xml.len(), 2);
    }

    #[test]
    fn bent_lines_kept() {
        let mut m = Map::new("R");
        let a = m.add_child(m.root, "A");
        let b = m.add_child(a, "B");
        m.nodes[b].bend = Some([(12.0, -4.5), (-30.0, 8.0)]);
        m.nodes[b].uid = "b".into();
        m.nodes[a].uid = "a".into();
        m.arrows.push(crate::model::Arrow { from: a, to: b, label: String::new(), color: None, bend: Some([(1.0, 2.0), (3.0, 4.0)]), look: None });
        let back = parse(&write(&m)).unwrap();
        let bb = back.nodes.iter().position(|n| n.text == "B").unwrap();
        assert_eq!(back.nodes[bb].bend, Some([(12.0, -4.5), (-30.0, 8.0)]));
        assert_eq!(back.arrows[0].bend, Some([(1.0, 2.0), (3.0, 4.0)]));
        assert!(decode_bend("1;2;x;4").is_none() && decode_bend("NaN;1;2;3").is_none());
    }

    #[test]
    fn extreme_font_sizes_survive_saving() {
        // 6 und 96 pt auf jeder Ebene: nach Speichern und Öffnen dieselbe Größe
        let mut s = crate::engine::Session::default();
        s.execute("node.addChild", serde_json::json!({"text": "A"})).unwrap();
        s.execute("node.addChild", serde_json::json!({"text": "A1"})).unwrap();
        let ids = [s.map.root, s.resolve_path("0").unwrap(), s.resolve_path("0/0").unwrap()];
        for pt in [6.0f32, 96.0] {
            for &id in &ids {
                s.execute("node.font", serde_json::json!({"id": id, "size": pt})).unwrap();
            }
            let back = parse(&write(&s.map)).unwrap();
            for (d, &id) in ids.iter().enumerate() {
                let got = back.nodes[id].font_scale.unwrap_or(1.0) * crate::model::base_font_size(d);
                assert!((got - pt).abs() < 0.05, "Ebene {d}: {got} statt {pt}");
            }
        }
        // „größer“ macht nie kleiner, „kleiner“ nie größer
        assert!(crate::model::font_step(120.0, 1) >= 120.0 && crate::model::font_step(5.0, -1) <= 5.0);
    }

    #[test]
    fn exact_font_size() {
        let mut m = Map::new("R");
        let a = m.add_child(m.root, "A");
        let b = m.add_child(a, "B");
        m.nodes[b].font_scale = Some(10.0 / 14.0);
        let c = m.add_child(a, "C");
        m.nodes[c].font_scale = Some(11.0 / 14.0);
        let back = parse(&write(&m)).unwrap();
        let f = |i: usize| back.nodes[i].font_scale.unwrap() * 14.0;
        assert!((f(b) - 10.0).abs() < 0.01 && (f(c) - 11.0).abs() < 0.01);
    }

    #[test]
    fn truncated_and_two_roots() {
        assert!(parse(r#"<map version="1.0.1"><node TEXT="A"><node TEXT="B">"#).is_err());
        let m = parse(r#"<map><node TEXT="A"/><node TEXT="B"/></map>"#).unwrap();
        assert_eq!(m.nodes[m.root].text, "A");
        let b = m.nodes[m.root].children[0];
        assert!(m.nodes[b].free.is_some_and(|(_, y)| y > 100.0));
    }

    #[test]
    fn malformed_files_do_not_panic_or_lose_data() {
        assert!(parse("<map><node TEXT=\"a\"/><mindfrei_page</mindfrei_page></map>").is_err());
        assert!(parse("<map><node TEXT=\"A\"><node TEXT=\"B\"><richcontent TYPE=\"NOTE\"><html><body><p>x").is_err());
        let m = parse("<map><node TEXT=\"A\" HGAP_QUANTITY=\"NaN pt\"><node TEXT=\"B\" FREE=\"true\"><node TEXT=\"C\" FREE=\"true\" HGAP_QUANTITY=\"30\"/></node></node></map>").unwrap();
        let c = m.nodes.iter().position(|n| n.text == "C").unwrap();
        assert!(m.nodes[c].free.is_none());
        assert_eq!(m.nodes[c].offset, Some((30.0, 0.0)));
        // lange Folgen von „&“ ohne Entität sind schnell
        let t = std::time::Instant::now();
        let _ = unescape(&format!("{};", "&".repeat(200_000)));
        assert!(t.elapsed().as_secs() < 2);
    }

    #[test]
    fn note_keeps_blank_lines_and_indent() {
        let mut m = Map::new("A");
        m.nodes[0].note = "a\n\n    code".into();
        let back = parse(&write(&m)).unwrap();
        assert_eq!(back.nodes[back.root].note, "a\n\n    code");
        // Freeplane-HTML mit Einrückung bleibt sauber
        let f = parse("<map><node TEXT=\"A\"><richcontent TYPE=\"NOTE\"><html>\n  <body>\n    <p>\n      eins\n    </p>\n    <p>\n      zwei\n    </p>\n  </body>\n</html></richcontent></node></map>").unwrap();
        assert_eq!(f.nodes[f.root].note, "eins\nzwei");
    }

    #[test]
    fn control_chars_escaped() {
        let mut m = Map::new("a\u{b}b\u{1}c");
        m.add_child(0, "x\ty");
        let out = write(&m);
        assert!(!out.chars().any(|c| (c as u32) < 0x20 && c != '\n'));
        let m2 = parse(&out).unwrap();
        assert_eq!(m2.nodes[m2.root].text, "a\nbc");
    }

    const SAMPLE: &str = r##"<map version="1.0.1">
<node ID="n1" TEXT="NISG 2026 &amp; Co">
  <font NAME="Montserrat" SIZE="16" BOLD="true"/>
  <node ID="n2" TEXT="Lactosan" POSITION="right" COLOR="#ffffff" BACKGROUND_COLOR="#C5151B"><edge COLOR="#C5151B"/>
    <node ID="n3" TEXT="Konzern" BACKGROUND_COLOR="#f7dcdc" LINK="https://example.com/?a=1&amp;b=2"/>
    <node ID="n4"><richcontent TYPE="NODE"><html><body><p>Mehrzeilig</p></body></html></richcontent>
      <richcontent TYPE="NOTE"><html><body><p>Eine Notiz &amp; mehr</p><p>Zweite Zeile</p></body></html></richcontent>
    </node>
  </node>
  <node ID="n5" TEXT="Strafen" POSITION="left" FOLDED="true"><node TEXT="bis 10 Mio. &#x20ac;"/></node>
</node>
</map>"##;

    #[test]
    fn parse_sample() {
        let m = parse(SAMPLE).unwrap();
        assert_eq!(m.nodes[m.root].text, "NISG 2026 & Co");
        assert!(m.nodes[m.root].bold);
        assert_eq!(m.count(), 6);
        let lac = m.nodes[m.root].children[0];
        assert_eq!(m.nodes[lac].color.as_deref(), Some("#C5151B"));
        assert_eq!(m.nodes[lac].background.as_deref(), Some("#C5151B"));
        let k = m.nodes[lac].children[0];
        assert_eq!(m.nodes[k].link.as_deref(), Some("https://example.com/?a=1&b=2"));
        let r = m.nodes[lac].children[1];
        assert_eq!(m.nodes[r].text, "Mehrzeilig");
        assert_eq!(m.nodes[r].note, "Eine Notiz & mehr\nZweite Zeile");
        let s = m.nodes[m.root].children[1];
        assert_eq!(m.nodes[s].side, Side::Left);
        assert!(m.nodes[s].folded);
        assert_eq!(m.nodes[m.nodes[s].children[0]].text, "bis 10 Mio. €");
    }

    #[test]
    fn roundtrip_extras() {
        let mut m = Map::new("R");
        let a = m.add_child(m.root, "A");
        let b = m.add_child(m.root, "B");
        let f = m.add_child(m.root, "Frei");
        m.nodes[f].free = Some((120.0, -80.0));
        m.nodes[a].boundary = Some("#ff0000".into());
        m.nodes[a].summary = Some("Kurz".into());
        m.nodes[b].set_attr("Start", Some("2026-01-05"));
        m.nodes[b].icons.push("full-1".into());
        m.arrows.push(crate::model::Arrow { from: a, to: b, label: "hängt ab".into(), color: None, bend: None, look: None });
        m.style.layout = crate::model::LayoutKind::Timeline;
        m.style.numbering = true;
        let m2 = parse(&write(&m)).unwrap();
        assert_eq!(m2.style, m.style);
        assert_eq!(m2.arrows.len(), 1);
        assert_eq!(m2.arrows[0].label, "hängt ab");
        assert_eq!(m2.nodes[m2.arrows[0].to].text, "B");
        let a2 = m2.nodes[m2.root].children[0];
        assert_eq!(m2.nodes[a2].boundary.as_deref(), Some("#ff0000"));
        assert_eq!(m2.nodes[a2].summary.as_deref(), Some("Kurz"));
        let b2 = m2.nodes[m2.root].children[1];
        assert_eq!(m2.nodes[b2].attr("Start"), Some("2026-01-05"));
        assert_eq!(m2.nodes[b2].icons, vec!["full-1".to_string()]);
        let f2 = m2.nodes[m2.root].children[2];
        assert_eq!(m2.nodes[f2].free, Some((120.0, -80.0)));
    }

    #[test]
    fn roundtrip() {
        let m = parse(SAMPLE).unwrap();
        let out = write(&m);
        let m2 = parse(&out).unwrap();
        assert_eq!(m.count(), m2.count());
        for (a, b) in m.preorder().iter().zip(m2.preorder().iter()) {
            let (x, y) = (&m.nodes[*a], &m2.nodes[*b]);
            assert_eq!(x.text, y.text);
            assert_eq!(x.note, y.note);
            assert_eq!(x.link, y.link);
            assert_eq!(x.background, y.background);
            assert_eq!(x.folded, y.folded);
            assert_eq!(x.side, y.side);
        }
    }

    #[test]
    fn reads_files_from_before_rename() {
        let old = format!(
            "<map><node TEXT=\"A\" {a}SUMMARY=\"S\" {a}ALIGN=\"left\" {a}PAGE=\"Eins\"><node TEXT=\"b\" {a}LOCKED=\"1\"/></node><{p} TITLE=\"Zwei\"><node TEXT=\"C\"/></{p}></map>",
            a = LEGACY_ATTR,
            p = LEGACY_PAGE
        );
        let m = parse(&old).unwrap();
        let r = m.root;
        assert_eq!(m.nodes[r].summary.as_deref(), Some("S"));
        assert_eq!(m.nodes[r].align.as_deref(), Some("left"));
        assert_eq!(m.page_title, "Eins");
        assert_eq!(m.nodes[m.nodes[r].children[0]].prop(crate::model::P_LOCKED), Some("1"));
        assert_eq!(m.pages.len(), 1);
        assert_eq!(m.pages[0].title, "Zwei");
        let out = write(&m);
        assert!(!out.contains(LEGACY_ATTR) && !out.contains(LEGACY_PAGE));
        assert!(out.contains("MINDFREI_SUMMARY") && out.contains("<mindfrei_page"));
    }
}
