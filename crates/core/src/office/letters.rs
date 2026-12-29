//! Textformat eines Punkts für Word, PowerPoint und die Zwischenablage: nur, was am Punkt selbst eingestellt ist. Alles
//! andere bestimmen die Vorlagen des Dokuments.

use super::*;
use crate::look::{Caps, Strike, Underline};
use crate::model::Node;
use ecolor::Color32;

/// Weiße Fläche, auf der der Text im Dokument steht
const PAPER: Color32 = Color32::WHITE;

pub(crate) struct Letters {
    bold: Option<bool>,
    italic: bool,
    underline: Option<Underline>,
    strike: Option<Strike>,
    caps: Option<Caps>,
    /// zusätzlicher Abstand in Punkt
    spacing: f32,
    font: Option<String>,
    color: Option<Color32>,
    fill: Option<Color32>,
    /// Verhältnis zur üblichen Größe
    pub scale: f32,
}

impl Letters {
    pub fn of(n: &Node) -> Letters {
        let hex = |c: &Option<String>| c.as_deref().and_then(crate::theme::parse_hex);
        let fill = hex(&n.background);
        // ohne eigene Schriftfarbe wählt die Map auf einer Füllung selbst; eine Farbe, die nur auf dem
        // Punkt lesbar war, verschwände auf dem weißen Blatt
        let color = match (hex(&n.text_color), fill) {
            (None, Some(f)) => Some(xlsx::ink_on(f)),
            (Some(c), None) if crate::edraw::mode::contrast(c, PAPER) < 1.5 => None,
            (c, _) => c,
        };
        Letters {
            bold: if n.bold { Some(true) } else { n.not_bold.then_some(false) },
            italic: n.italic,
            underline: crate::look::underline(n),
            strike: crate::look::strike(n),
            caps: crate::look::caps(n),
            spacing: crate::look::letter_spacing(n),
            font: n.font.clone(),
            color,
            fill,
            scale: n.font_scale.unwrap_or(1.0),
        }
    }

    /// Farben, Schrift und Größe als CSS; `base`: übliche Größe in Punkt.
    pub fn css(&self, base: f32) -> String {
        let mut s = Vec::new();
        s.extend(self.color.map(|c| format!("color:#{}", rgb(c))));
        s.extend(self.fill.map(|c| format!("background:#{}", rgb(c))));
        // Anführungszeichen hat kein Schriftname, sie beendeten hier die Angabe
        s.extend(self.font.as_ref().map(|f| format!("font-family:'{}'", xa(&f.replace(['\'', ';'], "")))));
        if self.scale != 1.0 {
            s.push(format!("font-size:{}pt", (base * self.scale * 10.0).round() / 10.0));
        }
        s.join(";")
    }

    pub fn filled(&self) -> bool {
        self.fill.is_some()
    }

    /// `w:rPr` für Word; `half`: Größe der Vorlage in halben Punkt. Word verlangt diese Reihenfolge.
    pub fn word(&self, half: u32) -> String {
        let mut s = String::new();
        if let Some(f) = &self.font {
            s.push_str(&format!("<w:rFonts w:ascii=\"{0}\" w:hAnsi=\"{0}\" w:cs=\"{0}\"/>", xa(f)));
        }
        s.push_str(match self.bold {
            Some(true) => "<w:b/>",
            Some(false) => "<w:b w:val=\"0\"/>",
            None => "",
        });
        s.push_str(if self.italic { "<w:i/>" } else { "" });
        s.push_str(match self.caps {
            Some(Caps::All) => "<w:caps/>",
            Some(Caps::Small) => "<w:smallCaps/>",
            None => "",
        });
        s.push_str(match self.strike {
            Some(Strike::Single) => "<w:strike/>",
            Some(Strike::Double) => "<w:dstrike/>",
            None => "",
        });
        if let Some(c) = self.color {
            s.push_str(&format!("<w:color w:val=\"{}\"/>", rgb(c)));
        }
        if self.spacing != 0.0 {
            s.push_str(&format!("<w:spacing w:val=\"{}\"/>", (self.spacing * 20.0).round() as i32));
        }
        if self.scale != 1.0 {
            // Word kennt 1 bis 1638 Punkt
            s.push_str(&format!("<w:sz w:val=\"{}\"/>", ((half as f32 * self.scale).round() as u32).clamp(2, 3276)));
        }
        if let Some(u) = self.underline {
            let kind = match u {
                Underline::Single => "single",
                Underline::Words => "words",
                Underline::Double => "double",
                Underline::Thick => "thick",
                Underline::Dotted => "dotted",
                Underline::Dashed => "dash",
                Underline::LongDash => "dashLong",
                Underline::DotDash => "dotDash",
                Underline::DotDotDash => "dotDotDash",
                Underline::Wavy => "wave",
            };
            s.push_str(&format!("<w:u w:val=\"{kind}\"/>"));
        }
        if let Some(f) = self.fill {
            s.push_str(&format!("<w:shd w:val=\"clear\" w:color=\"auto\" w:fill=\"{}\"/>", rgb(f)));
        }
        if s.is_empty() { s } else { format!("<w:rPr>{s}</w:rPr>") }
    }

    /// `a:rPr` für PowerPoint: Größe in 1/100 Punkt, `bold` wie auf der Folie üblich, `link` als letztes Element.
    pub fn slide(&self, size: u32, bold: bool, link: &str) -> String {
        let mut a = format!(" sz=\"{}\" b=\"{}\"", slide_size(size, self.scale), u8::from(self.bold.unwrap_or(bold)));
        a.push_str(if self.italic { " i=\"1\"" } else { "" });
        if let Some(u) = self.underline {
            let kind = match u {
                Underline::Single => "sng",
                Underline::Words => "words",
                Underline::Double => "dbl",
                Underline::Thick => "heavy",
                Underline::Dotted => "dotted",
                Underline::Dashed => "dash",
                Underline::LongDash => "dashLong",
                Underline::DotDash => "dotDash",
                Underline::DotDotDash => "dotDotDash",
                Underline::Wavy => "wavy",
            };
            a.push_str(&format!(" u=\"{kind}\""));
        }
        a.push_str(match self.strike {
            Some(Strike::Single) => " strike=\"sngStrike\"",
            Some(Strike::Double) => " strike=\"dblStrike\"",
            None => "",
        });
        a.push_str(match self.caps {
            Some(Caps::All) => " cap=\"all\"",
            Some(Caps::Small) => " cap=\"small\"",
            None => "",
        });
        if self.spacing != 0.0 {
            a.push_str(&format!(" spc=\"{}\"", (self.spacing * 100.0).round() as i32));
        }
        let mut inner = String::new();
        if let Some(c) = self.color {
            inner.push_str(&format!("<a:solidFill><a:srgbClr val=\"{}\"/></a:solidFill>", rgb(c)));
        }
        if let Some(f) = self.fill {
            inner.push_str(&format!("<a:highlight><a:srgbClr val=\"{}\"/></a:highlight>", rgb(f)));
        }
        if let Some(f) = &self.font {
            inner.push_str(&format!("<a:latin typeface=\"{0}\"/><a:cs typeface=\"{0}\"/>", xa(f)));
        }
        format!("<a:rPr lang=\"de-AT\"{a} dirty=\"0\">{inner}{link}</a:rPr>")
    }
}

/// Größe in 1/100 Punkt; PowerPoint kennt 1 bis 4000 Punkt.
pub(super) fn slide_size(size: u32, scale: f32) -> u32 {
    ((size as f32 * scale / 10.0).round() as u32 * 10).clamp(100, 400_000)
}

fn rgb(c: Color32) -> String {
    format!("{:02X}{:02X}{:02X}", c.r(), c.g(), c.b())
}
