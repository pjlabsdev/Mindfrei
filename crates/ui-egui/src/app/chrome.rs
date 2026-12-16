//! Fensterrahmen: Titelleiste mit Schnellzugriff, eigene Fensterknöpfe, Statusleiste und
//! Befehlssuche. Übernommen und angepasst aus GridCraft
//! (github.com/storytold/gridcraft, `ribbon/title_bar.rs` und `tabs.rs`, MIT/Apache-2.0).

use super::icons::{self, Icon};
use super::ribbon::Tok;
use super::*;
use egui::{Align, Layout, RichText, Ui};

const MAC: bool = cfg!(target_os = "macos");
/// Höhe der eigenen Titelleiste auf macOS. Seit macOS 26 sind die Ampel-Knöpfe größer und
/// weiter auseinander (14 pt Knopf, 23 pt Abstand, erster Knopf um 20 pt vom Rand); die Leiste
/// ist deshalb so hoch wie eine Fenster-Werkzeugleiste.
pub const MAC_TITLE_BAR: f32 = 38.0;
/// Bereich der Ampel-Knöpfe (rechter Rand des grünen Knopfs auf macOS 26 bei etwa 73 pt) plus Abstand.
/// Ältere macOS-Versionen brauchen weniger, der Abstand ist dort nur etwas größer.
const MAC_LIGHTS_END: f32 = 76.0;
const MAC_CONTENT_LEFT: f32 = MAC_LIGHTS_END + 16.0;
const TITLE_LEFT_PAD: f32 = if MAC { MAC_CONTENT_LEFT } else { 10.0 };
const TITLE_BAR_H: f32 = if MAC { MAC_TITLE_BAR } else { 40.0 };
/// Höhe der Knöpfe in der Titelleiste
const CH: f32 = 30.0;
/// Breite eines Symbolknopfs in der Titelleiste
const CW: f32 = 32.0;
/// Symbolgröße in der Titelleiste
const ICON: f32 = 19.0;
pub const CONTROL_W: f32 = 46.0;
const RESIZE_BAND: f32 = 5.0;
const TITLE_GAP: f32 = 12.0;

/// Eigene Fensterknöpfe gibt es auf Windows und Linux (Fenster ohne Systemrahmen).
pub const WINDOW_CONTROLS: bool = cfg!(not(any(target_os = "macos", target_arch = "wasm32")));

fn icon_button(ui: &mut Ui, k: &Tok, icon: Icon, color: Color32, tip: &str, size: Vec2) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(size, Sense::click());
    super::ribbon::paint_fill(ui, r, 4.0, &resp, k, false, true);
    let s = (size.x.min(size.y) - 10.0).clamp(10.0, ICON);
    icons::paint(ui.painter(), Rect::from_center_size(r.center(), vec2(s, s)), icon, color, k.accent);
    resp.on_hover_text(tip)
}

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
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = 3.0;
                ui.add_space(TITLE_LEFT_PAD);
                // AutoSave
                ui.label(RichText::new(crate::i18n::tr("AutoSpeichern")).size(13.5).color(k.dim));
                ui.add_space(3.0);
                let on = app.autosave;
                let (r, resp) = ui.allocate_exact_size(vec2(36.0, 20.0), Sense::click());
                ui.painter().rect_filled(r, 10.0, if on { k.accent } else { Color32::TRANSPARENT });
                ui.painter().rect_stroke(r, 10.0, Stroke::new(1.2, if on { k.accent } else { k.dim }), StrokeKind::Inside);
                let knob = if on { pos2(r.right() - 10.0, r.center().y) } else { pos2(r.left() + 10.0, r.center().y) };
                ui.painter().circle_filled(knob, 6.5, if on { k.on_accent } else { k.dim });
                if resp.on_hover_text(crate::i18n::tr("AutoSpeichern: nach jeder Änderung speichern (Mindmaps mit Datei)")).clicked() {
                    app.autosave = !app.autosave;
                    app.status = if app.autosave { "AutoSpeichern ist an".into() } else { "AutoSpeichern ist aus".into() };
                }
                ui.add_space(10.0);
                if icon_button(ui, &k, Icon::Home, k.dim, "Start", vec2(CW, CH)).clicked() {
                    app.commit_edit();
                    app.backstage = Some(super::backstage::Page::Home);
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
                        if ui.button(format!("{l} rückgängig")).clicked() {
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
                let left_end = ui.min_rect().right();
                let right = ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if WINDOW_CONTROLS {
                        ui.add_space(3.0 * CONTROL_W);
                    }
                    ui.add_space(8.0);
                    if icon_button(ui, &k, Icon::Command, k.dim, "Befehle suchen (Alt+Q)", vec2(CW, CH)).clicked() {
                        app.palette = Some(String::new());
                    }
                    let share = small_text_button(ui, &k, Icon::Share, crate::i18n::tr("Teilen"), crate::i18n::tr("Teilen: exportieren oder eine Kopie speichern"));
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
                    let dark = app.theme().dark;
                    let theme = icon_button(ui, &k, Icon::Moon, k.dim, "Dunkelmodus der Oberfläche (Rechtsklick: Oberfläche und Arbeitsfläche getrennt einstellen)", vec2(CW, CH));
                    if theme.clicked() {
                        app.run("view.darkMode");
                    }
                    let _ = dark;
                    theme.context_menu(|ui| {
                        for (mode, label) in [(UiMode::System, "Wie das System"), (UiMode::Light, "Hell"), (UiMode::Dark, "Dunkel")] {
                            if ui.radio(app.ui_mode == mode, crate::i18n::tr(label)).clicked() {
                                app.ui_mode = mode;
                                ui.close();
                            }
                        }
                        ui.separator();
                        ui.label(RichText::new(crate::i18n::tr("Arbeitsfläche (Papier)")).small().color(k.dim));
                        for (mode, label) in [(CanvasMode::Light, "Papier hell"), (CanvasMode::Dark, "Papier dunkel"), (CanvasMode::FollowUi, "Wie die Oberfläche")] {
                            if ui.radio(app.canvas_mode == mode, crate::i18n::tr(label)).clicked() {
                                app.canvas_mode = mode;
                                ui.close();
                            }
                        }
                    });
                    ui.min_rect().left()
                });
                let title = app.title_text();
                let max_w = title_max_width(rect.center().x, left_end, right.inner);
                paint_title(ui, rect.center(), &title, app.s.dirty, max_w, k.text);
            });
        });
}

fn small_text_button(ui: &mut Ui, k: &Tok, icon: Icon, label: &str, tip: &str) -> egui::Response {
    let font = FontId::proportional(13.5);
    let tw = ui.painter().layout_no_wrap(label.to_string(), font.clone(), k.text).size().x;
    let (r, resp) = ui.allocate_exact_size(vec2(tw + 50.0, CH), Sense::click());
    super::ribbon::paint_fill(ui, r, 5.0, &resp, k, false, true);
    icons::paint(ui.painter(), Rect::from_center_size(pos2(r.left() + 15.0, r.center().y), vec2(ICON - 1.0, ICON - 1.0)), icon, k.text, k.accent);
    ui.painter().text(pos2(r.left() + 29.0, r.center().y), Align2::LEFT_CENTER, label, font, k.text);
    icons::paint(ui.painter(), Rect::from_center_size(pos2(r.right() - 9.0, r.center().y + 1.0), vec2(11.0, 11.0)), Icon::Chevron, k.dim, k.dim);
    resp.on_hover_text(tip)
}

fn title_max_width(center_x: f32, left_end: f32, right_start: f32) -> f32 {
    let half = (center_x - left_end).min(right_start - center_x) - TITLE_GAP;
    (2.0 * half).max(0.0)
}

fn paint_title(ui: &Ui, center: Pos2, title: &str, dirty: bool, max_w: f32, color: Color32) {
    let font = FontId::new(14.0, family(true));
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
    let controls = Rect::from_min_size(pos2(screen.max.x - 3.0 * CONTROL_W, screen.min.y), vec2(3.0 * CONTROL_W, TITLE_BAR_H));
    egui::Area::new(egui::Id::unique("pj_window_controls")).order(egui::Order::Foreground).fixed_pos(controls.min).show(ctx, |ui| {
        ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
        ui.horizontal(|ui| {
            for kind in ["minimize", "maximize", "close"] {
                let (r, resp) = ui.allocate_exact_size(vec2(CONTROL_W, TITLE_BAR_H), Sense::click());
                let label = match kind {
                    "minimize" => "Minimieren",
                    "maximize" if maximized => "Verkleinern",
                    "maximize" => "Maximieren",
                    _ => "Schließen",
                };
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
                if resp.on_hover_text(label).clicked() {
                    match kind {
                        "minimize" => ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true)),
                        "maximize" => ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized)),
                        _ => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
                    }
                }
            }
        });
    });
    if maximized {
        return;
    }
    let Some(pos) = ctx.input(|i| i.pointer.hover_pos()) else { return };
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
        if !controls.contains(pos) {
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
                text(ui, mode.into());
                ui.add_space(12.0);
                app.page_tabs(ui, &k);
                if !app.status.is_empty() {
                    ui.add_space(14.0);
                    text(ui, app.status.clone());
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let zoom = (app.zoom * 100.0).round();
                    let zl = ui.add(egui::Label::new(RichText::new(format!("{zoom:.0}%")).size(12.5).color(k.dim)).sense(Sense::click()));
                    if zl.on_hover_text(crate::i18n::tr("Auf 100 % setzen")).clicked() {
                        app.zoom = 1.0;
                        app.center_on = Some(app.s.sel);
                    }
                    ui.add_space(4.0);
                    if icon_button(ui, &k, Icon::Plus, k.dim, "Vergrößern", vec2(18.0, 18.0)).clicked() {
                        app.zoom = ((zoom / 10.0).floor() * 10.0 + 10.0).min(400.0) / 100.0;
                    }
                    let mut z = zoom;
                    ui.spacing_mut().slider_width = 110.0;
                    if ui.add(egui::Slider::new(&mut z, 15.0..=400.0).show_value(false).logarithmic(true)).changed() {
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
                        icons::paint(ui.painter(), Rect::from_center_size(r.center(), vec2(14.0, 14.0)), icon, k.dim, k.dim);
                        if resp.on_hover_text(tip).clicked() && app.s.map.style.layout != kind {
                            app.set_layout(kind);
                        }
                    }
                    ui.add_space(16.0);
                    let id = app.s.sel;
                    let d = app.s.map.depth(id);
                    let n = &app.s.map.nodes[id];
                    let mut parts = vec![format!("Ebene: {d}"), format!("Unterpunkte: {}", n.children.len()), format!("Punkte: {}", app.s.map.count())];
                    if !app.hits.is_empty() {
                        parts.insert(0, format!("Treffer: {}", app.hits.len()));
                    }
                    for p in parts.into_iter().rev() {
                        text(ui, p);
                        ui.add_space(10.0);
                    }
                });
            });
        });
}

// ---------- Befehlssuche ----------

/// Alle Befehle mit Namen, für die Befehlssuche (Alt+Q).
pub const COMMANDS: &[(&str, &str)] = &[
    ("Unterpunkt anlegen", "node.child"),
    ("Nachbarpunkt anlegen", "node.sibling"),
    ("Hauptast anlegen", "node.main"),
    ("Text bearbeiten", "node.edit"),
    ("Punkt löschen", "node.delete"),
    ("Nach oben verschieben", "node.up"),
    ("Nach unten verschieben", "node.down"),
    ("Eine Ebene tiefer", "node.indent"),
    ("Eine Ebene höher", "node.outdent"),
    ("Zum zentralen Thema", "node.home"),
    ("Ein- oder ausklappen", "node.fold"),
    ("Fett", "node.bold"),
    ("Notiz bearbeiten", "node.note"),
    ("Link bearbeiten", "node.link"),
    ("Kopieren", "edit.copy"),
    ("Ausschneiden", "edit.cut"),
    ("Einfügen", "edit.paste"),
    ("Duplizieren", "edit.duplicate"),
    ("Rückgängig", "edit.undo"),
    ("Wiederholen", "edit.redo"),
    ("Anordnung: Mindmap", "layout.mindmap"),
    ("Anordnung: Logisches Diagramm", "layout.logic"),
    ("Anordnung: Organigramm", "layout.org"),
    ("Design: Klassisch", "design.Klassisch"),
    ("Design: Modern", "design.Modern"),
    ("Design: Ozean", "design.Ozean"),
    ("Design: Wald", "design.Wald"),
    ("Design: Sonnig", "design.Sonnig"),
    ("Design: Pastell", "design.Pastell"),
    ("Design: Business", "design.Business"),
    ("Design: Minimal", "design.Minimal"),
    ("Design: Nacht", "design.Nacht"),
    ("Design: Graphit", "design.Graphit"),
    ("Design: Neon", "design.Neon"),
    ("Design: Mitternacht", "design.Mitternacht"),
    ("Dunkelmodus umschalten", "view.darkMode"),
    ("Oberfläche hell", "view.uiLight"),
    ("Oberfläche dunkel", "view.uiDark"),
    ("Oberfläche wie das System", "view.uiSystem"),
    ("Arbeitsfläche hell/dunkel umschalten", "view.paperToggle"),
    ("Papierformat: unbegrenzt", "paper.none"),
    ("Papierformat: DIN A4", "paper.A4"),
    ("Papierformat: DIN A3", "paper.A3"),
    ("Papierformat: DIN A5", "paper.A5"),
    ("Papierformat: US Letter", "paper.Letter"),
    ("Papierformat: US Legal", "paper.Legal"),
    ("Papier hochkant", "paper.portrait"),
    ("Papier quer", "paper.landscape"),
    ("Papier hoch/quer automatisch", "paper.auto"),
    ("Arbeitsfläche hell (Druckansicht)", "view.paperLight"),
    ("Arbeitsfläche dunkel", "view.paperDark"),
    ("Arbeitsfläche wie die Oberfläche", "view.paperUi"),
    ("Einpassen", "view.fit"),
    ("Vergrößern", "view.zoomIn"),
    ("Verkleinern", "view.zoomOut"),
    ("Zoom 100 %", "view.zoom100"),
    ("Alles einklappen", "view.collapseAll"),
    ("Alles ausklappen", "view.expandAll"),
    ("Eigenschaften ein/aus", "view.panel"),
    ("Menüband minimieren/anzeigen", "view.ribbon"),
    ("Suchen", "find"),
    ("Nächster Treffer", "find.next"),
    ("Neue Mindmap", "file.new"),
    ("Öffnen", "file.open"),
    ("Speichern", "file.save"),
    ("Speichern unter", "file.saveAs"),
    ("Exportieren als Markdown", "file.export.md"),
    ("Exportieren als OPML", "file.export.opml"),
    ("Exportieren als SVG", "file.export.svg"),
    ("Exportieren als PNG", "file.export.png"),
    ("Exportieren als PDF", "file.export.pdf"),
    ("Exportieren als HTML", "file.export.html"),
    ("Importieren (OPML, Markdown, XMind)", "file.import"),
    ("Freies Thema einfügen", "node.floating"),
    ("Nach Updates suchen", "help.update"),
    ("Einstellungen", "file.options"),
    ("Alles auswählen", "edit.selectAll"),
    ("Thema davor einfügen", "node.before"),
    ("Elternthema einfügen", "node.parent"),
    ("Beziehung zeichnen", "arrow.start"),
    ("Umrandung ein/aus", "node.boundary"),
    ("Zusammenfassung ein/aus", "node.summary"),
    ("Aufgabe bearbeiten", "node.taskEdit"),
    ("Tags bearbeiten", "node.tagsEdit"),
    ("Anordnung: Rechts", "layout.right"),
    ("Anordnung: Links", "layout.left"),
    ("Anordnung: Baum", "layout.tree"),
    ("Anordnung: Zeitachse", "layout.timeline"),
    ("Anordnung: Fischgräte", "layout.fishbone"),
    ("Ansicht: Gliederung", "view.outline"),
    ("Ansicht: Mindmap", "view.map"),
    ("Ansicht: Gantt", "view.gantt"),
    ("Ansicht: Brainstorming", "view.brainstorm"),
    ("Ansicht: Kanban", "view.kanban"),
    ("Formel einfügen", "node.formulaEdit"),
    ("Tabelle einfügen", "node.tableEdit"),
    ("Bilder einbetten", "file.embedImages"),
    ("Neue Seite", "page.add"),
    ("Nächste Seite", "page.next"),
    ("Vorige Seite", "page.prev"),
    ("Seite löschen", "page.delete"),
    ("Präsentation starten", "view.present"),
    ("Fokus auf Teilbaum", "view.focus"),
    ("Suchen und Ersetzen", "find.replace"),
    ("Nummerierung ein/aus", "style.numbering"),
    ("Bild einfügen", "node.imagePick"),
    ("Kommentar schreiben", "node.commentEdit"),
    ("Callout ein/aus", "node.callout"),
    ("Link zu Punkt", "node.linkPick"),
    ("Format übertragen", "format.painter"),
    ("Kursiv", "node.italic"),
    ("Schrift größer", "font.bigger"),
    ("Schrift kleiner", "font.smaller"),
    ("Übersichtskarte / Minimap", "view.minimap"),
    ("Zen-Modus (F11)", "view.zen"),
    ("Auswahl zeigen", "view.selection"),
    ("Raster ein/aus", "style.grid"),
    ("Abstand kompakt", "style.spacing.0.7"),
    ("Abstand normal", "style.spacing.1"),
    ("Abstand weit", "style.spacing.1.4"),
    ("Drucken", "file.print"),
    ("Exportieren als Word", "file.export.docx"),
    ("Exportieren als Excel", "file.export.xlsx"),
    ("Exportieren als PowerPoint", "file.export.pptx"),
    ("Exportieren als XMind", "file.export.xmind"),
    ("Exportieren als MindManager", "file.export.mmap"),
    ("Exportieren als JPG", "file.export.jpg"),
    ("AutoSpeichern ein/aus", "file.autosave"),
    ("Datei-Ansicht (Backstage)", "file.backstage"),
    ("Tastenkürzel anzeigen", "help.keys"),
    ("Über Mindfrei", "help.about"),
];

pub fn palette(app: &mut Mindfrei, ctx: &egui::Context) {
    let Some(mut query) = app.palette.take() else { return };
    let k = Tok::of(app.theme());
    let mut run: Option<&'static str> = None;
    let mut close = ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
    let screen = ctx.content_rect();
    egui::Area::new(egui::Id::unique("pj_palette"))
        .order(egui::Order::Foreground)
        .fixed_pos(pos2(screen.center().x - 260.0, screen.top() + 70.0))
        .show(ctx, |ui| {
            egui::Frame::popup(ui.style()).fill(k.menu_bg).corner_radius(8).inner_margin(10).show(ui, |ui| {
                ui.set_width(520.0);
                let r = ui.add(egui::TextEdit::singleline(&mut query).hint_text(crate::i18n::tr("Befehl suchen …")).desired_width(f32::INFINITY).margin(vec2(8.0, 6.0)));
                if r.lost_focus() && !ui.input(|i| i.key_pressed(Key::Enter)) {
                    close = true;
                } else {
                    r.request_focus();
                }
                let q = query.to_lowercase();
                let hits: Vec<&(&str, &str)> = COMMANDS.iter().filter(|(l, _)| q.split_whitespace().all(|w| l.to_lowercase().contains(w))).take(12).collect();
                ui.add_space(6.0);
                if hits.is_empty() {
                    ui.label(RichText::new(crate::i18n::tr("Kein passender Befehl")).color(k.dim));
                }
                for (i, (label, id)) in hits.iter().enumerate() {
                    let (rr, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::click());
                    if resp.hovered() || i == 0 {
                        ui.painter().rect_filled(rr, 4.0, if i == 0 { k.accent_soft } else { k.hover });
                    }
                    ui.painter().text(pos2(rr.left() + 10.0, rr.center().y), Align2::LEFT_CENTER, crate::i18n::tr(label), FontId::proportional(13.5), k.text);
                    if resp.clicked() {
                        run = Some(id);
                    }
                }
                if ui.input(|i| i.key_pressed(Key::Enter)) {
                    run = hits.first().map(|(_, id)| *id);
                }
            });
        });
    if ctx.input(|i| i.pointer.any_click()) && !ctx.is_pointer_over_egui() {
        close = true;
    }
    if let Some(id) = run {
        app.run(id);
        return;
    }
    if !close {
        app.palette = Some(query);
    }
}
