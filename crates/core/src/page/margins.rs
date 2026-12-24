//! Ränder des Blatts (überall gleich oder je Seite) und Hilfslinien auf der Arbeitsfläche.

use super::*;
use serde_json::{json, Value as Json};

/// Größter Rand je Seite in mm
pub const MARGIN_MAX: f32 = 60.0;

/// Seitenränder wie in Word: (Kennung, Name, [links, oben, rechts, unten] in mm).
pub const MARGIN_PRESETS: [(&str, &str, [f32; 4]); 6] = [
    ("standard", "Standard", [10.0, 10.0, 10.0, 10.0]),
    ("normal", "Normal", [25.0, 25.0, 25.0, 20.0]),
    ("narrow", "Schmal", [12.7, 12.7, 12.7, 12.7]),
    ("moderate", "Mittel", [19.1, 25.4, 19.1, 25.4]),
    ("wide", "Breit", [50.8, 25.4, 50.8, 25.4]),
    ("none", "Ohne Rand", [0.0, 0.0, 0.0, 0.0]),
];

/// Was die Arbeitsfläche außer dem Papier zeigt; gedruckt wird davon nichts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Guides {
    /// gestrichelte Linie am Seitenrand
    pub margin: bool,
    /// gestrichelte Linien zwischen den Blättern
    pub breaks: bool,
    /// Zeile unter dem Blatt mit Format, Größe und Maßstab
    pub info: bool,
}

impl Default for Guides {
    fn default() -> Self {
        Guides { margin: true, breaks: true, info: true }
    }
}

impl PageSetup {
    /// Ränder in mm: links, oben, rechts, unten.
    pub fn margins(&self) -> [f32; 4] {
        self.sides.unwrap_or([self.margin_mm; 4])
    }

    /// Ränder setzen; sind alle vier gleich (und bis 40 mm), gilt wieder der gemeinsame Rand.
    pub fn set_margins(&mut self, m: [f32; 4]) {
        let m = m.map(|v| if v.is_finite() { v.clamp(0.0, MARGIN_MAX) } else { 0.0 });
        if m.iter().all(|v| (v - m[0]).abs() < 0.01) && m[0] <= 40.0 {
            self.margin_mm = m[0];
            self.sides = None;
        } else {
            self.sides = Some(m);
        }
    }

    /// Welche Vorlage den jetzigen Rändern entspricht.
    pub fn margin_preset(&self) -> Option<&'static str> {
        let m = self.margins();
        MARGIN_PRESETS.iter().find(|p| p.2.iter().zip(m).all(|(a, b)| (a - b).abs() < 0.05)).map(|p| p.0)
    }

    /// Teil 17 der Seiteneinrichtung: Ränder je Seite (leer = überall gleich).
    pub(super) fn encode_sides(&self) -> String {
        self.sides.map_or_else(String::new, |m| m.map(|v| v.to_string()).join(":"))
    }

    pub(super) fn decode_sides(&mut self, s: &str) {
        let v: Vec<f32> = s.split(':').filter_map(|x| x.parse::<f32>().ok()).filter(|x| x.is_finite()).collect();
        if let [l, t, r, b] = v[..] {
            self.set_margins([l, t, r, b]);
        }
    }

    /// Teil 18: ausgeblendete Hilfslinien (leer = alle zu sehen).
    pub(super) fn encode_guides(&self) -> String {
        let g = self.guides;
        [(g.margin, "margin"), (g.breaks, "breaks"), (g.info, "info")].iter().filter(|x| !x.0).map(|x| x.1).collect::<Vec<_>>().join(":")
    }

    pub(super) fn decode_guides(&mut self, s: &str) {
        let hidden = |k: &str| s.split(':').any(|x| x == k);
        self.guides = Guides { margin: !hidden("margin"), breaks: !hidden("breaks"), info: !hidden("info") };
    }
}

/// Ränder, Farbdruck und Hilfslinien aus den Parametern von `style.paper`.
pub fn look_params(ps: &mut PageSetup, p: &Json) -> Result<(), String> {
    match p.get("margins") {
        Some(Json::String(id)) => {
            let pr = MARGIN_PRESETS.iter().find(|x| x.0 == id).ok_or_else(|| format!("unbekannte Seitenränder „{id}“ ({})", MARGIN_PRESETS.map(|x| x.0).join(", ")))?;
            ps.set_margins(pr.2);
        }
        Some(o) if o.is_object() => {
            let mut m = ps.margins();
            for (slot, k) in m.iter_mut().zip(["left", "top", "right", "bottom"]) {
                if let Some(v) = o.get(k).and_then(Json::as_f64).filter(|v| v.is_finite()) {
                    *slot = v as f32;
                }
            }
            ps.set_margins(m);
        }
        _ => {}
    }
    if let Some(b) = p.get("printColor").and_then(Json::as_bool) {
        ps.background = b;
    }
    if let Some(g) = p.get("guides") {
        let on = |k: &str, old: bool| g.get(k).and_then(Json::as_bool).unwrap_or(old);
        ps.guides = Guides { margin: on("margin", ps.guides.margin), breaks: on("breaks", ps.guides.breaks), info: on("info", ps.guides.info) };
    }
    Ok(())
}

impl PageSetup {
    /// Seiteneinrichtung als JSON, mit den Namen von `style.paper`.
    pub fn describe(&self) -> Json {
        let (w, h) = self.paper_mm();
        let [l, t, r, b] = self.margins();
        let g = self.guides;
        json!({
            "paper": if self.canvas { self.paper.as_str() } else { "none" }, "width": w, "height": h,
            "orientation": match self.orientation { Orientation::Auto => "auto", Orientation::Portrait => "portrait", Orientation::Landscape => "landscape" },
            "margins": {"left": l, "top": t, "right": r, "bottom": b}, "scale": scale_ratio(self.scale()), "fitOne": self.fit_one, "fitWidth": self.fit_width,
            "header": self.header, "footer": self.footer, "frame": {"kind": self.frame.kind.id(), "filing": self.frame.filing, "zones": self.frame.zones},
            "titleBlock": self.title_block.describe(), "canvas": self.canvas, "printPaper": self.paper, "printColor": self.background,
            "guides": {"margin": g.margin, "breaks": g.breaks, "info": g.info},
            "fixed": self.fixed, "overflow": self.overflow.id(), "onChange": self.on_change.id(),
        })
    }
}
