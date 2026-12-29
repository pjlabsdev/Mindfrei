//! Auf dem Rechner installierte Schriften. Sie werden nur benutzt, nie kopiert oder mitgeliefert;
//! gelesen wird, was das System für alle Programme bereitstellt.

use fontdb::{Database, Source, Stretch, Style};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::OnceLock;

/// Datei und Nummer der Schrift darin (für Sammlungen `.ttc`).
#[derive(Clone, Debug, PartialEq)]
pub struct FontFile {
    pub path: PathBuf,
    pub index: u32,
}

#[derive(Debug)]
pub struct SystemFont {
    pub name: &'static str,
    pub regular: FontFile,
    /// Eigener fetter Schnitt, falls vorhanden
    pub bold: Option<FontFile>,
}

/// Darf die Schrift in Dokumente eingebettet werden, und kann sie lateinischen Text setzen?
fn usable(db: &Database, id: fontdb::ID) -> bool {
    db.with_face_data(id, |data, index| {
        ttf_parser::Face::parse(data, index).is_ok_and(|f| f.permissions() != Some(ttf_parser::Permissions::Restricted) && "aZ".chars().all(|c| f.glyph_index(c).is_some()))
    })
    .unwrap_or(false)
}

/// Zeilenhöhe der mitgelieferten Oberflächenschrift (Fira Sans), Anteil der Schriftgröße
const LINE: f32 = 1.2;

/// Gleicht die Zeilen einer Schrift an die von Fira Sans an: gleich hoch, Großbuchstaben senkrecht in der
/// Mitte. Segoe UI hat höhere Zeilen mit viel Luft oben, Text säße sonst zu tief und Felder wären höher
/// als die Schaltflächen daneben. Geändert wird nur die Kopie im Speicher; `false`, wenn Angaben fehlen.
pub fn even_lines(data: &mut [u8]) -> bool {
    let Some((em, cap)) = ttf_parser::Face::parse(data, 0).ok().and_then(|f| Some((f32::from(f.units_per_em()), f32::from(f.capital_height()?)))) else {
        return false;
    };
    // Tabellenverzeichnis: ab Byte 12 je 16 Byte mit Name, Prüfsumme, Lage und Länge
    let tables = data.get(4..6).map_or(0, |b| usize::from(u16::from_be_bytes([b[0], b[1]])));
    let find = |tag: &[u8]| {
        let entry = data.get(12..)?.as_chunks::<16>().0.iter().take(tables).find(|e| &e[..4] == tag)?;
        Some(u32::from_be_bytes([entry[8], entry[9], entry[10], entry[11]]) as usize)
    };
    let (Some(hhea), os2) = (find(b"hhea"), find(b"OS/2")) else { return false };
    let Some(lines) = data.get_mut(hhea + 4..hhea + 10) else { return false };
    // Höhe über und unter der Grundlinie, kein zusätzlicher Zeilenabstand
    let values = [(LINE * em + cap) / 2.0, (cap - LINE * em) / 2.0, 0.0];
    for (to, v) in lines.as_chunks_mut::<2>().0.iter_mut().zip(values) {
        *to = (v.round() as i16).to_be_bytes();
    }
    // die eben gesetzten Werte gelten, nicht die zweiten in OS/2 (Schalter USE_TYPO_METRICS)
    if let Some(flags) = os2.and_then(|o| data.get_mut(o + 63)) {
        *flags &= 0x7f;
    }
    true
}

fn scan() -> Vec<SystemFont> {
    let mut db = Database::new();
    db.load_system_fonts();
    let mut families: HashMap<&str, Vec<&fontdb::FaceInfo>> = HashMap::new();
    for f in db.faces().filter(|f| f.style == Style::Normal) {
        if let Some((name, _)) = f.families.first() {
            // Namen mit Punkt sind interne Systemschriften; `;` und `=` trennen Angaben in der Datei
            if !name.starts_with('.') && !name.contains([';', '=']) && super::canonical(name).is_none() {
                families.entry(name.as_str()).or_default().push(f);
            }
        }
    }
    let file = |f: &fontdb::FaceInfo| match &f.source {
        Source::File(p) => Some(FontFile { path: p.clone(), index: f.index }),
        Source::SharedFile(p, _) => Some(FontFile { path: p.clone(), index: f.index }),
        Source::Binary(_) => None,
    };
    let mut out = Vec::new();
    for (name, faces) in families {
        let nearest = |weight: u16, from: u16| {
            faces.iter().filter(|f| f.weight.0 >= from).min_by_key(|f| (f.stretch != Stretch::Normal, f.weight.0.abs_diff(weight), f.index))
        };
        let Some(regular) = nearest(400, 0).filter(|f| usable(&db, f.id)) else { continue };
        let Some(rf) = file(regular) else { continue };
        let bold = nearest(700, 600).filter(|f| f.id != regular.id && usable(&db, f.id)).and_then(|f| file(f));
        out.push(SystemFont { name: Box::leak(name.to_string().into_boxed_str()), regular: rf, bold });
    }
    out.sort_by_key(|f| f.name.to_lowercase());
    out
}

/// Installierte Schriften, alphabetisch und ohne die mitgelieferten. Wird einmal gelesen.
pub fn system() -> &'static [SystemFont] {
    static ALL: OnceLock<Vec<SystemFont>> = OnceLock::new();
    ALL.get_or_init(scan)
}

/// Sucht die installierten Schriften schon beim Start im Hintergrund. Auf Rechnern mit vielen Schriften
/// stockte sonst das erste Öffnen der Schriftliste oder einer Datei mit eigener Schrift.
pub fn warm_up() {
    #[cfg(not(target_arch = "wasm32"))]
    std::thread::spawn(|| {
        system();
    });
}

pub fn find(name: &str) -> Option<&'static SystemFont> {
    let name = name.trim();
    system().iter().find(|f| f.name.eq_ignore_ascii_case(name))
}

#[cfg(test)]
mod tests {
    #[test]
    fn installed_fonts_are_readable_and_not_bundled() {
        for f in super::system() {
            assert!(crate::fonts::canonical(f.name).is_none());
            assert!(f.regular.path.exists(), "{}", f.name);
            assert_eq!(crate::fonts::choose(f.name), Some(f.name));
        }
    }

    #[test]
    fn lines_get_even() {
        for (name, _, regular, _) in crate::fonts::FONTS {
            let mut data = regular.to_vec();
            if !super::even_lines(&mut data) {
                assert!(data == *regular, "{name}");
                continue;
            }
            let f = ttf_parser::Face::parse(&data, 0).unwrap();
            let (em, cap) = (f32::from(f.units_per_em()), f32::from(f.capital_height().unwrap()));
            let (up, down) = (f32::from(f.ascender()), -f32::from(f.descender()));
            assert!(((up + down) / em - super::LINE).abs() < 0.003, "{name}: Zeile {}", (up + down) / em);
            assert!((up - cap - down).abs() <= 2.0, "{name}: {} über, {down} unter dem Text", up - cap);
            assert_eq!(f.line_gap(), 0, "{name}");
        }
        assert!(!super::even_lines(&mut b"keine Schrift".to_vec()));
    }
}
