//! Mitgelieferte Schriftarten (SIL Open Font License bzw. Apache License 2.0, siehe
//! assets/fonts/licenses) und die auf dem Rechner installierten Schriften.
//! Mitgelieferte Schriften haben Latein inkl. Umlaute; Dateien holt `packaging/fonts.py`.

use std::collections::HashMap;

#[cfg(not(target_arch = "wasm32"))]
mod system;
#[cfg(not(target_arch = "wasm32"))]
pub use system::{even_lines, system, warm_up, FontFile, SystemFont};

/// (Name, Gruppe, Regular, Bold)
pub type FontEntry = (&'static str, &'static str, &'static [u8], &'static [u8]);

macro_rules! font {
    (single $name:literal, $group:literal, $stem:literal) => {
        // ohne fetten Schnitt: fett wird beim Zeichnen nachgebildet (`has_bold`)
        ($name, $group, include_bytes!(concat!("../../../assets/fonts/", $stem, "-Regular.ttf")) as &[u8], &[] as &[u8])
    };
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
    font!("Inter", "Serifenlos", "Inter"),
    font!("Roboto", "Serifenlos", "Roboto"),
    font!("Open Sans", "Serifenlos", "OpenSans"),
    font!("Noto Sans", "Serifenlos", "NotoSans"),
    font!("Source Sans 3", "Serifenlos", "SourceSans3"),
    font!("PT Sans", "Serifenlos", "PTSans"),
    font!("Raleway", "Serifenlos", "Raleway"),
    font!("Rubik", "Serifenlos", "Rubik"),
    font!("Karla", "Serifenlos", "Karla"),
    font!("Mulish", "Serifenlos", "Mulish"),
    font!("Manrope", "Serifenlos", "Manrope"),
    font!("Outfit", "Serifenlos", "Outfit"),
    font!("Plus Jakarta Sans", "Serifenlos", "PlusJakartaSans"),
    font!("Figtree", "Serifenlos", "Figtree"),
    font!("Lexend", "Serifenlos", "Lexend"),
    font!("Urbanist", "Serifenlos", "Urbanist"),
    font!("Jost", "Serifenlos", "Jost"),
    font!("Barlow", "Serifenlos", "Barlow"),
    font!("Cabin", "Serifenlos", "Cabin"),
    font!("Titillium Web", "Serifenlos", "TitilliumWeb"),
    font!("Exo 2", "Serifenlos", "Exo2"),
    font!("Hind", "Serifenlos", "Hind"),
    font!("Asap", "Serifenlos", "Asap"),
    font!("Overpass", "Serifenlos", "Overpass"),
    font!("Public Sans", "Serifenlos", "PublicSans"),
    font!("Red Hat Display", "Serifenlos", "RedHatDisplay"),
    font!("Space Grotesk", "Serifenlos", "SpaceGrotesk"),
    font!("Signika", "Serifenlos", "Signika"),
    font!("Dosis", "Serifenlos", "Dosis"),
    font!("Sora", "Serifenlos", "Sora"),
    font!("Archivo", "Serifenlos", "Archivo"),
    font!("Archivo Narrow", "Serifenlos", "ArchivoNarrow"),
    font!("Roboto Condensed", "Serifenlos", "RobotoCondensed"),
    font!("Barlow Condensed", "Serifenlos", "BarlowCondensed"),

    font!("Merriweather", "Serif", "Merriweather"),
    font!("Playfair Display", "Serif", "PlayfairDisplay"),
    font!("Source Serif 4", "Serif", "SourceSerif4"),
    font!("IBM Plex Serif", "Serif", "IBMPlexSerif"),
    font!("Libre Baskerville", "Serif", "LibreBaskerville"),
    font!("Noto Serif", "Serif", "NotoSerif"),
    font!("PT Serif", "Serif", "PTSerif"),
    font!("Lora", "Serif", "Lora"),
    font!("EB Garamond", "Serif", "EBGaramond"),
    font!("Crimson Pro", "Serif", "CrimsonPro"),
    font!("Cormorant Garamond", "Serif", "CormorantGaramond"),
    font!("Bitter", "Serif", "Bitter"),
    font!("Spectral", "Serif", "Spectral"),
    font!("Alegreya", "Serif", "Alegreya"),
    font!("Vollkorn", "Serif", "Vollkorn"),
    font!("Newsreader", "Serif", "Newsreader"),
    font!("Literata", "Serif", "Literata"),
    font!("Domine", "Serif", "Domine"),
    font!("Arvo", "Serif", "Arvo"),
    font!("Zilla Slab", "Serif", "ZillaSlab"),
    font!("Roboto Slab", "Serif", "RobotoSlab"),

    font!("JetBrains Mono", "Festbreite", "JetBrainsMono"),
    font!("Source Code Pro", "Festbreite", "SourceCodePro"),
    font!("Fira Code", "Festbreite", "FiraCode"),
    font!("IBM Plex Mono", "Festbreite", "IBMPlexMono"),
    font!("Roboto Mono", "Festbreite", "RobotoMono"),
    font!("Space Mono", "Festbreite", "SpaceMono"),
    font!("Inconsolata", "Festbreite", "Inconsolata"),

    font!("Caveat", "Handschrift", "Caveat"),
    font!("Kalam", "Handschrift", "Kalam"),
    font!(single "Patrick Hand", "Handschrift", "PatrickHand"),
    font!("Comic Neue", "Handschrift", "ComicNeue"),
    font!("Dancing Script", "Handschrift", "DancingScript"),
    font!("Shantell Sans", "Handschrift", "ShantellSans"),
    font!(single "Indie Flower", "Handschrift", "IndieFlower"),
    font!(single "Architects Daughter", "Handschrift", "ArchitectsDaughter"),
    font!(single "Pacifico", "Handschrift", "Pacifico"),
    font!(single "Great Vibes", "Handschrift", "GreatVibes"),
    font!(single "Sacramento", "Handschrift", "Sacramento"),
    font!(single "Permanent Marker", "Handschrift", "PermanentMarker"),

    font!("Oswald", "Überschriften", "Oswald"),
    font!("Josefin Sans", "Überschriften", "JosefinSans"),
    font!("Josefin Slab", "Überschriften", "JosefinSlab"),
    font!("Cinzel", "Überschriften", "Cinzel"),
    font!("Orbitron", "Überschriften", "Orbitron"),
    font!("Amatic SC", "Überschriften", "AmaticSC"),
    font!(single "Bebas Neue", "Überschriften", "BebasNeue"),
    font!(single "Anton", "Überschriften", "Anton"),
    font!(single "Abril Fatface", "Überschriften", "AbrilFatface"),

    font!("Carlito", "Passend zu Office-Schriften", "Carlito"),
    font!("Caladea", "Passend zu Office-Schriften", "Caladea"),
    font!("Arimo", "Passend zu Office-Schriften", "Arimo"),
    font!("Tinos", "Passend zu Office-Schriften", "Tinos"),
    font!("Cousine", "Passend zu Office-Schriften", "Cousine"),
    font!("Gelasio", "Passend zu Office-Schriften", "Gelasio"),
];

pub const DEFAULT: &str = "Fira Sans";

/// Freier Ersatz für verbreitete Schriften, die nicht mitgeliefert werden dürfen. Er gilt nur,
/// wenn die Schrift nicht installiert ist; die ersten sechs haben dieselben Zeichenbreiten.
pub const SUBSTITUTES: &[(&str, &str)] = &[
    ("Calibri", "Carlito"),
    ("Cambria", "Caladea"),
    ("Arial", "Arimo"),
    ("Times New Roman", "Tinos"),
    ("Courier New", "Cousine"),
    ("Georgia", "Gelasio"),
    ("Helvetica", "Arimo"),
    ("Helvetica Neue", "Arimo"),
    ("Times", "Tinos"),
    ("Courier", "Cousine"),
    ("Arial Narrow", "Archivo Narrow"),
    ("Aptos", "Inter"),
    ("Segoe UI", "Open Sans"),
    ("Consolas", "Inconsolata"),
    ("Garamond", "EB Garamond"),
    ("Baskerville", "Libre Baskerville"),
    ("Century Gothic", "Jost"),
    ("Futura", "Jost"),
    ("Rockwell", "Roboto Slab"),
    ("Impact", "Anton"),
    ("Comic Sans MS", "Comic Neue"),
];

fn bundled(name: &str) -> Option<&'static FontEntry> {
    FONTS.iter().find(|f| f.0.eq_ignore_ascii_case(name.trim()))
}

#[cfg(not(target_arch = "wasm32"))]
fn installed(name: &str) -> Option<&'static str> {
    system::find(name).map(|f| f.name)
}

#[cfg(target_arch = "wasm32")]
fn installed(_: &str) -> Option<&'static str> {
    None
}

/// Mitgelieferte Schrift in der Schreibweise des Katalogs (ohne Groß-/Kleinschreibung), sonst None.
pub fn canonical(name: &str) -> Option<&'static str> {
    bundled(name).map(|f| f.0)
}

/// Name einer Schrift, die sich wählen lässt: mitgeliefert, installiert oder mit bekanntem Ersatz.
pub fn choose(name: &str) -> Option<&'static str> {
    canonical(name).or_else(|| installed(name)).or_else(|| SUBSTITUTES.iter().find(|s| s.0.eq_ignore_ascii_case(name.trim())).map(|s| s.0))
}

/// Schrift, mit der ein gespeicherter Name hier gezeichnet wird: sie selbst, sonst ihr Ersatz.
/// None = weder vorhanden noch ersetzbar (dann gilt die Standardschrift).
pub fn resolve(name: &str) -> Option<&'static str> {
    thread_local! {
        static KNOWN: std::cell::RefCell<HashMap<String, Option<&'static str>>> = std::cell::RefCell::new(HashMap::new());
    }
    KNOWN.with(|k| {
        if let Some(r) = k.borrow().get(name) {
            return *r;
        }
        let r = canonical(name)
            .or_else(|| installed(name))
            .or_else(|| SUBSTITUTES.iter().find(|s| s.0.eq_ignore_ascii_case(name.trim())).and_then(|s| canonical(s.1)));
        let mut known = k.borrow_mut();
        // Namen stammen aus fremden Dateien: Speicher begrenzen
        if known.len() >= 512 {
            known.clear();
        }
        known.insert(name.to_string(), r);
        r
    })
}

/// Hat die Schrift einen eigenen fetten Schnitt? Sonst bildet ihn das Zeichnen nach.
pub fn has_bold(name: &str) -> bool {
    if let Some(f) = bundled(name) {
        return !f.3.is_empty();
    }
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(f) = system::find(name) {
        return f.bold.is_some();
    }
    true
}

/// egui-Familienname für Schrift und Schnitt.
pub fn family_name(name: &str, bold: bool) -> String {
    if bold { format!("{name} bold") } else { name.to_string() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fonts_parse() {
        for (name, _, r, b) in FONTS {
            for data in [r, b].into_iter().filter(|d| !d.is_empty()) {
                assert!(data.len() > 7_000, "{name} fehlt");
                assert_eq!(&data[..4], &[0, 1, 0, 0], "{name} ist kein TrueType");
            }
            assert_ne!(r, b, "{name}: fetter Schnitt gleicht dem normalen");
            assert_eq!(FONTS.iter().filter(|f| f.0 == *name).count(), 1, "{name} doppelt");
        }
        assert_eq!(canonical("lato"), Some("Lato"));
    }

    #[test]
    fn office_names_fall_back_to_free_fonts() {
        for (name, free) in SUBSTITUTES {
            assert!(canonical(free).is_some(), "{free} fehlt im Katalog");
            assert!(canonical(name).is_none(), "{name} darf nicht mitgeliefert werden");
            assert!(choose(name).is_some() && resolve(name).is_some());
        }
        assert_eq!(resolve("Gibt es nicht"), None);
        assert!(!has_bold("Patrick Hand") && has_bold("Lato"));
    }

    #[test]
    fn every_font_has_a_license_and_source() {
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../");
        let sources = std::fs::read_to_string(format!("{root}ATTRIBUTION.md")).unwrap();
        for (name, ..) in FONTS {
            let stem = name.replace(' ', "");
            assert!(sources.contains(&format!("assets/fonts/{stem}-")), "{name} fehlt in ATTRIBUTION.md");
            let ok = name == &DEFAULT || ["OFL", "Apache-2.0"].iter().any(|l| std::path::Path::new(&format!("{root}assets/fonts/licenses/{stem}-{l}.txt")).exists());
            assert!(ok, "{name}: Lizenztext fehlt");
        }
    }
}
