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

/// Statusleiste wie in GridCraft: Modus links, rechts Anordnungen, Zoom-Regler und Prozentwert.
pub fn status_bar(app: &mut Mindfrei, root: &mut Ui) {
    let k = Tok::of(app.theme());
    egui::Panel::bottom("status_bar")
        .exact_size(26.0)
        .resizable(false)
        .show_separator_line(false)
        .frame(egui::Frame::NONE.fill(k.window).inner_margin(egui::Margin::symmetric(12, 0)))
        .show(root, |ui| {
            let text = |ui: &mut Ui, s: String| {
                ui.add(egui::Label::new(RichText::new(s).size(12.5).color(k.dim)).selectable(false));
            };
            ui.horizontal_centered(|ui| {
                let mode = if app.edit.is_some() { "Bearbeiten" } else { "Bereit" };
                text(ui, crate::i18n::tr(mode).into());
                ui.add_space(12.0);
                app.page_tabs(ui, &k);
                if !app.status.is_empty() {
                    ui.add_space(14.0);
                    text(ui, crate::app::keys(&crate::i18n::tr_dyn(&app.status)));
                }
                app.macro_status(ui, &k);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let zoom = (app.zoom * 100.0).round();
                    let zl = ui.add(egui::Label::new(RichText::new(format!("{zoom:.0}%")).size(12.5).color(k.dim)).sense(Sense::click()));
                    if zl.tip(crate::i18n::tr("Zoom: feste Stufen, ganze Map, Auswahl oder eigener Wert")).clicked() {
                        // wie in Word: die Prozentzahl öffnet das Fenster Zoom
                        app.run("dialog.zoom");
                    }
                    ui.add_space(4.0);
                    if icon_button(ui, &k, Icon::Plus, k.dim, "Vergrößern", vec2(18.0, 18.0)).clicked() {
                        app.zoom = ((zoom / 10.0).floor() * 10.0 + 10.0).min(400.0) / 100.0;
                    }
                    let mut z = zoom;
                    ui.spacing_mut().slider_width = 110.0;
                    if ui.add(crate::app::syslook::Slider::new(&mut z, 15.0..=400.0).show_value(false).logarithmic(true)).changed() {
                        app.zoom = z / 100.0;
                    }
                    if icon_button(ui, &k, Icon::Minus, k.dim, "Verkleinern", vec2(18.0, 18.0)).clicked() {
                        app.zoom = ((zoom / 10.0).ceil() * 10.0 - 10.0).max(15.0) / 100.0;
                    }
                    ui.add_space(10.0);
                    for (icon, tip, kind) in [
                        (Icon::LayoutOrg, "Organigramm", LayoutKind::OrgChart),
                        (Icon::LayoutLogic, "Logisches Diagramm", LayoutKind::Logic),
                        (Icon::LayoutMind, "Mindmap", LayoutKind::Mindmap),
                    ] {
                        let (r, resp) = ui.allocate_exact_size(vec2(26.0, 20.0), Sense::click());
                        if app.s.map.style.layout == kind {
                            ui.painter().rect_filled(r, 3.0, k.pressed);
                        } else if resp.hovered() {
                            ui.painter().rect_filled(r, 3.0, k.hover);
                        }
                        icons::paint(ui.painter(), Rect::from_center_size(r.center(), vec2(18.0, 18.0)), icon, k.dim, k.dim);
                        if resp.tip_icon(crate::i18n::tr(tip)).clicked() && app.s.map.style.layout != kind {
                            app.set_layout(kind);
                        }
                    }
                    ui.add_space(16.0);
                    let id = app.s.sel;
                    let d = app.s.map.depth(id);
                    let n = &app.s.map.nodes[id];
                    use crate::i18n::trf;
                    let mut parts = vec![trf("Ebene: {}", &[&d]), trf("Unterpunkte: {}", &[&n.children.len()]), trf("Punkte: {}", &[&app.s.map.count()])];
                    if !app.hits.is_empty() {
                        parts.insert(0, trf("Treffer: {}", &[&app.hits.len()]));
                    }
                    for p in parts.into_iter().rev() {
                        text(ui, p);
                        ui.add_space(10.0);
                    }
                });
            });
        });
}
