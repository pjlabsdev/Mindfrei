//! Lesen und Schreiben des FreeMind-/Freeplane-Formats (.mm).

use crate::model::{Map, Node, NodeId, Side};
use quick_xml::events::{BytesStart, Event};
use quick_xml::Reader;

mod read_page;
mod write;
use read_page::*;
pub use write::*;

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
    let v: Vec<f32> = s.split(';').filter(|x| !x.trim().is_empty()).map(|x| x.trim().parse::<f32>().ok().filter(|f| f.is_finite() && f.abs() <= 1.0e6)).collect::<Option<_>>()?;
    match v.as_slice() {
        [a, b, c, d] => Some([(*a, *b), (*c, *d)]),
        _ => None,
    }
}

/// Lesehilfe für Dateien aus Versionen vor dem Namen Mindfrei: Ihre eigenen Attribute
/// beginnen mit zwei Buchstaben und `MIND_`, weitere Seiten heißen entsprechend `<..mind_page>`.
/// Sie werden beim Lesen auf die heutigen Namen abgebildet; gespeichert wird nur noch unter
/// `MINDFREI_…`/`<mindfrei_page>`.
fn current_key(k: String) -> String {
    match k.split_once("MIND_") {
        Some((p, rest)) if p.len() == 2 && p.bytes().all(|b| b.is_ascii_uppercase()) => format!("MINDFREI_{rest}"),
        _ => k,
    }
}

fn current_pages(xml: &str) -> std::borrow::Cow<'_, str> {
    const OLD: &str = "mind_page";
    let (mut out, mut done) = (String::new(), 0);
    for (at, _) in xml.match_indices(OLD) {
        // Nur Elementnamen: davor zwei Buchstaben und `<` oder `</`.
        let Some(start) = at.checked_sub(2).filter(|s| xml.is_char_boundary(*s)) else { continue };
        let before = &xml[..start];
        if xml[start..at].bytes().all(|b| b.is_ascii_lowercase()) && (before.ends_with('<') || before.ends_with("</")) {
            out.push_str(&xml[done..start]);
            out.push_str("mindfrei_page");
            done = at + OLD.len();
        }
    }
    if done == 0 {
        return xml.into();
    }
    out.push_str(&xml[done..]);
    out.into()
}

/// Ist das ein Name, den XML für ein Attribut erlaubt?
fn valid_name(k: &str) -> bool {
    k.starts_with(|c: char| c.is_alphabetic() || c == '_' || c == ':') && k.chars().all(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | '.' | ':'))
}

fn attrs(e: &BytesStart) -> Vec<(String, String)> {
    e.attributes()
        .flatten()
        // aus einer beschädigten Datei: Unter so einem Namen gespeichert, wäre sie nicht mehr lesbar
        .filter(|a| valid_name(a.key.as_ref()))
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
        // Bytes statt Zeichen: Byte 16 kann mitten in einem Umlaut liegen
        let window = &rest.as_bytes()[..rest.len().min(16)];
        if let Some(j) = window.iter().position(|&b| b == b';') {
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
            // auch die beiden letzten sind in XML verboten: Word öffnete die Datei nicht
            '\r' | '\u{fffe}' | '\u{ffff}' => {}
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
            crate::track::FILE_KEY => n.changes = crate::track::decode(&v),
            "MINDFREI_ALIGN" => n.align = Some(v.to_lowercase()).filter(|a| matches!(a.as_str(), "left" | "center" | "right")),
            _ if KNOWN.contains(&k.as_str()) => {}
            _ => n.extra_attrs.push((k, v)),
        }
    }
}

/// Bildverweis aus der Datei: andere Programme schreiben Leerzeichen und Umlaute als `%20`.
pub(crate) fn picture_from_uri(uri: String) -> String {
    match uri.strip_prefix("file:") {
        Some(rest) => crate::links::file_url_path(rest).to_string_lossy().into_owned(),
        None if uri.contains("://") || crate::media::is_embedded(&uri) || uri.starts_with("clip:") => uri,
        None => crate::links::percent_decode(&uri).unwrap_or(uri),
    }
}

/// Gegenstück zu [`picture_from_uri`]. Neben der Mindmap liegende Bilder ohne `file:`, sonst sucht
/// Freeplane sie nicht dort.
fn picture_to_uri(key: &str) -> String {
    if key.contains("://") || crate::media::is_embedded(key) || crate::media::is_clipart(key) {
        return key.to_string();
    }
    let path = key.replace('%', "%25").replace(' ', "%20").replace('#', "%23");
    let drive = path.as_bytes().get(1) == Some(&b':');
    match drive {
        true => format!("file:/{}", path.replace('\\', "/")),
        false if path.starts_with(['/', '\\', '~']) => format!("file:{path}"),
        false => path,
    }
}

/// Wandelt HTML-Inhalt einer Notiz grob in Text um.
fn html_to_text(html: &str) -> String {
    let mut out = String::new();
    let mut in_tag = false;
    let mut tag = String::new();
    // Zeilenumbrüche im HTML sind nur Formatierung: samt folgender Einrückung überspringen
    let mut skip_ws = false;
    // Gestaltungsangaben sind kein Text; in reinem Text (Freeplane: Markdown) zählt jeder Umbruch
    let (mut hidden, mut plain) = (false, false);
    for c in html.chars() {
        if skip_ws && !in_tag && (c == ' ' || c == '\t' || c == '\n' || c == '\r') {
            continue;
        }
        skip_ws = false;
        match c {
            '\n' | '\r' if !in_tag && !plain => skip_ws = true,
            '<' => {
                in_tag = true;
                tag.clear();
            }
            '>' => {
                in_tag = false;
                let t = tag.to_lowercase();
                match t.as_str() {
                    "style" | "script" | "title" => hidden = true,
                    "/style" | "/script" | "/title" => hidden = false,
                    "text" | "pre" => plain = true,
                    "/text" | "/pre" => plain = false,
                    _ => {}
                }
                if t.starts_with("/p") || t.starts_with("br") || t.starts_with("/li") || t.starts_with("/div") || t.starts_with("/tr") || matches!(t.as_bytes(), [b'/', b'h', b'1'..=b'6']) {
                    out.push('\n');
                }
            }
            _ if in_tag => tag.push(c),
            _ if hidden => {}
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

#[cfg(test)]
mod tests;
