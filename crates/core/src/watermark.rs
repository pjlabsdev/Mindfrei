//! Aussehen des Wasserzeichens: Lage, Größe, Farbe und Deckkraft, wie im Fenster „Wasserzeichen“
//! von Textprogrammen. Der Text selbst steht in `MapStyle::watermark`.

use crate::model::MapStyle;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value as Json};

/// Lage des Textes auf dem Blatt
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Lie {
    /// einmal groß, schräg von links unten nach rechts oben
    #[default]
    Diagonal,
    /// einmal groß, waagrecht
    Horizontal,
    /// klein und waagrecht über die ganze Fläche wiederholt
    Tiled,
}

impl Lie {
    pub const ALL: [Lie; 3] = [Lie::Diagonal, Lie::Horizontal, Lie::Tiled];

    pub fn id(self) -> &'static str {
        match self {
            Lie::Diagonal => "diagonal",
            Lie::Horizontal => "horizontal",
            Lie::Tiled => "tiled",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Lie::Diagonal => "Diagonal",
            Lie::Horizontal => "Waagrecht",
            Lie::Tiled => "Gekachelt",
        }
    }
    pub fn parse(s: &str) -> Option<Lie> {
        Lie::ALL.into_iter().find(|l| l.id() == s.trim())
    }
}

/// Kleinste und größte Schriftgröße in pt
pub const SIZE_MIN: f32 = 8.0;
pub const SIZE_MAX: f32 = 400.0;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct WatermarkLook {
    pub lie: Lie,
    /// Schriftgröße in pt; None = so groß, wie es auf das Blatt passt
    pub size: Option<f32>,
    /// `#rrggbb`; None = Grau passend zum Papier
    pub color: Option<String>,
    /// kräftig statt halbtransparent
    pub solid: bool,
}

impl WatermarkLook {
    /// Für die Gestaltung in der Datei: durch Leerzeichen getrennt, ohne `;` und `=`.
    pub fn encode(&self) -> String {
        let mut s = self.lie.id().to_string();
        if let Some(v) = self.size {
            s.push_str(&format!(" {v}"));
        }
        if let Some(c) = &self.color {
            s.push_str(&format!(" {c}"));
        }
        if self.solid {
            s.push_str(" solid");
        }
        s
    }

    pub fn decode(s: &str) -> Self {
        let mut l = WatermarkLook::default();
        for w in s.split_whitespace() {
            if w == "solid" {
                l.solid = true;
            } else if let Some(v) = Lie::parse(w) {
                l.lie = v;
            } else if w.starts_with('#') {
                l.color = color(w);
            } else if let Some(v) = w.parse::<f32>().ok().filter(|v| v.is_finite()) {
                l.size = Some(v.clamp(SIZE_MIN, SIZE_MAX));
            }
        }
        l
    }

    pub fn json(&self) -> Json {
        json!({"layout": self.lie.id(), "size": self.size, "color": self.color, "solid": self.solid})
    }
}

/// Ohne „none“: Ein unsichtbares Wasserzeichen gibt es nicht.
fn color(c: &str) -> Option<String> {
    crate::theme::valid_color(c).filter(|c| !crate::theme::is_no_color(Some(c)))
}

/// Parameter `watermark` und `watermarkLook` von `style.set`.
pub(crate) fn set(st: &mut MapStyle, p: &Json) -> Result<(), String> {
    if let Some(v) = p.get("watermark") {
        st.watermark = v.as_str().map(|t| t.trim().replace([';', '='], " ")).filter(|t| !t.is_empty());
        if st.watermark.is_none() {
            st.watermark_look = WatermarkLook::default();
        }
    }
    match p.get("watermarkLook") {
        None => {}
        Some(Json::Null) => st.watermark_look = WatermarkLook::default(),
        Some(v) => {
            let l = &mut st.watermark_look;
            if let Some(t) = v.get("layout").and_then(Json::as_str) {
                l.lie = Lie::parse(t).ok_or_else(|| format!("unbekannte Lage „{t}“ (diagonal, horizontal, tiled)"))?;
            }
            if let Some(s) = v.get("size") {
                l.size = s.as_f64().map(|s| (s as f32).clamp(SIZE_MIN, SIZE_MAX));
            }
            if let Some(c) = v.get("color") {
                l.color = match c.as_str() {
                    None => None,
                    Some(c) => Some(color(c).ok_or_else(|| format!("ungültige Farbe „{c}“"))?),
                };
            }
            if let Some(b) = v.get("solid").and_then(Json::as_bool) {
                l.solid = b;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::Session;
    use crate::model::Map;

    #[test]
    fn look_is_set_and_survives_the_file() {
        let mut s = Session::new(Map::new("M"));
        s.execute("style.set", json!({"watermark": "Entwurf"})).unwrap();
        assert_eq!(s.map.style.watermark_look, WatermarkLook::default(), "ohne Angabe diagonal und so groß wie möglich");
        s.execute("style.set", json!({"watermarkLook": {"layout": "horizontal", "size": 72, "color": "#C00000", "solid": true}})).unwrap();
        let back = crate::mm::parse(&crate::mm::write(&s.map)).unwrap();
        let l = &back.style.watermark_look;
        assert_eq!((l.lie, l.size, l.solid), (Lie::Horizontal, Some(72.0), true));
        assert!(l.color.as_deref().unwrap().eq_ignore_ascii_case("#c00000"));
        assert_eq!(back.style.watermark.as_deref(), Some("Entwurf"));
        assert!(s.execute("style.set", json!({"watermarkLook": {"layout": "quer"}})).is_err());
        assert!(s.execute("style.set", json!({"watermarkLook": {"color": "none"}})).is_err());
        // ohne Text kein Rest vom Aussehen in der Datei
        s.execute("style.set", json!({"watermark": null})).unwrap();
        assert!(!s.map.style.encode().contains("watermark"));
    }

    #[test]
    fn broken_values_fall_back() {
        assert_eq!(WatermarkLook::decode("quatsch NaN #zz inf"), WatermarkLook::default());
        assert_eq!(WatermarkLook::decode("9999").size, Some(SIZE_MAX));
    }
}
