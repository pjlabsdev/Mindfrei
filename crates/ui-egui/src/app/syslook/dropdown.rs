//! Aufklappmenüs und Auswahlfelder wie in Office: weiße Fläche mit kleiner Rundung und weichem
//! Schatten, Einträge über die ganze Breite, hellgrau unter dem Zeiger, die Auswahl in heller
//! Akzentfarbe, dünner Winkel statt gefülltem Dreieck. Anders als Rechtsklick-Menüs
//! ([`super::menu_style`]) sehen sie auf jedem System gleich aus.

use crate::app::ribbon::Tok;
use egui::{pos2, vec2, Align2, Color32, CornerRadius, FontId, Painter, Pos2, Rect, Response, Sense, Stroke, Style, Ui};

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

/// Zeile mit Feldern: gleich so hoch wie ein Feld, damit die Beschriftung davor mittig steht.
pub fn field_row<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> egui::InnerResponse<R> {
    let size = egui::vec2(ui.available_size_before_wrap().x, field_height(ui));
    // in einer rechtsbündigen Zeile (Statusleiste) wie `ui.horizontal` von rechts nach links
    let layout = if ui.layout().prefer_right_to_left() { egui::Layout::right_to_left(egui::Align::Center) } else { egui::Layout::left_to_right(egui::Align::Center) };
    ui.allocate_ui_with_layout(size, layout, add)
}

/// Beschriftung fester Breite in einer [`field_row`], die Felder stehen untereinander: linksbündig, in
/// Dialogen auf dem Mac wie dort üblich rechtsbündig.
pub fn field_label(ui: &mut Ui, width: f32, text: &str) {
    let size = egui::vec2(width, field_height(ui));
    let right = crate::app::dialog::mac_style(ui);
    let layout = if right { egui::Layout::right_to_left(egui::Align::Center) } else { egui::Layout::left_to_right(egui::Align::Center) };
    ui.allocate_ui_with_layout(size, layout, |ui| {
        ui.set_min_width(width);
        ui.label(text);
    });
}

/// Freier Inhalt eines Menüs (Felder, Kacheln, Symbole), bündig mit Überschrift und Einträgen.
pub fn menu_body<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    egui::Frame::new().inner_margin(egui::Margin { left: 12, right: 12, top: 0, bottom: 6 }).show(ui, add).inner
}

/// Eingabefelder innerhalb eines Menüs: mit Rand, den Schaltflächen dort nicht haben.
pub fn menu_fields<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let k = Tok::palette(ui.visuals().dark_mode);
    ui.scope(|ui| {
        let w = &mut ui.visuals_mut().widgets;
        w.inactive.bg_stroke = Stroke::new(1.0, k.input_border);
        w.hovered.bg_stroke = Stroke::new(1.0, k.dim);
        (w.active.bg_stroke, w.open.bg_stroke) = (Stroke::new(1.0, k.accent), Stroke::new(1.0, k.accent));
        add(ui)
    })
    .inner
}

/// Auswahlfeld mit Liste.
pub fn combo<'a>(id: impl egui::AsIdSalt) -> egui::ComboBox<'a> {
    egui::ComboBox::from_id_salt(id).popup_style(office_style.into()).icon(|ui, rect, _, _| {
        let k = Tok::palette(ui.visuals().dark_mode);
        let color = if ui.is_enabled() { k.text } else { k.disabled };
        if crate::app::dialog::mac_style(ui) {
            // Auswahlfeld des Macs: Winkel nach oben und nach unten
            let c = rect.center();
            for d in [-1.0, 1.0] {
                ui.painter().add(egui::Shape::line(vec![c + vec2(-3.0, 2.0 * d), c + vec2(0.0, 5.0 * d), c + vec2(3.0, 2.0 * d)], Stroke::new(1.2, color)));
            }
        } else {
            chevron(ui.painter(), rect.center(), color);
        }
    })
}

/// Name in einer Kachel, mittig um `c`: zu lange Namen etwas kleiner, danach mit „…“ gekürzt.
pub fn tile_label(p: &Painter, c: Pos2, width: f32, text: &str, size: f32, color: Color32) {
    let mut g = p.layout_no_wrap(text.to_string(), FontId::proportional(size), color);
    if g.size().x > width {
        let small = (size * width / g.size().x).max(size * 0.85);
        let mut job = egui::text::LayoutJob::simple_singleline(text.to_string(), FontId::proportional(small), color);
        job.wrap = egui::text::TextWrapping::truncate_at_width(width);
        g = p.layout_job(job);
    }
    p.galley(egui::Align2::CENTER_CENTER.anchor_size(c, g.size()).min, g, color);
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

/// Reiter mit schon übersetztem Namen, wie im Startfenster von Word: der gewählte fett und in der Akzentfarbe unterstrichen.
pub fn page_tab(ui: &mut Ui, k: &Tok, on: bool, name: &str, size: f32) -> bool {
    // so breit wie die fette Schrift, damit beim Wechseln nichts springt
    let bold = ui.painter().layout_no_wrap(name.into(), FontId::new(size, crate::app::draw::ui_bold()), k.text);
    let (r, resp) = ui.allocate_exact_size(vec2(bold.size().x, 32.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::accesskit::Role::Tab, true, on, name));
    let p = ui.painter();
    let g = if on { bold } else { p.layout_no_wrap(name.into(), FontId::proportional(size), if resp.hovered() { k.text } else { k.dim }) };
    p.galley(pos2(r.left(), r.center().y - g.size().y / 2.0), g, k.text);
    if on || resp.hovered() {
        p.rect_filled(Rect::from_min_max(pos2(r.left(), r.bottom() - 3.0), pos2(r.right(), r.bottom() - 1.0)), 1.0, if on { k.accent } else { k.border });
    }
    resp.clicked()
}
