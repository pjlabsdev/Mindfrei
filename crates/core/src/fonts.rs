//! Mitgelieferte Schriftarten (alle SIL Open Font License, siehe assets/fonts/licenses).
//! Jede Schrift hat einen normalen und einen fetten Schnitt; Latein inkl. Umlaute, € und Pfeile.

/// (Name, Gruppe, Regular, Bold)
pub type FontEntry = (&'static str, &'static str, &'static [u8], &'static [u8]);

macro_rules! font {
    ($name:literal, $group:literal, $stem:literal) => {
        (
            $name,
            $group,
            include_bytes!(concat!("../../../assets/fonts/", $stem, "-Regular.ttf")) as &[u8],
            include_bytes!(concat!("../../../assets/fonts/", $stem, "-Bold.ttf")) as &[u8],
        )
    };
}

pub static FONTS: &[FontEntry] = &[
    ("Fira Sans", "Serifenlos", include_bytes!("../../../assets/fonts/FiraSans-Regular.ttf"), include_bytes!("../../../assets/fonts/FiraSans-SemiBold.ttf")),
    font!("Lato", "Serifenlos", "Lato"),
    font!("Poppins", "Serifenlos", "Poppins"),
    font!("Montserrat", "Serifenlos", "Montserrat"),
    font!("Nunito", "Serifenlos", "Nunito"),
    font!("Quicksand", "Serifenlos", "Quicksand"),
    font!("Work Sans", "Serifenlos", "WorkSans"),
    font!("DM Sans", "Serifenlos", "DMSans"),
    font!("IBM Plex Sans", "Serifenlos", "IBMPlexSans"),
    font!("Atkinson Hyperlegible", "Serifenlos", "AtkinsonHyperlegible"),
    font!("Comfortaa", "Serifenlos", "Comfortaa"),
    font!("Merriweather", "Serif", "Merriweather"),
    font!("Playfair Display", "Serif", "PlayfairDisplay"),
    font!("Source Serif 4", "Serif", "SourceSerif4"),
    font!("IBM Plex Serif", "Serif", "IBMPlexSerif"),
    font!("Libre Baskerville", "Serif", "LibreBaskerville"),
    font!("JetBrains Mono", "Festbreite", "JetBrainsMono"),
    font!("Caveat", "Handschrift", "Caveat"),
    font!("Kalam", "Handschrift", "Kalam"),
    font!("Patrick Hand", "Handschrift", "PatrickHand"),
];

pub const DEFAULT: &str = "Fira Sans";

/// Name in der Schreibweise des Katalogs (ohne Groß-/Kleinschreibung), sonst None.
pub fn canonical(name: &str) -> Option<&'static str> {
    FONTS.iter().find(|f| f.0.eq_ignore_ascii_case(name.trim())).map(|f| f.0)
}

/// egui-Familienname für Schrift und Schnitt.
pub fn family_name(name: &str, bold: bool) -> String {
    if bold { format!("{name} bold") } else { name.to_string() }
}

#[cfg(test)]
mod tests {
    #[test]
    fn fonts_parse() {
        for (name, _, r, b) in super::FONTS {
            for data in [r, b] {
                assert!(data.len() > 10_000, "{name} fehlt");
                assert_eq!(&data[..4], &[0, 1, 0, 0], "{name} ist kein TrueType");
            }
        }
        assert_eq!(super::canonical("lato"), Some("Lato"));
    }
}
