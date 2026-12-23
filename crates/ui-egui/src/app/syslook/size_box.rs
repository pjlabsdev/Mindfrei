//! Größenfeld für Schrift: eintippen oder aus der Liste wählen, überall gleich.

use super::Tips as _;
use egui::{pos2, vec2, Rect, Sense, StrokeKind, Ui};

/// Wann eine eingetippte Größe gilt; ein Klick in die Liste gilt immer sofort.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Take {
    /// mit Eingabe- oder Tabtaste (Menüband)
    Keys,
    /// auch, wenn man woanders hinklickt; Esc verwirft
    Leave,
    /// schon beim Tippen (Dialoge, die erst mit OK übernehmen)
    Typing,
}

/// Größenfeld wie in Word: beliebige Zahl eintippen (Eingabe- oder Tabtaste übernimmt), oder aus
/// der Liste wählen. Gleicher Rahmen, gleiche Höhe und Schrift wie die Schriftart-Auswahl daneben.
/// `salt` muss den Punkt enthalten, wenn das Feld auch beim Verlassen übernimmt, sonst bekäme nach
/// einem Klick auf einen anderen Punkt dieser die Größe.
pub fn size_box(ui: &mut Ui, salt: impl egui::AsIdSalt, pt: f32, take: Take) -> Option<f32> {
    let mut out = None;
    let current = format!("{}", (pt * 10.0).round() / 10.0).replace('.', if crate::i18n::current().code == "en" { "." } else { "," });
    let id = ui.make_persistent_id(("pj_size_box", salt));
    // Angefangenes gilt nur, solange das Feld den Cursor hat: nach einem Wechsel des Punkts bleibt
    // sonst bei seiner Rückkehr der alte Text stehen
    let edit_id = id.with("edit");
    let typing = ui.memory(|m| m.has_focus(edit_id) || m.had_focus_last_frame(edit_id));
    let mut text = ui.data(|d| d.get_temp::<String>(id)).filter(|_| typing).unwrap_or_else(|| current.clone());
    let pad = ui.spacing().button_padding;
    let h = ui.spacing().interact_size.y.max(ui.text_style_height(&egui::TextStyle::Button) + 2.0 * pad.y);
    let arrow_w = ui.spacing().icon_width + pad.x;
    // „12,5“ muss auch bei breitem Innenabstand (Seitenleiste) vor den Pfeil passen
    let (rect, frame) = ui.allocate_exact_size(vec2((pad.x + 26.0 + arrow_w).max(54.0), h), Sense::hover());
    let text_rect = Rect::from_min_max(rect.min + vec2(pad.x, 0.0), pos2(rect.right() - arrow_w, rect.bottom()));
    let arrow_rect = Rect::from_min_max(pos2(rect.right() - arrow_w, rect.top()), rect.max);
    let fill = ui.visuals().widgets.inactive;
    ui.painter().rect_filled(rect, fill.corner_radius, fill.weak_bg_fill);
    let edit = egui::TextEdit::singleline(&mut text)
        .frame(egui::Frame::NONE)
        .font(egui::TextStyle::Button)
        .margin(egui::Margin::ZERO)
        .align(egui::Align2::LEFT_CENTER)
        .id(edit_id);
    let r = ui.put(text_rect, edit);
    ui.advance_cursor_after_rect(rect);
    if r.gained_focus() {
        // wie in Word: die alte Größe ist markiert, Tippen ersetzt sie
        let mut state = egui::TextEdit::load_state(ui.ctx(), r.id).unwrap_or_default();
        let end = egui::text::CCursor::new(text.chars().count());
        state.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(0), end)));
        state.store(ui.ctx(), r.id);
    }
    let arrow = ui.interact(arrow_rect, id.with("arrow"), Sense::click());
    // Rahmen wie bei der Auswahlliste: Zustand aus Feld und Pfeil zusammen
    let hovered = frame.hovered() || r.hovered() || arrow.hovered();
    let w = ui.visuals().widgets.clone();
    let style = if r.has_focus() || arrow.is_pointer_button_down_on() { &w.active } else if hovered { &w.hovered } else { &w.inactive };
    let painter = ui.painter();
    painter.rect(rect, style.corner_radius, egui::Color32::TRANSPARENT, if r.has_focus() { ui.visuals().selection.stroke } else { style.bg_stroke }, StrokeKind::Inside);
    let c = arrow_rect.center() - vec2(pad.x * 0.5, 0.0);
    super::chevron(painter, c, ui.visuals().text_color());
    if r.has_focus() {
        ui.data_mut(|d| d.insert_temp(id, text.clone()));
        if take == Take::Typing && r.changed() {
            out = crate::model::parse_pt(&text);
        }
    }
    if r.lost_focus() {
        ui.data_mut(|d| d.remove::<String>(id));
        let keys = ui.input(|i| i.key_pressed(egui::Key::Enter) || i.key_pressed(egui::Key::Tab));
        let left = take == Take::Leave && !ui.input(|i| i.key_pressed(egui::Key::Escape));
        if text != current && (keys || left) {
            out = crate::model::parse_pt(&text);
        }
    }
    let tip = crate::i18n::tr("Schriftgröße: Zahl von 1 bis 400 eintippen und Eingabetaste drücken");
    r.tip_icon(tip);
    let arrow = arrow.tip_icon(tip);
    super::popup(&arrow).show(|ui| {
        ui.set_min_width(46.0);
        for v in crate::model::FONT_SIZES {
            if ui.selectable_label((v - pt).abs() < 0.25, format!("{}", v as i32)).clicked() {
                out = Some(v);
            }
        }
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::Pos2;

    #[test]
    fn typed_size_is_taken_over() {
        assert_eq!(type_size(Take::Keys), (None, Some(133.5)));
        assert_eq!(type_size(Take::Typing).0, Some(133.5), "Dialog: gilt ohne Eingabetaste");
    }

    #[test]
    fn leaving_the_field_takes_the_size_only_for_the_same_topic() {
        assert_eq!(leave_to(0), Some(20.0));
        assert_eq!(leave_to(1), None, "anderer Punkt gewählt: er bekommt die Größe nicht");
        assert_eq!(leave(Take::Keys, 0), None, "Menüband: nur mit Eingabe- oder Tabtaste");
    }

    fn leave_to(salt: i32) -> Option<f32> {
        leave(Take::Leave, salt)
    }

    /// Tippt 20 beim Punkt 0 und klickt daneben, während der Punkt `salt` gewählt ist.
    fn leave(take: Take, salt: i32) -> Option<f32> {
        let ctx = egui::Context::default();
        focus(&ctx, take);
        frame(&ctx, take, 0, vec![egui::Event::Text("20".into())]);
        let at = pos2(300.0, 150.0);
        let events = [vec![egui::Event::PointerMoved(at)], vec![press(at, true)], vec![press(at, false)], vec![]];
        events.into_iter().filter_map(|e| frame(&ctx, take, salt, e)).next()
    }

    fn frame(ctx: &egui::Context, take: Take, salt: i32, events: Vec<egui::Event>) -> Option<f32> {
        let mut got = None;
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(400.0, 200.0))), events, ..Default::default() };
        ctx.run_ui(input, |ui| got = size_box(ui, salt, 14.0, take)).textures_delta.clear();
        got
    }

    fn press(pos: Pos2, pressed: bool) -> egui::Event {
        egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() }
    }

    fn focus(ctx: &egui::Context, take: Take) {
        let at = pos2(14.0, 14.0);
        for e in [vec![], vec![egui::Event::PointerMoved(at)], vec![press(at, true)], vec![press(at, false)], vec![]] {
            frame(ctx, take, 0, e);
        }
    }

    /// Größe gleich nach dem Tippen und nach der Eingabetaste
    fn type_size(take: Take) -> (Option<f32>, Option<f32>) {
        let ctx = egui::Context::default();
        focus(&ctx, take);
        let typed = frame(&ctx, take, 0, vec![egui::Event::Text("133,5".into())]);
        let key = egui::Event::Key { key: egui::Key::Enter, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() };
        (typed, frame(&ctx, take, 0, vec![key]))
    }
}
