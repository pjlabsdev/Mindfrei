//! Format eines Punkts als Entwurf und die Befehle, die den Unterschied herstellen.

use super::*;
use crate::model::{Map, P_BORDER, P_FILL, P_HEIGHT, P_LINE, P_PADDING, P_SHADOW, P_SHAPE, P_WIDTH};
use crate::more::{kv, kv_get};

/// Rahmen bzw. Astlinie
#[derive(Clone, PartialEq, Debug, Default)]
pub(in crate::app) struct Line {
    pub color: Option<String>,
    pub width: Option<f32>,
    pub dash: Option<String>,
    pub arrow: bool,
}

impl Line {
    fn of(v: Option<&str>) -> Self {
        let l = kv(v);
        let get = |k: &str| kv_get(&l, k).map(String::from);
        Line { color: get("color"), width: get("width").and_then(|v| v.parse().ok()), dash: get("dash"), arrow: get("arrow").as_deref() == Some("true") }
    }
}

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
    // Thema
    pub shape: Option<String>,
    pub fill: Option<String>,
    pub gradient: Option<String>,
    pub gradient_to: Option<String>,
    pub pattern: Option<String>,
    pub shadow: bool,
    pub border: Line,
    pub line: Line,
    /// das zentrale Thema hat keine Astlinie
    pub has_line: bool,
    /// Beispieltext für die Vorschau
    pub sample: String,
    pub map_font: String,
}

impl TopicFormat {
    pub fn of(map: &Map, id: NodeId) -> Self {
        let n = &map.nodes[id];
        let depth = map.depth(id);
        let fill = kv(n.prop(P_FILL));
        let get = |k: &str| kv_get(&fill, k).map(String::from);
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
            shape: n.prop(P_SHAPE).map(String::from),
            fill: n.background.clone(),
            gradient: get("gradient"),
            gradient_to: get("to"),
            pattern: get("pattern"),
            shadow: n.prop(P_SHADOW) == Some("true"),
            border: Line::of(n.prop(P_BORDER)),
            line: Line::of(n.prop(P_LINE)),
            has_line: id != map.root,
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

    pub fn color_mut(&mut self, slot: Slot) -> &mut Option<String> {
        match slot {
            Slot::Text => &mut self.color,
            Slot::Fill => &mut self.fill,
            Slot::Gradient => &mut self.gradient_to,
            Slot::Border => &mut self.border.color,
        }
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
        add("node.shape", &|p| put(p, "shape", &self.shape, &old.shape));
        add("format.marker", &|p| put(p, "color", &self.fill, &old.fill));
        add("node.fill", &|p| {
            put(p, "gradient", &self.gradient, &old.gradient);
            put(p, "to", &self.gradient_to, &old.gradient_to);
            put(p, "pattern", &self.pattern, &old.pattern);
        });
        add("node.shadow", &|p| put(p, "shadow", &self.shadow, &old.shadow));
        add("node.border", &|p| {
            put(p, "color", &self.border.color, &old.border.color);
            put(p, "width", &self.border.width, &old.border.width);
            put(p, "dash", &self.border.dash, &old.border.dash);
        });
        add("node.line", &|p| {
            put(p, "width", &self.line.width, &old.line.width);
            put(p, "dash", &self.line.dash, &old.line.dash);
            put(p, "arrow", &self.line.arrow, &old.line.arrow);
        });
        out
    }
}
