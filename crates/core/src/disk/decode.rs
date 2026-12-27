//! Text aus Dateien anderer Programme: Der Windows-Editor speichert „Unicode“ als UTF-16,
//! ältere Programme schreiben Windows-1252.

/// Die Zeichen 0x80 bis 0x9F in Windows-1252 (Latin-1 hat dort nur Steuerzeichen).
const WINDOWS: [u16; 32] = [
    0x20AC, 0x81, 0x201A, 0x0192, 0x201E, 0x2026, 0x2020, 0x2021, 0x02C6, 0x2030, 0x0160, 0x2039, 0x0152, 0x8D, 0x017D, 0x8F, 0x90, 0x2018, 0x2019, 0x201C, 0x201D, 0x2022, 0x2013, 0x2014,
    0x02DC, 0x2122, 0x0161, 0x203A, 0x0153, 0x9D, 0x017E, 0x0178,
];

fn windows_1252(b: &[u8]) -> String {
    b.iter().map(|&c| c.checked_sub(0x80).and_then(|i| WINDOWS.get(usize::from(i))).and_then(|&u| char::from_u32(u.into())).unwrap_or(c.into())).collect()
}

/// UTF-8 und, mit Kennung am Anfang, UTF-16; `None` bei allem anderen.
fn unicode(b: &[u8]) -> Option<String> {
    let wide = |b: &[u8], unit: fn([u8; 2]) -> u16| {
        let units = b.chunks_exact(2).map(|c| unit([c[0], c[1]]));
        char::decode_utf16(units).map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER)).collect()
    };
    match b {
        [0xFF, 0xFE, rest @ ..] => Some(wide(rest, u16::from_le_bytes)),
        [0xFE, 0xFF, rest @ ..] => Some(wide(rest, u16::from_be_bytes)),
        [0xEF, 0xBB, 0xBF, rest @ ..] => std::str::from_utf8(rest).ok().map(String::from),
        _ => std::str::from_utf8(b).ok().map(String::from),
    }
}

/// Text einer fremden Datei, notfalls als Windows-1252 gelesen.
pub fn decode(b: &[u8]) -> String {
    unicode(b).unwrap_or_else(|| windows_1252(b))
}

/// Wie [`decode`] für eine Mindmap: Windows-1252 nur, wenn die Datei es selbst angibt. Sonst ist
/// sie beschädigt, und falsche Umlaute würden beim nächsten Speichern festgeschrieben.
pub fn decode_xml(b: &[u8]) -> Option<String> {
    unicode(b).or_else(|| {
        let head = String::from_utf8_lossy(&b[..b.len().min(200)]).to_lowercase();
        let head = head.trim_start().strip_prefix("<?xml")?.split("?>").next()?;
        (head.contains("iso-8859-1") || head.contains("windows-1252")).then(|| windows_1252(b))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn texts_of_other_programs() {
        let t = "Gr\u{f6}\u{df}e \u{201e}3 \u{20ac}\u{201c}";
        let le: Vec<u8> = [0xFF, 0xFE].into_iter().chain(t.encode_utf16().flat_map(u16::to_le_bytes)).collect();
        let be: Vec<u8> = [0xFE, 0xFF].into_iter().chain(t.encode_utf16().flat_map(u16::to_be_bytes)).collect();
        let bom = [b"\xEF\xBB\xBF", t.as_bytes()].concat();
        let old = b"Gr\xF6\xDFe \x843 \x80\x93";
        for b in [&le, &be, &bom, t.as_bytes(), old] {
            assert_eq!(decode(b), t);
        }
        assert_eq!(decode(b""), "");
        assert_eq!(decode_xml(old), None, "eine besch\u{e4}digte Mindmap wird nicht erraten");
        let xml = [b"<?xml version=\"1.0\" encoding=\"ISO-8859-1\"?>".as_slice(), old].concat();
        assert!(decode_xml(&xml).is_some_and(|x| x.ends_with(t)));
        assert_eq!(decode_xml(&le).as_deref(), Some(t));
    }
}
