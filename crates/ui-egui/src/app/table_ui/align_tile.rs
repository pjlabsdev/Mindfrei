//! Bildschaltfläche für die Lage der Tabelle, wie im Fenster „Tabelleneigenschaften“ von Word.

use crate::app::ribbon::Tok;
use egui::{pos2, vec2, Align2, Color32, Rect, Response, Sense, Stroke, StrokeKind, Ui};
use mindfrei_core::table::HAlign;

const TILE: egui::Vec2 = vec2(54.0, 46.0);

/// Blatt mit einer kleinen Tabelle an ihrem Platz, darunter der schon übersetzte Name. `None`: wie das Thema.
pub(super) fn show(ui: &mut Ui, on: bool, at: Option<HAlign>, name: &str) -> Response {
    let k = Tok::palette(ui.visuals().dark_mode);
    let font = egui::FontId::proportional(13.0);
    let g = ui.painter().layout_no_wrap(name.to_string(), font, k.text);
    let (all, resp) = ui.allocate_exact_size(vec2(g.size().x.max(TILE.x) + 4.0, TILE.y + 22.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, on, name));
    let p = ui.painter();
    let r = Rect::from_min_size(pos2(all.center().x - TILE.x / 2.0, all.top()), TILE);
    let edge = if on { Stroke::new(2.0, k.accent) } else { Stroke::new(1.0, if resp.hovered() || resp.has_focus() { k.dim } else { k.input_border }) };
    p.rect(r, 3.0, if on { k.accent_soft } else { k.input_bg }, edge, StrokeKind::Inside);
    // das Blatt bleibt auch im Dunkeln weiß
    let page = r.shrink2(vec2(9.0, 7.0));
    p.rect(page, 0.0, Color32::WHITE, Stroke::new(1.0, Color32::from_gray(0xB0)), StrokeKind::Inside);
    let (grey, ink) = (Stroke::new(1.0, Color32::from_gray(0xB8)), Stroke::new(1.2, Color32::from_gray(0x40)));
    for i in 0..3 {
        let y = page.bottom() - 4.0 - 3.0 * i as f32;
        p.hline(page.shrink(4.0).x_range(), y, grey);
    }
    let size = vec2(13.0, 12.0);
    let x = match at {
        Some(HAlign::Left) => page.left() + 4.0,
        Some(HAlign::Right) => page.right() - 4.0 - size.x,
        _ => page.center().x - size.x / 2.0,
    };
    let t = Rect::from_min_size(pos2(x, page.top() + 4.0), size);
    if at.is_none() {
        // die Lage steht nicht fest: Tabelle nur gestrichelt
        let corners = [t.left_top(), t.right_top(), t.right_bottom(), t.left_bottom(), t.left_top()];
        p.extend(egui::Shape::dashed_line(&corners, ink, 2.0, 2.0));
    } else {
        p.rect_stroke(t, 0.0, ink, StrokeKind::Middle);
        p.hline(t.x_range(), t.center().y, ink);
        p.vline(t.center().x, t.y_range(), ink);
    }
    let at = Align2::CENTER_BOTTOM.align_size_within_rect(g.size(), all);
    p.galley(at.min, g, k.text);
    resp
}
