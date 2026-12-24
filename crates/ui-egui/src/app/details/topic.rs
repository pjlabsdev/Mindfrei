//! Format eines Punkts als Entwurf und die Befehle, die den Unterschied herstellen.

use super::*;
use crate::model::{Map, P_HEIGHT, P_PADDING, P_WIDTH};

#[derive(Clone, PartialEq, Debug)]
pub(in crate::app) struct TopicFormat {
    // Schriftart
    pub font: Option<String>,
    pub size: f32,
    pub bold: bool,
    /// zentrales Thema und Hauptthemen sind immer fett
    pub always_bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
    pub color: Option<String>,
    /// `super`, `sub` oder `normal`
    pub script: &'static str,
    /// Warum sich nichts hoch- oder tiefstellen lässt; `None`, wenn es geht
    pub no_script: Option<&'static str>,
    // Absatz
    pub align: Option<String>,
    pub spacing: f32,
    pub width: Option<f32>,
    pub height: Option<f32>,
    pub padding: Option<f32>,
    /// Beispieltext für die Vorschau
    pub sample: String,
    pub map_font: String,
}

impl TopicFormat {
    pub fn of(map: &Map, id: NodeId) -> Self {
        let n = &map.nodes[id];
        let depth = map.depth(id);
        TopicFormat {
            font: n.font.clone(),
            size: (crate::model::base_font_size(depth) * n.font_scale.unwrap_or(1.0) * 10.0).round() / 10.0,
            bold: n.bold || depth < 2,
            always_bold: depth < 2,
            italic: n.italic,
            underline: n.underline,
            strike: n.strike,
            color: n.text_color.clone(),
            script: crate::more::script_mode(&n.text),
            no_script: (!crate::more::scriptable(&n.text)).then_some(gates::NOTHING_TO_SCRIPT),
            align: n.align.clone(),
            spacing: mindfrei_core::look::line_spacing(n),
            width: n.prop_f32(P_WIDTH),
            height: n.prop_f32(P_HEIGHT),
            padding: n.prop_f32(P_PADDING),
            sample: n.text.lines().next().unwrap_or_default().chars().take(40).collect(),
            map_font: map.style.font.clone().unwrap_or_else(|| crate::fonts::DEFAULT.into()),
        }
    }

    /// Schrift einer Tabellenzelle statt der des Themas; `n` = `format_node()`.
    pub fn use_cell(&mut self, n: &crate::model::Node, depth: usize) {
        self.size = (crate::model::base_font_size(depth) * n.font_scale.unwrap_or(1.0) * 10.0).round() / 10.0;
        (self.bold, self.always_bold, self.no_script) = (n.bold, false, Some(gates::NO_SCRIPT));
        (self.italic, self.underline, self.strike) = (n.italic, n.underline, n.strike);
        self.color = n.text_color.clone();
    }

    /// Befehle, die aus `old` diesen Stand machen.
    pub fn steps(&self, old: &TopicFormat) -> Vec<(&'static str, Json)> {
        fn put<T: PartialEq + Serialize>(p: &mut serde_json::Map<String, Json>, key: &str, new: &T, old: &T) {
            if new != old {
                p.insert(key.into(), json!(new));
            }
        }
        let mut out = Vec::new();
        let mut add = |id: &'static str, f: &dyn Fn(&mut serde_json::Map<String, Json>)| {
            let mut p = serde_json::Map::new();
            f(&mut p);
            if !p.is_empty() {
                out.push((id, Json::Object(p)));
            }
        };
        add("node.font", &|p| {
            put(p, "family", &self.font, &old.font);
            put(p, "size", &self.size, &old.size);
            put(p, "bold", &self.bold, &old.bold);
            put(p, "italic", &self.italic, &old.italic);
            put(p, "underline", &self.underline, &old.underline);
            put(p, "strike", &self.strike, &old.strike);
            put(p, "color", &self.color, &old.color);
            put(p, "align", &self.align, &old.align);
        });
        add("format.script", &|p| put(p, "mode", &self.script, &old.script));
        add("node.lineSpacing", &|p| put(p, "value", &self.spacing, &old.spacing));
        add("node.size", &|p| {
            put(p, "width", &self.width, &old.width);
            put(p, "height", &self.height, &old.height);
            put(p, "padding", &self.padding, &old.padding);
        });
        out
    }
}
