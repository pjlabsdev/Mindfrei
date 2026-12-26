//! Gestaltung einer Map.

use super::*;

/// Gestaltung der ganzen Map – wird in der Datei mitgespeichert.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MapStyle {
    pub layout: LayoutKind,
    /// Form der Unterpunkte (ab Ebene 2)
    pub shape: Shape,
    /// Form der Hauptthemen und freien Themen; None = gefüllte Blöcke
    #[serde(default)]
    pub main_shape: Option<Shape>,
    pub line: LineStyle,
    /// Hauptäste und Unterpunkte durchnummerieren (1., 1.1 …)
    pub numbering: bool,
    /// Jeder Hauptast in eigener Farbe; aus = alle in der ersten Farbe
    pub rainbow: bool,
    /// Kanten in Astfarbe (sonst grau)
    pub colored_lines: bool,
    /// Farbthema der Map (Name); leer = Thema der Oberfläche
    #[serde(default)]
    pub theme: Option<String>,
    /// Seiteneinrichtung (siehe `page::PageSetup::encode`)
    #[serde(default)]
    pub page: Option<String>,
    /// Abstand zwischen Punkten (1.0 = normal)
    #[serde(default = "one")]
    pub spacing: f32,
    /// Punktraster im Hintergrund
    #[serde(default = "yes")]
    pub grid: bool,
    /// Aussehen des Rasters und Ausrichten daran
    #[serde(default)]
    pub grid_setup: crate::grid::GridSetup,
    /// eigene Hintergrundfarbe
    #[serde(default)]
    pub background: Option<String>,
    /// Schriftart der ganzen Map (None = Standard)
    #[serde(default)]
    pub font: Option<String>,
    /// Wasserzeichen (z. B. „Entwurf“, „Vertraulich“) über der ganzen Map
    #[serde(default)]
    pub watermark: Option<String>,
    /// Lage, Größe, Farbe und Deckkraft des Wasserzeichens
    #[serde(default)]
    pub watermark_look: crate::watermark::WatermarkLook,
    /// handgezeichneter Stil (leicht zittrige Linien und Rahmen)
    #[serde(default)]
    pub hand_drawn: bool,
    /// Hintergrundmuster (siehe `look::TEXTURES`)
    #[serde(default)]
    pub texture: Option<String>,
    /// Füllung im handgezeichneten Stil (siehe `look::SKETCH_FILLS`); None = voll
    #[serde(default)]
    pub sketch_fill: Option<String>,
    /// Farbverlauf der Arbeitsfläche: von der Hintergrundfarbe nach unten zu dieser Farbe (#rrggbb)
    #[serde(default)]
    pub gradient: Option<String>,
    /// Designvorlage wie in EdrawMind (Nummer, siehe `edraw`): Form, Füllung, Rand, Textfarbe
    /// und Linie je Ebene. None = Gestaltung über `shape`/`line`/`theme`.
    #[serde(default)]
    pub design: Option<u16>,
    /// Farbschema wie in EdrawMind (Nummer); None = das des Designs bzw. Farbthemas
    #[serde(default)]
    pub palette: Option<u16>,
}

pub(super) fn one() -> f32 {
    1.0
}

pub(super) fn yes() -> bool {
    true
}

impl Default for MapStyle {
    fn default() -> Self {
        MapStyle { layout: LayoutKind::Mindmap, shape: Shape::Underline, main_shape: None, line: LineStyle::Curve, numbering: false, rainbow: true, colored_lines: true, theme: None, page: None, spacing: 1.0, grid: true, grid_setup: Default::default(), background: None, font: None, watermark: None, watermark_look: Default::default(), hand_drawn: false, texture: None, sketch_fill: None, gradient: None, design: None, palette: None }
    }
}

impl MapStyle {
    /// Übernimmt eine Designvorlage: Formen, Linien, Farben und Schrift, samt Hintergrund.
    pub fn set_design(&mut self, d: &crate::edraw::D) {
        self.design = Some(d.id);
        self.palette = None;
        self.theme = Some(d.name.to_string());
        self.shape = d.shape();
        self.main_shape = None;
        self.line = d.line();
        self.rainbow = d.rainbow;
        self.colored_lines = true;
        self.font = crate::edraw::own::font(d.id).map(String::from);
        self.background = None;
        self.hand_drawn = d.hand_drawn();
        self.texture = d.paper.then(|| "paper".to_string());
        if crate::edraw::own::motif(d.id).is_some() {
            // eigener (oder leerer) Hintergrund des Designs statt Muster und Verlauf
            self.texture = crate::edraw::own::backdrop(d.id).then(|| "design".to_string());
            self.gradient = None;
        }
    }

    /// Form, die alle Themen außer der Mitte haben; None = Haupt- und Unterthemen verschieden
    pub fn one_shape(&self) -> Option<Shape> {
        self.main_shape.filter(|m| *m == self.shape && self.design.is_none())
    }

    /// Sitzt die Linie eines Punkts dieser Ebene am unteren Rand (Unterstrich)?
    pub fn underlined(&self, depth: usize) -> bool {
        match depth {
            0 => false,
            1 => self.main_shape == Some(Shape::Underline),
            _ => self.shape == Shape::Underline,
        }
    }

    pub fn encode(&self) -> String {
        let mut s = format!(
            "layout={};shape={};line={};numbering={};rainbow={};coloredLines={}",
            self.layout.id(),
            self.shape.id(),
            self.line.id(),
            self.numbering,
            self.rainbow,
            self.colored_lines
        );
        if let Some(m) = self.main_shape {
            s.push_str(&format!(";mainShape={}", m.id()));
        }
        if let Some(t) = &self.theme {
            s.push_str(&format!(";theme={}", t.replace([';', '='], "")));
        }
        if let Some(p) = &self.page {
            s.push_str(&format!(";page={}", p.replace([';', '='], "")));
        }
        if (self.spacing - 1.0).abs() > 0.01 {
            s.push_str(&format!(";spacing={}", self.spacing));
        }
        if !self.grid {
            s.push_str(";grid=false");
        }
        if self.grid_setup != Default::default() {
            s.push_str(&format!(";gridSetup={}", self.grid_setup.encode()));
        }
        if let Some(b) = &self.background {
            s.push_str(&format!(";background={b}"));
        }
        if let Some(f) = &self.font {
            s.push_str(&format!(";font={}", f.replace([';', '='], "")));
        }
        if let Some(w) = &self.watermark {
            s.push_str(&format!(";watermark={}", w.replace([';', '='], " ").trim()));
            if self.watermark_look != Default::default() {
                s.push_str(&format!(";watermarkLook={}", self.watermark_look.encode()));
            }
        }
        if self.hand_drawn {
            s.push_str(";handDrawn=true");
        }
        if let Some(t) = &self.texture {
            s.push_str(&format!(";texture={t}"));
        }
        if let Some(f) = &self.sketch_fill {
            s.push_str(&format!(";sketchFill={f}"));
        }
        if let Some(g) = &self.gradient {
            s.push_str(&format!(";gradient={g}"));
        }
        if let Some(d) = self.design {
            s.push_str(&format!(";design={d}"));
        }
        if let Some(p) = self.palette {
            s.push_str(&format!(";palette={p}"));
        }
        s
    }
    pub fn decode(s: &str) -> Self {
        let mut st = MapStyle::default();
        for part in s.split(';') {
            let Some((k, v)) = part.split_once('=') else { continue };
            match k.trim() {
                "layout" => st.layout = LayoutKind::parse(v).unwrap_or(st.layout),
                "shape" => st.shape = Shape::parse(v).unwrap_or(st.shape),
                "mainShape" => st.main_shape = Shape::parse(v),
                "line" => st.line = LineStyle::parse(v).unwrap_or(st.line),
                "numbering" => st.numbering = v.trim() == "true",
                "rainbow" => st.rainbow = v.trim() != "false",
                "coloredLines" => st.colored_lines = v.trim() != "false",
                "theme" => st.theme = Some(v.trim().to_string()).filter(|t| !t.is_empty()),
                "page" => st.page = Some(v.trim().to_string()).filter(|t| !t.is_empty()),
                "spacing" => st.spacing = v.trim().parse::<f32>().ok().filter(|x| x.is_finite()).unwrap_or(1.0).clamp(0.4, 3.0),
                "grid" => st.grid = v.trim() != "false",
                "gridSetup" => st.grid_setup = crate::grid::GridSetup::decode(v),
                "background" => st.background = crate::theme::valid_color(v),
                // auch hier fehlende Schriften behalten: auf dem anderen Rechner sind sie vielleicht da
                "font" => st.font = Some(v.trim().to_string()).filter(|f| !f.is_empty()).map(|f| crate::fonts::choose(&f).map(String::from).unwrap_or(f)),
                "watermark" => st.watermark = Some(v.trim().to_string()).filter(|t| !t.is_empty()),
                "watermarkLook" => st.watermark_look = crate::watermark::WatermarkLook::decode(v),
                "handDrawn" => st.hand_drawn = v.trim() == "true",
                "texture" => st.texture = crate::look::TEXTURES.iter().find(|t| **t == v.trim()).map(|t| t.to_string()),
                "sketchFill" => st.sketch_fill = crate::look::SKETCH_FILLS.iter().find(|t| **t == v.trim()).map(|t| t.to_string()),
                "gradient" => st.gradient = crate::theme::valid_color(v),
                "design" => st.design = crate::edraw::design_named(v).map(|d| d.id),
                "palette" => st.palette = crate::edraw::palette_named(v).map(|p| p.id),
                _ => {}
            }
        }
        st
    }
}
