//! Fensterrahmen: Titelleiste mit Schnellzugriff, eigene Fensterknöpfe, Statusleiste und
//! Befehlssuche. Übernommen und angepasst aus GridCraft
//! (github.com/storytold/gridcraft, `ribbon/title_bar.rs` und `tabs.rs`, MIT/Apache-2.0).

use super::icons::{self, Icon};
use super::ribbon::Tok;
use super::*;
use egui::{Align, Layout, RichText, Ui};

mod title_bar;
mod window;
mod options;
mod options_run;
mod palette;
#[cfg(target_os = "macos")]
pub mod lights;
pub use title_bar::*;
pub use window::*;
pub use options::{command_name, label_of, COMMANDS, WATERMARKS};
pub use palette::*;

const MAC: bool = cfg!(target_os = "macos");
/// Höhe der eigenen Titelleiste auf macOS. Seit macOS 26 sind die Ampel-Knöpfe größer und
/// weiter auseinander (14 pt Knopf, 23 pt Abstand, erster Knopf um 20 pt vom Rand); die Leiste
/// ist deshalb so hoch wie eine Fenster-Werkzeugleiste.
pub const MAC_TITLE_BAR: f32 = 38.0;
/// Bereich der Ampel-Knöpfe (rechter Rand des grünen Knopfs auf macOS 26 bei etwa 73 pt) plus Abstand.
/// Ältere macOS-Versionen brauchen weniger, der Abstand ist dort nur etwas größer.
const MAC_LIGHTS_END: f32 = 76.0;
const MAC_CONTENT_LEFT: f32 = MAC_LIGHTS_END + 16.0;
/// Rand links und rechts, wo kein Fensterknopf liegt
const EDGE_PAD: f32 = 10.0;
const TITLE_BAR_H: f32 = if MAC { MAC_TITLE_BAR } else { 40.0 };
/// Höhe der Knöpfe in der Titelleiste
const CH: f32 = 30.0;
/// Breite eines Symbolknopfs in der Titelleiste
const CW: f32 = 32.0;
/// Symbolgröße in der Titelleiste
const ICON: f32 = 20.0;
pub const CONTROL_W: f32 = 46.0;
const RESIZE_BAND: f32 = 5.0;
const TITLE_GAP: f32 = 12.0;

/// Eigene Fensterknöpfe gibt es auf Windows und Linux (Fenster ohne Systemrahmen).
pub const WINDOW_CONTROLS: bool = cfg!(not(any(target_os = "macos", target_arch = "wasm32")));

/// Ein Fensterknopf (Minimieren, Maximieren, Schließen).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Control {
    Minimize,
    Maximize,
    Close,
}

/// Wo die Fensterknöpfe des Systems bzw. die eigenen liegen.
#[derive(Clone, PartialEq, Debug)]
pub struct ControlLayout {
    /// Knöpfe am linken Rand, von links nach rechts
    pub left: Vec<Control>,
    /// Knöpfe am rechten Rand, von links nach rechts
    pub right: Vec<Control>,
}

impl ControlLayout {
    /// Windows und die meisten Linux-Oberflächen: rechts, Schließen ganz außen
    pub fn right_default() -> Self {
        Self { left: vec![], right: vec![Control::Minimize, Control::Maximize, Control::Close] }
    }

    /// Liest eine Knopf-Anordnung im Format von GNOME/GTK (`"close,minimize:maximize"`,
    /// `"appmenu:minimize,maximize,close"`): vor dem Doppelpunkt links, danach rechts.
    /// Unbekannte Namen (appmenu, icon, spacer) werden übergangen.
    pub fn parse(spec: &str) -> Option<Self> {
        let spec = spec.trim().trim_matches(|c| c == '\'' || c == '"');
        let (l, r) = spec.split_once(':')?;
        let side = |part: &str| -> Vec<Control> {
            part.split(',')
                .filter_map(|n| match n.trim() {
                    "minimize" => Some(Control::Minimize),
                    "maximize" => Some(Control::Maximize),
                    "close" => Some(Control::Close),
                    _ => None,
                })
                .collect()
        };
        let out = Self { left: side(l), right: side(r) };
        (!out.left.is_empty() || !out.right.is_empty()).then_some(out)
    }

    /// Anordnung dieses Systems; unter Linux aus den Einstellungen der Oberfläche
    /// (GNOME, Cinnamon, Budgie, MATE und alle, die die GTK-Einstellung setzen).
    pub fn system() -> Self {
        // eigene Vorgabe, z. B. MINDFREI_BUTTON_LAYOUT="close,minimize,maximize:" für Knöpfe links
        if let Some(l) = std::env::var("MINDFREI_BUTTON_LAYOUT").ok().and_then(|v| Self::parse(&v)) {
            return l;
        }
        #[cfg(all(unix, not(target_os = "macos"), not(target_arch = "wasm32")))]
        {
            for (schema, key) in [
                ("org.gnome.desktop.wm.preferences", "button-layout"),
                ("org.cinnamon.desktop.wm.preferences", "button-layout"),
                ("org.mate.Marco.general", "button-layout"),
            ] {
                if let Ok(out) = std::process::Command::new("gsettings").args(["get", schema, key]).output() {
                    if out.status.success() {
                        if let Some(l) = Self::parse(&String::from_utf8_lossy(&out.stdout)) {
                            return l;
                        }
                    }
                }
            }
        }
        Self::right_default()
    }
}

fn control_layout() -> &'static ControlLayout {
    static L: std::sync::OnceLock<ControlLayout> = std::sync::OnceLock::new();
    L.get_or_init(ControlLayout::system)
}

/// Freier Platz links und rechts in der Titelleiste, den die Fensterknöpfe belegen.
/// macOS: Ampel links (im Vollbild ausgeblendet). Windows/Linux: eigene Knöpfe an der Seite,
/// die das System vorgibt.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Insets {
    pub left: f32,
    pub right: f32,
}

pub fn insets(fullscreen: bool) -> Insets {
    insets_for(MAC, WINDOW_CONTROLS, control_layout(), fullscreen)
}

fn insets_for(mac: bool, own_controls: bool, layout: &ControlLayout, fullscreen: bool) -> Insets {
    if fullscreen {
        return Insets { left: EDGE_PAD, right: EDGE_PAD };
    }
    if mac {
        return Insets { left: MAC_CONTENT_LEFT, right: EDGE_PAD };
    }
    if !own_controls {
        return Insets { left: EDGE_PAD, right: EDGE_PAD };
    }
    let side = |n: usize| if n == 0 { EDGE_PAD } else { n as f32 * CONTROL_W + EDGE_PAD };
    Insets { left: side(layout.left.len()), right: side(layout.right.len()) }
}

/// Wie viel die Titelleiste zeigen kann, wenn das Fenster schmal wird: zuerst verschwinden die
/// Beschriftungen, dann die weniger wichtigen Knöpfe – nie überlagern sich Teile.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Density {
    /// alles mit Beschriftung
    Full,
    /// ohne Text bei AutoSpeichern und Teilen
    Compact,
    /// rechts nur Teilen und Befehlssuche
    Minimal,
}

/// Mindestplatz für den Titel in der Mitte
const MIN_TITLE: f32 = 160.0;
/// So viel bekommt die Symbolleiste mindestens, bevor die rechte Seite Platz macht. Was darüber
/// hinaus nicht passt, kommt hinter „Weitere Steuerelemente“ – viele eigene Befehle verdrängen
/// nicht die übrige Titelleiste.
const QUICK_MIN: f32 = 330.0;

/// Breite der Bedienelemente rechts je Stufe (ohne Rand)
fn right_width(d: Density, share_w: f32) -> f32 {
    match d {
        Density::Full => CW + share_w + CW + 3.0 * 3.0 + 8.0,
        Density::Compact => CW + (CW + 14.0) + CW + 3.0 * 3.0 + 8.0,
        Density::Minimal => CW + (CW + 14.0) + 3.0 * 2.0 + 8.0,
    }
}

/// Größte Stufe, bei der links und rechts samt Mindestplatz für den Titel passen. `quick_full` und
/// `quick_short`: Wunschbreite der Symbolleiste mit und ohne „AutoSpeichern“ als Text.
fn density_for(width: f32, ins: Insets, quick_full: f32, quick_short: f32, share_w: f32) -> Density {
    for (d, quick) in [(Density::Full, quick_full), (Density::Compact, quick_short)] {
        if ins.left + quick.min(QUICK_MIN) + MIN_TITLE + right_width(d, share_w) + ins.right <= width {
            return d;
        }
    }
    Density::Minimal
}

/// Platz für die Symbolleiste links vom Titel
fn left_space(width: f32, ins: Insets, d: Density, share_w: f32) -> f32 {
    let title = if d == Density::Minimal { 90.0 } else { MIN_TITLE };
    (width - ins.left - ins.right - right_width(d, share_w) - title).max(0.0)
}

pub(super) fn icon_button(ui: &mut Ui, k: &Tok, icon: Icon, color: Color32, tip: &str, size: Vec2) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(size, Sense::click());
    super::ribbon::paint_fill(ui, r, 4.0, &resp, k, false, true);
    let s = (size.x.min(size.y) - 10.0).clamp(10.0, ICON);
    icons::paint(ui.painter(), Rect::from_center_size(r.center(), vec2(s, s)), icon, color, color);
    resp.tip_icon(crate::i18n::tr(tip))
}

#[cfg(test)]
mod tests;
