//! Eingebettete Bilder (data:-Adressen), Base64 und die eingebauten Cliparts.

mod traces;
#[cfg(all(test, not(target_arch = "wasm32")))]
pub(crate) use traces::tests::photo;
pub use traces::{clean_uri, without_traces};

/// Base64 (Standardalphabet, mit Auffüllung).
pub fn base64_encode(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::with_capacity(data.len().div_ceil(3) * 4);
    for c in data.chunks(3) {
        let b = [c[0], c.get(1).copied().unwrap_or(0), c.get(2).copied().unwrap_or(0)];
        let n = ((b[0] as u32) << 16) | ((b[1] as u32) << 8) | b[2] as u32;
        for i in 0..4 {
            if i <= c.len() {
                s.push(T[((n >> (18 - 6 * i)) & 63) as usize] as char);
            } else {
                s.push('=');
            }
        }
    }
    s
}

/// Base64 lesen; Leerraum wird übergangen, ungültige Zeichen ergeben `None`.
pub fn base64_decode(s: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(s.len() / 4 * 3);
    let mut acc = 0u32;
    let mut bits = 0u32;
    for c in s.bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            b'=' => break,
            b' ' | b'\n' | b'\r' | b'\t' => continue,
            _ => return None,
        } as u32;
        acc = (acc << 6) | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
            acc &= (1 << bits) - 1;
        }
    }
    Some(out)
}

/// Ist der Bildschlüssel ein eingebettetes Bild?
pub fn is_embedded(key: &str) -> bool {
    key.starts_with("data:")
}

/// Bytes und MIME-Typ eines eingebetteten Bilds.
pub fn data_uri_bytes(key: &str) -> Option<(Vec<u8>, String)> {
    let rest = key.strip_prefix("data:")?;
    let (head, data) = rest.split_once(',')?;
    let mime = head.split(';').next().unwrap_or("application/octet-stream").to_string();
    if !head.ends_with(";base64") {
        return None;
    }
    let data = base64_decode(data)?;
    // Mindmaps aus früheren Versionen enthalten gedreht aufgenommene Fotos noch, wie die Kamera sie ablegt
    #[cfg(not(target_arch = "wasm32"))]
    if let Some((turned, mime)) = turned(&data) {
        return Some((turned, mime.into()));
    }
    Some((data, mime))
}

/// Fotos aus Handy und Kamera liegen oft quer in der Datei und sagen nur dazu, wie sie zu drehen
/// sind. `None`, wenn nichts zu drehen ist.
#[cfg(not(target_arch = "wasm32"))]
fn turned(bytes: &[u8]) -> Option<(Vec<u8>, &'static str)> {
    use image::{metadata::Orientation, ImageDecoder};
    let mut decoder = image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().ok()?.into_decoder().ok()?;
    let how = decoder.orientation().ok().filter(|o| *o != Orientation::NoTransforms)?;
    let mut img = image::DynamicImage::from_decoder(decoder).ok()?;
    img.apply_orientation(how);
    let mut out = std::io::Cursor::new(Vec::new());
    let mime = if image::guess_format(bytes).ok()? == image::ImageFormat::Jpeg {
        img.to_rgb8().write_with_encoder(image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 92)).ok()?;
        "image/jpeg"
    } else {
        img.write_to(&mut out, image::ImageFormat::Png).ok()?;
        "image/png"
    };
    Some((out.into_inner(), mime))
}

/// Bilddaten aus einer Datei, aufrecht gedreht.
#[cfg(not(target_arch = "wasm32"))]
pub fn upright(bytes: Vec<u8>) -> Vec<u8> {
    turned(&bytes).map_or(bytes, |t| t.0)
}

/// Größte Kantenlänge eingebetteter Bilder (größere werden verkleinert), wenn nichts anderes eingestellt ist.
pub const MAX_EMBED_EDGE: u32 = 1600;

static EMBED_EDGE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(MAX_EMBED_EDGE);

/// Größte Kantenlänge eingebetteter Bilder; 0 = Bilder nicht verkleinern (Einstellung der Oberfläche).
pub fn set_embed_edge(px: u32) {
    EMBED_EDGE.store(if px == 0 { 0 } else { px.clamp(200, 8000) }, std::sync::atomic::Ordering::Relaxed);
}

/// Eingestellte größte Kantenlänge; 0 = nicht verkleinern.
pub fn embed_edge() -> u32 {
    EMBED_EDGE.load(std::sync::atomic::Ordering::Relaxed)
}

/// Bilddaten als data:-Adresse; große Bilder werden verkleinert, Fremdformate als PNG. Aufnahmeort und
/// Kameradaten kommen nicht mit in die Mindmap.
#[cfg(not(target_arch = "wasm32"))]
pub fn embed_bytes(bytes: &[u8]) -> Result<String, String> {
    let turned = turned(bytes);
    let bytes = turned.as_ref().map_or(bytes, |t| &t.0);
    let fmt = image::guess_format(bytes).map_err(|_| "kein lesbares Bild".to_string())?;
    let img = image::load_from_memory(bytes).map_err(|e| format!("Bild nicht lesbar: {e}"))?;
    let edge = embed_edge();
    let big = edge > 0 && (img.width() > edge || img.height() > edge);
    let bare = || without_traces(bytes).unwrap_or_else(|| bytes.to_vec());
    let (out, mime) = match fmt {
        image::ImageFormat::Png if !big => (bare(), "image/png"),
        image::ImageFormat::Jpeg if !big => (bare(), "image/jpeg"),
        _ => {
            let img = if big { img.thumbnail(edge, edge) } else { img };
            let mut buf = std::io::Cursor::new(Vec::new());
            if fmt == image::ImageFormat::Jpeg {
                img.to_rgb8().write_to(&mut buf, image::ImageFormat::Jpeg).map_err(|e| e.to_string())?;
                (buf.into_inner(), "image/jpeg")
            } else {
                img.write_to(&mut buf, image::ImageFormat::Png).map_err(|e| e.to_string())?;
                (buf.into_inner(), "image/png")
            }
        }
    };
    Ok(format!("data:{mime};base64,{}", base64_encode(&out)))
}

/// Bilddatei lesen und einbetten.
#[cfg(not(target_arch = "wasm32"))]
pub fn embed_file(path: &std::path::Path) -> Result<String, String> {
    let bytes = crate::disk::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    embed_bytes(&bytes)
}

/// Eingebaute Cliparts (eigene Vektorzeichnungen): Schlüssel `clip:<name>` und deutscher Name.
pub const CLIPARTS: &[(&str, &str)] = &[
    ("idea", "Idee"),
    ("star", "Stern"),
    ("heart", "Herz"),
    ("check", "Erledigt"),
    ("cross", "Abgelehnt"),
    ("warning", "Warnung"),
    ("question", "Frage"),
    ("info", "Information"),
    ("target", "Ziel"),
    ("rocket", "Start"),
    ("trophy", "Erfolg"),
    ("flag", "Meilenstein"),
    ("person", "Person"),
    ("team", "Team"),
    ("house", "Haus"),
    ("gear", "Einstellung"),
    ("clock", "Zeit"),
    ("calendar", "Termin"),
    ("mail", "Post"),
    ("phone", "Telefon"),
    ("book", "Buch"),
    ("money", "Geld"),
    ("chart", "Diagramm"),
    ("lock", "Sicherheit"),
    ("key", "Schlüssel"),
    ("globe", "Welt"),
    ("cloud", "Wolke"),
    ("sun", "Sonne"),
    ("leaf", "Natur"),
    ("puzzle", "Baustein"),
    // Büro
    ("laptop", "Laptop"),
    ("document", "Dokument"),
    ("folder", "Ordner"),
    ("pencil", "Bleistift"),
    ("briefcase", "Aktentasche"),
    ("printer", "Drucker"),
    ("clipboard", "Klemmbrett"),
    // Technik
    ("server", "Server"),
    ("database", "Datenbank"),
    ("wifi", "Funknetz"),
    ("battery", "Akku"),
    ("bug", "Fehler"),
    ("code", "Programmcode"),
    ("robot", "Roboter"),
    // Natur und Wetter
    ("rain", "Regen"),
    ("snow", "Schnee"),
    ("lightning", "Gewitter"),
    ("moon", "Mond"),
    ("tree", "Baum"),
    ("flower", "Blume"),
    ("umbrella", "Schirm"),
    // Verkehr und Reisen
    ("car", "Auto"),
    ("bike", "Fahrrad"),
    ("plane", "Flugzeug"),
    ("train", "Zug"),
    ("ship", "Schiff"),
    ("pin", "Ort"),
    // Essen
    ("coffee", "Kaffee"),
    ("apple", "Apfel"),
    ("cake", "Kuchen"),
    ("pizza", "Pizza"),
    // Bildung und Gesundheit
    ("graduation", "Abschluss"),
    ("flask", "Labor"),
    ("medical", "Medizin"),
    ("pill", "Tablette"),
    ("pulse", "Herzschlag"),
    // Sport und Feiern
    ("ball", "Ball"),
    ("medal", "Medaille"),
    ("gift", "Geschenk"),
    ("balloon", "Ballon"),
    ("music", "Musik"),
    // Gefühle
    ("happy", "Fröhlich"),
    ("sad", "Traurig"),
    ("thumbs", "Daumen hoch"),
];

/// Gruppen der Cliparts für die Auswahl (Name der Gruppe, Schlüssel).
pub const CLIPART_GROUPS: &[(&str, &[&str])] = &[
    ("Zeichen", &["idea", "star", "heart", "check", "cross", "warning", "question", "info", "target", "puzzle", "lock", "key"]),
    ("Arbeit", &["rocket", "trophy", "flag", "person", "team", "gear", "clock", "calendar", "mail", "phone", "chart", "money", "book", "laptop", "document", "folder", "pencil", "briefcase", "printer", "clipboard"]),
    ("Technik", &["server", "database", "wifi", "battery", "bug", "code", "robot", "globe", "cloud"]),
    ("Natur", &["sun", "leaf", "rain", "snow", "lightning", "moon", "tree", "flower", "umbrella"]),
    ("Reisen", &["house", "car", "bike", "plane", "train", "ship", "pin"]),
    ("Alltag", &["coffee", "apple", "cake", "pizza", "graduation", "flask", "medical", "pill", "pulse", "ball", "medal", "gift", "balloon", "music"]),
    ("Gefühle", &["happy", "sad", "thumbs"]),
];

pub fn is_clipart(key: &str) -> bool {
    key.strip_prefix("clip:").is_some_and(|n| CLIPARTS.iter().any(|(k, _)| *k == n))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_clipart_in_exactly_one_group() {
        for (k, _) in CLIPARTS {
            let n = CLIPART_GROUPS.iter().filter(|(_, v)| v.contains(k)).count();
            assert_eq!(n, 1, "{k} steht in {n} Gruppen");
        }
        for (_, v) in CLIPART_GROUPS {
            for k in *v {
                assert!(CLIPARTS.iter().any(|(c, _)| c == k), "{k} ist kein Clipart");
            }
        }
        assert!(CLIPARTS.len() >= 70);
    }

    #[test]
    fn base64_roundtrip() {
        for data in [&b""[..], b"a", b"ab", b"abc", b"abcd", &[0u8, 255, 17, 128, 3]] {
            assert_eq!(base64_decode(&base64_encode(data)).as_deref(), Some(data));
        }
        assert_eq!(base64_encode(b"Mann"), "TWFubg==");
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn embed_png_and_shrink() {
        let img = image::RgbImage::from_pixel(2400, 100, image::Rgb([200, 10, 10]));
        let mut buf = std::io::Cursor::new(Vec::new());
        img.write_to(&mut buf, image::ImageFormat::Png).unwrap();
        let uri = embed_bytes(&buf.into_inner()).unwrap();
        assert!(uri.starts_with("data:image/png;base64,"));
        let (bytes, mime) = data_uri_bytes(&uri).unwrap();
        assert_eq!(mime, "image/png");
        let back = image::load_from_memory(&bytes).unwrap();
        assert_eq!(back.width(), MAX_EMBED_EDGE);
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn photos_from_a_phone_stand_upright() {
        // quer gespeichert, links rot und rechts blau, mit der Angabe „um 90° nach rechts drehen“
        let img = image::RgbImage::from_fn(40, 20, |x, _| if x < 20 { image::Rgb([250, 0, 0]) } else { image::Rgb([0, 0, 250]) });
        let mut jpg = std::io::Cursor::new(Vec::new());
        img.write_to(&mut jpg, image::ImageFormat::Jpeg).unwrap();
        let mut bytes = jpg.into_inner();
        let exif = b"\xFF\xE1\x00\x22Exif\0\0MM\0\x2A\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0\x06\0\0\0\0\0\0";
        bytes.splice(2..2, exif.iter().copied());
        let old = format!("data:image/jpeg;base64,{}", base64_encode(&bytes));
        for uri in [embed_bytes(&bytes).unwrap(), old] {
            let (b, mime) = data_uri_bytes(&uri).unwrap();
            assert_eq!(mime, "image/jpeg");
            let up = image::load_from_memory(&b).unwrap().to_rgb8();
            assert_eq!(up.dimensions(), (20, 40));
            assert!(up.get_pixel(10, 5)[0] > 200 && up.get_pixel(10, 35)[2] > 200, "oben rot, unten blau");
            assert!(turned(&b).is_none(), "nicht noch einmal drehen");
        }
        assert_eq!(upright(b"kein Bild".to_vec()), b"kein Bild");
    }
}
