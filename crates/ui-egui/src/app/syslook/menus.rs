//! Rechtsklick-Menüs nach System. macOS hebt den Eintrag unter dem Zeiger in der
//! Akzentfarbe hervor (aufgehellt, weil egui die Schriftfarbe beim Darüberfahren nicht
//! wechselt), KDE mit Akzent-Tönung und Rand, Windows 11 und GNOME mit einem blassen Grau.
//! Rundung von Menüs und Hinweisen kommt aus [`Look::menu_radius`] (in `apply_style`).

use super::Look;
use crate::app::icons::{self, Icon};
use crate::app::ribbon::Tok;
use egui::{pos2, vec2, CornerRadius, Rect, Response, Stroke, Ui};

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
pub fn icon_item(ui: &mut Ui, icon: Icon, label: &str, enabled: bool) -> Response {
    let r = ui.add_enabled(enabled, egui::Button::new(format!("{ICON_GAP}{}", crate::i18n::tr(label))));
    menu_icon(ui, r.rect, icon, enabled);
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
