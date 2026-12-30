//! Textformat der Themen aus XMind und MindManager.

use super::*;
use crate::engine::Look;
use serde_json::Value as Json;

/// Übliche Größe je Ebene (zentrales Thema, Hauptthema, tiefer) in Punkt, wenn die Datei keine nennt.
pub(crate) const XMIND_SIZES: [f32; 3] = [30.0, 18.0, 14.0];
pub(crate) const MANAGER_SIZES: [f32; 3] = [14.0, 12.0, 10.0];

/// Name bei XMind und in CSS
const NAMES: [(&str, &str); 8] = [
    ("fo:color", "color"),
    ("svg:fill", "background"),
    ("fo:font-weight", "font-weight"),
    ("fo:font-style", "font-style"),
    ("fo:font-family", "font-family"),
    ("fo:font-size", "font-size"),
    ("fo:text-decoration", "text-decoration"),
    ("fo:text-transform", "text-transform"),
];

fn points(v: &str) -> Option<f32> {
    v.trim().trim_end_matches("pt").trim().parse::<f32>().ok().filter(|p| (1.0..=400.0).contains(p))
}

fn plain(v: &Json) -> Option<String> {
    v.as_str().map(String::from).or_else(|| v.as_f64().map(|n| n.to_string()))
}

/// Übliche Größen eines XMind-Blatts aus seinem Design.
pub(super) fn xmind_sizes(sheet: &Json) -> [f32; 3] {
    let mut out = XMIND_SIZES;
    for (at, name) in out.iter_mut().zip(["centralTopic", "mainTopic", "subTopic"]) {
        if let Some(p) = plain(&sheet["theme"][name]["properties"]["fo:font-size"]).as_deref().and_then(points) {
            *at = p;
        }
    }
    out
}

/// Eigenes Format eines Themas (`style.properties`).
pub(super) fn xmind(m: &mut Map, id: usize, topic: &Json, sizes: [f32; 3]) {
    let p = &topic["style"]["properties"];
    if p.is_object() {
        let base = sizes[m.depth(id).min(2)];
        Look::topic(NAMES.iter().filter_map(|(k, css)| Some((*css, plain(&p[*k])?)))).put(m, id, base);
    }
}

/// Dasselbe aus `styles.xml` des alten Formats. Die Größe bleibt weg: Wie groß Themen dort üblicherweise
/// sind, steht nicht in der Datei.
pub(super) fn xmind_old(m: &mut Map, id: usize, props: &El) {
    let look = Look::topic(NAMES.iter().filter(|n| n.1 != "font-size").filter_map(|(k, css)| Some((*css, props.attr(k)?.to_string()))));
    look.put(m, id, 1.0);
}

/// `aarrggbb` von MindManager als `#rrggbbaa`
fn argb(v: &str) -> Option<String> {
    (v.len() == 8 && v.is_ascii()).then(|| format!("#{}{}", &v[2..], &v[..2]))
}

/// Übliche Größen einer MindManager-Map.
pub(super) fn manager_sizes(all: &[&El]) -> [f32; 3] {
    let mut out = MANAGER_SIZES;
    for e in all {
        let at = match (e.local(), e.attr("Level")) {
            ("RootTopicDefaultsGroup", _) => 0,
            ("RootSubTopicDefaultsGroup", Some("0")) => 1,
            ("RootSubTopicDefaultsGroup", Some("1")) => 2,
            _ => continue,
        };
        if let Some(p) = e.child("DefaultText").and_then(|t| t.child("Font")?.attr("Size")).and_then(points) {
            out[at] = p;
        }
    }
    out
}

/// Eigenes Format eines Themas (`ap:Font`, `ap:Color`).
pub(super) fn manager(m: &mut Map, id: usize, topic: &El, sizes: [f32; 3]) {
    let mut pairs: Vec<(&str, String)> = Vec::new();
    if let Some(f) = topic.child("Text").and_then(|t| t.child("Font")) {
        let on = |k: &str| f.attr(k).map(|v| matches!(v, "true" | "1"));
        pairs.extend(f.attr("Color").and_then(argb).map(|c| ("color", c)));
        pairs.extend(f.attr("Name").map(|n| ("font-family", n.to_string())));
        pairs.extend(f.attr("Size").and_then(points).map(|p| ("font-size", format!("{p}pt"))));
        pairs.extend(on("Bold").map(|b| ("font-weight", if b { "bold" } else { "normal" }.to_string())));
        pairs.extend((on("Italic") == Some(true)).then(|| ("font-style", "italic".into())));
        pairs.extend((on("Underline") == Some(true)).then(|| ("text-decoration", "underline".into())));
        pairs.extend((on("Strikethrough") == Some(true)).then(|| ("text-decoration", "line-through".into())));
    }
    pairs.extend(topic.child("Color").and_then(|c| c.attr("FillColor")).and_then(argb).map(|c| ("background", c)));
    let base = sizes[m.depth(id).min(2)];
    Look::topic(pairs).put(m, id, base);
}
