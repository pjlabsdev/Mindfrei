//! Farbschemata. PJmind setzt auf eine ruhige, handwerkliche Optik:
//! Papiergrund, kräftige Hauptäste, feine Unterstreichungen darunter.

use egui::Color32;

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
    pub theme: &'static str,
    pub shape: crate::model::Shape,
    pub line: crate::model::LineStyle,
    pub rainbow: bool,
    pub colored_lines: bool,
}

pub fn designs() -> Vec<Design> {
    use crate::model::{LineStyle as L, Shape as S};
    let d = |name, theme, shape, line, rainbow, colored_lines| Design { name, theme, shape, line, rainbow, colored_lines };
    vec![
        d("Klassisch", "Papier", S::Underline, L::Curve, true, true),
        d("Modern", "Klar", S::Rounded, L::Taper, true, true),
        d("Ozean", "Ozean", S::Capsule, L::Curve, true, true),
        d("Wald", "Wald", S::Rounded, L::Elbow, true, true),
        d("Sonnig", "Sonne", S::Underline, L::Taper, true, true),
        d("Pastell", "Pastell", S::Capsule, L::Curve, true, true),
        d("Business", "Business", S::Rect, L::Elbow, false, false),
        d("Minimal", "Mono", S::Plain, L::Straight, false, false),
        d("Nacht", "Nacht", S::Rounded, L::Curve, true, true),
        d("Graphit", "Graphit", S::Rect, L::Elbow, true, true),
        d("Neon", "Neon", S::Capsule, L::Taper, true, true),
        d("Mitternacht", "Mitternacht", S::Underline, L::Curve, true, true),
    ]
}
