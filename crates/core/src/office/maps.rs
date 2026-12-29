//! Textformat eines Punkts für XMind und MindManager. Beide kennen nur eine Art der Unterstreichung und
//! weder Kapitälchen noch Zeichenabstand.

use super::letters::{rgb, Letters};
use super::*;
use crate::import::{MANAGER_SIZES, XMIND_SIZES};
use crate::look::Caps;

/// Größe in Punkt auf einer Ebene, wenn sie nicht die übliche ist
fn points(scale: f32, sizes: [f32; 3], depth: usize) -> Option<f32> {
    (scale != 1.0).then(|| (sizes[depth.min(2)] * scale * 10.0).round() / 10.0)
}

/// `style` eines Themas; ohne eigenes Format keiner.
pub(super) fn xmind(map: &Map, id: NodeId) -> Option<serde_json::Value> {
    let l = Letters::of(&map.nodes[id]);
    let mut p = serde_json::Map::new();
    let mut put = |k: &str, v: Option<String>| {
        if let Some(v) = v {
            p.insert(k.into(), v.into());
        }
    };
    put("fo:color", l.color.map(|c| format!("#{}", rgb(c))));
    put("svg:fill", l.fill.map(|c| format!("#{}", rgb(c))));
    put("fo:font-weight", l.bold.map(|b| if b { "bold" } else { "normal" }.into()));
    put("fo:font-style", l.italic.then(|| "italic".into()));
    put("fo:font-family", l.font.clone());
    put("fo:font-size", points(l.scale, XMIND_SIZES, map.depth(id)).map(|s| format!("{s}pt")));
    let lines: Vec<&str> = l.underline.map(|_| "underline").into_iter().chain(l.strike.map(|_| "line-through")).collect();
    put("fo:text-decoration", (!lines.is_empty()).then(|| lines.join(" ")));
    put("fo:text-transform", (l.caps == Some(Caps::All)).then(|| "uppercase".into()));
    (!p.is_empty()).then(|| serde_json::json!({"id": format!("mindfrei-style-{id}"), "properties": p}))
}

/// `ap:Text` und die Füllung eines Themas.
pub(super) fn manager(map: &Map, id: NodeId) -> String {
    let n = &map.nodes[id];
    let l = Letters::of(n);
    let mut font = String::new();
    let mut put = |k: &str, v: Option<String>| {
        if let Some(v) = v {
            font.push_str(&format!(" {k}=\"{}\"", xa(&v)));
        }
    };
    put("Color", l.color.map(|c| format!("ff{}", rgb(c).to_lowercase())));
    put("Size", points(l.scale, MANAGER_SIZES, map.depth(id)).map(|s| s.to_string()));
    put("Name", l.font.clone());
    put("Bold", l.bold.map(|b| b.to_string()));
    put("Italic", l.italic.then(|| "true".into()));
    put("Underline", l.underline.map(|_| "true".into()));
    put("Strikethrough", l.strike.map(|_| "true".into()));
    let text = xa(&n.text);
    let text = if font.is_empty() { format!("<ap:Text PlainText=\"{text}\"/>") } else { format!("<ap:Text PlainText=\"{text}\"><ap:Font{font}/></ap:Text>") };
    text + &l.fill.map_or(String::new(), |c| format!("<ap:Color FillColor=\"ff{}\"/>", rgb(c).to_lowercase()))
}
