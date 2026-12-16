//! Farbschemata. Mindfrei setzt auf eine ruhige, handwerkliche Optik:
//! Papiergrund, kräftige Hauptäste, feine Unterstreichungen darunter.

use ecolor::Color32;

#[derive(Clone)]
pub struct Theme {
    pub name: &'static str,
    pub dark: bool,
    pub background: Color32,
    pub dots: Color32,
    pub root_fill: Color32,
    pub root_text: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub link: Color32,
    pub select: Color32,
    pub search: Color32,
    pub highlight: Color32,
    pub branches: Vec<Color32>,
    pub panel: Color32,
}

fn hex(s: &str) -> Color32 {
    parse_hex(s).unwrap_or(Color32::GRAY)
}

/// Gespeicherter Wert für „Keine Farbe“: keine Füllung bzw. transparenter Hintergrund.
/// Anders als `None` (automatisch, Farbe aus dem Design) wird dann gar nichts gefüllt.
pub const NO_COLOR: &str = "none";

/// Ist der gespeicherte Farbwert „Keine Farbe“?
pub fn is_no_color(s: Option<&str>) -> bool {
    s.is_some_and(|s| s.trim().eq_ignore_ascii_case(NO_COLOR))
}

/// Gültiger Farbwert für Befehle: `#rrggbb` oder „none“.
pub fn valid_color(s: &str) -> Option<String> {
    if is_no_color(Some(s)) {
        Some(NO_COLOR.into())
    } else {
        parse_hex(s).map(|_| s.trim().to_string())
    }
}

pub fn parse_hex(s: &str) -> Option<Color32> {
    let s = s.trim().trim_start_matches('#');
    if s.len() != 6 {
        return None;
    }
    let v = u32::from_str_radix(s, 16).ok()?;
    Some(Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8))
}

pub fn to_hex(c: Color32) -> String {
    format!("#{:02x}{:02x}{:02x}", c.r(), c.g(), c.b())
}

pub fn themes() -> Vec<Theme> {
    vec![
        Theme {
            name: "Papier",
            dark: false,
            background: hex("#f6f1e8"),
            dots: hex("#e3dccd"),
            root_fill: hex("#2b2a33"),
            root_text: hex("#fbf8f2"),
            text: hex("#24232b"),
            muted: hex("#7a7468"),
            link: hex("#1d5fae"),
            select: hex("#00838a"),
            search: hex("#f2c94c"),
            highlight: hex("#f6d9d4"),
            branches: ["#c8463d", "#2f6db5", "#2f8f6b", "#8a5cc2", "#d08a1f", "#4f8a9e", "#b0527d", "#6b7a2e"]
                .iter()
                .map(|s| hex(s))
                .collect(),
            panel: hex("#efe8dc"),
        },
        Theme {
            name: "Nacht",
            dark: true,
            background: hex("#16171d"),
            dots: hex("#262833"),
            root_fill: hex("#f3eee4"),
            root_text: hex("#16171d"),
            text: hex("#e7e3da"),
            muted: hex("#9a958a"),
            link: hex("#7fb2ff"),
            select: hex("#4fd1c5"),
            search: hex("#c9a227"),
            highlight: hex("#4a2c2e"),
            branches: ["#ff6b5e", "#5aa0ff", "#45c49a", "#b48cff", "#ffb547", "#6cc6dc", "#f07fb4", "#a8c35a"]
                .iter()
                .map(|s| hex(s))
                .collect(),
            panel: hex("#1d1f27"),
        },
        Theme {
            name: "Klar",
            dark: false,
            background: hex("#ffffff"),
            dots: hex("#eceff3"),
            root_fill: hex("#c5151b"),
            root_text: hex("#ffffff"),
            text: hex("#1f2328"),
            muted: hex("#6b7280"),
            link: hex("#0b62b5"),
            select: hex("#00838a"),
            search: hex("#ffe58a"),
            highlight: hex("#f7dcdc"),
            branches: ["#c5151b", "#0059ab", "#00825f", "#726c8c", "#d0711f", "#2f8aa0", "#9b3d74", "#5f7a26"]
                .iter()
                .map(|s| hex(s))
                .collect(),
            panel: hex("#f6f7f9"),
        },
        mk("Ozean", false, "#eef6f8", "#0b3c49", "#ffffff", "#17313a", &["#0e7c86", "#2f6db5", "#1aa3a3", "#3c5a99", "#2b8cbe", "#5aa9b8", "#3f7f9f", "#1d5d7a"]),
        mk("Wald", false, "#f2f5ee", "#2f3e2c", "#f6f9f2", "#263023", &["#3a7d44", "#8a6d3b", "#5b8c2a", "#a0522d", "#2e6b5e", "#7a8b2a", "#6b4f3a", "#4f7a5a"]),
        mk("Sonne", false, "#fff8ef", "#5a2d0c", "#fff8ef", "#3b2412", &["#e0662a", "#d4a017", "#c2410c", "#b45309", "#db2777", "#ea580c", "#a16207", "#be123c"]),
        mk("Pastell", false, "#fbf9ff", "#4b4370", "#ffffff", "#2e2a40", &["#7c6fd6", "#e07a9b", "#4fa3a5", "#d99a4e", "#6c9bd2", "#9b7ed6", "#5fa86f", "#d1765f"]),
        mk("Business", false, "#ffffff", "#1f2a44", "#ffffff", "#1f2328", &["#1f4e79", "#2e75b6", "#5b6b7f", "#0f766e", "#7f6000", "#3f3f46", "#1e40af", "#475569"]),
        mk("Mono", false, "#fafafa", "#222222", "#fafafa", "#222222", &["#3f3f46", "#52525b", "#71717a", "#27272a", "#57534e", "#44403c", "#525252", "#404040"]),
        mk("Graphit", true, "#1e1f22", "#e8e8e8", "#1e1f22", "#e6e6e6", &["#d97757", "#6aa5e8", "#7cc29a", "#c79be8", "#e3b85b", "#6cc4c4", "#e889a8", "#a7b86a"]),
        mk("Neon", true, "#0f1020", "#f5f5ff", "#0f1020", "#ecebff", &["#ff3ea5", "#00e5ff", "#7cff4f", "#ffd23f", "#b388ff", "#ff7a3d", "#3dffc5", "#ff5e7e"]),
        mk("Mitternacht", true, "#0d1b2a", "#e0e6ed", "#0d1b2a", "#dde5ee", &["#4ea8de", "#5390d9", "#64dfdf", "#7400b8", "#80ffdb", "#6930c3", "#48bfe3", "#5e60ce"]),
        // weitere Farbthemen für die Designvorlagen
        mk("Morandi", false, "#f4f1ec", "#6b5e57", "#f7f4ef", "#3d3632", &["#a26769", "#7d8c7a", "#8e9aaf", "#b8a07e", "#9c8aa5", "#6f8f8b", "#c09a8a", "#8a8f6a"]),
        mk("Frisch", false, "#f3fbf8", "#0f766e", "#ffffff", "#123b36", &["#10b981", "#06b6d4", "#84cc16", "#14b8a6", "#22c55e", "#0ea5e9", "#65a30d", "#0d9488"]),
        mk("Koralle", false, "#fff6f3", "#c2410c", "#fff6f3", "#3f1d12", &["#f97360", "#fb923c", "#f43f5e", "#e879a0", "#fbbf24", "#ef4444", "#fda4af", "#ea580c"]),
        mk("Lavendel", false, "#f8f6fe", "#5b4b9a", "#ffffff", "#2b2547", &["#8b7cf6", "#c084fc", "#818cf8", "#a78bfa", "#e879f9", "#6d5bd0", "#93c5fd", "#d8b4fe"]),
        mk("Skizze", false, "#fbf8f0", "#2d2a26", "#fbf8f0", "#2d2a26", &["#d1495b", "#2e86ab", "#3a7d44", "#edae49", "#7b4b94", "#00798c", "#c06014", "#566246"]),
        mk("Tafel", true, "#1f3a33", "#f1efe6", "#1f3a33", "#eeece2", &["#f6e27f", "#8fd3fe", "#f7a8b8", "#b8f2a0", "#ffd0a1", "#d3b8ff", "#a0f0ed", "#ffffff"]),
        mk("Blaupause", true, "#0f3057", "#e8f1ff", "#0f3057", "#dce9ff", &["#9ad0ff", "#ffffff", "#7fe3d0", "#ffd479", "#c5b3ff", "#7fb8ff", "#b6f0ff", "#ffb3a8"]),
        mk("Retro", false, "#f5ecd9", "#7c2d12", "#f5ecd9", "#3b2414", &["#b5482f", "#2f6f5e", "#d0902f", "#3f5a8a", "#8c4a6b", "#6b7b2f", "#a8642a", "#4a6a7a"]),
        mk("Nordisch", false, "#f2f4f7", "#2e3440", "#eceff4", "#2e3440", &["#5e81ac", "#bf616a", "#a3be8c", "#b48ead", "#d08770", "#88c0d0", "#ebcb8b", "#81a1c1"]),
        mk("Bonbon", false, "#fff9fd", "#db2777", "#ffffff", "#3b1530", &["#ec4899", "#8b5cf6", "#06b6d4", "#f59e0b", "#10b981", "#f43f5e", "#6366f1", "#14b8a6"]),
        mk("Kontrast", false, "#ffffff", "#000000", "#ffffff", "#000000", &["#0047ab", "#b00020", "#006400", "#6a0dad", "#8b4500", "#005f73", "#9b2226", "#283618"]),
        mk("Espresso", true, "#231c19", "#f1e3d3", "#231c19", "#efe4d6", &["#d4a373", "#e76f51", "#90be6d", "#f4a261", "#a3c4bc", "#e9c46a", "#cdb4db", "#bc6c25"]),
    ]
}

/// Ein Farbthema aus wenigen Grundfarben.
#[allow(clippy::too_many_arguments)]
fn mk(name: &'static str, dark: bool, bg: &str, root: &str, root_text: &str, text: &str, branches: &[&str]) -> Theme {
    let bgc = hex(bg);
    let txt = hex(text);
    let mix = |a: Color32, b: Color32, f: f32| {
        let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * f).round() as u8;
        Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
    };
    Theme {
        name,
        dark,
        background: bgc,
        dots: mix(bgc, txt, 0.09),
        root_fill: hex(root),
        root_text: hex(root_text),
        text: txt,
        muted: mix(bgc, txt, 0.55),
        link: if dark { hex("#7fb2ff") } else { hex("#0b62b5") },
        select: if dark { hex("#4fd1c5") } else { hex("#00838a") },
        search: if dark { hex("#c9a227") } else { hex("#ffe58a") },
        highlight: mix(bgc, hex("#e5484d"), 0.2),
        branches: branches.iter().map(|s| hex(s)).collect(),
        panel: mix(bgc, txt, 0.05),
    }
}

/// Designvorlage: Farbthema plus Form, Linie und Farbschema – wie die Designs in EdrawMind.
pub struct Design {
    pub name: &'static str,
    /// Gruppe in der Galerie
    pub group: &'static str,
    pub theme: &'static str,
    pub shape: crate::model::Shape,
    pub line: crate::model::LineStyle,
    pub rainbow: bool,
    pub colored_lines: bool,
    /// Schrift der Map (None = Standard)
    pub font: Option<&'static str>,
}

pub fn designs() -> Vec<Design> {
    use crate::model::{LineStyle as L, Shape as S};
    #[allow(clippy::too_many_arguments)]
    fn d(group: &'static str, name: &'static str, theme: &'static str, shape: S, line: L, rainbow: bool, colored_lines: bool, font: Option<&'static str>) -> Design {
        Design { name, group, theme, shape, line, rainbow, colored_lines, font }
    }
    vec![
        // Klassisch
        d("Klassisch", "Klassisch", "Papier", S::Underline, L::Curve, true, true, None),
        d("Klassisch", "Modern", "Klar", S::Rounded, L::Taper, true, true, Some("Lato")),
        d("Klassisch", "Nordisch", "Nordisch", S::Rounded, L::Curve, true, true, Some("Work Sans")),
        d("Klassisch", "Minimal", "Mono", S::Plain, L::Straight, false, false, Some("DM Sans")),
        // Bunt
        d("Bunt", "Ozean", "Ozean", S::Capsule, L::Curve, true, true, Some("Nunito")),
        d("Bunt", "Wald", "Wald", S::Rounded, L::Elbow, true, true, Some("Lato")),
        d("Bunt", "Sonnig", "Sonne", S::Underline, L::Taper, true, true, Some("Poppins")),
        d("Bunt", "Frisch", "Frisch", S::Capsule, L::Taper, true, true, Some("Quicksand")),
        d("Bunt", "Koralle", "Koralle", S::Rounded, L::Curve, true, true, Some("Poppins")),
        d("Bunt", "Bonbon", "Bonbon", S::Capsule, L::Curve, true, true, Some("Comfortaa")),
        // Sanft
        d("Sanft", "Pastell", "Pastell", S::Capsule, L::Curve, true, true, Some("Nunito")),
        d("Sanft", "Morandi", "Morandi", S::Rounded, L::Curve, true, true, Some("Source Serif 4")),
        d("Sanft", "Lavendel", "Lavendel", S::Capsule, L::Taper, true, true, Some("Quicksand")),
        d("Sanft", "Retro", "Retro", S::Underline, L::Curve, true, true, Some("Playfair Display")),
        // Business
        d("Business", "Business", "Business", S::Rect, L::Elbow, false, false, Some("IBM Plex Sans")),
        d("Business", "Bericht", "Business", S::Underline, L::Straight, true, true, Some("Merriweather")),
        d("Business", "Akademisch", "Papier", S::Underline, L::Elbow, false, false, Some("Libre Baskerville")),
        d("Business", "Kontrast", "Kontrast", S::Rect, L::Straight, true, true, Some("Atkinson Hyperlegible")),
        // Handschrift
        d("Handschrift", "Skizze", "Skizze", S::Underline, L::Taper, true, true, Some("Caveat")),
        d("Handschrift", "Notizbuch", "Papier", S::Plain, L::Curve, true, true, Some("Patrick Hand")),
        d("Handschrift", "Tafel", "Tafel", S::Underline, L::Taper, true, true, Some("Kalam")),
        // Dunkel
        d("Dunkel", "Nacht", "Nacht", S::Rounded, L::Curve, true, true, None),
        d("Dunkel", "Graphit", "Graphit", S::Rect, L::Elbow, true, true, Some("IBM Plex Sans")),
        d("Dunkel", "Neon", "Neon", S::Capsule, L::Taper, true, true, Some("Montserrat")),
        d("Dunkel", "Mitternacht", "Mitternacht", S::Underline, L::Curve, true, true, Some("Lato")),
        d("Dunkel", "Blaupause", "Blaupause", S::Rect, L::Elbow, false, false, Some("JetBrains Mono")),
        d("Dunkel", "Espresso", "Espresso", S::Rounded, L::Curve, true, true, Some("Source Serif 4")),
    ]
}
