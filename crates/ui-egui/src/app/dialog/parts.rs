//! Bausteine im Inhalt der Dialoge, wie Word sie auf dem jeweiligen System zeigt: Registerkarten,
//! Überschriften, Beschriftungen. Auf dem Mac stehen Überschriften fett, Beschriftungen rechtsbündig vor
//! ihrem Feld und Registerkarten mittig auf dem Rand der Fläche; sonst Überschrift mit Linie,
//! Beschriftung linksbündig und Karteireiter.

use super::*;
use egui::{pos2, Shape, StrokeKind, UiBuilder, UiStackInfo};

/// Merkmal, an dem Felder erkennen, dass sie in einem Dialog stehen
const TAG: &str = "pj_dialog";

pub(super) fn body_tag() -> UiBuilder {
    UiBuilder::new().ui_stack_info(UiStackInfo::default().with_tag(TAG))
}

/// Inhalt eines Dialogs auf dem Mac: Pfeile neben dem Zahlenfeld, Doppelwinkel in Auswahlfeldern.
pub fn mac_style(ui: &Ui) -> bool {
    Look::system() == Look::Mac && ui.stack().iter().any(|s| s.info.tags.contains(TAG))
}

/// Fetter Text auf dem Mac (Überschrift, Rückfrage), sonst in normaler Schrift.
pub fn lead(ui: &Ui, text: impl Into<String>) -> RichText {
    let t = RichText::new(text).strong();
    if mac_style(ui) { t.font(FontId::new(13.0, crate::app::draw::ui_bold())) } else { t }
}

/// Überschrift eines Abschnitts (deutscher Text).
pub fn heading(ui: &mut Ui, key: &str) {
    ui.add_space(4.0);
    let text = lead(ui, crate::i18n::tr(key));
    if mac_style(ui) {
        ui.label(text);
    } else {
        ui.horizontal(|ui| {
            ui.label(text);
            let r = ui.available_rect_before_wrap();
            ui.painter().hline(r.x_range(), r.center().y, ui.visuals().widgets.noninteractive.bg_stroke);
            ui.allocate_space(vec2(r.width(), 1.0));
        });
    }
    ui.add_space(2.0);
}

/// Überschrift eines weiteren Abschnitts: auf dem Mac trennt ihn eine Linie vom vorigen.
pub fn section(ui: &mut Ui, key: &str) {
    if mac_style(ui) {
        ui.add_space(6.0);
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
        ui.painter().hline(r.x_range(), r.center().y, ui.visuals().widgets.noninteractive.bg_stroke);
        ui.add_space(2.0);
    }
    heading(ui, key);
}

/// Breite für eine Spalte von Beschriftungen (deutsche Texte): so breit wie die längste.
pub fn label_width(ui: &Ui, keys: &[&str]) -> f32 {
    let font = egui::TextStyle::Body.resolve(ui.style());
    let widest = keys.iter().map(|k| ui.painter().layout_no_wrap(crate::i18n::tr(k).to_string(), font.clone(), Color32::PLACEHOLDER).size().x).fold(0.0, f32::max);
    widest.ceil() + if mac_style(ui) { 12.0 } else { 4.0 }
}

/// Feld mit der Beschriftung darüber, wie Schriftart, Schriftschnitt und Größe in Word.
pub fn below<R>(ui: &mut Ui, key: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 4.0;
        ui.label(crate::i18n::tr(key));
        add(ui)
    })
    .inner
}

/// Registerkarten mit ihrer Fläche. `items`: Wert und schon übersetzter Name.
pub fn tabs<T: Copy + PartialEq>(ui: &mut Ui, cur: &mut T, items: &[(T, &str)], add: impl FnOnce(&mut Ui, T)) {
    let k = Tok::palette(ui.visuals().dark_mode);
    let pills = Look::system().cancel_first();
    let font = FontId::proportional(13.0);
    let pad = if pills { 24.0 } else { 20.0 };
    let names: Vec<_> = items.iter().map(|i| ui.painter().layout_no_wrap(i.1.to_string(), font.clone(), k.text)).collect();
    let widths: Vec<f32> = names.iter().map(|g| g.size().x + pad).collect();
    let (total, h) = (widths.iter().sum::<f32>(), if pills { 24.0 } else { 26.0 });
    let (back, under) = (ui.painter().add(Shape::Noop), ui.painter().add(Shape::Noop));
    let (bar, _) = ui.allocate_exact_size(vec2(ui.available_width().max(total), h), Sense::hover());
    let mut x = if pills { bar.center().x - total / 2.0 } else { bar.left() };
    let line = Stroke::new(1.0, k.border);
    if pills {
        let track = Rect::from_min_size(pos2(x, bar.top()), vec2(total, h));
        let fill = if k.dark { Color32::from_gray(0x3A) } else { Color32::from_gray(0xE2) };
        ui.painter().rect_filled(track, 6.0, fill);
    }
    let id = |name: &str| ui.scope_id().with(("karte", name));
    let at = items.iter().position(|i| i.0 == *cur);
    let mut step = keys::tab_step(ui);
    // steht man auf der Registerkarte, wechseln auch die Pfeile
    if at.is_some_and(|at| ui.memory(|m| m.has_focus(id(items[at].1)))) {
        let (back, on) = ui.input_mut(|i| (i.consume_key(Modifiers::NONE, Key::ArrowLeft), i.consume_key(Modifiers::NONE, Key::ArrowRight)));
        let arrow = isize::from(on) - isize::from(back);
        let end = at.unwrap() as isize + arrow;
        if (0..items.len() as isize).contains(&end) && arrow != 0 {
            step = arrow;
            ui.memory_mut(|m| m.request_focus(id(items[end as usize].1)));
        }
    }
    if let (Some(at), true) = (at, step != 0) {
        *cur = items[(at as isize + step).rem_euclid(items.len() as isize) as usize].0;
    }
    let mut chosen = Rect::NOTHING;
    for ((item, g), w) in items.iter().zip(names).zip(widths) {
        let r = Rect::from_min_size(pos2(x, bar.top()), vec2(w, h));
        x += w;
        let resp = ui.interact(r, id(item.1), Sense::click());
        if resp.has_focus() {
            let arrows = egui::EventFilter { horizontal_arrows: true, ..Default::default() };
            ui.memory_mut(|m| m.set_focus_lock_filter(resp.id, arrows));
        }
        let on = *cur == item.0;
        resp.widget_info(|| egui::WidgetInfo::selected(egui::accesskit::Role::Tab, true, on, item.1));
        let p = ui.painter();
        if pills {
            if on {
                let fill = if k.dark { Color32::from_gray(0x66) } else { Color32::WHITE };
                p.rect(r.shrink(1.0), 5.0, fill, Stroke::new(1.0, if k.dark { Color32::TRANSPARENT } else { k.border }), StrokeKind::Inside);
            }
        } else if on {
            chosen = r;
        } else {
            let r = Rect::from_min_max(r.min + vec2(0.0, 3.0), r.max);
            p.rect(r, 0.0, if resp.hovered() { k.hover } else { Color32::TRANSPARENT }, line, StrokeKind::Inside);
        }
        if resp.has_focus() {
            p.rect_stroke(r.shrink(2.0), 3.0, Stroke::new(1.0, k.accent), StrokeKind::Inside);
        }
        let color = if on || !pills { k.text } else { k.text.gamma_multiply(0.85) };
        p.galley_with_override_text_color(r.center() - g.size() / 2.0, g, color);
        if resp.clicked() {
            *cur = item.0;
        }
    }
    let gap = std::mem::take(&mut ui.spacing_mut().item_spacing.y);
    let margin = Margin { left: 16, right: 16, top: if pills { 10 } else { 12 }, bottom: 14 };
    let area = egui::Frame::new().inner_margin(margin).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = gap;
        ui.set_min_width(bar.width() - 32.0);
        add(ui, *cur);
    });
    ui.spacing_mut().item_spacing.y = gap;
    let area = area.response.rect;
    if pills {
        // der Rand läuft wie in Word hinter der Mitte der Registerkarten
        let r = Rect::from_min_max(pos2(area.left(), bar.center().y), area.max);
        let fill = if k.dark { Color32::from_white_alpha(6) } else { Color32::from_black_alpha(6) };
        ui.painter().set(back, egui::epaint::RectShape::new(r, 6.0, fill, line, StrokeKind::Inside));
    } else {
        ui.painter().set(back, egui::epaint::RectShape::new(area, 0.0, k.card, line, StrokeKind::Inside));
        // die gewählte Karte geht ohne Linie in die Fläche über
        let p = ui.painter();
        let (l, r, t, b) = (chosen.left() + 0.5, chosen.right() - 0.5, chosen.top() + 0.5, area.top() + 0.5);
        let open = Rect::from_min_max(pos2(l, t), pos2(r, area.top() + 1.0));
        p.set(under, egui::epaint::RectShape::filled(open, 0.0, k.card));
        p.add(Shape::line(vec![pos2(l, b), pos2(l, t), pos2(r, t), pos2(r, b)], line));
    }
}
