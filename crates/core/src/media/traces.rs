//! Was Kamera und Bildprogramm neben dem Bild in die Datei schreiben: Aufnahmeort, Gerät, Zeit, Namen.

/// Bild ohne diese Angaben, Bildpunkt für Bildpunkt gleich. `None`, wenn es keine enthält.
pub fn without_traces(bytes: &[u8]) -> Option<Vec<u8>> {
    let out = if bytes.starts_with(b"\xFF\xD8") {
        jpeg(bytes)?
    } else if bytes.starts_with(PNG) {
        png(bytes)?
    } else {
        return None;
    };
    (out.len() < bytes.len()).then_some(out)
}

const PNG: &[u8] = b"\x89PNG\r\n\x1a\n";

/// JPEG: Exif und XMP (APP1), weitere Bilder derselben Aufnahme (MPF), IPTC (APP13) und Kommentare gehen;
/// Farbprofil und die Angaben zum Entschlüsseln bleiben. Hinter dem Bildende hängt oft noch ein Vorschaubild.
fn jpeg(b: &[u8]) -> Option<Vec<u8>> {
    let mut out = b[..2].to_vec();
    let mut i = 2;
    loop {
        while b.get(i) == Some(&0xFF) && b.get(i + 1) == Some(&0xFF) {
            i += 1;
        }
        let (0xFF, kind) = (*b.get(i)?, *b.get(i + 1)?) else { return None };
        if kind == 0xD9 {
            out.extend(&b[i..i + 2]);
            return Some(out);
        }
        let len = u16::from_be_bytes([*b.get(i + 2)?, *b.get(i + 3)?]) as usize;
        let seg = b.get(i..i + 2 + len.max(2))?;
        i += seg.len();
        let trace = match kind {
            0xE1 | 0xED | 0xFE => true,
            0xE2 => seg[4..].starts_with(b"MPF\0"),
            _ => false,
        };
        if !trace {
            out.extend(seg);
        }
        // nach dem Beginn eines Durchgangs folgen die Bilddaten bis zur nächsten Marke
        if kind == 0xDA {
            let len = b[i..].windows(2).position(|w| w[0] == 0xFF && !matches!(w[1], 0 | 0xD0..=0xD7 | 0xFF))?;
            out.extend(&b[i..i + len]);
            i += len;
        }
    }
}

/// PNG: Exif, Texte und Änderungszeit gehen, alles für die Darstellung bleibt.
fn png(b: &[u8]) -> Option<Vec<u8>> {
    let mut out = PNG.to_vec();
    let mut i = PNG.len();
    loop {
        let len = u32::from_be_bytes(b.get(i..i + 4)?.try_into().ok()?) as usize;
        let chunk = b.get(i..i.checked_add(len)?.checked_add(12)?)?;
        i += chunk.len();
        let kind = &chunk[4..8];
        if !matches!(kind, b"eXIf" | b"tEXt" | b"iTXt" | b"zTXt" | b"tIME") {
            out.extend(chunk);
        }
        if kind == b"IEND" {
            return Some(out);
        }
    }
}

/// Das eingebettete Bild ohne diese Angaben; `None`, wenn es keine enthält oder nicht eingebettet ist.
pub fn clean_uri(key: &str) -> Option<String> {
    let (head, data) = key.strip_prefix("data:")?.split_once(',')?;
    let raw = super::base64_decode(data).filter(|_| head.ends_with(";base64"))?;
    let bare = without_traces(&raw)?;
    // ein quer abgelegtes Foto verliert mit den Angaben auch seine Drehung: zuerst aufrichten
    #[cfg(not(target_arch = "wasm32"))]
    if let Some((up, mime)) = super::turned(&raw) {
        return Some(format!("data:{mime};base64,{}", super::base64_encode(&up)));
    }
    Some(format!("data:{head},{}", super::base64_encode(&bare)))
}

#[cfg(all(test, not(target_arch = "wasm32")))]
pub(crate) mod tests {
    use super::*;

    /// Foto mit Ortsangabe, Farbprofil, Kommentar und angehängtem Vorschaubild.
    pub(crate) fn photo() -> Vec<u8> {
        let img = image::RgbImage::from_fn(40, 20, |x, y| image::Rgb([x as u8 * 6, y as u8 * 9, 90]));
        let mut jpg = std::io::Cursor::new(Vec::new());
        img.write_to(&mut jpg, image::ImageFormat::Jpeg).unwrap();
        let mut b = jpg.into_inner();
        let seg = |kind: u8, body: &[u8]| [&[0xFF, kind], &(body.len() as u16 + 2).to_be_bytes()[..], body].concat();
        let extra = [seg(0xE1, b"Exif\0\0MM\0\x2A\0\0\0\x08\0\0GPS 48.2 16.4"), seg(0xE2, b"ICC_PROFILE\0\x01\x01profil"), seg(0xE2, b"MPF\0zwei"), seg(0xFE, b"von Kim")].concat();
        b.splice(2..2, extra);
        b.extend(b"\xFF\xD8Vorschau GPS\xFF\xD9");
        b
    }

    fn holds(b: &[u8], t: &str) -> bool {
        b.windows(t.len()).any(|w| w == t.as_bytes())
    }

    #[test]
    fn photos_lose_the_place_but_no_pixel() {
        let b = photo();
        let bare = without_traces(&b).unwrap();
        assert!(["GPS", "MPF", "Kim", "Vorschau"].iter().all(|t| holds(&b, t) && !holds(&bare, t)) && holds(&bare, "profil"));
        assert_eq!(image::load_from_memory(&b).unwrap(), image::load_from_memory(&bare).unwrap());
        assert!(without_traces(&bare).is_none() && without_traces(b"GIF89a").is_none());
        // abgeschnitten oder beschädigt: unverändert lassen, nie abstürzen
        for n in 0..b.len() {
            without_traces(&b[..n]);
        }
    }

    #[test]
    fn pngs_lose_texts_but_no_pixel() {
        let img = image::RgbaImage::from_fn(9, 7, |x, y| image::Rgba([x as u8 * 20, y as u8 * 30, 5, 200]));
        let mut out = std::io::Cursor::new(Vec::new());
        img.write_to(&mut out, image::ImageFormat::Png).unwrap();
        let clean = out.into_inner();
        assert!(without_traces(&clean).is_none());
        let mut b = clean.clone();
        let body = b"Author\0Kim";
        // die Prüfsumme liest hier niemand
        let chunk = [&(body.len() as u32).to_be_bytes()[..], b"tEXt", body, &[0; 4]].concat();
        b.splice(33..33, chunk);
        assert_eq!(without_traces(&b).unwrap(), clean);
        for n in 0..b.len() {
            without_traces(&b[..n]);
        }
    }
}
