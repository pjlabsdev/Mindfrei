//! Format eines Punkts als Entwurf und die Befehle, die den Unterschied herstellen.

use super::*;
use mindfrei_core::look::{self, Caps, Strike, Underline};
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
    pub underline: Option<Underline>,
    /// Zeichenabstand in Punkt; in Tabellenzellen gibt es ihn nicht
    pub letters: f32,
    pub in_cell: bool,
    pub strike: Option<Strike>,
    /// Kapitälchen oder Großbuchstaben; in Tabellenzellen gibt es sie nicht
    pub caps: Option<Caps>,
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
    /// Worin sich die ausgewählten Punkte oder Zellen unterscheiden (Namen wie in den Befehlen):
    /// Das Fenster lässt es offen, bis jemand etwas wählt, dann gilt es für alle.
    pub mixed: Vec<String>,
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
            underline: look::underline(n),
            letters: look::letter_spacing(n),
            in_cell: false,
            strike: look::strike(n),
            caps: look::caps(n),
            color: n.text_color.clone(),
            script: crate::more::script_mode(&n.text),
            no_script: (!crate::more::scriptable(&n.text)).then_some(gates::NOTHING_TO_SCRIPT),
            align: n.align.clone(),
            spacing: look::line_spacing(n),
            width: n.prop_f32(P_WIDTH),
            height: n.prop_f32(P_HEIGHT),
            padding: n.prop_f32(P_PADDING),
            sample: n.text.lines().next().unwrap_or_default().chars().take(40).collect(),
            map_font: map.style.font.clone().unwrap_or_else(|| crate::fonts::DEFAULT.into()),
            mixed: Vec::new(),
        }
    }

    /// Merkt sich, worin andere aus der Auswahl von diesem Stand abweichen.
    pub fn compare(&mut self, others: impl Iterator<Item = TopicFormat>) {
        for o in others {
            self.always_bold &= o.always_bold;
            for (cmd, p) in o.steps(self) {
                // Text, der sich gar nicht hoch- oder tiefstellen lässt, zählt nicht mit
                if cmd == "format.script" && o.no_script.is_some() {
                    continue;
                }
                let keys = p.as_object().into_iter().flat_map(|p| p.keys().cloned());
                self.mixed.extend(keys);
            }
        }
        self.mixed.sort_unstable();
        self.mixed.dedup();
    }

    pub fn is_mixed(&self, key: &str) -> bool {
        self.mixed.iter().any(|k| k == key)
    }

    /// Hier wurde gewählt: gilt für die ganze Auswahl.
    pub fn settle(&mut self, key: &str) {
        self.mixed.retain(|k| k != key);
    }

    /// Schrift einer Tabellenzelle statt der des Themas; `n` = `format_node()`.
    pub fn use_cell(&mut self, n: &crate::model::Node, depth: usize) {
        self.size = (crate::model::base_font_size(depth) * n.font_scale.unwrap_or(1.0) * 10.0).round() / 10.0;
        (self.bold, self.always_bold, self.no_script) = (n.bold, false, Some(gates::NO_SCRIPT));
        (self.italic, self.underline, self.strike) = (n.italic, n.underline.then_some(Underline::Single), n.strike.then_some(Strike::Single));
        (self.letters, self.caps, self.in_cell) = (0.0, None, true);
        self.color = n.text_color.clone();
    }

    /// Befehle, die aus `old` diesen Stand machen.
    pub fn steps(&self, old: &TopicFormat) -> Vec<(&'static str, Json)> {
        let chosen = |key: &str| old.is_mixed(key) && !self.is_mixed(key);
        fn put<T: PartialEq + Serialize>(p: &mut serde_json::Map<String, Json>, key: &str, new: &T, old: &T, chosen: bool) {
            if chosen || new != old {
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
            put(p, "family", &self.font, &old.font, chosen("family"));
            put(p, "size", &self.size, &old.size, chosen("size"));
            put(p, "bold", &self.bold, &old.bold, chosen("bold"));
            put(p, "italic", &self.italic, &old.italic, chosen("italic"));
            put(p, "underline", &look::underline_json(self.underline), &look::underline_json(old.underline), chosen("underline"));
            put(p, "letterSpacing", &self.letters, &old.letters, chosen("letterSpacing"));
            put(p, "strike", &look::strike_json(self.strike), &look::strike_json(old.strike), chosen("strike"));
            put(p, "caps", &self.caps.map(Caps::id), &old.caps.map(Caps::id), chosen("caps"));
            put(p, "color", &self.color, &old.color, chosen("color"));
            put(p, "align", &self.align, &old.align, chosen("align"));
        });
        add("format.script", &|p| put(p, "mode", &self.script, &old.script, chosen("mode")));
        add("node.lineSpacing", &|p| put(p, "value", &self.spacing, &old.spacing, chosen("value")));
        add("node.size", &|p| {
            put(p, "width", &self.width, &old.width, chosen("width"));
            put(p, "height", &self.height, &old.height, chosen("height"));
            put(p, "padding", &self.padding, &old.padding, chosen("padding"));
        });
        out
    }
}
