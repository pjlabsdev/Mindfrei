//! Zahlenfeld wie in Word: Wert mit Einheit links, rechts zwei kleine Pfeile zum Erhöhen und
//! Verringern. Verstellt wird durch Eintippen, Pfeile und Pfeiltasten, nicht durch Ziehen mit der Maus.

use crate::app::ribbon::Tok;
use egui::emath::Numeric;
use egui::{pos2, vec2, Align, Color32, DragValue, Layout, Painter, Pos2, Rect, Response, Sense, Shape, Stroke, StrokeKind, Ui};
use std::ops::RangeInclusive;

/// Umrechnung der Maße in der Map (Punkt) in Zentimeter
pub const CM: f32 = 2.54 / 72.0;
/// Breite der Spalte mit den beiden Pfeilen
const ARROWS: f32 = 15.0;
/// In Dialogen auf dem Mac stehen die Pfeile neben dem Feld: Breite und Abstand
const STEPPER: (f32, f32) = (18.0, 5.0);

fn small_chevron(p: &Painter, c: Pos2, up: bool, color: Color32) {
    let h = if up { -1.4 } else { 1.4 };
    p.add(Shape::line(vec![c + vec2(-2.8, -h), c + vec2(0.0, h), c + vec2(2.8, -h)], Stroke::new(1.2, color)));
}

/// Einen Schritt weiter, auf ganze Schritte: aus 3,17 cm werden 3,2 cm. `true`, wenn sich der Wert ändert.
/// Aus einem leeren Feld geht es vom kleinsten Wert aus weiter.
fn step_to<N: Numeric>(v: &mut N, step: f64, up: bool, lo: f64, hi: f64) -> bool {
    let n = if v.to_f64().is_nan() { lo } else { v.to_f64() } / step;
    let n = if up { (n + 1e-6).floor() + 1.0 } else { (n - 1e-6).ceil() - 1.0 };
    let new = (n * step).clamp(lo, hi);
    let changed = new != v.to_f64();
    if changed {
        *v = N::from_f64(new);
    }
    changed
}

/// ↑ und ↓ gehen wie in Word einen ganzen Schritt weiter, nicht nur den Bruchteil, den `DragValue` nähme.
/// Gleich vor dem Zahlenfeld aufrufen. `true`, wenn sich der Wert ändert.
pub fn arrow_keys<N: Numeric>(ui: &Ui, v: &mut N, step: f64, range: RangeInclusive<f64>) -> bool {
    let id = ui.next_auto_id();
    if !ui.is_enabled() || !ui.memory(|m| m.has_focus(id)) {
        return false;
    }
    let mut changed = false;
    for (key, up) in [(egui::Key::ArrowUp, true), (egui::Key::ArrowDown, false)] {
        for _ in 0..ui.input_mut(|i| i.count_and_consume_key(egui::Modifiers::NONE, key)) {
            changed |= step_to(v, step, up, *range.start(), *range.end());
        }
    }
    if changed {
        crate::app::dialog::select_all(ui.ctx(), id);
    }
    changed
}

/// Jedes Zahlenfeld geht hier durch: Ziehen verstellt nichts, wie in Word. Wer beim Klicken verrutscht,
/// hätte sonst unbemerkt einen anderen Wert; so steht die Schreibmarke im Feld, der Wert ist ausgewählt.
pub fn typed<N: Numeric>(ui: &mut Ui, v: &mut N, field: impl for<'a> FnOnce(&'a mut N) -> DragValue<'a>) -> Response {
    let (writing, before) = (ui.memory(|m| m.has_focus(ui.next_auto_id())), *v);
    let mut r = ui.add(field(v));
    if !writing && r.dragged() {
        *v = before;
        r.flags.remove(egui::response::Flags::CHANGED);
        crate::app::dialog::focus_all(ui.ctx(), &r);
    }
    if ui.is_enabled() && (r.hovered() || r.dragged()) {
        ui.set_cursor_icon(egui::CursorIcon::Text);
    }
    r
}

/// Leeres Zahlenfeld für eine Auswahl mit verschiedenen Werten; `v` bekommt nur, was eingetippt wird.
pub(super) fn blank<N: Numeric>(ui: &mut Ui, v: &mut N, lo: f64, field: impl for<'a> FnOnce(DragValue<'a>) -> DragValue<'a>) -> Response {
    let writing = ui.memory(|m| m.has_focus(ui.next_auto_id()));
    let mut got = None;
    // ohne Zahl auch keine Einheit; `DragValue` zeichnet sie sonst allein
    let color = ui.visuals().override_text_color;
    if !writing {
        ui.visuals_mut().override_text_color = Some(Color32::TRANSPARENT);
    }
    let mut r = ui.add(
        field(DragValue::from_get_set(|new| {
            got = new.or(got);
            got.unwrap_or(lo)
        }))
        .custom_formatter(|_, _| String::new()),
    );
    ui.visuals_mut().override_text_color = color;
    if !writing && r.dragged() {
        got = None;
        crate::app::dialog::focus_all(ui.ctx(), &r);
    }
    if ui.is_enabled() && (r.hovered() || r.dragged()) {
        ui.set_cursor_icon(egui::CursorIcon::Text);
    }
    r.flags.set(egui::response::Flags::CHANGED, got.is_some());
    if let Some(n) = got {
        *v = N::from_f64(n);
    }
    r
}

/// Zahlenfeld mit Pfeilen. Ist der Wert NaN, bleibt das Feld leer. `step` ist der Schritt der Pfeile, `width` die ganze Breite;
/// `setup` legt Einheit, Nachkommastellen usw. fest.
pub fn spin<N: Numeric>(ui: &mut Ui, v: &mut N, range: RangeInclusive<N>, step: f64, width: f32, setup: impl for<'a> FnOnce(DragValue<'a>) -> DragValue<'a>) -> Response {
    let k = Tok::palette(ui.visuals().dark_mode);
    let h = super::field_height(ui);
    let enabled = ui.is_enabled();
    let beside = crate::app::dialog::mac_style(ui);
    let (arrows, gap) = if beside { STEPPER } else { (ARROWS, 0.0) };
    let (all, _) = ui.allocate_exact_size(vec2(width + if beside { gap + 4.0 } else { 0.0 }, h), Sense::hover());
    let steps = Rect::from_min_max(pos2(all.right() - arrows, all.top()), all.max);
    let rect = if beside { Rect::from_min_max(all.min, pos2(steps.left() - gap, all.bottom())) } else { all };
    if beside {
        let fill = if k.dark { Color32::from_white_alpha(26) } else { k.card };
        ui.painter().rect(steps, 5.0, fill, if k.dark { Stroke::NONE } else { Stroke::new(1.0, k.input_border) }, StrokeKind::Inside);
    }
    let frame = ui.painter().add(Shape::Noop);
    let (lo, hi) = (range.start().to_f64(), range.end().to_f64());
    let field = Rect::from_min_max(rect.min, pos2(if beside { rect.right() } else { steps.left() }, rect.bottom()));
    let mut changed = false;
    // eigene Fläche: die Marke der Zeile bleibt hinter dem ganzen Feld samt Pfeilen
    let mut resp = {
        let ui = &mut ui.new_child(egui::UiBuilder::new().max_rect(field).layout(Layout::left_to_right(Align::Center).with_main_align(Align::Min)));
        changed |= arrow_keys(ui, v, step, lo..=hi);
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
        if v.to_f64().is_nan() {
            blank(ui, v, lo, |field| setup(field.custom_parser(crate::i18n::parse_number).range(range).speed(step / 5.0)))
        } else {
            typed(ui, v, |v| {
                let field = DragValue::new(v).custom_formatter(|v, places| crate::i18n::number(v, *places.end() as i32)).custom_parser(crate::i18n::parse_number);
                setup(field.range(range).speed(step / 5.0))
            })
        }
    };
    for up in [true, false] {
        let half = Rect::from_min_size(pos2(steps.left(), if up { rect.top() } else { rect.center().y }), vec2(arrows, h / 2.0));
        // kein Halt für den Tabulator, wie in Word; am Anschlag ist der Pfeil grau und reagiert nicht
        let on = enabled && (v.to_f64().is_nan() || if up { v.to_f64() < hi } else { v.to_f64() > lo });
        let r = ui.interact(half, resp.id.with(("spin", up)), if on { Sense::CLICK } else { Sense::hover() });
        let name = crate::i18n::tr(if up { "Pfeil nach oben" } else { "Pfeil nach unten" });
        r.widget_info(|| egui::WidgetInfo { label: Some(name.into()), ..egui::WidgetInfo::new(egui::Role::SpinButton) });
        if r.hovered() && on {
            ui.painter().rect_filled(half.shrink(1.0), 2.0, k.hover);
        }
        small_chevron(ui.painter(), half.center() + vec2(if beside { 0.0 } else { -1.0 }, if up { 1.0 } else { -1.0 }), up, if on { k.text } else { k.disabled });
        if r.clicked() {
            changed |= step_to(v, step, up, lo, hi);
        }
        // wer gerade im Feld schreibt, bleibt beim Klick auf den Pfeil darin
        if r.clicked() && ui.memory(|m| m.had_focus_last_frame(resp.id)) {
            crate::app::dialog::focus_all(ui.ctx(), &resp);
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
