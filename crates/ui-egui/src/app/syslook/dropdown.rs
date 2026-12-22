//! Aufklappmenüs und Auswahlfelder wie in Office: weiße Fläche mit kleiner Rundung und weichem
//! Schatten, Einträge über die ganze Breite, hellgrau unter dem Zeiger, die Auswahl in heller
//! Akzentfarbe, dünner Winkel statt gefülltem Dreieck. Anders als Rechtsklick-Menüs
//! ([`super::menu_style`]) sehen sie auf jedem System gleich aus.

use crate::app::ribbon::Tok;
use egui::{pos2, vec2, Align2, Color32, CornerRadius, FontId, Painter, Pos2, Response, Sense, Stroke, Style, Ui};

/// Stil für den Inhalt eines Aufklappmenüs, gilt auch für seine Untermenüs.
pub fn office_style(s: &mut Style) {
    let k = Tok::palette(s.visuals.dark_mode);
    s.spacing.button_padding = vec2(12.0, 5.0);
    s.spacing.item_spacing = vec2(4.0, 1.0);
    s.spacing.menu_margin = egui::Margin::same(4);
    let v = &mut s.visuals;
    v.menu_corner_radius = CornerRadius::same(8);
    v.popup_shadow = egui::epaint::Shadow { offset: [0, 4], blur: 14, spread: 0, color: Color32::from_black_alpha(if k.dark { 110 } else { 46 }) };
    v.selection.stroke = Stroke::new(1.0, k.text);
    let r = CornerRadius::same(4);
    let i = &mut v.widgets.inactive;
    (i.weak_bg_fill, i.bg_stroke, i.corner_radius, i.expansion) = (Color32::TRANSPARENT, Stroke::NONE, r, 0.0);
    for (w, fill) in [(&mut v.widgets.hovered, k.hover), (&mut v.widgets.active, k.pressed), (&mut v.widgets.open, k.hover)] {
        (w.weak_bg_fill, w.bg_fill, w.bg_stroke, w.corner_radius, w.expansion) = (fill, fill, Stroke::NONE, r, 0.0);
        w.fg_stroke = Stroke::new(1.0, k.text);
    }
}

/// Aufklappmenü an einer Schaltfläche.
pub fn popup(button: &Response) -> egui::Popup<'_> {
    egui::Popup::menu(button).gap(2.0).style(office_style)
}

/// Zahlenfeld, das Nachkommastellen in der Schreibweise der Sprache zeigt und liest (1,15).
pub fn number_field<N: egui::emath::Numeric>(v: &mut N) -> egui::DragValue<'_> {
    egui::DragValue::new(v).custom_formatter(|v, places| crate::i18n::localized(egui::emath::format_with_decimals_in_range(v, places))).custom_parser(crate::i18n::parse_number)
}

/// Höhe von Auswahl- und Zahlenfeldern, damit sie nebeneinander gleich hoch sind.
pub fn field_height(ui: &Ui) -> f32 {
    let text = ui.text_style_height(&egui::TextStyle::Button);
    ui.spacing().interact_size.y.max(text + 2.0 * ui.spacing().button_padding.y)
}

/// Auswahlfeld mit Liste.
pub fn combo<'a>(id: impl egui::AsIdSalt) -> egui::ComboBox<'a> {
    egui::ComboBox::from_id_salt(id).popup_style(office_style.into()).icon(|ui, rect, _, _| {
        let k = Tok::palette(ui.visuals().dark_mode);
        chevron(ui.painter(), rect.center(), if ui.is_enabled() { k.text } else { k.disabled });
    })
}

/// Dünner Winkel nach unten: „hier klappt etwas auf“.
pub fn chevron(p: &Painter, c: Pos2, color: Color32) {
    p.add(egui::Shape::line(vec![c + vec2(-3.5, -1.75), c + vec2(0.0, 1.75), c + vec2(3.5, -1.75)], Stroke::new(1.2, color)));
}

/// Überschrift eines Abschnitts im Menü, bündig mit den Einträgen.
pub fn menu_head(ui: &mut Ui, text: &str) {
    let k = Tok::palette(ui.visuals().dark_mode);
    let font = FontId::new(12.0, crate::app::draw::ui_bold());
    let g = ui.painter().layout_no_wrap(text.to_string(), font, k.dim);
    let (r, _) = ui.allocate_exact_size(vec2(g.size().x + 24.0, 24.0), Sense::hover());
    let at = Align2::LEFT_CENTER.align_size_within_rect(g.size(), r.translate(vec2(12.0, 0.0)));
    ui.painter().galley(pos2(at.left(), at.top()), g, k.dim);
}
