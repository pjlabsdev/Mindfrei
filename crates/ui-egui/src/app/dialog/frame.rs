//! Titelleiste und Schaltflächen der Dialogfenster nach Betriebssystem.

use super::*;

const BTN_MIN_W: f32 = 84.0;
const BTN_H: f32 = 26.0;

pub(super) fn title_height(look: Look) -> f32 {
    match look {
        Look::Mac => 30.0,
        Look::Gnome => 46.0,
        _ => 34.0,
    }
}

/// Titelleiste; gibt `true` zurück, wenn der Schließen-Knopf gedrückt wurde. `lights`: auf dem Mac mit Ampel.
pub(super) fn title_bar(ui: &mut Ui, k: &Tok, title: &str, look: Look, lights: bool) -> bool {
    let mac = look == Look::Mac;
    let h = title_height(look);
    let w = ui.available_width().max(ui.min_rect().width());
    let (rect, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
    let p = ui.painter().clone();
    let font = FontId::proportional(13.0);
    if mac {
        let mut left = rect.left() + f32::from(MARGIN_X);
        let mut hit = false;
        if lights {
            // Ampel wie bei macOS: rot schließt, Gelb/Grün sind in Dialogen ausgegraut
            let r = 7.0;
            let c0 = Pos2::new(rect.left() + 9.0 + r, rect.center().y);
            let area = Rect::from_center_size(c0, vec2(2.0 * r + 4.0, 2.0 * r + 4.0));
            // hier und bei den anderen Systemen: kein Halt für den Tabulator, das erste Feld kommt zuerst
            let resp = ui.interact(area, ui.scope_id().with("schliessen"), Sense::CLICK);
            let group = Rect::from_min_max(Pos2::new(rect.left(), rect.top()), Pos2::new(rect.left() + 70.0, rect.bottom()));
            let near = ui.rect_contains_pointer(group);
            p.circle(c0, r, Color32::from_rgb(0xFF, 0x5F, 0x57), Stroke::new(0.5, Color32::from_rgb(0xE0, 0x44, 0x3E)));
            if near {
                let d = 3.0;
                let s = Stroke::new(1.3, Color32::from_rgb(0x4D, 0x00, 0x00));
                p.line_segment([c0 + vec2(-d, -d), c0 + vec2(d, d)], s);
                p.line_segment([c0 + vec2(-d, d), c0 + vec2(d, -d)], s);
            }
            let grey = if k.dark { Color32::from_gray(85) } else { Color32::from_gray(208) };
            for i in 1..3 {
                p.circle(c0 + vec2(23.0 * i as f32 * 0.87, 0.0), r, grey, Stroke::NONE);
            }
            hit = resp.tip_icon(crate::i18n::tr("Schließen")).clicked();
            left = rect.left() + 76.0;
        }
        // wie in Word links und fett, etwas blasser als der Inhalt
        let color = k.text.gamma_multiply(0.8);
        let g = p.layout_no_wrap(title.to_string(), FontId::new(13.0, crate::app::draw::ui_bold()), color);
        p.galley(Pos2::new(left, rect.center().y - g.size().y / 2.0), g, color);
        hit
    } else if look != Look::Windows {
        // GNOME: Kopfleiste mit Titel fett in der Mitte, runder grauer Schließen-Knopf rechts;
        // KDE: Titel mittig, runder Knopf, der beim Darüberfahren rot wird
        let gnome = look == Look::Gnome;
        let g = p.layout_no_wrap(title.to_string(), FontId::new(13.0, crate::app::draw::ui_bold()), k.text);
        p.galley(Pos2::new(rect.center().x - g.size().x / 2.0, rect.center().y - g.size().y / 2.0), g, k.text);
        let r = if gnome { 12.0 } else { 9.0 };
        let c = Pos2::new(rect.right() - if gnome { 10.0 } else { 8.0 } - r, rect.center().y);
        let resp = ui.interact(Rect::from_center_size(c, vec2(2.0 * r + 4.0, 2.0 * r + 4.0)), ui.scope_id().with("schliessen"), Sense::CLICK);
        let hot = resp.hovered();
        let down = resp.is_pointer_button_down_on();
        let (fill, fg) = if gnome {
            let a = if down { 46 } else if hot { 30 } else { 18 };
            (if k.dark { Color32::from_white_alpha(a) } else { Color32::from_black_alpha(a) }, k.text)
        } else if hot {
            (Color32::from_rgb(0xDA, 0x44, 0x53), Color32::WHITE)
        } else {
            (Color32::TRANSPARENT, k.text)
        };
        p.circle_filled(c, r, fill);
        let d = if gnome { 4.0 } else { 3.5 };
        let s = Stroke::new(1.4, fg);
        p.line_segment([c + vec2(-d, -d), c + vec2(d, d)], s);
        p.line_segment([c + vec2(-d, d), c + vec2(d, -d)], s);
        resp.tip_icon(crate::i18n::tr("Schließen")).clicked()
    } else {
        p.text(Pos2::new(rect.left() + 14.0, rect.center().y), Align2::LEFT_CENTER, title, font, k.text);
        // ✕ wie in Windows: 46 breit, rot beim Darüberfahren, Ecke rechts oben mitgerundet
        let b = Rect::from_min_max(Pos2::new(rect.right() - 46.0, rect.top()), rect.right_bottom());
        let resp = ui.interact(b, ui.scope_id().with("schliessen"), Sense::CLICK);
        let hot = resp.hovered();
        if hot {
            let fill = if resp.is_pointer_button_down_on() { Color32::from_rgb(0xF1, 0x70, 0x7A) } else { Color32::from_rgb(0xC4, 0x2B, 0x1C) };
            p.rect_filled(b, CornerRadius { ne: 8, ..Default::default() }, fill);
        }
        let c = b.center();
        let d = 5.0;
        let s = Stroke::new(1.0, if hot { Color32::WHITE } else { k.text });
        p.line_segment([c + vec2(-d, -d), c + vec2(d, d)], s);
        p.line_segment([c + vec2(-d, d), c + vec2(d, -d)], s);
        resp.tip_icon(crate::i18n::tr("Schließen")).clicked()
    }
}

/// Fußzeile mit den Schaltflächen; gibt die gedrückte zurück.
pub(super) fn footer(ui: &mut Ui, k: &Tok, buttons: &[Btn], look: Look) -> Option<&'static str> {
    let mac = look.cancel_first();
    let mut pressed = None;
    // rechts in der Reihenfolge des Systems
    let rank = |r: Role| match (mac, r) {
        (true, Role::Plain) => 0,
        (true, Role::Cancel) => 1,
        (true, Role::Default) => 2,
        (false, Role::Default) => 0,
        (false, Role::Plain) => 1,
        (false, Role::Cancel) => 2,
        (_, Role::Aside) => 3,
    };
    let mut right: Vec<&Btn> = buttons.iter().filter(|b| b.role != Role::Aside).collect();
    right.sort_by_key(|b| rank(b.role));
    ui.horizontal(|ui| {
        for b in buttons.iter().filter(|b| b.role == Role::Aside) {
            if button(ui, k, b, look) {
                pressed = Some(b.key);
            }
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            for b in right.iter().rev() {
                if button(ui, k, b, look) {
                    pressed = Some(b.key);
                }
            }
        });
    });
    pressed
}

/// Platz, den alle Schaltflächen nebeneinander brauchen; zwischen links und rechts bleibt eine Lücke.
pub(super) fn footer_width(ui: &Ui, buttons: &[Btn]) -> f32 {
    let gap = ui.spacing().item_spacing.x;
    let aside = if buttons.iter().any(|b| b.role == Role::Aside) { 12.0 } else { 0.0 };
    buttons.iter().map(|b| button_width(ui, b) + gap).sum::<f32>() + aside
}

fn button_width(ui: &Ui, b: &Btn) -> f32 {
    let text = crate::i18n::tr(b.key).to_string();
    BTN_MIN_W.max(ui.painter().layout_no_wrap(text, FontId::proportional(13.0), Color32::PLACEHOLDER).size().x + 28.0)
}

fn button(ui: &mut Ui, k: &Tok, b: &Btn, look: Look) -> bool {
    let primary = b.role == Role::Default;
    let text = crate::i18n::tr(b.key);
    let enabled = b.gate.open();
    let (fill, fg, stroke) = if primary && enabled {
        (k.accent, k.on_accent, Stroke::NONE)
    } else {
        let fg = if enabled { k.text } else { k.disabled };
        match look {
            // wie in Word auf dem Mac: im Dunkeln eine hellere Fläche ohne Rand
            Look::Mac if k.dark => (Color32::from_white_alpha(if enabled { 26 } else { 12 }), fg, Stroke::NONE),
            _ => (k.card, fg, Stroke::new(1.0, k.input_border)),
        }
    };
    let h = if look == Look::Gnome { 32.0 } else { BTN_H };
    let radius = look.button_radius();
    let btn = egui::Button::new(RichText::new(text).size(13.0).color(fg)).fill(fill).stroke(stroke).corner_radius(radius).min_size(vec2(button_width(ui, b), h));
    ui.add_gated(b.gate.clone(), b.key, btn).clicked()
}
