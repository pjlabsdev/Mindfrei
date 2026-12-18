//! Titelleiste mit Titel, Knöpfen und Platz für die Fensterknöpfe.

use crate::app::syslook::SysUi as _;
use super::*;

pub fn title_bar(app: &mut Mindfrei, root: &mut Ui) {
    let k = Tok::of(app.theme());
    egui::Panel::top("title_bar")
        .exact_size(TITLE_BAR_H)
        .resizable(false)
        .show_separator_line(false)
        .frame(egui::Frame::NONE.fill(k.window))
        .show(root, |ui| {
            let rect = ui.max_rect();
            let bg = ui.interact(rect, ui.scope_id().with("drag_title"), Sense::click_and_drag());
            if bg.drag_started() {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
            }
            if bg.double_clicked() {
                let max = ui.ctx().input(|i| i.viewport().maximized.unwrap_or(false));
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Maximized(!max));
            }
            let fullscreen = ui.ctx().input(|i| i.viewport().fullscreen.unwrap_or(false));
            let ins = insets(fullscreen);
            let autosave_label = crate::i18n::tr("AutoSpeichern");
            let share_label = crate::i18n::tr("Teilen");
            let text_w = |t: &str| ui.painter().layout_no_wrap(t.to_string(), FontId::proportional(13.5), k.text).size().x;
            let density = density_for(rect.width(), ins, text_w(autosave_label), text_w(share_label) + 50.0);
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = 3.0;
                ui.add_space(ins.left);
                if density == Density::Minimal {
                    if icon_button(ui, &k, Icon::Save, k.dim, &keys("Speichern (⌘S)"), vec2(CW, CH)).clicked() {
                        app.save(false);
                    }
                    let can_undo = !app.s.undo.is_empty();
                    let can_redo = !app.s.redo.is_empty();
                    if icon_button(ui, &k, Icon::Undo, if can_undo { k.dim } else { k.disabled }, &keys("Rückgängig (⌘Z)"), vec2(CW, CH)).clicked() && can_undo {
                        app.undo();
                    }
                    if icon_button(ui, &k, Icon::Redo, if can_redo { k.dim } else { k.disabled }, &keys("Wiederholen (⇧⌘Z)"), vec2(CW, CH)).clicked() && can_redo {
                        app.redo();
                    }
                    return title_right(app, ui, &k, rect, ins, density);
                }
                // AutoSave
                if density == Density::Full {
                    ui.label(RichText::new(autosave_label).size(13.5).color(k.dim));
                    ui.add_space(3.0);
                }
                let on = app.autosave;
                let (r, resp) = ui.allocate_exact_size(vec2(36.0, 20.0), Sense::click());
                ui.painter().rect_filled(r, 10.0, if on { k.accent } else { Color32::TRANSPARENT });
                ui.painter().rect_stroke(r, 10.0, Stroke::new(1.2, if on { k.accent } else { k.dim }), StrokeKind::Inside);
                let knob = if on { pos2(r.right() - 10.0, r.center().y) } else { pos2(r.left() + 10.0, r.center().y) };
                ui.painter().circle_filled(knob, 6.5, if on { k.on_accent } else { k.dim });
                if resp.on_hover_text(crate::i18n::tr("AutoSpeichern: nach jeder Änderung speichern (Mindmaps mit Datei)")).clicked() {
                    app.autosave = !app.autosave;
                    app.status = crate::i18n::tr(if app.autosave { "AutoSpeichern ist an" } else { "AutoSpeichern ist aus" }).into();
                }
                ui.add_space(10.0);
                if icon_button(ui, &k, Icon::Home, k.dim, "Start", vec2(CW, CH)).clicked() {
                    app.commit_edit();
                    app.backstage = Some(super::super::backstage::Page::Home);
                }
                if icon_button(ui, &k, Icon::Save, k.dim, &keys("Speichern (⌘S)"), vec2(CW, CH)).clicked() {
                    app.save(false);
                }
                let can_undo = !app.s.undo.is_empty();
                let can_redo = !app.s.redo.is_empty();
                if icon_button(ui, &k, Icon::Undo, if can_undo { k.dim } else { k.disabled }, &keys("Rückgängig (⌘Z)"), vec2(CW, CH)).clicked()
                    && can_undo
                {
                    app.undo();
                }
                let list = icon_button(ui, &k, Icon::Chevron, k.dim, "Rückgängig-Liste", vec2(18.0, CH));
                egui::Popup::menu(&list).show(|ui| {
                    if app.s.undo.is_empty() {
                        ui.label(crate::i18n::tr("Kann nicht rückgängig machen"));
                    }
                    let labels: Vec<String> = app.s.undo.iter().rev().take(20).map(|(l, _)| l.clone()).collect();
                    for (i, l) in labels.iter().enumerate() {
                        if ui.button(crate::i18n::trf("{} rückgängig", &[&crate::i18n::tr_dyn(l)])).clicked() {
                            for _ in 0..=i {
                                app.undo();
                            }
                        }
                    }
                });
                if icon_button(ui, &k, Icon::Redo, if can_redo { k.dim } else { k.disabled }, &keys("Wiederholen (⇧⌘Z)"), vec2(CW, CH)).clicked()
                    && can_redo
                {
                    app.redo();
                }
                let more = icon_button(ui, &k, Icon::More, k.dim, "Weitere Befehle", vec2(CW, CH));
                egui::Popup::menu(&more).show(|ui| {
                    for (label, id) in [
                        ("Neue Mindmap", "file.new"),
                        ("Öffnen …", "file.open"),
                        ("Speichern unter …", "file.saveAs"),
                        ("Alles einklappen", "view.collapseAll"),
                        ("Alles ausklappen", "view.expandAll"),
                        ("Einpassen", "view.fit"),
                        ("Importieren …", "file.import"),
                        ("Präsentation", "view.present"),
                    ] {
                        if ui.button(crate::i18n::tr(label)).clicked() {
                            app.run(id);
                        }
                    }
                });
                title_right(app, ui, &k, rect, ins, density);
            });
        });
}

/// Rechte Seite der Titelleiste (Befehlssuche, Teilen, Dunkelmodus) und der Titel in der Mitte.
pub(super) fn title_right(app: &mut Mindfrei, ui: &mut Ui, k: &Tok, rect: Rect, ins: Insets, density: Density) {
    let left_end = ui.min_rect().right();
    let right = ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        ui.add_space(ins.right);
        if icon_button(ui, k, Icon::Command, k.dim, "Befehle suchen (Alt+Q)", vec2(CW, CH)).clicked() {
            app.palette = Some(String::new());
        }
        let share = small_text_button(ui, k, Icon::Share, if density == Density::Full { crate::i18n::tr("Teilen") } else { "" }, crate::i18n::tr("Teilen: exportieren oder eine Kopie speichern"));
        egui::Popup::menu(&share).show(|ui| {
            for (label, id) in [
                ("Als Markdown exportieren (.md) …", "file.export.md"),
                ("Als OPML exportieren (.opml) …", "file.export.opml"),
                ("Als Bild exportieren (.png) …", "file.export.png"),
                ("Als PDF exportieren (.pdf) …", "file.export.pdf"),
                ("Als Webseite exportieren (.html) …", "file.export.html"),
                ("Als Grafik exportieren (.svg) …", "file.export.svg"),
                ("Kopie speichern (.mm) …", "file.saveAs"),
            ] {
                if ui.button(crate::i18n::tr(label)).clicked() {
                    app.run(id);
                }
            }
        });
        if density != Density::Minimal {
            let dark = app.theme().dark;
            let theme = icon_button(ui, k, Icon::Moon, k.dim, "Dunkelmodus der Oberfläche (Rechtsklick: Oberfläche und Arbeitsfläche getrennt einstellen)", vec2(CW, CH));
            if theme.clicked() {
                app.run("view.darkMode");
            }
            let _ = dark;
            theme.context_menu(|ui| {
                crate::app::syslook::menu_style(ui);
                for (mode, label) in [(UiMode::System, "Wie das System"), (UiMode::Light, "Hell"), (UiMode::Dark, "Dunkel")] {
                    if ui.sys_radio(app.ui_mode == mode, crate::i18n::tr(label)).clicked() {
                        app.ui_mode = mode;
                        ui.close();
                    }
                }
                ui.separator();
                ui.label(RichText::new(crate::i18n::tr("Arbeitsfläche (Papier)")).small().color(k.dim));
                for (mode, label) in [(CanvasMode::Light, "Papier hell"), (CanvasMode::Dark, "Papier dunkel"), (CanvasMode::FollowUi, "Wie die Oberfläche")] {
                    if ui.sys_radio(app.canvas_mode == mode, crate::i18n::tr(label)).clicked() {
                        app.canvas_mode = mode;
                        ui.close();
                    }
                }
            });
        }
        ui.min_rect().left()
    });
    let title = app.title_text();
    // mittig im Fenster, solange der Titel dort Platz hat, sonst mittig in der freien Lücke
    let gap = right.inner - left_end - 2.0 * TITLE_GAP;
    let centered = title_max_width(rect.center().x, left_end, right.inner);
    let font = FontId::new(14.0, draw::ui_bold());
    let need = ui.painter().layout_no_wrap(format!("{title} •"), font, k.text).size().x;
    let (center, max_w) = if centered >= need.min(gap) { (rect.center(), centered) } else { (pos2((left_end + right.inner) / 2.0, rect.center().y), gap) };
    if max_w >= 40.0 {
        paint_title(ui, center, &title, app.s.dirty, max_w, k.text);
    }
}

pub(super) fn small_text_button(ui: &mut Ui, k: &Tok, icon: Icon, label: &str, tip: &str) -> egui::Response {
    let font = FontId::proportional(13.5);
    let tw = ui.painter().layout_no_wrap(label.to_string(), font.clone(), k.text).size().x;
    let (r, resp) = ui.allocate_exact_size(vec2(tw + 50.0, CH), Sense::click());
    super::super::ribbon::paint_fill(ui, r, 5.0, &resp, k, false, true);
    icons::paint(ui.painter(), Rect::from_center_size(pos2(r.left() + 15.0, r.center().y), vec2(ICON - 1.0, ICON - 1.0)), icon, k.text, k.text);
    ui.painter().text(pos2(r.left() + 29.0, r.center().y), Align2::LEFT_CENTER, label, font, k.text);
    icons::paint(ui.painter(), Rect::from_center_size(pos2(r.right() - 9.0, r.center().y + 1.0), vec2(11.0, 11.0)), Icon::Chevron, k.dim, k.dim);
    resp.on_hover_text(tip)
}

pub(super) fn title_max_width(center_x: f32, left_end: f32, right_start: f32) -> f32 {
    let half = (center_x - left_end).min(right_start - center_x) - TITLE_GAP;
    (2.0 * half).max(0.0)
}

pub(super) fn paint_title(ui: &Ui, center: Pos2, title: &str, dirty: bool, max_w: f32, color: Color32) {
    let font = FontId::new(14.0, draw::ui_bold());
    let p = ui.painter();
    let dot = dirty.then(|| p.layout_no_wrap(" •".to_string(), font.clone(), color));
    let dot_w = dot.as_ref().map_or(0.0, |g| g.size().x);
    let mut job = egui::text::LayoutJob::simple_singleline(title.to_string(), font, color);
    job.wrap = egui::text::TextWrapping::truncate_at_width((max_w - dot_w).max(0.0));
    let galley = p.layout_job(job);
    let w = galley.size().x + dot_w;
    let left = center.x - w / 2.0;
    let top = center.y - galley.size().y / 2.0;
    let gw = galley.size().x;
    p.galley(pos2(left, top), galley, color);
    if let Some(d) = dot {
        p.galley(pos2(left + gw, top), d, color);
    }
}
