//! Akzentfarbe der Oberfläche (Standard-Schaltflächen, Auswahl, Register, Häkchen,
//! Fortschrittsbalken …). Wie in den Programmen des Systems kommt sie aus den
//! Einstellungen des Systems: macOS „Akzentfarbe“, Windows „Akzentfarbe“ (Personalisierung),
//! GNOME `accent-color`, KDE `AccentColor`. In Datei › Optionen lässt sie sich auf das
//! Türkis von Mindfrei oder eine eigene Farbe stellen (`Settings::ui_accent`).

use egui::Color32;
use std::sync::atomic::{AtomicU32, Ordering};

/// Grundfarbe für `Tok`; 0 = Türkis von Mindfrei, sonst 0xFF_RRGGBB.
#[cfg(not(test))]
static BASE: AtomicU32 = AtomicU32::new(0);
// in Tests je Faden, damit parallele Tests sich die Farbe nicht gegenseitig umstellen
#[cfg(test)]
thread_local! {
    static BASE: AtomicU32 = const { AtomicU32::new(0) };
}

fn base<R>(f: impl FnOnce(&AtomicU32) -> R) -> R {
    #[cfg(test)]
    return BASE.with(f);
    #[cfg(not(test))]
    f(&BASE)
}

/// Wert der Einstellung für das Türkis von Mindfrei
pub const MINDFREI: &str = "mindfrei";

/// Auswahl wie in den Systemeinstellungen (Blau, Lila, Rosa, Rot, Orange, Gelb, Grün, Graphit)
pub const SWATCHES: [(&str, u32); 8] = [
    ("Blau", 0x007AFF),
    ("Lila", 0x953D96),
    ("Rosa", 0xF74F9E),
    ("Rot", 0xE0383E),
    ("Orange", 0xF7821B),
    ("Gelb", 0xC9A400),
    ("Grün", 0x62BA46),
    ("Graphit", 0x8C8C8C),
];

fn rgb(v: u32) -> Color32 {
    Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

pub fn hex(c: Color32) -> String {
    format!("#{:02X}{:02X}{:02X}", c.r(), c.g(), c.b())
}

pub fn parse_hex(s: &str) -> Option<Color32> {
    let h = s.trim().trim_start_matches('#');
    (h.len() == 6).then(|| u32::from_str_radix(h, 16).ok()).flatten().map(rgb)
}

/// Grundfarbe nach der Einstellung: `None` = wie das System.
pub fn resolve(setting: Option<&str>) -> Option<Color32> {
    match setting {
        Some(MINDFREI) => None,
        Some(s) => parse_hex(s).or_else(|| Some(system())),
        None => Some(system()),
    }
}

/// Setzt die Grundfarbe für alle `Tok` (None = Türkis von Mindfrei).
pub fn set_base(c: Option<Color32>) {
    let v = c.map_or(0, |c| 0xFF00_0000 | (c.r() as u32) << 16 | (c.g() as u32) << 8 | c.b() as u32);
    base(|b| b.store(v, Ordering::Relaxed));
}

/// Akzent, weicher Akzent (Hintergrund), Schrift auf Akzent – oder None für das Türkis.
pub fn derived(dark: bool) -> Option<(Color32, Color32, Color32)> {
    let v = base(|b| b.load(Ordering::Relaxed));
    (v != 0).then(|| derive(rgb(v & 0xFF_FFFF), dark))
}

/// Akzent, weicher Akzent und Schrift auf Akzent aus einer Grundfarbe
pub fn derive(c: Color32, dark: bool) -> (Color32, Color32, Color32) {
    let white = Color32::WHITE;
    // dunkel: etwas heller wie die System-Varianten, hell: dunkel genug für weiße Schrift auf Weiß
    let accent = if dark {
        if luminance(c) < 0.18 { mix(c, white, 0.3) } else { c }
    } else {
        let mut a = c;
        while luminance(a) > 0.32 {
            a = mix(a, Color32::BLACK, 0.12);
        }
        a
    };
    let soft = if dark { mix(rgb(0x333333), accent, 0.28) } else { mix(white, accent, 0.14) };
    // weiße Schrift wie in den Systemen, solange sie lesbar bleibt (Kontrast ≥ 3), sonst fast Schwarz
    let on = if 1.05 / (luminance(accent) + 0.05) >= 3.0 { white } else { rgb(0x111111) };
    (accent, soft, on)
}

fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}

/// relative Leuchtdichte (WCAG)
fn luminance(c: Color32) -> f32 {
    let l = |v: u8| {
        let v = v as f32 / 255.0;
        if v <= 0.040_45 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * l(c.r()) + 0.7152 * l(c.g()) + 0.0722 * l(c.b())
}

/// Akzentfarbe des Systems, sonst dessen Vorgabe.
pub fn system() -> Color32 {
    read_system().unwrap_or_else(|| rgb(fallback()))
}

fn fallback() -> u32 {
    if cfg!(target_os = "macos") {
        0x007AFF
    } else if cfg!(windows) {
        0x0078D4
    } else if kde() {
        0x3DAEE9
    } else {
        0x3584E4
    }
}

pub(super) fn kde() -> bool {
    std::env::var("XDG_CURRENT_DESKTOP").map(|d| d.to_ascii_uppercase().contains("KDE")).unwrap_or(false)
}

#[cfg(target_os = "macos")]
fn read_system() -> Option<Color32> {
    use objc2_app_kit::{NSColor, NSColorSpace};
    let c = NSColor::controlAccentColor();
    let c = c.colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())?;
    let f = |v: f64| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    Some(Color32::from_rgb(f(c.redComponent()), f(c.greenComponent()), f(c.blueComponent())))
}

#[cfg(windows)]
fn read_system() -> Option<Color32> {
    use std::os::windows::process::CommandExt;
    // ohne Konsolenfenster (CREATE_NO_WINDOW)
    let out = std::process::Command::new("reg").args(["query", r"HKCU\Software\Microsoft\Windows\DWM", "/v", "AccentColor"]).creation_flags(0x0800_0000).output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    let v = text.split_whitespace().find_map(|w| w.strip_prefix("0x")).and_then(|h| u32::from_str_radix(h, 16).ok())?;
    // Wert ist 0xAABBGGRR
    Some(Color32::from_rgb(v as u8, (v >> 8) as u8, (v >> 16) as u8))
}

/// Einstellungen von KDE Plasma.
#[cfg(all(unix, not(target_os = "macos"), not(target_arch = "wasm32")))]
pub(super) fn kdeglobals() -> Option<String> {
    let dir = std::env::var_os("XDG_CONFIG_HOME").map(std::path::PathBuf::from).or_else(|| std::env::var_os("HOME").map(|h| std::path::Path::new(&h).join(".config")))?;
    std::fs::read_to_string(dir.join("kdeglobals")).ok()
}

#[cfg(all(unix, not(target_os = "macos"), not(target_arch = "wasm32")))]
fn read_system() -> Option<Color32> {
    if kde() {
        let text = kdeglobals()?;
        let v = text.lines().find_map(|l| l.strip_prefix("AccentColor="))?;
        let n: Vec<u8> = v.split(',').filter_map(|x| x.trim().parse().ok()).collect();
        return (n.len() >= 3).then(|| Color32::from_rgb(n[0], n[1], n[2]));
    }
    // GNOME ab Version 47: Name der Farbe, Werte wie libadwaita
    let out = std::process::Command::new("gsettings").args(["get", "org.gnome.desktop.interface", "accent-color"]).output().ok()?;
    if !out.status.success() {
        return None;
    }
    let v = match String::from_utf8_lossy(&out.stdout).trim().trim_matches('\'') {
        "teal" => 0x2190A4,
        "green" => 0x3A944A,
        "yellow" => 0xC88800,
        "orange" => 0xED5B00,
        "red" => 0xE62D42,
        "pink" => 0xD56199,
        "purple" => 0x9141AC,
        "slate" => 0x6F8396,
        _ => 0x3584E4,
    };
    Some(rgb(v))
}

#[cfg(not(any(target_os = "macos", windows, all(unix, not(target_os = "macos"), not(target_arch = "wasm32")))))]
fn read_system() -> Option<Color32> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_round_trip() {
        let c = parse_hex("#1A2b3C").unwrap_or_default();
        assert_eq!(hex(c), "#1A2B3C");
        assert!(parse_hex("xyz").is_none());
    }

    #[test]
    fn derived_colors_are_legible() {
        for v in SWATCHES.iter().map(|s| s.1).chain([0xFFFFFF, 0x000000, 0xFFFF00, fallback()]) {
            for dark in [false, true] {
                let (a, _, on) = derive(rgb(v), dark);
                let (hi, lo) = if luminance(a) > luminance(on) { (luminance(a), luminance(on)) } else { (luminance(on), luminance(a)) };
                assert!((hi + 0.05) / (lo + 0.05) >= 3.0, "{v:06X} dunkel={dark}");
            }
        }
    }
}
