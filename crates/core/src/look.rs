//! Linienform der Beziehungen, Zeilenabstand, handgezeichneter Stil, Hintergrundmuster und
//! -bild der Map.

mod text;
pub use text::*;

use crate::engine::{always, str_param, CommandSpec};
use crate::model::{Arrow, P_BG_IMAGE, P_LINE_SPACING};
use crate::more::ids_param;
use serde_json::{json, Value as Json};

/// Hintergrundmuster der Arbeitsfläche; „design“ ist der Hintergrund, den ein eigenes Design mitbringt.
pub const TEXTURES: [&str; 11] = ["design", "dots", "lines", "grid", "paper", "linen", "diagonal", "waves", "herringbone", "triangles", "crosses"];

/// Füllungen im handgezeichneten Stil: Schraffur, Kreuzschraffur, Zickzack, Punkte, voll.
pub const SKETCH_FILLS: [&str; 5] = ["hachure", "crosshatch", "zigzag", "dots", "solid"];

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

/// Seiten eines Punkts, an denen eine Beziehung fest ansetzen kann: links, rechts, oben, unten.
pub const SIDES: [&str; 4] = ["left", "right", "top", "bottom"];

/// Liniensprung: Wie eine Beziehung über eine andere hinweggeht, die sie kreuzt.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Jump {
    #[default]
    None,
    Arc,
    Gap,
}

impl Jump {
    pub fn id(self) -> &'static str {
        match self {
            Jump::None => "none",
            Jump::Arc => "arc",
            Jump::Gap => "gap",
        }
    }
    pub fn parse(s: &str) -> Option<Jump> {
        [Jump::None, Jump::Arc, Jump::Gap].into_iter().find(|j| j.id() == s.trim())
    }
}

/// Wegpunkte einer Beziehung, je gemessen von der Mitte zwischen ihren beiden Punkten.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Via {
    len: u8,
    at: [(f32, f32); Via::MAX],
}

impl Via {
    pub const MAX: usize = 8;
    /// Höchstens `MAX` endliche Punkte aus `points`.
    pub fn new(points: impl IntoIterator<Item = (f32, f32)>) -> Via {
        let mut v = Via::default();
        for (x, y) in points.into_iter().filter(|p| p.0.is_finite() && p.1.is_finite()).take(Via::MAX) {
            v.at[usize::from(v.len)] = (x.clamp(-1e6, 1e6), y.clamp(-1e6, 1e6));
            v.len += 1;
        }
        v
    }
    pub fn points(&self) -> &[(f32, f32)] {
        &self.at[..usize::from(self.len)]
    }
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
}

/// Aussehen einer Beziehungslinie.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArrowLook {
    pub shape: LineShape,
    pub dash: Dash,
    pub start: bool,
    pub end: bool,
    pub width: f32,
    /// Lage der Beschriftung entlang der Linie (0 = Anfang, 1 = Ende)
    pub label_at: f32,
    /// Versatz des mittleren Teilstücks einer gewinkelten Linie (Weltkoordinaten)
    pub mid: f32,
    /// Hinter Ästen, Themen und ihrem Text statt davor
    pub back: bool,
    /// Fett, kursiv, unterstrichen der Beschriftung
    pub text: crate::textfmt::TextFmt,
    /// Feste Ansatzseite am Anfang und am Ende (Stelle in `SIDES`), sonst wählt die Führung
    pub sides: [Option<u8>; 2],
    /// Wegpunkte, durch die die Linie läuft
    pub via: Via,
    pub jump: Jump,
}

impl Default for ArrowLook {
    fn default() -> Self {
        ArrowLook { shape: LineShape::Curve, dash: Dash::Dash, start: false, end: true, width: 1.6, label_at: 0.5, mid: 0.0, back: false, text: Default::default(), sides: [None; 2], via: Via::default(), jump: Jump::None }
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
                "label" => l.label_at = v.trim().parse::<f32>().ok().filter(|x| x.is_finite()).unwrap_or(0.5).clamp(0.0, 1.0),
                "mid" => l.mid = v.trim().parse::<f32>().ok().filter(|x| x.is_finite()).unwrap_or(0.0).clamp(-100_000.0, 100_000.0),
                "back" => l.back = v.trim() == "true",
                "text" => l.text = crate::textfmt::TextFmt::decode(v),
                "fromSide" => l.sides[0] = side_of(v),
                "toSide" => l.sides[1] = side_of(v),
                "via" => l.via = Via::new(v.split('/').filter_map(|p| p.split_once(',')).filter_map(|(x, y)| Some((x.trim().parse().ok()?, y.trim().parse().ok()?)))),
                "jump" => l.jump = Jump::parse(v).unwrap_or_default(),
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
        let mut out = format!("shape={shape};dash={};start={};end={};width={}", self.dash.id(), self.start, self.end, self.width);
        if (self.label_at - 0.5).abs() > 1e-4 {
            out.push_str(&format!(";label={}", self.label_at));
        }
        if self.mid.abs() > 1e-3 {
            out.push_str(&format!(";mid={}", self.mid));
        }
        if self.back {
            out.push_str(";back=true");
        }
        if self.text != Default::default() {
            out.push_str(&format!(";text={}", self.text.encode()));
        }
        for (key, side) in ["fromSide", "toSide"].into_iter().zip(self.sides) {
            if let Some(s) = side.and_then(|s| SIDES.get(usize::from(s))) {
                out.push_str(&format!(";{key}={s}"));
            }
        }
        if !self.via.is_empty() {
            let points: Vec<String> = self.via.points().iter().map(|p| format!("{},{}", p.0, p.1)).collect();
            out.push_str(&format!(";via={}", points.join("/")));
        }
        if self.jump != Jump::None {
            out.push_str(&format!(";jump={}", self.jump.id()));
        }
        out
    }
}

fn side_of(v: &str) -> Option<u8> {
    SIDES.iter().position(|s| *s == v.trim()).map(|k| k as u8)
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

/// Übliche Zeilenabstände für die Auswahl in Fenstern und Menüs.
pub const LINE_SPACINGS: [f32; 4] = [1.0, 1.15, 1.5, 2.0];

/// Zeilenabstand eines Punkts (Faktor, 1 = normal).
pub fn line_spacing(n: &crate::model::Node) -> f32 {
    n.prop_f32(P_LINE_SPACING).map_or(1.0, |v| v.clamp(0.8, 3.0))
}

pub fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec {
            id: "node.lineSpacing",
            label: "Zeilenabstand",
            menu: &["Start", "Absatz"],
            shortcut: None,
            params: "{ids?: [Punkte] (sonst der gewählte), value: 0.8–3|null (1 = normal)}",
            enabled: always,
            undoable: true,
            run: |s, p| {
                let v = p.get("value").and_then(Json::as_f64).map(|w| (w as f32).clamp(0.8, 3.0)).filter(|w| (w - 1.0).abs() > 0.001);
                for id in ids_param(s, p)? {
                    if s.map.nodes[id].locked() {
                        return Err(crate::engine::LOCKED.into());
                    }
                    s.map.nodes[id].set_prop(P_LINE_SPACING, v.map(|w| format!("{w}")).as_deref());
                }
                Ok(json!({}))
            },
        },
        CommandSpec {
            id: "arrow.style",
            label: "Beziehung gestalten",
            menu: &["Format", "Beziehung"],
            shortcut: None,
            params: "{index?: number, indices?: [number] (sonst alle), shape?: curve|straight|elbow, dash?: solid|dash|dot, start?: bool (Pfeil am Anfang), end?: bool (Pfeil am Ende), width?: 0.5–8, labelAt?: 0–1 (Lage der Beschriftung entlang der Linie), mid?: number (Versatz des Mittelstücks einer gewinkelten Linie), back?: bool (hinter Themen und Text statt davor), fromSide?: auto|left|right|top|bottom (Ansatzseite am Anfang), toSide?: wie fromSide (am Ende), via?: [[x, y]]|null (bis 8 Wegpunkte, je gemessen von der Mitte zwischen beiden Punkten; hebt eine Biegung von Hand auf), jump?: none|arc|gap (Sprung über gekreuzte Beziehungen), reset?: bool (Aussehen und Farbe wie im Design; Ebene und Verlauf bleiben)}",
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
                let mut sides = [None; 2];
                for (k, key) in ["fromSide", "toSide"].into_iter().enumerate() {
                    sides[k] = match str_param(p, key) {
                        None => None,
                        Some("auto") => Some(None),
                        Some(x) => Some(Some(side_of(x).ok_or_else(|| format!("{key}: auto, left, right, top oder bottom, nicht „{x}“"))?)),
                    };
                }
                let jump = str_param(p, "jump").map(|v| Jump::parse(v).ok_or("jump: none, arc oder gap")).transpose()?;
                let via = match p.get("via") {
                    None => None,
                    Some(Json::Null) => Some(Via::default()),
                    Some(v) => {
                        let list = v.as_array().ok_or("via: Liste von [x, y]")?;
                        let points: Vec<(f32, f32)> = list.iter().filter_map(|p| Some((p.get(0)?.as_f64()? as f32, p.get(1)?.as_f64()? as f32))).collect();
                        if points.len() != list.len() || points.len() > Via::MAX {
                            return Err(format!("via: höchstens {} Punkte [x, y]", Via::MAX));
                        }
                        Some(Via::new(points))
                    }
                };
                let dash = str_param(p, "dash").map(|v| Dash::parse(v).ok_or("dash: solid, dash oder dot")).transpose()?;
                for i in idx {
                    let a = &mut s.map.arrows[i];
                    if p.get("reset").and_then(Json::as_bool) == Some(true) {
                        a.look = ArrowLook::of(a).back.then(|| ArrowLook { back: true, ..Default::default() }.encode());
                        a.color = None;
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
                    if let Some(b) = p.get("back").and_then(Json::as_bool) {
                        l.back = b;
                    }
                    if let Some(t) = p.get("labelAt").and_then(Json::as_f64).filter(|t| t.is_finite()) {
                        l.label_at = (t as f32).clamp(0.0, 1.0);
                    }
                    if let Some(m) = p.get("mid").and_then(Json::as_f64).filter(|m| m.is_finite()) {
                        l.mid = (m as f32).clamp(-100_000.0, 100_000.0);
                    }
                    if let Some(w) = p.get("width").and_then(Json::as_f64) {
                        l.width = (w as f32).clamp(0.5, 8.0);
                    }
                    for k in 0..2 {
                        if let Some(side) = sides[k] {
                            l.sides[k] = side;
                        }
                    }
                    if let Some(j) = jump {
                        l.jump = j;
                    }
                    if let Some(v) = via {
                        l.via = v;
                        if !v.is_empty() {
                            a.bend = None;
                        }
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
            params: "{handDrawn?: bool (handgezeichneter Stil), texture?: design (Hintergrund eines kreativen Designs)|dots|lines|grid|paper|linen|diagonal|waves|herringbone|triangles|crosses|none, fill?: hachure|crosshatch|zigzag|dots|solid (Füllung im handgezeichneten Stil), gradient?: \"#rrggbb\"|null (Verlauf der Arbeitsfläche nach unten), image?: Bilddatei|data:-Adresse|null (Hintergrundbild, in die Datei übernommen)}",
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
                if let Some(f) = str_param(p, "fill") {
                    s.map.style.sketch_fill = match f {
                        "solid" | "" | "none" => None,
                        f => Some(SKETCH_FILLS.iter().find(|x| **x == f).ok_or_else(|| format!("unbekannte Füllung „{f}“ ({})", SKETCH_FILLS.join(", ")))?.to_string()),
                    };
                }
                if let Some(g) = p.get("gradient") {
                    s.map.style.gradient = match g.as_str() {
                        None | Some("") | Some("none") => None,
                        Some(c) => Some(crate::theme::valid_color(c).ok_or_else(|| format!("ungültige Farbe „{c}“"))?),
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
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::Session;
    use crate::model::Map;

    /// Die Ebene steht in der Datei, übersteht das Zurücksetzen und ist ohne Angabe vorn.
    #[test]
    fn relation_goes_behind_the_topics() {
        let mut m = Map::new("M");
        let (a, b) = (m.add_child(m.root, "A"), m.add_child(m.root, "B"));
        let mut s = Session::new(m);
        s.execute("arrow.add", json!({"from": a, "to": b})).unwrap();
        assert!(!ArrowLook::of(&s.map.arrows[0]).back);
        s.execute("arrow.style", json!({"index": 0, "back": true, "width": 3})).unwrap();
        let file = crate::mm::parse(&crate::mm::write(&s.map)).unwrap();
        assert!(ArrowLook::of(&file.arrows[0]).back);
        assert_eq!(s.execute("inspect.arrows", json!({})).unwrap()[0]["back"], true);
        s.execute("arrow.set", json!({"index": 0, "color": "#aa3344"})).unwrap();
        s.execute("arrow.style", json!({"index": 0, "reset": true})).unwrap();
        assert_eq!(ArrowLook::of(&s.map.arrows[0]), ArrowLook { back: true, ..Default::default() });
        assert_eq!(s.map.arrows[0].color, None, "wie im Design, auch die Farbe");
        s.execute("arrow.style", json!({"index": 0, "back": false})).unwrap();
        assert_eq!(ArrowLook::of(&s.map.arrows[0]), ArrowLook::default());
    }

    #[test]
    fn arrow_style_canvas_and_spacing_roundtrip() {
        let mut s = Session::new(crate::model::Map::new("M"));
        s.execute("node.addChild", json!({"text": "A"})).unwrap();
        let a = s.sel;
        s.execute("node.addChild", json!({"path": "", "text": "B"})).unwrap();
        let b = s.sel;
        s.execute("node.lineSpacing", json!({"ids": [a], "value": 1.5})).unwrap();
        s.execute("arrow.add", json!({"from": a, "to": b})).unwrap();
        s.execute("arrow.style", json!({"index": 0, "shape": "straight", "dash": "solid", "start": true, "width": 3})).unwrap();
        assert!(s.execute("arrow.style", json!({"index": 0, "shape": "zickzack"})).is_err());
        s.execute("style.canvas", json!({"handDrawn": true, "texture": "linen", "image": "data:image/png;base64,AAAA", "fill": "crosshatch", "gradient": "#ddeeff"})).unwrap();
        assert!(s.execute("style.canvas", json!({"fill": "kritzel"})).is_err());
        let m = crate::mm::parse(&crate::mm::write(&s.map)).unwrap();
        assert!((line_spacing(&m.nodes[m.nodes[m.root].children[0]]) - 1.5).abs() < 1e-6);
        let al = ArrowLook::of(&m.arrows[0]);
        assert_eq!((al.shape, al.dash, al.start, al.end, al.width), (LineShape::Straight, Dash::Solid, true, true, 3.0));
        assert!(m.style.hand_drawn);
        assert_eq!(m.style.texture.as_deref(), Some("linen"));
        assert_eq!(m.style.sketch_fill.as_deref(), Some("crosshatch"));
        assert_eq!(m.style.gradient.as_deref(), Some("#ddeeff"));
        assert_eq!(m.nodes[m.root].prop(P_BG_IMAGE), Some("data:image/png;base64,AAAA"));
        assert_eq!(from_freeplane(Some("LINE"), Some("2 7"), None, Some("NONE"), Some("DEFAULT")).map(|s| ArrowLook::decode(&s).dash), Some(Dash::Dot));
        assert_eq!(from_freeplane(None, None, None, Some("NONE"), Some("DEFAULT")), None);
    }

    #[test]
    fn arrow_label_position_mid_and_reattach() {
        let mut s = Session::new(crate::model::Map::new("M"));
        let ids: Vec<_> = ["A", "B", "C"].iter().map(|t| s.execute("node.addChild", json!({"path": "", "text": t})).map(|_| s.sel).unwrap()).collect();
        s.execute("arrow.add", json!({"from": ids[0], "to": ids[1], "label": "x"})).unwrap();
        s.execute("arrow.style", json!({"index": 0, "shape": "elbow", "labelAt": 0.2, "mid": -35})).unwrap();
        s.execute("arrow.set", json!({"index": 0, "bend": [[10, 10], [20, 20]]})).unwrap();
        s.execute("arrow.set", json!({"index": 0, "to": ids[2]})).unwrap();
        assert!(s.execute("arrow.set", json!({"index": 0, "to": ids[0]})).is_err());
        let m = crate::mm::parse(&crate::mm::write(&s.map)).unwrap();
        let a = &m.arrows[0];
        assert_eq!(m.nodes[a.to].text, "C");
        assert_eq!(a.bend, None, "umgehängt: alte Biegung verworfen");
        let l = ArrowLook::of(a);
        assert!((l.label_at - 0.2).abs() < 1e-6 && (l.mid + 35.0).abs() < 1e-4);
        assert_eq!(ArrowLook::default().encode(), "shape=curve;dash=dash;start=false;end=true;width=1.6");
    }
}
