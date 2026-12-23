//! Befehle für das Aussehen von Bildern: Korrekturen, Rahmen, Vorlagen, Alternativtext,
//! Zurücksetzen, Komprimieren und Speichern als Datei.

use super::*;

/// Fertige Bildvorlagen: Kennung, Name, Form, weiche Kanten, Rahmen (Farbe, Stärke), Schatten.
pub struct Style {
    pub id: &'static str,
    pub name: &'static str,
    pub shape: &'static str,
    pub soft: f32,
    pub border: Option<(&'static str, f32)>,
    pub shadow: bool,
}

pub const STYLES: [Style; 8] = [
    Style { id: "none", name: "Ohne", shape: "rect", soft: 0.0, border: None, shadow: false },
    Style { id: "shadow", name: "Mit Schatten", shape: "rect", soft: 0.0, border: None, shadow: true },
    Style { id: "whiteFrame", name: "Weißer Rahmen mit Schatten", shape: "rect", soft: 0.0, border: Some(("#ffffff", 5.0)), shadow: true },
    Style { id: "blackFrame", name: "Schwarzer Rahmen", shape: "rect", soft: 0.0, border: Some(("#242424", 3.0)), shadow: false },
    Style { id: "rounded", name: "Abgerundete Ecken", shape: "rounded", soft: 0.0, border: None, shadow: false },
    Style { id: "roundedShadow", name: "Abgerundet mit Schatten", shape: "rounded", soft: 0.0, border: None, shadow: true },
    Style { id: "oval", name: "Oval", shape: "ellipse", soft: 0.0, border: None, shadow: false },
    Style { id: "soft", name: "Weiche Kanten", shape: "rect", soft: 35.0, border: None, shadow: false },
];

/// Vorlage, der das Bild gerade entspricht.
pub fn style_of(n: &crate::model::Node) -> Option<&'static str> {
    let (fx, fr) = (Fx::of(n), Frame::of(n));
    STYLES
        .iter()
        .find(|s| {
            let line = match s.border {
                Some((c, w)) => fr.width == w && fr.color == c && fr.dash == "solid",
                None => fr.width == 0.0,
            };
            line && s.shape == fx.shape && s.soft == fx.soft && s.shadow == fr.shadow
        })
        .map(|s| s.id)
}

/// Zahl aus den Parametern: fehlt sie, bleibt der alte Wert; `null` setzt zurück.
fn num(p: &Json, k: &str, cur: f32, lo: f32, hi: f32) -> Result<f32, String> {
    match p.get(k) {
        None => Ok(cur),
        Some(Json::Null) => Ok(0.0),
        Some(v) => v.as_f64().filter(|x| x.is_finite()).map(|x| (x as f32).clamp(lo, hi)).ok_or_else(|| format!("{k}: Zahl von {lo} bis {hi} oder null")),
    }
}

fn choice(p: &Json, k: &str, cur: &'static str, list: &[&'static str]) -> Result<&'static str, String> {
    match p.get(k) {
        None => Ok(cur),
        Some(Json::Null) => Ok(list[0]),
        Some(v) => v.as_str().and_then(|v| list.iter().find(|x| **x == v)).copied().ok_or_else(|| format!("{k}: {}", list.join(", "))),
    }
}

/// Entfernt alles, was `image.*` am Punkt gesetzt hat.
pub(crate) fn clear(n: &mut crate::model::Node) {
    for p in [P_IMG_FX, P_IMG_FRAME, P_IMG_ALT, P_IMG_SCALE, P_IMG_POS] {
        n.set_prop(p, None);
    }
}

/// Bilddaten verkleinern und neu packen; `None`, wenn das Ergebnis nicht kleiner wäre.
#[cfg(not(target_arch = "wasm32"))]
fn compress(uri: &str, edge: u32, quality: u8) -> Result<Option<String>, String> {
    let (bytes, _) = crate::media::data_uri_bytes(uri).ok_or("nur eingebettete Bilder lassen sich komprimieren (Datei › Informationen › Bilder einbetten)")?;
    let img = image::load_from_memory(&bytes).map_err(|e| format!("Bild nicht lesbar: {e}"))?;
    let img = if img.width().max(img.height()) > edge { img.resize(edge, edge, image::imageops::FilterType::Lanczos3) } else { img };
    let rgba = img.to_rgba8();
    let (out, mime) = if rgba.pixels().any(|p| p.0[3] < 255) {
        (png(&rgba).ok_or("Bild nicht speicherbar")?, "image/png")
    } else {
        (jpeg(&img, quality)?, "image/jpeg")
    };
    Ok((out.len() < bytes.len()).then(|| format!("data:{mime};base64,{}", crate::media::base64_encode(&out))))
}

#[cfg(not(target_arch = "wasm32"))]
fn jpeg(img: &image::DynamicImage, quality: u8) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, quality).encode_image(&img.to_rgb8()).map_err(|e| e.to_string())?;
    Ok(out)
}

/// Bilddaten eines Punkts für eine Datei mit der Endung `ext`, mit dem eingestellten Aussehen.
#[cfg(not(target_arch = "wasm32"))]
fn file_bytes(s: &crate::engine::Session, id: usize, ext: &str) -> Result<Vec<u8>, String> {
    let n = &s.map.nodes[id];
    let key = n.image.clone().unwrap_or_default();
    let uri = if crate::media::is_embedded(&key) { key.to_string() } else { crate::engine::embed_image(s, &key)? };
    let (bytes, mime) = crate::media::data_uri_bytes(&uri).ok_or("Bild nicht lesbar")?;
    let fx = Fx::of(n);
    if fx == Fx::default() && ((ext == "png" && mime == "image/png") || (ext != "png" && mime == "image/jpeg")) {
        return Ok(bytes);
    }
    let img = image::load_from_memory(&bytes).map_err(|e| format!("Bild nicht lesbar: {e}"))?;
    let mut out = apply(&img, &fx);
    if ext == "png" {
        return png(&out).ok_or_else(|| "Bild nicht speicherbar".into());
    }
    // JPEG kennt keine Transparenz: auf Weiß legen
    for p in out.pixels_mut() {
        let a = p.0[3] as u32;
        for c in p.0.iter_mut().take(3) {
            *c = ((*c as u32 * a + 255 * (255 - a)) / 255) as u8;
        }
        p.0[3] = 255;
    }
    jpeg(&image::DynamicImage::ImageRgba8(out), 92)
}

pub(super) fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec {
            id: "image.adjust",
            label: "Bildkorrektur",
            menu: &["Format", "Bild"],
            shortcut: None,
            params: "{ids?: [Punkte], brightness?: -100–100, contrast?: -100–100, saturation?: -100–100, transparency?: 0–100, color?: none|gray|sepia|blackwhite|invert|warm|cool, filter?: none|blur|sharpen|mosaic} – null setzt einen Wert zurück; das Bild selbst bleibt unverändert",
            enabled: always,
            undoable: true,
            run: |s, p| {
                for id in image_ids(s, p, false)? {
                    let mut fx = Fx::of(&s.map.nodes[id]);
                    fx.brightness = num(p, "brightness", fx.brightness, -100.0, 100.0)?;
                    fx.contrast = num(p, "contrast", fx.contrast, -100.0, 100.0)?;
                    fx.saturation = num(p, "saturation", fx.saturation, -100.0, 100.0)?;
                    fx.transparency = num(p, "transparency", fx.transparency, 0.0, 100.0)?;
                    fx.color = choice(p, "color", fx.color, &COLORS)?;
                    fx.filter = choice(p, "filter", fx.filter, &FILTERS)?;
                    s.map.nodes[id].set_prop(P_IMG_FX, fx.encode().as_deref());
                }
                Ok(json!({}))
            },
        },
        CommandSpec {
            id: "image.frame",
            label: "Bildrahmen",
            menu: &["Format", "Bild"],
            shortcut: None,
            params: "{ids?: [Punkte], shape?: rect|rounded|ellipse, soft?: 0–100 (weiche Kanten), width?: 0–12 (Rahmen in Punkt, 0 = ohne), color?: \"#rrggbb\", dash?: solid|dashed, shadow?: bool}",
            enabled: always,
            undoable: true,
            run: |s, p| {
                for id in image_ids(s, p, false)? {
                    let n = &mut s.map.nodes[id];
                    let (mut fx, mut fr) = (Fx::of(n), Frame::of(n));
                    fx.shape = choice(p, "shape", fx.shape, &SHAPES)?;
                    fx.soft = num(p, "soft", fx.soft, 0.0, 100.0)?;
                    fr.width = num(p, "width", fr.width, 0.0, 12.0)?;
                    fr.dash = match p.get("dash") {
                        None => fr.dash,
                        Some(_) => choice(p, "dash", "solid", &["solid", "dashed"])?.into(),
                    };
                    if let Some(c) = str_param(p, "color") {
                        let hex = c.len() == 7 && c.starts_with('#') && c[1..].chars().all(|x| x.is_ascii_hexdigit());
                        if !hex {
                            return Err("color: \"#rrggbb\"".into());
                        }
                        fr.color = c.to_string();
                        // Farbe ohne Stärke: sichtbarer Rahmen
                        if fr.width == 0.0 && p.get("width").is_none() {
                            fr.width = 2.0;
                        }
                    }
                    if let Some(v) = p.get("shadow") {
                        fr.shadow = v.as_bool().ok_or("shadow: true oder false")?;
                    }
                    n.set_prop(P_IMG_FX, fx.encode().as_deref());
                    n.set_prop(P_IMG_FRAME, fr.encode().as_deref());
                }
                Ok(json!({}))
            },
        },
        CommandSpec {
            id: "image.style",
            label: "Bildvorlage",
            menu: &["Format", "Bild"],
            shortcut: None,
            params: "{ids?: [Punkte], name: none|shadow|whiteFrame|blackFrame|rounded|roundedShadow|oval|soft} – Form, Rahmen und Schatten in einem Schritt",
            enabled: always,
            undoable: true,
            run: |s, p| {
                let name = str_param(p, "name").ok_or("`name` fehlt")?;
                let st = STYLES.iter().find(|x| x.id == name).ok_or_else(|| format!("unbekannte Bildvorlage „{name}“ ({})", STYLES.map(|x| x.id).join(", ")))?;
                for id in image_ids(s, p, false)? {
                    let n = &mut s.map.nodes[id];
                    let fx = Fx { shape: st.shape, soft: st.soft, ..Fx::of(n) };
                    let mut fr = Frame { shadow: st.shadow, ..Frame::default() };
                    if let Some((c, w)) = st.border {
                        fr.color = c.into();
                        fr.width = w;
                    }
                    n.set_prop(P_IMG_FX, fx.encode().as_deref());
                    n.set_prop(P_IMG_FRAME, fr.encode().as_deref());
                }
                Ok(json!({}))
            },
        },
        CommandSpec {
            id: "image.alt",
            label: "Alternativtext",
            menu: &["Format", "Bild"],
            shortcut: None,
            params: "{ids?: [Punkte], text: string|null} – Beschreibung des Bilds für Vorlesehilfen (im HTML- und SVG-Export enthalten)",
            enabled: always,
            undoable: true,
            run: |s, p| {
                let text = match p.get("text") {
                    Some(Json::String(t)) => Some(t.trim_start().to_string()).filter(|t| !t.is_empty()),
                    Some(Json::Null) => None,
                    _ => return Err("`text` fehlt".into()),
                };
                for id in image_ids(s, p, true)? {
                    s.map.nodes[id].set_prop(P_IMG_ALT, text.as_deref());
                }
                Ok(json!({}))
            },
        },
        CommandSpec {
            id: "image.reset",
            label: "Bild zurücksetzen",
            menu: &["Format", "Bild"],
            shortcut: None,
            params: "{ids?: [Punkte]} – Korrekturen, Farbe, Filter, Form, Rahmen, Schatten und Größe auf Standard (Lage und Alternativtext bleiben)",
            enabled: always,
            undoable: true,
            run: |s, p| {
                for id in image_ids(s, p, true)? {
                    for k in [P_IMG_FX, P_IMG_FRAME, P_IMG_SCALE] {
                        s.map.nodes[id].set_prop(k, None);
                    }
                }
                Ok(json!({}))
            },
        },
        CommandSpec {
            id: "image.compress",
            label: "Bild komprimieren",
            menu: &["Format", "Bild"],
            shortcut: None,
            params: "{ids?: [Punkte], edge?: 100–8000 (längste Kante in Bildpunkten, Standard 1200), quality?: 30–95 (JPEG, Standard 82)} – nur eingebettete Bilder; Ergebnis {saved: Bytes}",
            enabled: always,
            undoable: true,
            run: |s, p| {
                let ids = image_ids(s, p, false)?;
                let edge = p.get("edge").and_then(Json::as_u64).unwrap_or(1200).clamp(100, 8000) as u32;
                let quality = p.get("quality").and_then(Json::as_u64).unwrap_or(82).clamp(30, 95) as u8;
                #[cfg(not(target_arch = "wasm32"))]
                {
                    let mut saved = 0;
                    for id in ids {
                        let key = s.map.nodes[id].image.clone().unwrap_or_default();
                        if let Some(uri) = compress(&key, edge, quality)? {
                            saved += key.len().saturating_sub(uri.len()) * 3 / 4;
                            s.map.nodes[id].image = Some(uri.into());
                        }
                    }
                    Ok(json!({"saved": saved}))
                }
                #[cfg(target_arch = "wasm32")]
                {
                    let _ = (ids, edge, quality);
                    Err("im Browser nicht verfügbar".into())
                }
            },
        },
        CommandSpec {
            id: "image.save",
            label: "Bild als Datei speichern",
            menu: &["Format", "Bild"],
            shortcut: None,
            params: "{id?: Punkt, file: Zieldatei (.png oder .jpg), overwrite?: bool} – Bild des Punkts mit Korrekturen und Form (ohne Rahmen und Schatten) speichern",
            enabled: always,
            undoable: false,
            run: |s, p| {
                // speichern ändert nichts: auch bei gesperrten Themen erlaubt
                let id = s.target(p)?;
                if !s.map.nodes[id].image.as_deref().is_some_and(|k| !k.starts_with("clip:")) {
                    return Err("kein Punkt mit Bild ausgewählt".into());
                }
                let file = str_param(p, "file").filter(|f| !f.is_empty()).ok_or("`file` fehlt")?;
                #[cfg(not(target_arch = "wasm32"))]
                {
                    use crate::export::{plan, write, Overwrite};
                    let path = std::path::PathBuf::from(file);
                    let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
                    if !matches!(ext.as_str(), "png" | "jpg" | "jpeg") {
                        return Err("Dateiendung .png oder .jpg angeben".into());
                    }
                    let mode = if p.get("overwrite").and_then(Json::as_bool) == Some(true) { Overwrite::All } else { Overwrite::Rename };
                    let sources: Vec<std::path::PathBuf> = s.path.iter().map(std::path::PathBuf::from).collect();
                    let targets = plan(&path, 1, &sources, mode, &Default::default())?;
                    write(&targets, &[file_bytes(s, id, &ext)?], mode)?;
                    Ok(json!({"file": targets.first().map(|t| t.display().to_string())}))
                }
                #[cfg(target_arch = "wasm32")]
                {
                    let _ = file;
                    Err("im Browser nicht verfügbar".into())
                }
            },
        },
    ]
}
