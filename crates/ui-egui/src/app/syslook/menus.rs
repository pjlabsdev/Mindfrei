//! Rechtsklick-Menüs nach System. macOS hebt den Eintrag unter dem Zeiger in der
//! Akzentfarbe hervor (aufgehellt, weil egui die Schriftfarbe beim Darüberfahren nicht
//! wechselt), KDE mit Akzent-Tönung und Rand, Windows 11 und GNOME mit einem blassen Grau.
//! Rundung von Menüs und Hinweisen kommt aus [`Look::menu_radius`] (in `apply_style`).

use super::{Gate, Gated as _, Look};
use crate::app::icons::{self, Icon};
use crate::app::ribbon::Tok;
use egui::{pos2, vec2, Align2, Color32, CornerRadius, FontId, Rect, Response, Stroke, StrokeKind, Ui};

/// Am Anfang jedes Menüs (auch Untermenüs) aufrufen.
pub fn menu_style(ui: &mut Ui) {
    let look = Look::system();
    let k = Tok::palette(ui.visuals().dark_mode);
    let v = ui.visuals_mut();
    v.override_text_color = None;
    for w in [&mut v.widgets.noninteractive, &mut v.widgets.inactive] {
        w.fg_stroke = Stroke::new(1.0, k.text);
    }
    let tint = |a: f32| k.accent.gamma_multiply(a);
    let (hover, border) = match look {
        Look::Mac => (tint(if k.dark { 0.55 } else { 0.32 }), Stroke::NONE),
        Look::Kde => (tint(0.22), Stroke::new(1.0, k.accent)),
        Look::Windows => (if k.dark { egui::Color32::from_white_alpha(15) } else { egui::Color32::from_black_alpha(10) }, Stroke::NONE),
        Look::Gnome => (if k.dark { egui::Color32::from_white_alpha(18) } else { egui::Color32::from_black_alpha(14) }, Stroke::NONE),
    };
    let radius = CornerRadius::same(match look {
        Look::Mac => 4,
        Look::Windows => 4,
        Look::Gnome => 6,
        Look::Kde => 3,
    });
    for w in [&mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
        w.weak_bg_fill = hover;
        w.bg_fill = hover;
        w.bg_stroke = border;
        w.fg_stroke = Stroke::new(1.0, k.text);
        w.corner_radius = radius;
        w.expansion = 0.0;
    }
    v.widgets.inactive.corner_radius = radius;
    let s = ui.spacing_mut();
    s.button_padding = egui::vec2(if look == Look::Mac { 8.0 } else { 10.0 }, if look == Look::Gnome { 6.0 } else { 3.0 });
}

/// Platz für das Symbol vor der Beschriftung
const ICON_GAP: &str = "       ";

fn menu_icon(ui: &Ui, r: Rect, icon: Icon, enabled: bool) {
    let k = Tok::palette(ui.visuals().dark_mode);
    let (c, a) = if enabled { (k.text, k.accent) } else { (k.disabled, k.disabled) };
    icons::paint(ui.painter(), Rect::from_center_size(pos2(r.left() + 16.0, r.center().y), vec2(16.0, 16.0)), icon, c, a);
}

/// Menüeintrag mit Symbol davor, wie in den Menüs von Word.
pub fn icon_item(ui: &mut Ui, icon: Icon, label: &str, gate: impl Into<Gate>) -> Response {
    let gate = gate.into();
    let enabled = gate.open();
    let r = ui.add_gated(gate, label, egui::Button::new(format!("{ICON_GAP}{}", crate::i18n::tr(label))));
    menu_icon(ui, r.rect, icon, enabled);
    r
}

/// Menüeintrag mit Farbfeld davor: `None` steht für automatisch (Feld mit A), „none“ für
/// keine Farbe (rote Diagonale).
pub fn color_item(ui: &mut Ui, color: Option<&str>, label: &str) -> Response {
    color_choice(ui, color, label, false)
}

/// Wie [`color_item`], hervorgehoben, wenn die Farbe gerade gilt.
pub fn color_choice(ui: &mut Ui, color: Option<&str>, label: &str, on: bool) -> Response {
    let r = ui.selectable_label(on, format!("{ICON_GAP}{}", crate::i18n::tr(label)));
    let k = Tok::palette(ui.visuals().dark_mode);
    let f = Rect::from_center_size(pos2(r.rect.left() + 16.0, r.rect.center().y), vec2(14.0, 14.0));
    let p = ui.painter();
    if crate::theme::is_no_color(color) {
        p.rect_filled(f, 2.0, Color32::WHITE);
        p.line_segment([f.left_bottom(), f.right_top()], Stroke::new(1.4, Color32::from_rgb(0xd1, 0x34, 0x38)));
    } else if let Some(c) = color.and_then(crate::theme::parse_hex) {
        p.rect_filled(f, 2.0, c);
    } else {
        p.text(f.center(), Align2::CENTER_CENTER, "A", FontId::proportional(10.0), k.dim);
    }
    p.rect_stroke(f, 2.0, Stroke::new(1.0, k.border), StrokeKind::Inside);
    r
}

/// Untermenü, auf Wunsch mit Symbol; die Beschriftung steht auch ohne Symbol in derselben Spalte.
pub fn icon_sub(ui: &mut Ui, icon: Option<Icon>, label: &str, add: impl FnOnce(&mut Ui)) {
    let r = ui.menu_button(format!("{ICON_GAP}{}", crate::i18n::tr(label)), |ui| {
        menu_style(ui);
        add(ui);
    });
    if let Some(icon) = icon {
        menu_icon(ui, r.response.rect, icon, true);
    }
}
