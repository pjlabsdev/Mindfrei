//! Aussehen von Text aus Word und anderen Programmen. In einer Mindmap gilt es für das ganze Thema:
//! Übernommen wird, was in einer Zeile durchgehend gilt, nicht ein einzelnes fettes Wort.

use super::{value, Line};
use crate::look::{set_caps, set_letter_spacing, set_strike, set_underline, Caps, Strike, Underline};
use crate::model::Node;

mod cell;
mod topic;
mod word;

/// Aussehen einer Stelle im Text; leer = wie der Grundtext.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Look {
    bold: bool,
    /// ausdrücklich nicht fett, nur aus Word-Dateien
    light: bool,
    italic: bool,
    strike: Option<Strike>,
    caps: Option<Caps>,
    underline: Option<Underline>,
    color: Option<String>,
    fill: Option<String>,
    font: Option<&'static str>,
    pt: Option<f32>,
    /// zusätzlicher Abstand der Zeichen in Punkt
    spacing: Option<f32>,
}

impl Look {
    /// Nur, was an beiden Stellen gilt.
    fn common(&mut self, o: &Look) {
        self.bold &= o.bold;
        self.light &= o.light;
        self.italic &= o.italic;
        if self.strike != o.strike {
            self.strike = None;
        }
        if self.caps != o.caps {
            self.caps = None;
        }
        if self.underline != o.underline {
            self.underline = None;
        }
        if self.color != o.color {
            self.color = None;
        }
        if self.fill != o.fill {
            self.fill = None;
        }
        if self.font != o.font {
            self.font = None;
        }
        if self.pt != o.pt {
            self.pt = None;
        }
        if self.spacing != o.spacing {
            self.spacing = None;
        }
    }

    /// Was eine Marke ändert.
    fn tag(&mut self, name: &str, tag: &str) {
        match name {
            "b" | "strong" => self.bold = true,
            "i" | "em" => self.italic = true,
            "u" | "ins" => self.underline = self.underline.or(Some(Underline::Single)),
            "s" | "strike" | "del" => self.strike = self.strike.or(Some(Strike::Single)),
            "mark" => self.fill = Some("#ffff00".into()),
            "font" => {
                if let Some(c) = value(tag, "color") {
                    self.color = color(c);
                }
                if let Some(f) = value(tag, "face") {
                    self.font = font(f);
                }
            }
            _ => {}
        }
        let style = crate::more::decode_entities(value(tag, "style").unwrap_or_default());
        for (key, v) in style.split(';').filter_map(|d| d.split_once(':')) {
            self.css(key.trim().to_ascii_lowercase().as_str(), v.trim());
        }
        // ein Link ist überall blau und unterstrichen, das ist keine Einstellung
        if name == "a" {
            (self.color, self.underline) = (None, None);
        }
        // eine Überschrift ist von sich aus groß und fett; in der Map zeigt das ihre Ebene
        if matches!(name, "h1" | "h2" | "h3" | "h4" | "h5" | "h6") {
            (self.bold, self.pt, self.font) = (false, None, None);
        }
    }

    fn css(&mut self, key: &str, v: &str) {
        let low = v.to_ascii_lowercase();
        match key {
            "font-weight" => self.bold = low.starts_with("bold") || low.parse::<f32>().is_ok_and(|w| w >= 600.0),
            "font-style" => self.italic = low.starts_with("italic") || low.starts_with("oblique"),
            "text-decoration" | "text-decoration-line" => {
                if low.contains("line-through") {
                    self.strike = Some(if low.contains("double") { Strike::Double } else { Strike::Single });
                }
                if low.contains("underline") {
                    let kind = [("double", Underline::Double), ("dotted", Underline::Dotted), ("dashed", Underline::Dashed), ("wavy", Underline::Wavy)];
                    self.underline = Some(kind.iter().find(|k| low.contains(k.0)).map_or(Underline::Single, |k| k.1));
                }
            }
            "text-line-through" if low == "double" => self.strike = Some(Strike::Double),
            "text-decoration-style" if low == "double" && self.strike.is_some() => self.strike = Some(Strike::Double),
            "font-variant" | "font-variant-caps" if low.contains("small-caps") => self.caps = Some(Caps::Small),
            "font-variant" | "font-variant-caps" if self.caps == Some(Caps::Small) => self.caps = None,
            "text-transform" if low == "uppercase" => self.caps = Some(Caps::All),
            "text-transform" if self.caps == Some(Caps::All) => self.caps = None,
            // so nennt Word seine Arten
            "text-underline" => {
                self.underline = match low.split_whitespace().next().unwrap_or("") {
                    "none" => None,
                    "words" => Some(Underline::Words),
                    "double" => Some(Underline::Double),
                    "thick" => Some(Underline::Thick),
                    t if t.starts_with("dotted") => Some(Underline::Dotted),
                    t if t.starts_with("dash-long") => Some(Underline::LongDash),
                    t if t.starts_with("dot-dot-dash") => Some(Underline::DotDotDash),
                    t if t.starts_with("dot-dash") => Some(Underline::DotDash),
                    t if t.starts_with("dash") => Some(Underline::Dashed),
                    t if t.starts_with("wav") => Some(Underline::Wavy),
                    _ => Some(Underline::Single),
                }
            }
            "color" => self.color = color(&low),
            "background" | "background-color" | "mso-highlight" => self.fill = color(&low),
            "font-family" => self.font = font(v),
            "font-size" => self.pt = size(&low),
            "letter-spacing" => self.spacing = low.strip_suffix("pt").and_then(|v| v.trim().parse().ok()).filter(|v| crate::look::LETTER_SPACING.contains(v)),
            _ => {}
        }
    }

    /// Am Thema; `base`: Größe des Grundtexts in Punkt, die Größe gilt im Verhältnis dazu.
    pub(crate) fn apply(&self, n: &mut Node, base: f32) {
        n.bold |= self.bold;
        n.italic |= self.italic;
        if self.strike.is_some() {
            set_strike(n, self.strike);
        }
        if self.caps.is_some() {
            set_caps(n, self.caps);
        }
        if self.underline.is_some() {
            set_underline(n, self.underline);
        }
        if let Some(s) = self.spacing {
            set_letter_spacing(n, s);
        }
        n.text_color = self.color.clone().or(n.text_color.take());
        n.background = self.fill.clone().or(n.background.take());
        n.font = self.font.map(String::from).or(n.font.take());
        if let Some(f) = self.pt.map(|pt| (pt / base).clamp(crate::model::FONT_SCALE_MIN, crate::model::FONT_SCALE_MAX)).filter(|f| (f - 1.0).abs() > 0.01) {
            n.font_scale = Some(f);
        }
    }
}

/// Farbe einer Fläche als `#rrggbb`, auch Schwarz, Weiß und Grau.
pub(super) fn ground(v: &str) -> Option<String> {
    rgb(v).map(|[r, g, b]| format!("#{r:02x}{g:02x}{b:02x}"))
}

/// Farbe als `#rrggbb`. Schwarz, Weiß und Grau sind fast immer die Grundfarbe eines Dokuments oder einer
/// Webseite: Dann bleibt die Farbe des Designs, die auch auf dunklem Papier lesbar ist.
fn color(v: &str) -> Option<String> {
    let [r, g, b] = rgb(v)?;
    if r.max(g).max(b) - r.min(g).min(b) > 16 { ground(v) } else { None }
}

fn rgb(v: &str) -> Option<[u8; 3]> {
    let v = v.trim().to_ascii_lowercase();
    Some(if let Some(rest) = v.strip_prefix("rgb") {
        let parts: Vec<f32> = rest.trim_start_matches('a').trim_start_matches('(').split(|c: char| c == ',' || c == '/' || c == ')' || c.is_whitespace()).filter_map(|p| p.parse().ok()).collect();
        if parts.get(3) == Some(&0.0) {
            return None;
        }
        [*parts.first()?, *parts.get(1)?, *parts.get(2)?].map(|x| x.clamp(0.0, 255.0) as u8)
    } else if let Some(hex) = v.split_whitespace().next().filter(|h| h.starts_with('#')) {
        let short = hex.len() == 4 && hex.is_ascii();
        let long: String = if short { hex[1..].chars().flat_map(|c| [c, c]).collect() } else { hex[1..].into() };
        let c = crate::theme::parse_hex(&long)?;
        [c.r(), c.g(), c.b()]
    } else {
        // die Farben, die Word beim Namen nennt
        match v.split_whitespace().next()? {
            "red" => [255, 0, 0],
            "yellow" => [255, 255, 0],
            "lime" => [0, 255, 0],
            "green" => [0, 128, 0],
            "blue" => [0, 0, 255],
            "navy" => [0, 0, 128],
            "aqua" | "cyan" => [0, 255, 255],
            "teal" => [0, 128, 128],
            "fuchsia" | "magenta" => [255, 0, 255],
            "purple" => [128, 0, 128],
            "maroon" => [128, 0, 0],
            "olive" => [128, 128, 0],
            "orange" => [255, 165, 0],
            "white" => [255; 3],
            "black" => [0; 3],
            "gray" | "grey" => [128; 3],
            "silver" => [192; 3],
            _ => return None,
        }
    })
}

/// Erste Schrift der Aufzählung, wenn es sie hier gibt.
fn font(v: &str) -> Option<&'static str> {
    crate::fonts::choose(v.split(',').next()?.trim().trim_matches(['"', '\'']))
}

/// Größe in Punkt; andere Einheiten hängen vom Umfeld ab.
pub(super) fn size(v: &str) -> Option<f32> {
    let n = |unit: &str| v.strip_suffix(unit).and_then(|n| n.trim().parse::<f32>().ok());
    n("pt").or_else(|| n("px").map(|p| p * 0.75)).filter(|p| p.is_finite() && (1.0..=400.0).contains(p))
}

/// Offene Marken mit dem Aussehen des Texts darin.
#[derive(Default)]
pub(super) struct Open(Vec<(String, Look)>);

impl Open {
    pub(super) fn now(&self) -> Look {
        self.0.last().map(|o| o.1.clone()).unwrap_or_default()
    }

    pub(super) fn tag(&mut self, name: &str, tag: &str) {
        if matches!(name, "br" | "img" | "hr" | "meta" | "link" | "input" | "col" | "wbr" | "") || name.starts_with(['!', '?']) || tag.ends_with('/') {
            return;
        }
        if tag.starts_with('/') {
            if let Some(at) = self.0.iter().rposition(|o| o.0 == name) {
                self.0.truncate(at);
            }
            return;
        }
        // Absatz und Listenpunkt enden auch ohne Schlussmarke, wenn der nächste beginnt
        if matches!(name, "p" | "li") {
            let from = self.0.iter().rposition(|o| matches!(o.0.as_str(), "ul" | "ol")).map_or(0, |i| i + 1);
            if let Some(at) = self.0[from..].iter().position(|o| o.0 == name) {
                self.0.truncate(from + at);
            }
        }
        // kaputte Dateien öffnen ohne Ende
        if self.0.len() < 200 {
            let mut look = self.now();
            look.tag(name, tag);
            self.0.push((name.into(), look));
        }
    }
}

/// Aussehen einer Stelle zu dem der Zeile nehmen.
pub(crate) fn add(line: &mut Option<Look>, look: Look) {
    match line {
        Some(l) => l.common(&look),
        None => *line = Some(look),
    }
}

/// Grundtext ist, was in mehr als der Hälfte der Zeilen steht oder in Word in der Vorlage „Standard“:
/// Schrift und Größe davon gelten nicht als Einstellung. Gibt die Größe zurück, mit der sich die übrigen
/// vergleichen.
pub(super) fn base(lines: &mut [Line], html: &str) -> f32 {
    let normal = html.find("MsoNormal").and_then(|i| html[i..].split('}').next());
    let of = |key: &str| normal.and_then(|n| n.split(key).nth(1)?.split(';').next()).map(str::trim);
    let (normal_pt, normal_font) = (of("font-size:").and_then(size), of("font-family:").and_then(font));
    let half = lines.len() / 2;
    let looks = || lines.iter().filter_map(|l| l.look.as_ref());
    // bei einer Zeile zählt nur Word, dort steht die Vorlage zum Vergleich daneben
    let known = lines.len() > 1 || normal.is_some();
    let most_pt = looks().filter_map(|l| l.pt).find(|p| looks().filter(|l| l.pt == Some(*p)).count() > half.max(1));
    let most_font = looks().filter_map(|l| l.font).find(|f| looks().filter(|l| l.font == Some(*f)).count() > half.max(1));
    let font = most_font.or(normal_font);
    let pt = most_pt.or(normal_pt).unwrap_or(super::BASE_PT);
    for l in lines.iter_mut().filter_map(|l| l.look.as_mut()) {
        if !known || l.font == font {
            l.font = None;
        }
        if !known {
            l.pt = None;
        }
    }
    pt
}
