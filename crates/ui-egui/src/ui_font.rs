//! Schrift der Oberfläche: die Systemschrift, die auch Office nutzt.
//!
//! Windows: Segoe UI (normal und halbfett), macOS: San Francisco (variable Schrift, Gewicht 400/600).
//! Die Dateien werden nur zur Laufzeit vom System gelesen und nicht mitgeliefert.
//! Fehlen sie (Linux, Web, Tests), bleibt Fira Sans. Die Map selbst und alle Exporte bleiben bei ihren Schriften.

use egui::{FontData, FontTweak};

/// Name der Systemschrift (für Info-Dialog) und die beiden Schnitte normal und halbfett.
pub struct UiFont {
    pub name: &'static str,
    pub regular: FontData,
    pub bold: FontData,
}

/// Prüft, ob die Bytes eine lesbare Schrift sind, bevor egui sie bekommt.
fn parses(bytes: &[u8]) -> bool {
    let mut db = resvg::usvg::fontdb::Database::new();
    db.load_font_data(bytes.to_vec());
    !db.is_empty()
}

fn read(path: &std::path::Path) -> Option<Vec<u8>> {
    let b = std::fs::read(path).ok()?;
    parses(&b).then_some(b)
}

/// Ein fester Schnitt, Text senkrecht mittig in der Zeile.
fn fixed(bytes: Vec<u8>) -> FontData {
    let tweak = FontTweak { y_offset_factor: crate::fonts::centering(&bytes), ..Default::default() };
    FontData::from_owned(bytes).tweak(tweak)
}

/// Eine variable Schrift mit Gewichtsachse in zwei Gewichten.
fn variable(name: &'static str, bytes: Vec<u8>, regular: f32, bold: f32) -> Option<UiFont> {
    use egui::epaint::text::{Tag, VariationCoords};
    let y_offset_factor = crate::fonts::centering(&bytes);
    let base = FontData::from_owned(bytes);
    let axes = base.variation_axes();
    let axis = |tag: &[u8; 4]| axes.iter().find(|a| a.tag == Tag::new(tag));
    axis(b"wght")?;
    // San Francisco hat eine Achse für die Schriftgröße. Voreingestellt ist die eng gesetzte Form für
    // Überschriften; Programme von Apple und Office nehmen in Menüs und Listen die für kleinen Text.
    let small = axis(b"opsz").map(|a| a.range.min);
    let weight = |w: f32| {
        let coords = std::iter::once((*b"wght", w)).chain(small.map(|s| (*b"opsz", s)));
        FontTweak { coords: VariationCoords::new(coords), y_offset_factor, ..Default::default() }
    };
    Some(UiFont { name, regular: base.clone().tweak(weight(regular)), bold: base.tweak(weight(bold)) })
}

/// Systemschrift der Oberfläche, falls vorhanden.
/// `MINDFREI_UI_FONT=fira` schaltet sie ab; ein Pfad zu einer Schrift ersetzt sie (zum Ausprobieren).
pub fn system() -> Option<UiFont> {
    match std::env::var("MINDFREI_UI_FONT") {
        Ok(v) if v.eq_ignore_ascii_case("fira") => return None,
        Ok(v) if !v.is_empty() => {
            let (name, bytes) = ("eigene Schrift", read(std::path::Path::new(&v))?);
            return variable(name, bytes.clone(), 400.0, 600.0).or_else(|| Some(UiFont { name, regular: fixed(bytes.clone()), bold: fixed(bytes) }));
        }
        _ => {}
    }
    #[cfg(target_os = "windows")]
    {
        let dir = std::path::PathBuf::from(std::env::var_os("WINDIR").unwrap_or_else(|| "C:\\Windows".into())).join("Fonts");
        let regular = read(&dir.join("segoeui.ttf"))?;
        let bold = read(&dir.join("seguisb.ttf")).or_else(|| read(&dir.join("segoeuib.ttf")))?;
        Some(UiFont { name: "Segoe UI", regular: fixed(regular), bold: fixed(bold) })
    }
    #[cfg(target_os = "macos")]
    {
        let bytes = read(std::path::Path::new("/System/Library/Fonts/SFNS.ttf"))?;
        variable("San Francisco", bytes, 400.0, 600.0)
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    None
}

/// Name der Systemschrift, falls es sie gibt (einmal ermittelt, für die Einstellungen).
pub fn system_name() -> Option<&'static str> {
    static NAME: std::sync::OnceLock<Option<&'static str>> = std::sync::OnceLock::new();
    *NAME.get_or_init(|| system().map(|f| f.name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_font_is_not_variable() {
        // Fira hat keine Gewichtsachse: kein Absturz, nur kein Ergebnis
        assert!(variable("Fira", crate::fonts::FONTS[0].2.to_vec(), 400.0, 600.0).is_none());
        assert!(!parses(b"keine Schrift"));
    }
}
