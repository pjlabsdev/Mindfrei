//! Fensterrahmen, Fensterknöpfe, Größe ändern und Statusleiste.

use super::*;

/// Fensterknöpfe und Größenänderung am Rand für Fenster ohne Systemrahmen.
pub fn window_frame(app: &mut Mindfrei, ctx: &egui::Context) {
    if !WINDOW_CONTROLS {
        return;
    }
    let (maximized, fullscreen) = ctx.input(|i| (i.viewport().maximized.unwrap_or(false), i.viewport().fullscreen.unwrap_or(false)));
    if fullscreen {
        return;
    }
    let k = Tok::of(app.theme());
    let screen = ctx.content_rect();
    let layout = control_layout();
    let mut groups = Vec::new();
    for (left, list) in [(true, &layout.left), (false, &layout.right)] {
        if list.is_empty() {
            continue;
        }
        let w = list.len() as f32 * CONTROL_W;
        let x = if left { screen.min.x } else { screen.max.x - w };
        groups.push((Rect::from_min_size(pos2(x, screen.min.y), vec2(w, TITLE_BAR_H)), list.clone()));
    }
    for (i, (rect, list)) in groups.iter().enumerate() {
        window_buttons(ctx, &k, egui::Id::unique(if i == 0 { "pj_window_controls_a" } else { "pj_window_controls_b" }), *rect, list, maximized);
    }
    if maximized {
        return;
    }
    let on_controls = |p: Pos2| groups.iter().any(|(r, _)| r.contains(p));
    let Some(pos) = ctx.input(|i| i.pointer.hover_pos()) else { return };
    resize_edges(ctx, screen, pos, on_controls(pos));
}

pub(super) fn window_buttons(ctx: &egui::Context, k: &Tok, id: egui::Id, controls: Rect, list: &[Control], maximized: bool) {
    egui::Area::new(id).order(egui::Order::Foreground).fixed_pos(controls.min).show(ctx, |ui| {
        ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
        ui.horizontal(|ui| {
            for kind in list.iter().map(|c| match c {
                Control::Minimize => "minimize",
                Control::Maximize => "maximize",
                Control::Close => "close",
            }) {
                let (r, resp) = ui.allocate_exact_size(vec2(CONTROL_W, TITLE_BAR_H), Sense::click());
                let label = crate::i18n::tr(match kind {
                    "minimize" => "Minimieren",
                    "maximize" if maximized => "Verkleinern",
                    "maximize" => "Maximieren",
                    _ => "Schließen",
                });
                let hot = resp.hovered() || resp.is_pointer_button_down_on();
                if hot {
                    let fill = if kind == "close" {
                        Color32::from_rgb(0xC4, 0x2B, 0x1C)
                    } else if resp.is_pointer_button_down_on() {
                        k.pressed
                    } else {
                        k.hover
                    };
                    ui.painter().rect_filled(r, 0.0, fill);
                }
                let m = r.center();
                let stroke = Stroke::new(1.0, if kind == "close" && hot { Color32::WHITE } else { k.text });
                match kind {
                    "minimize" => {
                        ui.painter().line_segment([pos2(m.x - 5.0, m.y), pos2(m.x + 5.0, m.y)], stroke);
                    }
                    "maximize" if maximized => {
                        let front = Rect::from_min_size(pos2(m.x - 5.0, m.y - 3.0), vec2(8.0, 8.0));
                        ui.painter().rect_stroke(front, 0.0, stroke, StrokeKind::Inside);
                        ui.painter().line_segment([pos2(m.x - 3.0, m.y - 5.0), pos2(m.x + 5.0, m.y - 5.0)], stroke);
                        ui.painter().line_segment([pos2(m.x + 5.0, m.y - 5.0), pos2(m.x + 5.0, m.y + 3.0)], stroke);
                    }
                    "maximize" => {
                        ui.painter().rect_stroke(Rect::from_center_size(m, vec2(10.0, 10.0)), 0.0, stroke, StrokeKind::Inside);
                    }
                    _ => {
                        ui.painter().line_segment([m - vec2(5.0, 5.0), m + vec2(5.0, 5.0)], stroke);
                        ui.painter().line_segment([m + vec2(5.0, -5.0), m - vec2(5.0, -5.0)], stroke);
                    }
                }
                if resp.tip_icon(label).clicked() {
                    match kind {
                        "minimize" => ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true)),
                        "maximize" => ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized)),
                        _ => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
                    }
                }
            }
        });
    });
}

pub(super) fn resize_edges(ctx: &egui::Context, screen: Rect, pos: Pos2, on_controls: bool) {
    let l = pos.x <= screen.min.x + RESIZE_BAND;
    let r = pos.x >= screen.max.x - RESIZE_BAND;
    let t = pos.y <= screen.min.y + RESIZE_BAND;
    let b = pos.y >= screen.max.y - RESIZE_BAND;
    use egui::viewport::ResizeDirection as D;
    let dir = match (l, r, t, b) {
        (true, false, true, false) => Some(D::NorthWest),
        (false, true, true, false) => Some(D::NorthEast),
        (true, false, false, true) => Some(D::SouthWest),
        (false, true, false, true) => Some(D::SouthEast),
        (true, false, _, _) => Some(D::West),
        (false, true, _, _) => Some(D::East),
        (_, _, true, false) => Some(D::North),
        (_, _, false, true) => Some(D::South),
        _ => None,
    };
    if let Some(dir) = dir {
        if !on_controls {
            let cursor = match dir {
                D::North | D::South => egui::CursorIcon::ResizeVertical,
                D::East | D::West => egui::CursorIcon::ResizeHorizontal,
                D::NorthWest | D::SouthEast => egui::CursorIcon::ResizeNwSe,
                _ => egui::CursorIcon::ResizeNeSw,
            };
            ctx.set_cursor_icon(cursor);
            if ctx.input(|i| i.pointer.primary_pressed()) {
                ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(dir));
            }
        }
    }
}

/// Statusleiste wie in Word: Modus und Seiten links, rechts Fokus, Ansichten, Zoom-Regler und Prozentwert.
/// Windows legt für den Schatten einen Rahmen um das Fenster und schiebt den Inhalt um einen
/// Bildpunkt nach unten (winit): Die untersten zwei sind verdeckt, die Statusleiste ist dafür höher.
const HIDDEN_BELOW: i8 = if cfg!(target_os = "windows") { 2 } else { 0 };

pub fn status_bar(app: &mut Mindfrei, root: &mut Ui) {
    let k = Tok::of(app.theme());
    egui::Panel::bottom("status_bar")
        .exact_size(26.0 + f32::from(HIDDEN_BELOW))
        .resizable(false)
        .show_separator_line(false)
        .frame(egui::Frame::NONE.fill(k.window).inner_margin(egui::Margin { left: 12, right: 12, top: 0, bottom: HIDDEN_BELOW }))
        .show(root, |ui| {
            let text = |ui: &mut Ui, s: String| {
                ui.add(egui::Label::new(RichText::new(s).size(12.5).color(k.dim)).selectable(false));
            };
            // unter allem anderen: Ein Rechtsklick auf eine freie Stelle öffnet das Menü.
            // Kein Halt für den Tabulator, dort wäre nichts zu sehen und nichts zu tun
            let bar = ui.interact(ui.max_rect(), egui::Id::unique("pj_status_bar"), Sense::CLICK);
            app.status_menu(&bar);
            let shown = app.beh.status;
            ui.horizontal_centered(|ui| {
                // schmales Fenster: bei Makro-Aufnahme und Nachverfolgung brauchen die Seiten den Platz
                if shown.mode && ((app.s.recorder.is_none() && !app.s.map.tracking()) || ui.available_width() > 860.0) {
                    text(ui, crate::i18n::tr(if app.edit.is_some() { "Bearbeiten" } else { "Bereit" }).into());
                    ui.add_space(12.0);
                }
                app.macro_status(ui, &k);
                // im schmalen Fenster nur als Symbol
                if ui.available_width() > 860.0 {
                    app.track_status(ui, &k);
                } else if app.s.map.tracking() && status_button(ui, &k, Icon::TrackChanges, None, true).tip(crate::i18n::tr("Nachverfolgung ausschalten")).clicked() {
                    app.run("track.set");
                }
                app.dev_status(ui, &k);
                if app.news.unseen > 0 {
                    let n = crate::i18n::trf("{} neu von anderen", &[&app.news.unseen]);
                    let label = (ui.available_width() > 860.0).then_some(n.as_str());
                    if status_button(ui, &k, Icon::OthersChanges, label, false).tip(crate::i18n::tr("Zeigen, was andere geändert haben")).clicked() {
                        app.run("review.others");
                    }
                    ui.add_space(8.0);
                }
                app.people_status(ui, &k);
                if app.others_wait() {
                    let label = (ui.available_width() > 860.0).then_some("AutoSpeichern ist aus");
                    if status_button(ui, &k, Icon::Save, label, false).tip(crate::i18n::tr("Die anderen sehen Ihre Änderungen erst, wenn Sie speichern. Klicken schaltet AutoSpeichern ein.")).clicked() {
                        app.run("file.autosave");
                    }
                    ui.add_space(8.0);
                }
                // Platz für die Schaltflächen rechts, im letzten Bild gemessen
                let right_id = egui::Id::unique("pj_status_right");
                let right = ui.ctx().data(|d| d.get_temp::<f32>(right_id)).unwrap_or(460.0) + 30.0;
                // viele Seiten: die Reiter rollen wie die Blätter in Excel
                ui.style_mut().always_scroll_the_only_direction = true;
                egui::ScrollArea::horizontal()
                    .id_salt("pj_page_tabs")
                    .max_width((ui.available_width() - right).max(70.0))
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                    .follow(ui, |ui| app.page_tabs(ui, &k));
                let room = ui.available_width() - right - 14.0;
                if !app.status.is_empty() && room > 60.0 {
                    ui.add_space(14.0);
                    let s = crate::app::keys(&crate::i18n::tr_dyn(&app.status));
                    ui.scope(|ui| {
                        ui.set_max_width(room);
                        ui.add(egui::Label::new(RichText::new(s).size(12.5).color(k.dim)).selectable(false).truncate());
                    });
                }
                let left_end = ui.min_rect().right();
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if shown.zoom {
                        zoom_tools(app, ui, &k);
                        ui.add_space(10.0);
                    }
                    // wie Drucklayout, Weblayout, Gliederung und Entwurf in Word: die Ansichten
                    for (icon, tip, view, cmd) in [
                        (Icon::Kanban, "Kanban", View::Kanban, "view.kanban"),
                        (Icon::Brainstorm, "Brainstorming", View::Brainstorm, "view.brainstorm"),
                        (Icon::Gantt, "Gantt", View::Gantt, "view.gantt"),
                        (Icon::Outline, "Gliederung", View::Outline, "view.outline"),
                        (Icon::LayoutMind, "Mindmap", View::Map, "view.map"),
                    ]
                    .into_iter()
                    .filter(|_| shown.views)
                    {
                        if status_button(ui, &k, icon, None, app.view == view).tip_icon(crate::i18n::tr(tip)).clicked() {
                            app.run(cmd);
                        }
                    }
                    ui.add_space(8.0);
                    if shown.focus && status_button(ui, &k, Icon::Focus, Some("Fokus"), app.view_root.is_some()).tip(crate::i18n::tr("Nur den ausgewählten Teilbaum zeigen")).clicked() {
                        app.run("view.focus");
                    }
                    let used = ui.max_rect().right() - ui.min_rect().left();
                    ui.ctx().data_mut(|d| d.insert_temp(right_id, used));
                    ui.add_space(16.0);
                    let parts = app.status_parts();
                    for (p, click) in parts.into_iter().rev() {
                        // schmales Fenster: die Angaben weichen den Schaltflächen
                        let w = ui.painter().layout_no_wrap(p.clone(), FontId::proportional(12.5), k.dim).size().x;
                        if ui.min_rect().left() - w - 30.0 < left_end {
                            break;
                        }
                        match click {
                            Some(c) => app.status_click(ui, p, c),
                            None => text(ui, p),
                        }
                        ui.add_space(10.0);
                    }
                });
            });
        });
}

/// Schaltfläche der Statusleiste: Symbol, auf Wunsch mit Beschriftung.
fn status_button(ui: &mut Ui, k: &Tok, icon: Icon, label: Option<&str>, on: bool) -> egui::Response {
    let g = label.map(|l| ui.painter().layout_no_wrap(crate::i18n::tr(l).into(), FontId::proportional(12.5), k.dim));
    let (r, resp) = ui.allocate_exact_size(vec2(26.0 + g.as_ref().map_or(0.0, |g| g.size().x + 6.0), 20.0), Sense::click());
    if on || resp.hovered() {
        ui.painter().rect_filled(r, 3.0, if on { k.pressed } else { k.hover });
    }
    icons::paint(ui.painter(), Rect::from_center_size(pos2(r.left() + 13.0, r.center().y), vec2(18.0, 18.0)), icon, k.dim, k.dim);
    if let Some(g) = g {
        ui.painter().galley(pos2(r.left() + 25.0, r.center().y - g.size().y / 2.0), g, k.dim);
    }
    resp
}

/// Zoom rechts in der Statusleiste: −, Regler, + und Prozentwert (von rechts nach links gebaut).
/// Ohne Zoom in der gezeigten Ansicht grau, wie in Word.
fn zoom_tools(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let now = app.view_zoom();
    ui.gated(app.gate("view.zoomIn"), "Zoom", |ui| {
        let zoom = (now.unwrap_or(1.0) * 100.0).round();
        let zl = ui.add(egui::Label::new(RichText::new(format!("{zoom:.0}%")).size(12.5).color(k.dim)).sense(Sense::click()));
        if zl.tip(crate::i18n::tr("Zoom: feste Stufen, ganze Map, Auswahl oder eigener Wert")).clicked() {
            // wie in Word: die Prozentzahl öffnet das Fenster Zoom
            app.run("dialog.zoom");
        }
        ui.add_space(4.0);
        if icon_button(ui, k, Icon::Plus, k.dim, "Vergrößern", vec2(18.0, 18.0)).clicked() {
            app.step_view_zoom(true);
        }
        let mut z = zoom;
        let r = app.zoom_range();
        ui.spacing_mut().slider_width = 110.0;
        let slider = crate::app::syslook::Slider::new(&mut z, r.start() * 100.0..=r.end() * 100.0).show_value(false).logarithmic(true);
        if ui.add(slider).means(|| format!("{} „{}“", crate::i18n::tr("Regler"), crate::i18n::tr("Zoom"))).accessible_name(crate::i18n::tr("Zoom")).changed() {
            app.set_view_zoom(z / 100.0);
        }
        if icon_button(ui, k, Icon::Minus, k.dim, "Verkleinern", vec2(18.0, 18.0)).clicked() {
            app.step_view_zoom(false);
        }
    });
}
