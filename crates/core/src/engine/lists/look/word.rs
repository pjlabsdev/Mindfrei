//! Aussehen aus den Angaben einer Word-Datei (`w:rPr`).

use super::*;
use crate::import::El;

/// Die festen Farben des Textmarkers in Word.
const MARKERS: [(&str, &str); 12] = [
    ("yellow", "#ffff00"),
    ("green", "#00ff00"),
    ("cyan", "#00ffff"),
    ("magenta", "#ff00ff"),
    ("blue", "#0000ff"),
    ("red", "#ff0000"),
    ("darkBlue", "#00008b"),
    ("darkCyan", "#008b8b"),
    ("darkGreen", "#006400"),
    ("darkMagenta", "#8b008b"),
    ("darkRed", "#8b0000"),
    ("darkYellow", "#808000"),
];

/// Eine Art ein- oder ausschalten; „aus“ betrifft nur sie selbst, nicht die andere.
fn switch<T: PartialEq>(at: &mut Option<T>, kind: T, on: bool) {
    if on {
        *at = Some(kind);
    } else if at.as_ref() == Some(&kind) {
        *at = None;
    }
}

impl Look {
    /// Was die Angaben eines Textstücks oder seiner Vorlage ändern.
    pub(crate) fn word(&mut self, pr: &El) {
        for e in &pr.children {
            let val = e.attr("val").unwrap_or("");
            let on = !matches!(val, "0" | "false" | "off" | "none");
            match e.local() {
                "b" => (self.bold, self.light) = (on, !on),
                "i" => self.italic = on,
                "strike" => switch(&mut self.strike, Strike::Single, on),
                "dstrike" => switch(&mut self.strike, Strike::Double, on),
                "caps" => switch(&mut self.caps, Caps::All, on),
                "smallCaps" => switch(&mut self.caps, Caps::Small, on),
                "color" => self.color = color(&format!("#{val}")),
                "spacing" => self.spacing = val.parse::<f32>().ok().map(|v| v / 20.0).filter(|v| crate::look::LETTER_SPACING.contains(v)),
                "sz" => self.pt = val.parse::<f32>().ok().map(|v| v / 2.0).filter(|v| (1.0..=400.0).contains(v)),
                // eine Schrift aus dem Design des Dokuments ist keine Einstellung
                "rFonts" => self.font = if e.attr("asciiTheme").is_some() { None } else { e.attr("ascii").or(e.attr("hAnsi")).and_then(font) },
                "u" => {
                    self.underline = on.then_some(match val {
                        "words" => Underline::Words,
                        "double" | "wavyDouble" => Underline::Double,
                        "thick" => Underline::Thick,
                        "dotted" | "dottedHeavy" => Underline::Dotted,
                        "dash" | "dashedHeavy" => Underline::Dashed,
                        "dashLong" | "dashLongHeavy" => Underline::LongDash,
                        "dotDash" | "dashDotHeavy" => Underline::DotDash,
                        "dotDotDash" | "dashDotDotHeavy" => Underline::DotDotDash,
                        "wave" | "wavyHeavy" => Underline::Wavy,
                        _ => Underline::Single,
                    });
                }
                _ => {}
            }
        }
        self.shade(pr);
        // der Textmarker liegt über der Schattierung
        if let Some(m) = pr.child("highlight").and_then(|h| h.attr("val")).and_then(|h| MARKERS.iter().find(|m| m.0 == h)) {
            self.fill = Some(m.1.into());
        }
    }

    /// Schattierung eines Textstücks oder Absatzes
    pub(crate) fn shade(&mut self, pr: &El) {
        if let Some(f) = pr.child("shd").and_then(|s| s.attr("fill")) {
            self.fill = color(&format!("#{f}"));
        }
    }

    /// Ein Link ist überall blau und unterstrichen, das ist keine Einstellung.
    pub(crate) fn linked(&mut self) {
        (self.color, self.underline) = (None, None);
    }

    /// ohne eigenen Hintergrund
    pub(crate) fn plain_ground(&self) -> bool {
        self.fill.is_none()
    }

    /// ausdrücklich nicht fett
    pub(crate) fn light(&self) -> bool {
        self.light
    }
}
