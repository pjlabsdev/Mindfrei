//! Schaltflächen der Seitenleiste wie in den Aufgabenbereichen von Office: alle gleich hoch,
//! weiß mit feinem Rand, hellgrau unter dem Zeiger; Umschalter leuchten in der Akzentfarbe.

use super::{button_name, chevron, explain, Gate};
use crate::app::icons::{self, Icon};
use crate::app::motion;
use crate::app::ribbon::{button_fill, mix_c, small, Tok};
use egui::{pos2, vec2, Align2, FontId, Rect, Response, RichText, Sense, Stroke, StrokeKind, Ui, WidgetInfo};

const H: f32 = 26.0;
const PAD: f32 = 11.0;

#[derive(Default)]
struct Look {
    icon: Option<Icon>,
    on: Option<bool>,
    /// eine von mehreren Möglichkeiten, kein Umschalter
    choice: bool,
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
        Some(on) => WidgetInfo::selected(if look.choice { egui::Role::RadioButton } else { egui::Role::Switch }, enabled, on, text),
        None => WidgetInfo::labeled(egui::Role::Button, enabled, text),
    });
    let p = ui.painter();
    let set = motion::flag(ui.ctx(), resp.id.with("pj_on"), on, motion::QUICK);
    p.rect_filled(rect, 4.0, mix_c(k.card, k.accent_soft, set));
    if !on {
        let hot = button_fill(ui, &resp, &k, false, enabled);
        if hot.a() > 0 {
            p.rect_filled(rect, 4.0, hot);
        }
    }
    let edge = mix_c(if enabled { k.input_border } else { k.border }, k.accent, set);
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

/// Kopf eines Bereichs am Rand wie in Word: Titel, grau daneben die Anzahl, rechts `tools` und
/// Schließen ohne Rahmen (`tools` von rechts nach links); `true` beim Klick auf Schließen.
pub fn pane_title(ui: &mut Ui, title: &str, count: Option<usize>, close_tip: &str, tools: impl FnOnce(&mut Ui, &Tok)) -> bool {
    let k = Tok::palette(ui.visuals().dark_mode);
    let h = ui.spacing().interact_size.y;
    ui.allocate_ui_with_layout(vec2(ui.available_width(), h), egui::Layout::right_to_left(egui::Align::Center), |ui| {
        let gap = std::mem::replace(&mut ui.spacing_mut().item_spacing.x, 2.0);
        let closed = small(ui, &k, Icon::Close, "", close_tip, false, true).clicked();
        tools(ui, &k);
        ui.spacing_mut().item_spacing.x = gap;
        // der Titel nimmt, was die Schaltflächen übrig lassen
        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
            let room = ui.available_width() - if count.is_some() { 30.0 } else { 0.0 };
            ui.scope(|ui| {
                ui.set_max_width(room.max(0.0));
                ui.add(egui::Label::new(RichText::new(crate::i18n::tr(title)).font(FontId::new(16.0, crate::app::draw::ui_bold()))).truncate());
            });
            if let Some(n) = count {
                ui.label(RichText::new(n.to_string()).color(k.dim));
            }
        });
        closed
    })
    .inner
}

/// Schaltfläche, mit oder ohne Symbol davor.
pub fn pane_button(ui: &mut Ui, icon: impl Into<Option<Icon>>, text: &str) -> Response {
    paint(ui, text, Look { icon: icon.into(), ..Default::default() })
}

/// Wie [`pane_button`], ausgegraut, solange es nicht geht. `tip`: Infotext (schon übersetzt).
pub fn pane_button_if(ui: &mut Ui, gate: impl Into<Gate>, icon: impl Into<Option<Icon>>, text: &str, tip: &str) -> Response {
    let gate = gate.into();
    // ohne eigenen Bereich: Nur so bricht sie in einer Zeile, die umbricht, auch selbst um
    let r = ui.add_enabled(gate.open(), |ui: &mut Ui| pane_button(ui, icon, text));
    explain(r, &gate, button_name(text, tip), tip, text.is_empty())
}

/// Umschalter: Ein Klick auf den eingeschalteten schaltet ihn aus.
pub fn pane_toggle(ui: &mut Ui, on: bool, text: &str) -> Response {
    paint(ui, text, Look { on: Some(on), ..Default::default() })
}

/// Eine von mehreren Möglichkeiten; ein Klick auf die gewählte ändert nichts.
pub fn pane_choice(ui: &mut Ui, on: bool, text: &str) -> Response {
    paint(ui, text, Look { on: Some(on), choice: true, ..Default::default() })
}

/// Umschalter nur mit Symbol (fett, kursiv …).
pub fn pane_toggle_icon(ui: &mut Ui, on: bool, icon: Icon) -> Response {
    paint(ui, "", Look { icon: Some(icon), on: Some(on), ..Default::default() })
}

/// Schaltfläche, die ein Menü öffnet (Winkel rechts).
pub fn pane_menu(ui: &mut Ui, text: &str) -> Response {
    paint(ui, text, Look { menu: true, ..Default::default() })
}
