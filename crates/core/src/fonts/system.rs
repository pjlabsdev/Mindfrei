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

/// Verschiebung (Anteil der Schriftgröße, negativ = nach oben), mit der die Großbuchstaben mittig in
/// der Zeile stehen. Segoe UI hat oben viel mehr Luft als unten, der Text säße sonst zu tief.
pub fn centering(data: &[u8]) -> f32 {
    let Ok(f) = ttf_parser::Face::parse(data, 0) else { return 0.0 };
    let Some(cap) = f.capital_height().filter(|c| *c > 0) else { return 0.0 };
    let line = f32::from(f.ascender()) + f32::from(f.descender()) - f32::from(f.line_gap());
    ((f32::from(cap) - line) / 2.0 / f32::from(f.units_per_em())).clamp(-0.15, 0.15)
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
    fn text_is_moved_to_the_middle_of_the_line() {
        for (name, _, regular, _) in crate::fonts::FONTS {
            let f = ttf_parser::Face::parse(regular, 0).unwrap();
            let em = f32::from(f.units_per_em());
            let Some(cap) = f.capital_height().filter(|c| *c > 0) else { continue };
            let shift = super::centering(regular);
            if shift.abs() >= 0.15 {
                // verzierte Schreibschriften mit sehr ungleichen Zeilen: nur so weit wie erlaubt
                continue;
            }
            // Luft über den Großbuchstaben und unter der Grundlinie, nach der Verschiebung gleich
            let above = f32::from(f.ascender()) / em - f32::from(cap) / em + shift;
            let below = (f32::from(f.line_gap()) - f32::from(f.descender())) / em - shift;
            assert!((above - below).abs() < 0.002, "{name}: {above} über, {below} unter dem Text");
        }
        assert_eq!(super::centering(b"keine Schrift"), 0.0);
    }
}
