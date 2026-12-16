//! Gestaltung einzelner Punkte, Äste und Beziehungen: Schatten, Füllart, Rahmen, Strichart,
//! Aststärke und -pfeil, Zeilenabstand, hoch-/tiefgestellt; Linienform der Beziehungen;
//! handgezeichneter Stil, Hintergrundmuster und -bild der Map; eigene Designs.

use crate::engine::{always, color_param, str_param, CommandSpec, Result};
use crate::model::{Arrow, Node, P_BG_IMAGE, P_BORDER, P_BORDER_DASH, P_EDGE_ARROW, P_EDGE_DASH, P_EDGE_WIDTH, P_FILL, P_LINE_SPACING, P_SCRIPT, P_SHADOW};
use crate::tools::ids_param;
use serde_json::{json, Value as Json};

/// Hintergrundmuster der Arbeitsfläche.
pub const TEXTURES: [&str; 6] = ["dots", "lines", "grid", "paper", "linen", "diagonal"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dash {
    Solid,
    Dash,
    Dot,
}

impl Dash {
    pub fn parse(s: &str) -> Option<Dash> {
        match s.trim() {
            "solid" | "" => Some(Dash::Solid),
            "dash" | "dashed" => Some(Dash::Dash),
            "dot" | "dotted" => Some(Dash::Dot),
            _ => None,
        }
    }
    pub fn id(self) -> &'static str {
        match self {
            Dash::Solid => "solid",
            Dash::Dash => "dash",
            Dash::Dot => "dot",
        }
    }
    /// Freeplane-Schreibweise (`DASH`)
    pub fn freeplane(self) -> Option<&'static str> {
        match self {
            Dash::Solid => None,
            Dash::Dash => Some("7 7"),
            Dash::Dot => Some("2 7"),
        }
    }
    fn from_freeplane(s: &str) -> Dash {
        match s.trim() {
            "" | "SOLID" => Dash::Solid,
            "2 7" | "3 3" | "DOTS" | "CLOSE_DOTS" | "DISTANT_DOTS" => Dash::Dot,
            _ => Dash::Dash,
        }
    }
    /// Strich- und Lückenlänge in Bildpunkten bei Stärke `w`
    pub fn pattern(self, w: f32) -> Option<(f32, f32)> {
        match self {
            Dash::Solid => None,
            Dash::Dash => Some((7.0 * w.clamp(1.0, 2.5), 5.0 * w.clamp(1.0, 2.5))),
            Dash::Dot => Some((1.2 * w.clamp(1.0, 2.5), 2.5 * w.clamp(1.0, 2.5) + w)),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineShape {
    Curve,
    Straight,
    Elbow,
}

/// Aussehen einer Beziehungslinie.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArrowLook {
    pub shape: LineShape,
    pub dash: Dash,
    pub start: bool,
    pub end: bool,
    pub width: f32,
}

impl Default for ArrowLook {
    fn default() -> Self {
        ArrowLook { shape: LineShape::Curve, dash: Dash::Dash, start: false, end: true, width: 1.6 }
    }
}

impl ArrowLook {
    pub fn of(a: &Arrow) -> ArrowLook {
        a.look.as_deref().map(ArrowLook::decode).unwrap_or_default()
    }
    pub fn decode(s: &str) -> ArrowLook {
        let mut l = ArrowLook::default();
        for part in s.split(';') {
            let Some((k, v)) = part.split_once('=') else { continue };
            match k.trim() {
                "shape" => {
                    l.shape = match v.trim() {
                        "straight" => LineShape::Straight,
                        "elbow" => LineShape::Elbow,
                        _ => LineShape::Curve,
                    }
                }
                "dash" => l.dash = Dash::parse(v).unwrap_or(l.dash),
                "start" => l.start = v.trim() == "true",
                "end" => l.end = v.trim() != "false",
                "width" => l.width = v.trim().parse::<f32>().ok().filter(|x| x.is_finite()).unwrap_or(l.width).clamp(0.5, 8.0),
                _ => {}
            }
        }
        l
    }
    pub fn encode(&self) -> String {
        let shape = match self.shape {
            LineShape::Curve => "curve",
            LineShape::Straight => "straight",
            LineShape::Elbow => "elbow",
        };
        format!("shape={shape};dash={};start={};end={};width={}", self.dash.id(), self.start, self.end, self.width)
    }
}

/// Aussehen aus den Freeplane-Attributen einer `arrowlink`; None, wenn alles Standard ist.
pub fn from_freeplane(shape: Option<&str>, dash: Option<&str>, width: Option<&str>, start: Option<&str>, end: Option<&str>) -> Option<String> {
    let mut l = ArrowLook::default();
    if shape == Some("LINE") {
        l.shape = LineShape::Straight;
    }
    if let Some(d) = dash {
        l.dash = Dash::from_freeplane(d);
    }
    if let Some(w) = width.and_then(|w| w.trim().parse::<f32>().ok()).filter(|w| w.is_finite()) {
        l.width = w.clamp(0.5, 8.0);
    }
    l.start = start.is_some_and(|s| s != "NONE");
    l.end = end.is_none_or(|s| s != "NONE");
    (l != ArrowLook::default()).then(|| l.encode())
}

/// Gestaltung eines Punkts, wie sie die Oberfläche zeichnet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NodeLook {
    pub shadow: bool,
    /// 0 = einfarbig, 1 = Verlauf, 2 = Muster
    pub fill: u8,
    pub border_dash: Dash,
    pub edge_dash: Dash,
    pub edge_width: Option<f32>,
    pub edge_arrow: bool,
    pub line_spacing: f32,
    /// 1 = hochgestellt, -1 = tiefgestellt
    pub script: i8,
}

impl NodeLook {
    pub fn of(n: &Node) -> NodeLook {
        NodeLook {
            shadow: n.prop(P_SHADOW) == Some("true"),
            fill: match n.prop(P_FILL) {
                Some("gradient") => 1,
                Some("pattern") => 2,
                _ => 0,
            },
            border_dash: n.prop(P_BORDER_DASH).and_then(Dash::parse).unwrap_or(Dash::Solid),
            edge_dash: n.prop(P_EDGE_DASH).map(Dash::from_freeplane).unwrap_or(Dash::Solid),
            edge_width: n.prop_f32(P_EDGE_WIDTH).map(|w| w.clamp(0.5, 12.0)),
            edge_arrow: n.prop(P_EDGE_ARROW) == Some("end"),
            line_spacing: n.prop_f32(P_LINE_SPACING).map_or(1.0, |v| v.clamp(0.8, 3.0)),
            script: match n.prop(P_SCRIPT) {
                Some("sup") => 1,
                Some("sub") => -1,
                _ => 0,
            },
        }
    }
}

fn set_or_clear(n: &mut Node, key: &str, v: Option<String>) {
    n.set_prop(key, v.as_deref());
}

pub fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec {
            id: "node.style",
            label: "Thema gestalten",
            menu: &["Format", "Thema"],
            shortcut: None,
            params: "{ids?: [Punkte] (sonst der gewählte), shadow?: bool, fill?: solid|gradient|pattern, border?: \"#rrggbb\"|null (Rahmenfarbe), borderDash?: solid|dash|dot, edgeDash?: solid|dash|dot (Ast zum Elternpunkt), edgeWidth?: 0.5–12|null, edgeArrow?: bool (Pfeil am Ast), lineSpacing?: 0.8–3|null, script?: sup|sub|none}",
            enabled: always,
            undoable: true,
            run: |s, p| {
                let ids = ids_param(s, p)?;
                let border = if p.get("border").is_some() { Some(color_param(p, "border")?) } else { None };
                let dash = |k: &str| -> Result<Option<Dash>> { str_param(p, k).map(|v| Dash::parse(v).ok_or_else(|| format!("{k}: solid, dash oder dot"))).transpose() };
                let (bd, ed) = (dash("borderDash")?, dash("edgeDash")?);
                let fill = match str_param(p, "fill") {
                    None => None,
                    Some("solid") => Some(None),
                    Some(f @ ("gradient" | "pattern")) => Some(Some(f.to_string())),
                    Some(f) => return Err(format!("unbekannte Füllart „{f}“")),
                };
                let script = match str_param(p, "script") {
                    None => None,
                    Some("none") => Some(None),
                    Some(f @ ("sup" | "sub")) => Some(Some(f.to_string())),
                    Some(f) => return Err(format!("script: sup, sub oder none, nicht „{f}“")),
                };
                for id in ids {
                    if s.map.nodes[id].locked() {
                        return Err("node.style: der Punkt ist gesperrt".into());
                    }
                    let n = &mut s.map.nodes[id];
                    if let Some(v) = p.get("shadow").and_then(Json::as_bool) {
                        set_or_clear(n, P_SHADOW, v.then(|| "true".into()));
                    }
                    if let Some(f) = &fill {
                        set_or_clear(n, P_FILL, f.clone());
                    }
                    if let Some(b) = &border {
                        set_or_clear(n, P_BORDER, b.clone());
                    }
                    if let Some(d) = bd {
                        set_or_clear(n, P_BORDER_DASH, (d != Dash::Solid).then(|| d.id().into()));
                    }
                    if let Some(d) = ed {
                        // Freeplane schreibt die Strichart eines Asts als Namen
                        let v = match d {
                            Dash::Solid => None,
                            Dash::Dash => Some("DASHES".to_string()),
                            Dash::Dot => Some("CLOSE_DOTS".to_string()),
                        };
                        set_or_clear(n, P_EDGE_DASH, v);
                    }
                    if let Some(v) = p.get("edgeWidth") {
                        set_or_clear(n, P_EDGE_WIDTH, v.as_f64().map(|w| format!("{}", (w as f32).clamp(0.5, 12.0))));
                    }
                    if let Some(v) = p.get("edgeArrow").and_then(Json::as_bool) {
                        set_or_clear(n, P_EDGE_ARROW, v.then(|| "end".into()));
                    }
                    if let Some(v) = p.get("lineSpacing") {
                        set_or_clear(n, P_LINE_SPACING, v.as_f64().map(|w| format!("{}", (w as f32).clamp(0.8, 3.0))).filter(|w| w != "1"));
                    }
                    if let Some(sc) = &script {
                        set_or_clear(n, P_SCRIPT, sc.clone());
                    }
                }
                Ok(json!({}))
            },
        },
        CommandSpec {
            id: "arrow.style",
            label: "Beziehung gestalten",
            menu: &["Format", "Beziehung"],
            shortcut: None,
            params: "{index?: number, indices?: [number] (sonst alle), shape?: curve|straight|elbow, dash?: solid|dash|dot, start?: bool (Pfeil am Anfang), end?: bool (Pfeil am Ende), width?: 0.5–8, reset?: bool}",
            enabled: always,
            undoable: true,
            run: |s, p| {
                let n = s.map.arrows.len();
                let idx: Vec<usize> = match (p.get("index").and_then(Json::as_u64), p.get("indices").and_then(Json::as_array)) {
                    (Some(i), _) => vec![i as usize],
                    (None, Some(a)) => a.iter().filter_map(Json::as_u64).map(|i| i as usize).collect(),
                    _ => (0..n).collect(),
                };
                if idx.iter().any(|&i| i >= n) {
                    return Err("keine solche Beziehung".into());
                }
                let shape = match str_param(p, "shape") {
                    None => None,
                    Some("curve") => Some(LineShape::Curve),
                    Some("straight") => Some(LineShape::Straight),
                    Some("elbow") => Some(LineShape::Elbow),
                    Some(x) => return Err(format!("shape: curve, straight oder elbow, nicht „{x}“")),
                };
                let dash = str_param(p, "dash").map(|v| Dash::parse(v).ok_or("dash: solid, dash oder dot")).transpose()?;
                for i in idx {
                    let a = &mut s.map.arrows[i];
                    if p.get("reset").and_then(Json::as_bool) == Some(true) {
                        a.look = None;
                        continue;
                    }
                    let mut l = ArrowLook::of(a);
                    if let Some(x) = shape {
                        l.shape = x;
                    }
                    if let Some(d) = dash {
                        l.dash = d;
                    }
                    if let Some(b) = p.get("start").and_then(Json::as_bool) {
                        l.start = b;
                    }
                    if let Some(b) = p.get("end").and_then(Json::as_bool) {
                        l.end = b;
                    }
                    if let Some(w) = p.get("width").and_then(Json::as_f64) {
                        l.width = (w as f32).clamp(0.5, 8.0);
                    }
                    a.look = (l != ArrowLook::default()).then(|| l.encode());
                }
                Ok(json!({}))
            },
        },
        CommandSpec {
            id: "style.canvas",
            label: "Hintergrund und Stil",
            menu: &["Design", "Arbeitsfläche"],
            shortcut: None,
            params: "{handDrawn?: bool (handgezeichneter Stil), texture?: dots|lines|grid|paper|linen|diagonal|none, image?: Bilddatei|data:-Adresse|null (Hintergrundbild, in die Datei übernommen)}",
            enabled: always,
            undoable: true,
            run: |s, p| {
                if let Some(v) = p.get("handDrawn").and_then(Json::as_bool) {
                    s.map.style.hand_drawn = v;
                }
                if let Some(t) = str_param(p, "texture") {
                    s.map.style.texture = match t {
                        "none" | "" => None,
                        t => Some(TEXTURES.iter().find(|x| **x == t).ok_or_else(|| format!("unbekanntes Muster „{t}“ ({})", TEXTURES.join(", ")))?.to_string()),
                    };
                }
                if let Some(v) = p.get("image") {
                    let img = match v.as_str() {
                        None | Some("") => None,
                        Some(f) if f.starts_with("data:") || f.contains("://") => Some(f.to_string()),
                        Some(f) => Some(crate::engine::embed_image(s, f)?),
                    };
                    let r = s.map.root;
                    s.map.nodes[r].set_prop(P_BG_IMAGE, img.as_deref());
                }
                Ok(json!({"style": s.map.style.encode()}))
            },
        },
        CommandSpec {
            id: "style.custom",
            label: "Eigenes Design anwenden",
            menu: &[],
            shortcut: None,
            params: "{style: Gestaltung wie style.set sie liefert (layout=…;shape=…;…)} – übernimmt Formen, Linien, Farben, Schrift und Hintergrund, nicht Anordnung und Papier",
            enabled: always,
            undoable: true,
            run: |s, p| {
                let enc = str_param(p, "style").ok_or("`style` fehlt")?;
                let d = crate::model::MapStyle::decode(enc);
                let st = &mut s.map.style;
                st.theme = d.theme;
                st.shape = d.shape;
                st.line = d.line;
                st.rainbow = d.rainbow;
                st.colored_lines = d.colored_lines;
                st.font = d.font;
                st.background = d.background;
                st.spacing = d.spacing;
                st.hand_drawn = d.hand_drawn;
                st.texture = d.texture;
                st.numbering = d.numbering;
                Ok(json!({"style": st.encode()}))
            },
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::Session;

    #[test]
    fn node_and_arrow_style_roundtrip() {
        let mut s = Session::new(crate::model::Map::new("M"));
        s.execute("node.addChild", json!({"text": "A"})).unwrap();
        let a = s.sel;
        s.execute("node.addChild", json!({"path": "", "text": "B"})).unwrap();
        let b = s.sel;
        s.execute("node.style", json!({"id": a, "shadow": true, "fill": "gradient", "border": "#112233", "borderDash": "dot", "edgeDash": "dash", "edgeWidth": 5, "edgeArrow": true, "lineSpacing": 1.5, "script": "sup"})).unwrap();
        assert!(s.execute("node.style", json!({"id": a, "fill": "plaid"})).is_err());
        s.execute("arrow.add", json!({"from": a, "to": b})).unwrap();
        s.execute("arrow.style", json!({"index": 0, "shape": "straight", "dash": "solid", "start": true, "width": 3})).unwrap();
        s.execute("style.canvas", json!({"handDrawn": true, "texture": "linen", "image": "data:image/png;base64,AAAA"})).unwrap();
        let text = crate::mm::write(&s.map);
        let m = crate::mm::parse(&text).unwrap();
        let l = NodeLook::of(&m.nodes[m.nodes[m.root].children[0]]);
        assert!(l.shadow && l.fill == 1 && l.border_dash == Dash::Dot && l.edge_dash == Dash::Dash && l.edge_arrow && l.script == 1);
        assert_eq!(l.edge_width, Some(5.0));
        assert!((l.line_spacing - 1.5).abs() < 1e-6);
        let al = ArrowLook::of(&m.arrows[0]);
        assert_eq!((al.shape, al.dash, al.start, al.end, al.width), (LineShape::Straight, Dash::Solid, true, true, 3.0));
        assert!(m.style.hand_drawn);
        assert_eq!(m.style.texture.as_deref(), Some("linen"));
        assert_eq!(m.nodes[m.root].prop(P_BG_IMAGE), Some("data:image/png;base64,AAAA"));
        // Freeplane-Beziehung ohne eigenes Aussehen
        assert_eq!(from_freeplane(Some("LINE"), Some("2 7"), None, Some("NONE"), Some("DEFAULT")).map(|s| ArrowLook::decode(&s).dash), Some(Dash::Dot));
        assert_eq!(from_freeplane(None, None, None, Some("NONE"), Some("DEFAULT")), None);
        // eigenes Design
        let enc = s.map.style.encode();
        let mut t = Session::new(crate::model::Map::new("N"));
        t.execute("style.custom", json!({"style": enc})).unwrap();
        assert!(t.map.style.hand_drawn);
    }
}
