//! Aussehen von Punktbildern: Korrekturen, Farbe, Filter, Form, weiche Kanten und Schatten.
//! Alles steht als Eigenschaft am Punkt; das eingebettete Bild selbst bleibt unverändert und
//! wird erst beim Zeichnen (bzw. Export) berechnet.

use crate::model::Node;
use crate::more::{kv, kv_get};

/// Korrekturen, Farbe, Filter, Form und weiche Kanten („k=v;k=v“).
pub const P_IMG_FX: &str = "MINDFREI_IMG_FX";
/// Rahmen und Schatten des Bilds („k=v;k=v“: color, width, dash, shadow).
pub const P_IMG_FRAME: &str = "MINDFREI_IMG_FRAME";
/// Alternativtext (Beschreibung für Vorlesehilfen).
pub const P_IMG_ALT: &str = "MINDFREI_IMG_ALT";

pub const COLORS: [&str; 7] = ["none", "gray", "sepia", "blackwhite", "invert", "warm", "cool"];
pub const FILTERS: [&str; 4] = ["none", "blur", "sharpen", "mosaic"];
pub const SHAPES: [&str; 3] = ["rect", "rounded", "ellipse"];

/// Eckenradius der Form „abgerundet“ als Anteil der kürzeren Seite.
pub const CORNER: f32 = 0.12;
/// Rand des Schattenbilds rundum als Anteil der längeren Bildseite.
pub const SHADOW_PAD: f32 = 0.12;

/// Alles, was die Bildpunkte verändert.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fx {
    /// −100 bis 100
    pub brightness: f32,
    pub contrast: f32,
    pub saturation: f32,
    /// 0 bis 100
    pub transparency: f32,
    pub color: &'static str,
    pub filter: &'static str,
    pub shape: &'static str,
    /// weiche Kanten, 0 bis 100
    pub soft: f32,
    /// statt des Bilds seinen weichen Schatten zeichnen
    pub shadow: bool,
}

impl Default for Fx {
    fn default() -> Self {
        Fx { brightness: 0.0, contrast: 0.0, saturation: 0.0, transparency: 0.0, color: "none", filter: "none", shape: "rect", soft: 0.0, shadow: false }
    }
}

fn pick(list: &[&'static str], v: Option<&str>) -> &'static str {
    v.and_then(|v| list.iter().find(|x| **x == v)).copied().unwrap_or(list[0])
}

impl Fx {
    pub fn parse(s: Option<&str>) -> Self {
        let v = kv(s);
        let num = |k: &str, lo: f32| kv_get(&v, k).and_then(|x| x.parse::<f32>().ok()).filter(|x| x.is_finite()).map_or(0.0, |x| x.clamp(lo, 100.0));
        Fx {
            brightness: num("brightness", -100.0),
            contrast: num("contrast", -100.0),
            saturation: num("saturation", -100.0),
            transparency: num("transparency", 0.0),
            color: pick(&COLORS, kv_get(&v, "color")),
            filter: pick(&FILTERS, kv_get(&v, "filter")),
            shape: pick(&SHAPES, kv_get(&v, "shape")),
            soft: num("soft", 0.0),
            shadow: kv_get(&v, "shadow") == Some("true"),
        }
    }

    pub fn of(n: &Node) -> Self {
        Self::parse(n.prop(P_IMG_FX))
    }

    /// Nur die Abweichungen vom Standard; `None`, wenn es keine gibt.
    pub fn encode(&self) -> Option<String> {
        let mut out = Vec::new();
        for (k, v) in [("brightness", self.brightness), ("contrast", self.contrast), ("saturation", self.saturation), ("transparency", self.transparency), ("soft", self.soft)] {
            if v.abs() >= 0.5 {
                out.push(format!("{k}={}", v.round()));
            }
        }
        for (k, v, std) in [("color", self.color, "none"), ("filter", self.filter, "none"), ("shape", self.shape, "rect")] {
            if v != std {
                out.push(format!("{k}={v}"));
            }
        }
        if self.shadow {
            out.push("shadow=true".into());
        }
        (!out.is_empty()).then(|| out.join(";"))
    }

    /// Schlüssel für die Bildquelle: das Bild `key` mit diesem Aussehen.
    pub fn key(&self, key: &str) -> String {
        match self.encode() {
            Some(s) if !key.starts_with("clip:") => format!("{FX_KEY}{s}|{key}"),
            _ => key.to_string(),
        }
    }
}

const FX_KEY: &str = "fx:";

/// Zerlegt einen Schlüssel aus [`Fx::key`] in Aussehen und Bild.
pub fn split_key(key: &str) -> Option<(Fx, &str)> {
    let (s, base) = key.strip_prefix(FX_KEY)?.split_once('|')?;
    Some((Fx::parse(Some(s)), base))
}

/// Rahmen und Schatten.
#[derive(Clone, Debug, PartialEq)]
pub struct Frame {
    pub color: String,
    /// Stärke in Punkt, 0 = kein Rahmen
    pub width: f32,
    pub dash: String,
    pub shadow: bool,
}

impl Default for Frame {
    fn default() -> Self {
        Frame { color: "#242424".into(), width: 0.0, dash: "solid".into(), shadow: false }
    }
}

impl Frame {
    pub fn of(n: &Node) -> Self {
        let v = kv(n.prop(P_IMG_FRAME));
        let d = Frame::default();
        Frame {
            color: kv_get(&v, "color").map_or(d.color, String::from),
            width: kv_get(&v, "width").and_then(|w| w.parse::<f32>().ok()).filter(|w| w.is_finite()).map_or(0.0, |w| w.clamp(0.0, 12.0)),
            dash: kv_get(&v, "dash").map_or(d.dash, String::from),
            shadow: kv_get(&v, "shadow") == Some("true"),
        }
    }

    pub fn encode(&self) -> Option<String> {
        let mut out = Vec::new();
        if self.width > 0.0 {
            out.push(format!("color={};width={}", self.color, self.width));
            if self.dash != "solid" {
                out.push(format!("dash={}", self.dash));
            }
        }
        if self.shadow {
            out.push("shadow=true".into());
        }
        (!out.is_empty()).then(|| out.join(";"))
    }
}

/// Alternativtext eines Punktbilds.
pub fn alt(n: &Node) -> &str {
    n.prop(P_IMG_ALT).unwrap_or("")
}

/// Das eingebettete Bild so, wie es im Punkt aussieht (für Exporte ohne Zeichenfläche).
#[cfg(not(target_arch = "wasm32"))]
pub fn rendered_uri(n: &Node) -> Option<String> {
    let key = n.image.as_deref()?;
    let fx = Fx::of(n);
    if fx == Fx::default() {
        return None;
    }
    let (bytes, _) = crate::media::data_uri_bytes(key)?;
    let img = image::load_from_memory(&bytes).ok()?;
    Some(format!("data:image/png;base64,{}", crate::media::base64_encode(&png(&apply(&img, &fx))?)))
}

#[cfg(target_arch = "wasm32")]
pub fn rendered_uri(_: &Node) -> Option<String> {
    None
}

#[cfg(not(target_arch = "wasm32"))]
pub fn png(img: &image::RgbaImage) -> Option<Vec<u8>> {
    let mut buf = std::io::Cursor::new(Vec::new());
    img.write_to(&mut buf, image::ImageFormat::Png).ok()?;
    Some(buf.into_inner())
}

/// Berechnet das Aussehen. Alle Maße hängen an der Bildgröße, damit Vorschau und Export gleich sind.
#[cfg(not(target_arch = "wasm32"))]
pub fn apply(img: &image::DynamicImage, fx: &Fx) -> image::RgbaImage {
    if fx.shadow {
        return shadow(img, fx);
    }
    let short = img.width().min(img.height()).max(1) as f32;
    let mut out = match fx.filter {
        "blur" => image::imageops::fast_blur(&img.to_rgba8(), (short * 0.015).max(0.6)),
        "sharpen" => img.unsharpen((short * 0.004).max(0.8), 0).to_rgba8(),
        "mosaic" => {
            let cell = (short * 0.04).max(2.0);
            let (w, h) = (img.width(), img.height());
            let small = img.resize_exact(((w as f32 / cell).round() as u32).max(1), ((h as f32 / cell).round() as u32).max(1), image::imageops::FilterType::Triangle);
            small.resize_exact(w, h, image::imageops::FilterType::Nearest).to_rgba8()
        }
        _ => img.to_rgba8(),
    };
    let cf = if fx.contrast < 0.0 { 1.0 + fx.contrast / 100.0 } else { 1.0 + fx.contrast / 50.0 };
    let sf = if fx.saturation < 0.0 { 1.0 + fx.saturation / 100.0 } else { 1.0 + fx.saturation / 60.0 };
    let bright = fx.brightness / 200.0;
    let opacity = 1.0 - fx.transparency / 100.0;
    let (w, h) = (out.width() as f32, out.height() as f32);
    for (x, y, p) in out.enumerate_pixels_mut() {
        let mut c = [p.0[0] as f32 / 255.0, p.0[1] as f32 / 255.0, p.0[2] as f32 / 255.0];
        let luma = |c: &[f32; 3]| 0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2];
        for v in &mut c {
            *v = ((*v - 0.5) * cf + 0.5 + bright).clamp(0.0, 1.0);
        }
        let l = luma(&c);
        for v in &mut c {
            *v = l + (*v - l) * sf;
        }
        match fx.color {
            "gray" => c = [l; 3],
            "sepia" => c = [l * 1.07 + 0.02, l * 0.86 + 0.02, l * 0.62 + 0.02],
            "blackwhite" => c = [if l >= 0.5 { 1.0 } else { 0.0 }; 3],
            "invert" => c = c.map(|v| 1.0 - v),
            "warm" => c = [c[0] * 1.1, c[1] * 1.02, c[2] * 0.82],
            "cool" => c = [c[0] * 0.84, c[1] * 0.99, c[2] * 1.12],
            _ => {}
        }
        let a = p.0[3] as f32 * opacity * mask(fx, x as f32 + 0.5, y as f32 + 0.5, w, h);
        p.0 = [(c[0] * 255.0).round() as u8, (c[1] * 255.0).round() as u8, (c[2] * 255.0).round() as u8, a.round() as u8];
    }
    out
}

/// Deckkraft (0–1) an einer Stelle: Form mit geglättetem Rand und weiche Kanten.
#[cfg(not(target_arch = "wasm32"))]
fn mask(fx: &Fx, x: f32, y: f32, w: f32, h: f32) -> f32 {
    if fx.shape == "rect" && fx.soft < 0.5 {
        return 1.0;
    }
    let (hx, hy) = (w / 2.0, h / 2.0);
    let (dx, dy) = ((x - hx).abs(), (y - hy).abs());
    // Abstand zum Rand in Bildpunkten, innen negativ
    let d = match fx.shape {
        "ellipse" => {
            let k = ((dx / hx).powi(2) + (dy / hy).powi(2)).sqrt();
            let g = ((dx / (hx * hx)).powi(2) + (dy / (hy * hy)).powi(2)).sqrt();
            if g < 1e-6 { -hx.min(hy) } else { k * (k - 1.0) / g }
        }
        s => {
            let r = if s == "rounded" { CORNER * w.min(h) } else { 0.0 };
            let (qx, qy) = (dx - hx + r, dy - hy + r);
            qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r
        }
    };
    if fx.soft < 0.5 {
        return (0.5 - d).clamp(0.0, 1.0);
    }
    let t = (-d / (fx.soft / 100.0 * 0.5 * w.min(h)).max(1.0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Weicher Schatten: schwarze Silhouette des Bilds mit Rand [`SHADOW_PAD`] rundum.
#[cfg(not(target_arch = "wasm32"))]
fn shadow(img: &image::DynamicImage, fx: &Fx) -> image::RgbaImage {
    let (w, h) = (img.width().max(1) as f32, img.height().max(1) as f32);
    // Unschärfe braucht keine Auflösung
    let s = (200.0 / w.max(h)).min(1.0);
    let small = img.resize_exact(((w * s).round() as u32).max(1), ((h * s).round() as u32).max(1), image::imageops::FilterType::Triangle);
    let flat = apply(&small, &Fx { shape: fx.shape, soft: fx.soft, transparency: fx.transparency, ..Fx::default() });
    let pad = (SHADOW_PAD * flat.width().max(flat.height()) as f32).round().max(1.0) as u32;
    let mut out = image::RgbaImage::new(flat.width() + 2 * pad, flat.height() + 2 * pad);
    for (x, y, p) in flat.enumerate_pixels() {
        out.put_pixel(x + pad, y + pad, image::Rgba([0, 0, 0, (p.0[3] as f32 * 0.5) as u8]));
    }
    image::imageops::fast_blur(&out, (pad as f32 / 3.0).max(0.6))
}
