//! Zahlenfeld wie in Word: Wert mit Einheit links, rechts zwei kleine Pfeile zum Erhöhen und
//! Verringern. Eintippen und Ziehen mit der Maus gehen wie bei jedem Zahlenfeld.

use crate::app::ribbon::Tok;
use egui::emath::Numeric;
use egui::{pos2, vec2, Align, Color32, DragValue, Layout, Painter, Pos2, Rect, Response, Sense, Shape, Stroke, StrokeKind, Ui};
use std::ops::RangeInclusive;

/// Umrechnung der Maße in der Map (Punkt) in Zentimeter
pub const CM: f32 = 2.54 / 72.0;
/// Breite der Spalte mit den beiden Pfeilen
const ARROWS: f32 = 15.0;

fn small_chevron(p: &Painter, c: Pos2, up: bool, color: Color32) {
    let h = if up { -1.4 } else { 1.4 };
    p.add(Shape::line(vec![c + vec2(-2.8, -h), c + vec2(0.0, h), c + vec2(2.8, -h)], Stroke::new(1.2, color)));
}

/// Zahlenfeld mit Pfeilen. `step` ist der Schritt der Pfeile, `width` die ganze Breite;
/// `setup` legt Einheit, Nachkommastellen usw. fest.
pub fn spin<N: Numeric>(ui: &mut Ui, v: &mut N, range: RangeInclusive<N>, step: f64, width: f32, setup: impl for<'a> FnOnce(DragValue<'a>) -> DragValue<'a>) -> Response {
    let k = Tok::palette(ui.visuals().dark_mode);
    let h = super::field_height(ui);
    let enabled = ui.is_enabled();
    let (rect, _) = ui.allocate_exact_size(vec2(width, h), Sense::hover());
    let frame = ui.painter().add(Shape::Noop);
    let (lo, hi) = (range.start().to_f64(), range.end().to_f64());
    let field = Rect::from_min_max(rect.min, pos2(rect.right() - ARROWS, rect.bottom()));
    // eigene Fläche: die Marke der Zeile bleibt hinter dem ganzen Feld samt Pfeilen
    let mut resp = {
        let ui = &mut ui.new_child(egui::UiBuilder::new().max_rect(field).layout(Layout::left_to_right(Align::Center).with_main_align(Align::Min)));
        // den Rahmen zeichnet das ganze Feld, nicht der Text darin
        ui.spacing_mut().interact_size = field.size();
        ui.spacing_mut().button_padding = vec2(7.0, 0.0);
        let vis = ui.visuals_mut();
        for w in [&mut vis.widgets.inactive, &mut vis.widgets.hovered, &mut vis.widgets.active, &mut vis.widgets.open] {
            (w.weak_bg_fill, w.bg_fill, w.bg_stroke, w.expansion) = (Color32::TRANSPARENT, Color32::TRANSPARENT, Stroke::NONE, 0.0);
        }
        vis.extreme_bg_color = Color32::TRANSPARENT;
        vis.text_edit_bg_color = Some(Color32::TRANSPARENT);
        vis.selection.stroke = Stroke::new(0.0, k.text);
        // ohne Nullen am Ende: 22 statt 22,0
        let field = DragValue::new(v).custom_formatter(|v, places| crate::i18n::number(v, *places.end() as i32)).custom_parser(crate::i18n::parse_number);
        ui.add(setup(field.range(range).speed(step / 5.0)))
    };
    let mut changed = false;
    for up in [true, false] {
        let half = Rect::from_min_size(pos2(field.right(), if up { rect.top() } else { rect.center().y }), vec2(ARROWS, h / 2.0));
        // am Anschlag ist der Pfeil grau und reagiert nicht
        let on = enabled && if up { v.to_f64() < hi } else { v.to_f64() > lo };
        let r = ui.interact(half, resp.id.with(("spin", up)), if on { Sense::click() } else { Sense::hover() });
        let name = crate::i18n::tr(if up { "Pfeil nach oben" } else { "Pfeil nach unten" });
        r.widget_info(|| egui::WidgetInfo { label: Some(name.into()), ..egui::WidgetInfo::new(egui::Role::SpinButton) });
        if r.hovered() && on {
            ui.painter().rect_filled(half.shrink(1.0), 2.0, k.hover);
        }
        small_chevron(ui.painter(), half.center() + vec2(-1.0, if up { 1.0 } else { -1.0 }), up, if on { k.text } else { k.disabled });
        if r.clicked() {
            // auf ganze Schritte, damit aus 3,17 cm 3,2 cm werden
            let n = v.to_f64() / step;
            let n = if up { (n + 1e-6).floor() + 1.0 } else { (n - 1e-6).ceil() - 1.0 };
            let new = (n * step).clamp(lo, hi);
            if new != v.to_f64() {
                *v = N::from_f64(new);
                changed = true;
            }
        }
    }
    let (focus, hot) = (resp.has_focus(), resp.hovered() && enabled);
    let line = if focus { Stroke::new(1.0, k.accent) } else { Stroke::new(1.0, if hot { k.dim } else { k.input_border }) };
    let fill = if enabled { k.input_bg } else { Color32::TRANSPARENT };
    ui.painter().set(frame, egui::epaint::RectShape::new(rect, 4.0, fill, line, StrokeKind::Inside));
    if changed {
        resp.mark_changed();
        ui.ctx().request_repaint();
    }
    resp
}

/// Längenfeld in Zentimetern für einen Wert in Punkt (Maß der Map), wie Höhe und Breite in Word.
pub fn cm_field(ui: &mut Ui, pt: &mut f32, range: RangeInclusive<f32>) -> Response {
    let mut cm = *pt * CM;
    let r = spin(ui, &mut cm, range.start() * CM..=range.end() * CM, 0.1, 78.0, |d| d.max_decimals(2).suffix(" cm"));
    if r.changed() {
        *pt = cm / CM;
    }
    r
}
