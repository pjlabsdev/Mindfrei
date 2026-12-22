//! Schaltflächen der Seitenleiste wie in den Aufgabenbereichen von Office: alle gleich hoch,
//! weiß mit feinem Rand, hellgrau unter dem Zeiger; Umschalter leuchten in der Akzentfarbe.

use super::chevron;
use crate::app::icons::{self, Icon};
use crate::app::ribbon::{button_fill, Tok};
use egui::{pos2, vec2, Align2, FontId, Rect, Response, Sense, Stroke, StrokeKind, Ui, WidgetInfo};

const H: f32 = 26.0;
const PAD: f32 = 11.0;

#[derive(Default)]
struct Look {
    icon: Option<Icon>,
    on: Option<bool>,
    menu: bool,
}

fn paint(ui: &mut Ui, text: &str, look: Look) -> Response {
    let k = Tok::palette(ui.visuals().dark_mode);
    let enabled = ui.is_enabled();
    let on = look.on == Some(true);
    let fg = if enabled { k.text } else { k.disabled };
    let g = ui.painter().layout_no_wrap(text.to_string(), FontId::proportional(13.0), fg);
    let lead = if look.icon.is_some() { 20.0 + if text.is_empty() { 0.0 } else { 5.0 } } else { 0.0 };
    // mit Symbol etwas schmalerer Rand, reine Symbole quadratisch
    let pad = if look.icon.is_some() { if text.is_empty() { 4.0 } else { 7.0 } } else { PAD };
    let tail = if text.is_empty() { pad } else { PAD } + if look.menu { 14.0 } else { 0.0 };
    let (rect, resp) = ui.allocate_exact_size(vec2(pad + lead + g.size().x + tail, H), Sense::click());
    resp.widget_info(|| match look.on {
        Some(on) => WidgetInfo::selected(egui::Role::Button, enabled, on, text),
        None => WidgetInfo::labeled(egui::Role::Button, enabled, text),
    });
    let p = ui.painter();
    p.rect_filled(rect, 4.0, if on { k.accent_soft } else { k.card });
    if !on {
        let hot = button_fill(ui, &resp, &k, false, enabled);
        if hot.a() > 0 {
            p.rect_filled(rect, 4.0, hot);
        }
    }
    let edge = if on { k.accent } else if enabled { k.input_border } else { k.border };
    p.rect_stroke(rect, 4.0, Stroke::new(1.0, edge), StrokeKind::Inside);
    if let Some(i) = look.icon {
        let at = Rect::from_min_size(pos2(rect.left() + pad, rect.center().y - 10.0), vec2(20.0, 20.0));
        icons::paint(p, at, i, fg, if enabled { k.accent } else { k.disabled });
    }
    let at = Align2::LEFT_CENTER.anchor_size(pos2(rect.left() + pad + lead, rect.center().y), g.size());
    p.galley(at.min, g, fg);
    if look.menu {
        chevron(p, pos2(rect.right() - 12.0, rect.center().y), if enabled { k.dim } else { k.disabled });
    }
    resp
}

/// Schaltfläche, mit oder ohne Symbol davor.
pub fn pane_button(ui: &mut Ui, icon: impl Into<Option<Icon>>, text: &str) -> Response {
    paint(ui, text, Look { icon: icon.into(), ..Default::default() })
}

/// Wie [`pane_button`], ausgegraut, solange `enabled` nicht gilt.
pub fn pane_button_if(ui: &mut Ui, enabled: bool, icon: impl Into<Option<Icon>>, text: &str) -> Response {
    ui.add_enabled_ui(enabled, |ui| pane_button(ui, icon, text)).inner
}

/// Umschalter bzw. eine von mehreren Möglichkeiten.
pub fn pane_toggle(ui: &mut Ui, on: bool, text: &str) -> Response {
    paint(ui, text, Look { on: Some(on), ..Default::default() })
}

/// Umschalter nur mit Symbol (fett, kursiv …).
pub fn pane_toggle_icon(ui: &mut Ui, on: bool, icon: Icon) -> Response {
    paint(ui, "", Look { icon: Some(icon), on: Some(on), ..Default::default() })
}

/// Schaltfläche, die ein Menü öffnet (Winkel rechts).
pub fn pane_menu(ui: &mut Ui, text: &str) -> Response {
    paint(ui, text, Look { menu: true, ..Default::default() })
}
