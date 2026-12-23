//! Bildwerkzeuge für Bilder in Punkten: drehen, spiegeln, zuschneiden (eingebettete Bilder werden
//! neu gespeichert, Rückgängig stellt das alte Bild wieder her), Anzeigegröße und Lage zum Text.
//! Korrekturen, Form, Rahmen und Schatten stehen in `effects`, ihre Befehle in `cmd_look`.

use crate::engine::{always, str_param, CommandSpec};
use crate::more::ids_param;
use serde_json::{json, Value as Json};

mod cmd_look;
mod effects;
pub(crate) use cmd_look::clear;
pub use cmd_look::{style_of, Style, STYLES};
pub use effects::*;

/// Anzeigegröße des Bilds als Faktor (1 = Standard, passt in 180 × 140).
pub const P_IMG_SCALE: &str = "MINDFREI_IMG_SCALE";
/// Erlaubter Bereich des Anzeigefaktors.
pub const SCALE: std::ops::RangeInclusive<f32> = 0.2..=4.0;
/// Lage des Bilds zum Text: top (Standard), bottom, left, right.
pub const P_IMG_POS: &str = "MINDFREI_IMG_POS";

pub const POSITIONS: [&str; 4] = ["top", "bottom", "left", "right"];

/// Anzeigefaktor eines Punktbilds.
pub fn scale(n: &crate::model::Node) -> f32 {
    n.prop_f32(P_IMG_SCALE).map_or(1.0, |v| v.clamp(*SCALE.start(), *SCALE.end()))
}

/// Lage des Bilds zum Text.
pub fn position(n: &crate::model::Node) -> &'static str {
    n.prop(P_IMG_POS).and_then(|p| POSITIONS.iter().find(|x| **x == p).copied()).unwrap_or("top")
}

/// Wendet Drehen, Spiegeln und Zuschneiden auf eine data:-Adresse an.
#[cfg(not(target_arch = "wasm32"))]
pub fn transform(uri: &str, rotate: u32, flip_h: bool, flip_v: bool, crop: Option<[f32; 4]>) -> Result<String, String> {
    let (bytes, mime) = crate::media::data_uri_bytes(uri).ok_or("nur eingebettete Bilder lassen sich bearbeiten (Datei › Informationen › Bilder einbetten)")?;
    if mime == "image/svg+xml" {
        return Err("SVG-Bilder lassen sich nicht bearbeiten".into());
    }
    let mut img = image::load_from_memory(&bytes).map_err(|e| format!("Bild nicht lesbar: {e}"))?;
    if let Some([x, y, w, h]) = crop {
        let (iw, ih) = (img.width() as f32, img.height() as f32);
        let x0 = (x.clamp(0.0, 1.0) * iw).floor() as u32;
        let y0 = (y.clamp(0.0, 1.0) * ih).floor() as u32;
        let cw = ((w.clamp(0.0, 1.0) * iw).round() as u32).min(img.width() - x0.min(img.width()));
        let ch = ((h.clamp(0.0, 1.0) * ih).round() as u32).min(img.height() - y0.min(img.height()));
        if cw < 2 || ch < 2 {
            return Err("Ausschnitt zu klein".into());
        }
        img = img.crop_imm(x0, y0, cw, ch);
    }
    img = match rotate % 360 {
        90 => img.rotate90(),
        180 => img.rotate180(),
        270 => img.rotate270(),
        0 => img,
        r => return Err(format!("drehen nur um 90, 180 oder 270 Grad, nicht {r}")),
    };
    if flip_h {
        img = img.fliph();
    }
    if flip_v {
        img = img.flipv();
    }
    let mut buf = std::io::Cursor::new(Vec::new());
    let (fmt, mime) = if mime == "image/jpeg" { (image::ImageFormat::Jpeg, "image/jpeg") } else { (image::ImageFormat::Png, "image/png") };
    if fmt == image::ImageFormat::Jpeg {
        img.to_rgb8().write_to(&mut buf, fmt).map_err(|e| e.to_string())?;
    } else {
        img.write_to(&mut buf, fmt).map_err(|e| e.to_string())?;
    }
    Ok(format!("data:{mime};base64,{}", crate::media::base64_encode(&buf.into_inner())))
}

/// „16:9“ → 1,78; nur sinnvolle Verhältnisse.
fn parse_aspect(s: &str) -> Option<f32> {
    let (w, h) = s.split_once(':')?;
    let r = w.trim().parse::<f32>().ok()? / h.trim().parse::<f32>().ok()?;
    (0.05..=20.0).contains(&r).then_some(r)
}

/// Größter mittiger Ausschnitt mit dem Seitenverhältnis `a` (Breite : Höhe).
#[cfg(not(target_arch = "wasm32"))]
fn aspect_crop(uri: &str, a: f32) -> Result<[f32; 4], String> {
    let (bytes, _) = crate::media::data_uri_bytes(uri).ok_or("nur eingebettete Bilder lassen sich bearbeiten (Datei › Informationen › Bilder einbetten)")?;
    let img = image::load_from_memory(&bytes).map_err(|e| format!("Bild nicht lesbar: {e}"))?;
    let cur = img.width() as f32 / img.height().max(1) as f32;
    let (w, h) = if cur > a { (a / cur, 1.0) } else { (1.0, cur / a) };
    Ok([(1.0 - w) / 2.0, (1.0 - h) / 2.0, w, h])
}

fn image_ids(s: &crate::engine::Session, p: &Json, clip: bool) -> Result<Vec<usize>, String> {
    let ids: Vec<usize> = ids_param(s, p)?.into_iter().filter(|&i| s.map.nodes[i].image.as_deref().is_some_and(|k| clip || !k.starts_with("clip:"))).collect();
    if ids.is_empty() {
        return Err("kein Punkt mit Bild ausgewählt".into());
    }
    if ids.iter().any(|&i| s.map.nodes[i].locked()) {
        return Err(crate::engine::LOCKED.into());
    }
    Ok(ids)
}

pub fn specs() -> Vec<CommandSpec> {
    let mut v = vec![
        CommandSpec {
            id: "image.transform",
            label: "Bild bearbeiten",
            menu: &["Format", "Bild"],
            shortcut: None,
            params: "{ids?: [Punkte] (sonst der gewählte), rotate?: 90|180|270 (im Uhrzeigersinn), flipH?: bool (waagrecht spiegeln), flipV?: bool (senkrecht spiegeln), crop?: [x, y, w, h] (Ausschnitt in Anteilen 0–1), aspect?: \"16:9\" (mittig auf dieses Seitenverhältnis zuschneiden)} – nur eingebettete Bilder",
            enabled: always,
            undoable: true,
            run: |s, p| {
                let ids = image_ids(s, p, false)?;
                let rotate = p.get("rotate").and_then(Json::as_u64).unwrap_or(0) as u32;
                let fh = p.get("flipH").and_then(Json::as_bool).unwrap_or(false);
                let fv = p.get("flipV").and_then(Json::as_bool).unwrap_or(false);
                let crop = match p.get("crop") {
                    None | Some(Json::Null) => None,
                    Some(Json::Array(a)) if a.len() == 4 => {
                        let v: Vec<f32> = a.iter().filter_map(Json::as_f64).map(|x| x as f32).filter(|x| x.is_finite()).collect();
                        if v.len() != 4 {
                            return Err("crop: vier Zahlen 0–1".into());
                        }
                        Some([v[0], v[1], v[2], v[3]])
                    }
                    _ => return Err("crop: [x, y, w, h] mit Anteilen 0–1".into()),
                };
                let aspect = match p.get("aspect") {
                    None | Some(Json::Null) => None,
                    Some(v) => Some(v.as_str().and_then(parse_aspect).ok_or("aspect: Seitenverhältnis wie \"16:9\"")?),
                };
                if rotate == 0 && !fh && !fv && crop.is_none() && aspect.is_none() {
                    return Err("nichts zu tun: `rotate`, `flipH`, `flipV`, `crop` oder `aspect` angeben".into());
                }
                #[cfg(not(target_arch = "wasm32"))]
                {
                    for id in ids {
                        let key = s.map.nodes[id].image.clone().unwrap_or_default();
                        let crop = match aspect {
                            Some(a) => Some(aspect_crop(&key, a)?),
                            None => crop,
                        };
                        s.map.nodes[id].image = Some(transform(&key, rotate, fh, fv, crop)?.into());
                    }
                    Ok(json!({}))
                }
                #[cfg(target_arch = "wasm32")]
                {
                    let _ = ids;
                    Err("im Browser nicht verfügbar".into())
                }
            },
        },
        CommandSpec {
            id: "image.scale",
            label: "Bildgröße",
            menu: &["Format", "Bild"],
            shortcut: None,
            params: "{ids?: [Punkte], value: 0.2–4|null (1 = Standardgröße), by?: number (Faktor auf die jetzige Größe)}",
            enabled: always,
            undoable: true,
            run: |s, p| {
                for id in image_ids(s, p, true)? {
                    let cur = scale(&s.map.nodes[id]);
                    let v = match (p.get("by").and_then(Json::as_f64), p.get("value")) {
                        (Some(b), _) => Some(cur * b as f32),
                        (None, Some(Json::Null)) | (None, None) => None,
                        (None, Some(v)) => Some(v.as_f64().ok_or("value: Zahl oder null")? as f32),
                    };
                    let v = v.filter(|x| x.is_finite()).map(|x| x.clamp(*SCALE.start(), *SCALE.end())).filter(|x| (x - 1.0).abs() > 0.001);
                    s.map.nodes[id].set_prop(P_IMG_SCALE, v.map(|x| format!("{x:.3}")).as_deref());
                }
                Ok(json!({}))
            },
        },
        CommandSpec {
            id: "image.position",
            label: "Bildposition",
            menu: &["Format", "Bild"],
            shortcut: None,
            params: "{ids?: [Punkte], at: top|bottom|left|right} – Lage des Bilds zum Text",
            enabled: always,
            undoable: true,
            run: |s, p| {
                let at = str_param(p, "at").ok_or("`at` fehlt")?;
                let at = POSITIONS.iter().find(|x| **x == at).ok_or_else(|| format!("at: top, bottom, left oder right, nicht „{at}“"))?;
                for id in image_ids(s, p, true)? {
                    s.map.nodes[id].set_prop(P_IMG_POS, if *at == "top" { None } else { Some(at) });
                }
                Ok(json!({}))
            },
        },
    ];
    v.extend(cmd_look::specs());
    v
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;
