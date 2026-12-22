//! Schriftart-Auswahl mit Suche und das Größenfeld.

use super::*;
use crate::app::fonts_rt;

/// Zeile der Liste: Überschrift einer Gruppe oder eine Schrift.
enum Row {
    Group(&'static str),
    Font(&'static str),
}

fn rows(search: &str, installed: bool) -> Vec<Row> {
    let q = search.trim().to_lowercase();
    // auch unter dem Namen der Office-Schrift zu finden, die sie ersetzt
    let hit = |name: &str| q.is_empty() || name.to_lowercase().contains(&q) || crate::fonts::SUBSTITUTES.iter().any(|s| s.1 == name && s.0.to_lowercase().contains(&q));
    let mut out = Vec::new();
    let mut group = "";
    for (name, g, _, _) in crate::fonts::FONTS.iter().filter(|f| hit(f.0)) {
        if *g != group {
            group = g;
            out.push(Row::Group(g));
        }
        out.push(Row::Font(name));
    }
    #[cfg(not(target_arch = "wasm32"))]
    if installed {
        let own: Vec<Row> = crate::fonts::system().iter().filter(|f| hit(f.name)).map(|f| Row::Font(f.name)).collect();
        if !own.is_empty() {
            out.push(Row::Group("Auf diesem Computer"));
            out.extend(own);
        }
    }
    #[cfg(target_arch = "wasm32")]
    let _ = installed;
    out
}

/// Auswahlliste der Schriften, jede in ihrer eigenen Schrift; `installed`: auch die des Rechners.
/// Rückgabe: Some(None) = Standard/„wie die Map“, Some(Some(name)) = Schrift gewählt.
pub fn font_picker(ui: &mut egui::Ui, id: &str, shown: &str, inherited: bool, with_inherit: bool, installed: bool) -> Option<Option<String>> {
    let mut out = None;
    let label = if inherited && with_inherit { format!("{shown} ({})", crate::i18n::tr("Map")) } else { shown.to_string() };
    let face = |name: &str| fonts_rt::family_of(crate::fonts::resolve(name).unwrap_or(crate::fonts::DEFAULT), false);
    let search_id = ui.make_persistent_id((id, "search"));
    let r = egui::ComboBox::from_id_salt(id)
        .width(130.0)
        .selected_text(RichText::new(label).family(face(shown)))
        .height(460.0)
        // sonst schlösse schon der Klick ins Suchfeld die Liste
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show_ui(ui, |ui| {
            ui.set_min_width(250.0);
            let opened = ui.data(|d| d.get_temp::<String>(search_id)).is_none();
            let mut search = ui.data(|d| d.get_temp::<String>(search_id)).unwrap_or_default();
            let edit = ui.add(egui::TextEdit::singleline(&mut search).hint_text(crate::i18n::tr("Schrift suchen …")).desired_width(f32::INFINITY));
            if opened {
                edit.request_focus();
            }
            let list = rows(&search, installed);
            let entered = edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if entered && !search.trim().is_empty() {
                let exact = crate::fonts::choose(&search).filter(|n| list.iter().any(|r| matches!(r, Row::Font(f) if f == n)));
                let first = list.iter().find_map(|r| if let Row::Font(n) = r { Some(*n) } else { None });
                if let Some(n) = exact.or(first) {
                    out = Some(Some(n.to_string()));
                }
            }
            ui.data_mut(|d| d.insert_temp(search_id, search));
            if with_inherit && ui.selectable_label(inherited, crate::i18n::tr("Wie die Map")).clicked() {
                out = Some(None);
            }
            ui.separator();
            if list.is_empty() {
                ui.label(RichText::new(crate::i18n::tr("Keine Schrift gefunden")).weak());
            }
            // feste Zeilenhöhe: nur die sichtbaren Zeilen werden gesetzt
            let row_h = 30.0;
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.spacing_mut().button_padding.y = 1.0;
            egui::ScrollArea::vertical().max_height(300.0).min_scrolled_height(300.0).auto_shrink([false, true]).show_rows(ui, row_h, list.len(), |ui, range| {
                for row in &list[range] {
                    match row {
                        Row::Group(g) => {
                            ui.allocate_ui_with_layout(vec2(ui.available_width(), row_h), Layout::left_to_right(Align::Center), |ui| {
                                ui.set_min_height(row_h);
                                ui.add_space(4.0);
                                ui.label(RichText::new(crate::i18n::tr(g)).small().weak());
                            });
                        }
                        Row::Font(name) => {
                            let on = !inherited && *name == shown;
                            let office = crate::fonts::SUBSTITUTES.iter().find(|s| s.1 == *name);
                            let beside = office.map(|s| crate::i18n::trf("wie {}", &[&s.0])).unwrap_or_default();
                            let r = ui.add_sized([ui.available_width(), row_h], egui::Button::selectable(on, RichText::new(*name).size(15.0).family(face(name))).right_text(RichText::new(beside).small().weak()));
                            let r = match office {
                                Some(s) => r.on_hover_text(crate::i18n::trf("Freie Schrift im Stil von {}", &[&s.0])),
                                None => r,
                            };
                            if r.clicked() {
                                out = Some(Some(name.to_string()));
                            }
                        }
                    }
                }
            });
            if out.is_some() {
                ui.close();
            }
        });
    if r.inner.is_none() {
        // zu: beim nächsten Öffnen wieder die ganze Liste zeigen
        ui.data_mut(|d| d.remove::<String>(search_id));
    }
    out
}

/// Größenfeld wie in Word: beliebige Zahl eintippen (Eingabe- oder Tabtaste übernimmt), oder aus
/// der Liste wählen. Gleicher Rahmen, gleiche Höhe und Schrift wie die Schriftart-Auswahl daneben.
pub(super) fn size_box(ui: &mut Ui, pt: f32) -> Option<f32> {
    let mut out = None;
    let current = format!("{}", (pt * 10.0).round() / 10.0).replace('.', if crate::i18n::current().code == "en" { "." } else { "," });
    let id = ui.make_persistent_id("pj_size_box");
    let mut text = ui.data_mut(|d| d.get_temp::<String>(id)).unwrap_or_else(|| current.clone());
    let pad = ui.spacing().button_padding;
    let h = ui.spacing().interact_size.y.max(ui.text_style_height(&egui::TextStyle::Button) + 2.0 * pad.y);
    let (rect, frame) = ui.allocate_exact_size(vec2(54.0, h), Sense::hover());
    let arrow_w = ui.spacing().icon_width + pad.x;
    let text_rect = Rect::from_min_max(rect.min + vec2(pad.x, 0.0), pos2(rect.right() - arrow_w, rect.bottom()));
    let arrow_rect = Rect::from_min_max(pos2(rect.right() - arrow_w, rect.top()), rect.max);
    let edit = egui::TextEdit::singleline(&mut text)
        .frame(egui::Frame::NONE)
        .font(egui::TextStyle::Button)
        .margin(egui::Margin::ZERO)
        .align(egui::Align2::LEFT_CENTER)
        .id(id.with("edit"));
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
    let s = ui.spacing().icon_width * 0.32;
    painter.add(egui::Shape::convex_polygon(vec![c + vec2(-s, -s * 0.5), c + vec2(s, -s * 0.5), c + vec2(0.0, s * 0.6)], style.fg_stroke.color, Stroke::NONE));
    if r.has_focus() {
        ui.data_mut(|d| d.insert_temp(id, text.clone()));
    }
    if r.lost_focus() {
        ui.data_mut(|d| d.remove::<String>(id));
        if text != current && ui.input(|i| i.key_pressed(egui::Key::Enter) || i.key_pressed(egui::Key::Tab)) {
            out = crate::model::parse_pt(&text);
        }
    }
    let tip = crate::i18n::tr("Schriftgröße: Zahl von 1 bis 400 eintippen und Eingabetaste drücken");
    r.on_hover_text(tip);
    let arrow = arrow.on_hover_text(tip);
    egui::Popup::menu(&arrow).show(|ui| {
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

    #[test]
    fn search_finds_fonts_by_their_office_name() {
        let names = |q: &str| rows(q, false).into_iter().filter_map(|r| if let Row::Font(n) = r { Some(n) } else { None }).collect::<Vec<_>>();
        assert_eq!(names("calibri"), ["Carlito"]);
        assert_eq!(names("").len(), crate::fonts::FONTS.len());
        assert!(names("gibtesnicht").is_empty());
    }

    #[test]
    fn typed_size_is_taken_over() {
        let ctx = egui::Context::default();
        let run = |events: Vec<egui::Event>| {
            let mut got = None;
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(400.0, 200.0))), events, ..Default::default() };
            ctx.run_ui(input, |ui| got = size_box(ui, 14.0)).textures_delta.clear();
            got
        };
        run(vec![]);
        let at = pos2(14.0, 14.0);
        let press = |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        run(vec![egui::Event::PointerMoved(at)]);
        run(vec![press(true)]);
        run(vec![press(false)]);
        run(vec![]);
        run(vec![egui::Event::Text("133,5".into())]);
        let key = egui::Event::Key { key: egui::Key::Enter, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() };
        assert_eq!(run(vec![key]), Some(133.5));
    }
}
