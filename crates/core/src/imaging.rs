//! Bildwerkzeuge für Bilder in Punkten: drehen, spiegeln, zuschneiden (eingebettete Bilder werden
//! neu gespeichert, Rückgängig stellt das alte Bild wieder her), Anzeigegröße und Lage zum Text.

use crate::engine::{always, str_param, CommandSpec};
use crate::more::ids_param;
use serde_json::{json, Value as Json};

/// Anzeigegröße des Bilds als Faktor (1 = Standard, passt in 180 × 140).
pub const P_IMG_SCALE: &str = "MINDFREI_IMG_SCALE";
/// Lage des Bilds zum Text: top (Standard), bottom, left, right.
pub const P_IMG_POS: &str = "MINDFREI_IMG_POS";

pub const POSITIONS: [&str; 4] = ["top", "bottom", "left", "right"];

/// Anzeigefaktor eines Punktbilds.
pub fn scale(n: &crate::model::Node) -> f32 {
    n.prop_f32(P_IMG_SCALE).map_or(1.0, |v| v.clamp(0.2, 4.0))
}

/// Lage des Bilds zum Text.
pub fn position(n: &crate::model::Node) -> &'static str {
    n.prop(P_IMG_POS).and_then(|p| POSITIONS.iter().find(|x| **x == p).copied()).unwrap_or("top")
}

/// Wendet Drehen, Spiegeln und Zuschneiden auf eine data:-Adresse an.
#[cfg(not(target_arch = "wasm32"))]
pub fn transform(uri: &str, rotate: u32, flip_h: bool, flip_v: bool, crop: Option<[f32; 4]>) -> Result<String, String> {
    let (bytes, mime) = crate::media::data_uri_bytes(uri).ok_or("nur eingebettete Bilder lassen sich bearbeiten (Einfügen › Bilder einbetten)")?;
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

fn image_ids(s: &crate::engine::Session, p: &Json, clip: bool) -> Result<Vec<usize>, String> {
    let ids: Vec<usize> = ids_param(s, p)?.into_iter().filter(|&i| s.map.nodes[i].image.as_deref().is_some_and(|k| clip || !k.starts_with("clip:"))).collect();
    if ids.is_empty() {
        return Err("kein Punkt mit Bild ausgewählt".into());
    }
    if ids.iter().any(|&i| s.map.nodes[i].locked()) {
        return Err("der Punkt ist gesperrt".into());
    }
    Ok(ids)
}

pub fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec {
            id: "image.transform",
            label: "Bild bearbeiten",
            menu: &["Format", "Bild"],
            shortcut: None,
            params: "{ids?: [Punkte] (sonst der gewählte), rotate?: 90|180|270 (im Uhrzeigersinn), flipH?: bool (waagrecht spiegeln), flipV?: bool (senkrecht spiegeln), crop?: [x, y, w, h] (Ausschnitt in Anteilen 0–1)} – nur eingebettete Bilder",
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
                if rotate == 0 && !fh && !fv && crop.is_none() {
                    return Err("nichts zu tun: rotate, flipH, flipV oder crop angeben".into());
                }
                #[cfg(not(target_arch = "wasm32"))]
                {
                    for id in ids {
                        let key = s.map.nodes[id].image.clone().unwrap_or_default();
                        s.map.nodes[id].image = Some(transform(&key, rotate, fh, fv, crop)?);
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
                    let v = v.filter(|x| x.is_finite()).map(|x| x.clamp(0.2, 4.0)).filter(|x| (x - 1.0).abs() > 0.001);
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
    ]
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;

    fn png(w: u32, h: u32) -> String {
        let img = image::RgbImage::from_fn(w, h, |x, _| if x < w / 2 { image::Rgb([255, 0, 0]) } else { image::Rgb([0, 0, 255]) });
        let mut buf = std::io::Cursor::new(Vec::new());
        img.write_to(&mut buf, image::ImageFormat::Png).expect("PNG");
        crate::media::embed_bytes(&buf.into_inner()).expect("einbetten")
    }

    fn decode(uri: &str) -> image::RgbImage {
        let (b, _) = crate::media::data_uri_bytes(uri).expect("data");
        image::load_from_memory(&b).expect("Bild").to_rgb8()
    }

    #[test]
    fn rotate_flip_crop() {
        let src = png(40, 20);
        let r = decode(&transform(&src, 90, false, false, None).expect("drehen"));
        assert_eq!((r.width(), r.height()), (20, 40));
        // links rot → nach waagrechtem Spiegeln rechts rot
        let f = decode(&transform(&src, 0, true, false, None).expect("spiegeln"));
        assert_eq!(f.get_pixel(39, 0).0, [255, 0, 0]);
        let c = decode(&transform(&src, 0, false, false, Some([0.5, 0.0, 0.5, 1.0])).expect("zuschneiden"));
        assert_eq!((c.width(), c.height()), (20, 20));
        assert_eq!(c.get_pixel(0, 0).0, [0, 0, 255]);
        assert!(transform("clip:star", 90, false, false, None).is_err());
        assert!(transform(&src, 45, false, false, None).is_err());
    }

    #[test]
    fn commands_and_undo() {
        let mut s = crate::engine::Session::new(crate::model::Map::new("Bild"));
        let r = s.map.root;
        let src = png(30, 10);
        s.map.nodes[r].image = Some(src.clone());
        s.execute("image.transform", json!({"rotate": 90})).expect("drehen");
        assert_ne!(s.map.nodes[r].image.as_deref(), Some(src.as_str()));
        s.execute("edit.undo", json!({})).expect("zurück");
        assert_eq!(s.map.nodes[r].image.as_deref(), Some(src.as_str()));
        s.execute("image.scale", json!({"value": 2})).expect("Größe");
        assert_eq!(scale(&s.map.nodes[r]), 2.0);
        s.execute("image.scale", json!({"by": 0.5})).expect("kleiner");
        assert_eq!(scale(&s.map.nodes[r]), 1.0);
        assert!(s.map.nodes[r].prop(P_IMG_SCALE).is_none());
        s.execute("image.position", json!({"at": "left"})).expect("links");
        assert_eq!(position(&s.map.nodes[r]), "left");
        assert!(s.execute("image.position", json!({"at": "middle"})).is_err());
        s.map.nodes[r].image = Some("clip:star".into());
        assert!(s.execute("image.transform", json!({"rotate": 90})).is_err());
        s.execute("image.scale", json!({"value": 2})).expect("Clipart größer");
    }
}
