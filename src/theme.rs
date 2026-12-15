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
    ]
}
