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
/// Rand links und rechts, wo kein Fensterknopf liegt
const EDGE_PAD: f32 = 10.0;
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

/// Ein Fensterknopf (Minimieren, Maximieren, Schließen).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Control {
    Minimize,
    Maximize,
    Close,
}

/// Wo die Fensterknöpfe des Systems bzw. die eigenen liegen.
#[derive(Clone, PartialEq, Debug)]
pub struct ControlLayout {
    /// Knöpfe am linken Rand, von links nach rechts
    pub left: Vec<Control>,
    /// Knöpfe am rechten Rand, von links nach rechts
    pub right: Vec<Control>,
}

impl ControlLayout {
    /// Windows und die meisten Linux-Oberflächen: rechts, Schließen ganz außen
    pub fn right_default() -> Self {
        Self { left: vec![], right: vec![Control::Minimize, Control::Maximize, Control::Close] }
    }

    /// Liest eine Knopf-Anordnung im Format von GNOME/GTK (`"close,minimize:maximize"`,
    /// `"appmenu:minimize,maximize,close"`): vor dem Doppelpunkt links, danach rechts.
    /// Unbekannte Namen (appmenu, icon, spacer) werden übergangen.
    pub fn parse(spec: &str) -> Option<Self> {
        let spec = spec.trim().trim_matches(|c| c == '\'' || c == '"');
        let (l, r) = spec.split_once(':')?;
        let side = |part: &str| -> Vec<Control> {
            part.split(',')
                .filter_map(|n| match n.trim() {
                    "minimize" => Some(Control::Minimize),
                    "maximize" => Some(Control::Maximize),
                    "close" => Some(Control::Close),
                    _ => None,
                })
                .collect()
        };
        let out = Self { left: side(l), right: side(r) };
        (!out.left.is_empty() || !out.right.is_empty()).then_some(out)
    }

    /// Anordnung dieses Systems; unter Linux aus den Einstellungen der Oberfläche
    /// (GNOME, Cinnamon, Budgie, MATE und alle, die die GTK-Einstellung setzen).
    pub fn system() -> Self {
        // eigene Vorgabe, z. B. MINDFREI_BUTTON_LAYOUT="close,minimize,maximize:" für Knöpfe links
        if let Some(l) = std::env::var("MINDFREI_BUTTON_LAYOUT").ok().and_then(|v| Self::parse(&v)) {
            return l;
        }
        #[cfg(all(unix, not(target_os = "macos"), not(target_arch = "wasm32")))]
        {
            for (schema, key) in [
                ("org.gnome.desktop.wm.preferences", "button-layout"),
                ("org.cinnamon.desktop.wm.preferences", "button-layout"),
                ("org.mate.Marco.general", "button-layout"),
            ] {
                if let Ok(out) = std::process::Command::new("gsettings").args(["get", schema, key]).output() {
                    if out.status.success() {
                        if let Some(l) = Self::parse(&String::from_utf8_lossy(&out.stdout)) {
                            return l;
                        }
                    }
                }
            }
        }
        Self::right_default()
    }
}

fn control_layout() -> &'static ControlLayout {
    static L: std::sync::OnceLock<ControlLayout> = std::sync::OnceLock::new();
    L.get_or_init(ControlLayout::system)
}

/// Freier Platz links und rechts in der Titelleiste, den die Fensterknöpfe belegen.
/// macOS: Ampel links (im Vollbild ausgeblendet). Windows/Linux: eigene Knöpfe an der Seite,
/// die das System vorgibt.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Insets {
    pub left: f32,
    pub right: f32,
}

pub fn insets(fullscreen: bool) -> Insets {
    insets_for(MAC, WINDOW_CONTROLS, control_layout(), fullscreen)
}

fn insets_for(mac: bool, own_controls: bool, layout: &ControlLayout, fullscreen: bool) -> Insets {
    if fullscreen {
        return Insets { left: EDGE_PAD, right: EDGE_PAD };
    }
    if mac {
        return Insets { left: MAC_CONTENT_LEFT, right: EDGE_PAD };
    }
    if !own_controls {
        return Insets { left: EDGE_PAD, right: EDGE_PAD };
    }
    let side = |n: usize| if n == 0 { EDGE_PAD } else { n as f32 * CONTROL_W + EDGE_PAD };
    Insets { left: side(layout.left.len()), right: side(layout.right.len()) }
}

/// Wie viel die Titelleiste zeigen kann, wenn das Fenster schmal wird: zuerst verschwinden die
/// Beschriftungen, dann die weniger wichtigen Knöpfe – nie überlagern sich Teile.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Density {
    /// alles mit Beschriftung
    Full,
    /// ohne Text bei AutoSpeichern und Teilen
    Compact,
    /// nur Speichern, Rückgängig, Wiederholen, Teilen und Befehlssuche
    Minimal,
}

/// Breite der Bedienelemente links und rechts je Stufe (ohne Ränder)
fn widths(d: Density, autosave_w: f32, share_w: f32) -> (f32, f32) {
    let toggle = 36.0 + 3.0;
    let buttons = |n: f32| n * (CW + 3.0);
    match d {
        Density::Full => (autosave_w + 6.0 + toggle + 10.0 + buttons(5.0) + 18.0, CW + share_w + CW + 3.0 * 3.0 + 8.0),
        Density::Compact => (toggle + 10.0 + buttons(5.0) + 18.0, CW + (CW + 14.0) + CW + 3.0 * 3.0 + 8.0),
        Density::Minimal => (buttons(3.0), CW + (CW + 14.0) + 3.0 * 2.0 + 8.0),
    }
}

/// Größte Stufe, bei der links und rechts samt Mindestplatz für den Titel passen
fn density_for(width: f32, ins: Insets, autosave_w: f32, share_w: f32) -> Density {
    const MIN_TITLE: f32 = 160.0;
    for d in [Density::Full, Density::Compact] {
        let (l, r) = widths(d, autosave_w, share_w);
        if ins.left + l + MIN_TITLE + r + ins.right <= width {
            return d;
        }
    }
    Density::Minimal
}

fn icon_button(ui: &mut Ui, k: &Tok, icon: Icon, color: Color32, tip: &str, size: Vec2) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(size, Sense::click());
    super::ribbon::paint_fill(ui, r, 4.0, &resp, k, false, true);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, crate::i18n::tr(tip)));
    let s = (size.x.min(size.y) - 10.0).clamp(10.0, ICON);
    icons::paint(ui.painter(), Rect::from_center_size(r.center(), vec2(s, s)), icon, color, k.accent);
    resp.on_hover_text(crate::i18n::tr(tip))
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
                let paused = app.recovery_file.is_some();
                let on = app.autosave && !paused;
                let (r, resp) = ui.allocate_exact_size(vec2(36.0, 20.0), Sense::click());
                ui.painter().rect_filled(r, 10.0, if on { k.accent } else { Color32::TRANSPARENT });
                ui.painter().rect_stroke(r, 10.0, Stroke::new(1.2, if on { k.accent } else { k.dim }), StrokeKind::Inside);
                let knob = if on { pos2(r.right() - 10.0, r.center().y) } else { pos2(r.left() + 10.0, r.center().y) };
                ui.painter().circle_filled(knob, 6.5, if on { k.on_accent } else { k.dim });
                let tip = if paused { "AutoSpeichern pausiert. Bitte die wiederhergestellte Map zuerst speichern." }
                    else { "AutoSpeichern: nach jeder Änderung speichern (Mindmaps mit Datei)" };
                resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Switch, !paused, on, crate::i18n::tr("AutoSpeichern")));
                if resp.on_hover_text(crate::i18n::tr(tip)).clicked() {
                    if paused {
                        app.status = crate::i18n::tr(tip).into();
                    } else {
                        app.run("file.autosave");
                        app.status = crate::i18n::tr(if app.autosave { "AutoSpeichern ist an" } else { "AutoSpeichern ist aus" }).into();
                    }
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
fn title_right(app: &mut Mindfrei, ui: &mut Ui, k: &Tok, rect: Rect, ins: Insets, density: Density) {
    let left_end = ui.min_rect().right();
    let wide = rect.width() >= 1100.0 && density == Density::Full;
    let right = ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        ui.add_space(ins.right);
        if !wide && icon_button(ui, k, Icon::Command, k.dim, "Befehle suchen (Alt+Q)", vec2(CW, CH)).clicked() {
            app.run("find.command");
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
        }
        ui.min_rect().left()
    });
    let title = app.title_text();
    let (mut center, width) = title_slot(rect.center(), left_end, right.inner);
    if wide && width >= 340.0 {
        let search_w = (width * 0.53).clamp(230.0, 360.0);
        let search = Rect::from_center_size(pos2(right.inner - TITLE_GAP - search_w / 2.0, center.y), vec2(search_w, CH));
        let resp = ui.interact(search, ui.scope_id().with("command_search"), Sense::click());
        let label = crate::i18n::tr("Befehle suchen (Alt+Q)");
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
        let active = resp.hovered() || resp.has_focus();
        ui.painter().rect_filled(search, 5.0, k.card);
        ui.painter().rect_stroke(search, 5.0, Stroke::new(1.0, if active { k.accent } else { k.input_border }), StrokeKind::Inside);
        icons::paint(ui.painter(), Rect::from_center_size(search.left_center() + vec2(17.0, 0.0), vec2(16.0, 16.0)), Icon::Command, k.dim, k.accent);
        ui.painter().text(search.left_center() + vec2(33.0, 0.0), Align2::LEFT_CENTER, label, FontId::proportional(13.0), k.dim);
        if resp.clicked() {
            app.run("find.command");
        }
        let w = (search.left() - left_end - 2.0 * TITLE_GAP).max(0.0);
        center.x = left_end + TITLE_GAP + w / 2.0;
        paint_title(ui, center, &title, app.s.dirty, w, k.text);
    } else {
        paint_title(ui, center, &title, app.s.dirty, width, k.text);
    }

}

fn small_text_button(ui: &mut Ui, k: &Tok, icon: Icon, label: &str, tip: &str) -> egui::Response {
    let font = FontId::proportional(13.5);
    let tw = ui.painter().layout_no_wrap(label.to_string(), font.clone(), k.text).size().x;
    let (r, resp) = ui.allocate_exact_size(vec2(tw + 50.0, CH), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    let fill = if resp.is_pointer_button_down_on() { k.accent.gamma_multiply(0.8) } else { k.accent };
    ui.painter().rect_filled(r, 5.0, fill);
    if resp.hovered() || resp.has_focus() {
        ui.painter().rect_stroke(r, 5.0, Stroke::new(1.5, k.text), StrokeKind::Inside);
    }
    icons::paint(ui.painter(), Rect::from_center_size(pos2(r.left() + 15.0, r.center().y), vec2(ICON - 1.0, ICON - 1.0)), icon, k.on_accent, k.on_accent);
    ui.painter().text(pos2(r.left() + 29.0, r.center().y), Align2::LEFT_CENTER, label, font, k.on_accent);
    icons::paint(ui.painter(), Rect::from_center_size(pos2(r.right() - 9.0, r.center().y + 1.0), vec2(11.0, 11.0)), Icon::Chevron, k.on_accent, k.on_accent);
    resp.on_hover_text(crate::i18n::tr(tip))
}

fn title_slot(mut center: Pos2, left_end: f32, right_start: f32) -> (Pos2, f32) {
    let width = (right_start - left_end - 2.0 * TITLE_GAP).max(0.0);
    center.x = (left_end + right_start) / 2.0;
    (center, width)
}

fn paint_title(ui: &Ui, center: Pos2, title: &str, dirty: bool, max_w: f32, color: Color32) {
    if max_w < 24.0 {
        return;
    }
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

fn window_buttons(ctx: &egui::Context, k: &Tok, id: egui::Id, controls: Rect, list: &[Control], maximized: bool) {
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
}

fn resize_edges(ctx: &egui::Context, screen: Rect, pos: Pos2, on_controls: bool) {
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
                let compact = ui.available_width() < 1040.0;
                ui.spacing_mut().item_spacing.x = if compact { 4.0 } else { 6.0 };
                text(ui, crate::i18n::tr(mode).into());
                ui.add_space(6.0);
                // Blättern und Hinzufügen bleiben außerhalb der scrollbaren Reiter.
                let pages = app.s.map.page_count();
                if pages > 1 {
                    for (dir, label, cmd) in [(-1.0, "Vorige Seite", "page.prev"), (1.0, "Nächste Seite", "page.next")] {
                        let (rect, resp) = ui.allocate_exact_size(vec2(21.0, 21.0), Sense::click());
                        let label = crate::i18n::tr(label);
                        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
                        super::ribbon::paint_fill(ui, rect, 4.0, &resp, &k, false, true);
                        let c = rect.center();
                        let chevron = vec![c + vec2(-2.0 * dir, -4.0), c + vec2(2.0 * dir, 0.0), c + vec2(-2.0 * dir, 4.0)];
                        ui.painter().add(egui::Shape::line(chevron, Stroke::new(1.5, k.text)));
                        if resp.on_hover_text(label).clicked() {
                            app.run(cmd);
                        }
                    }
                }
                let pages_w = (ui.available_width() * 0.3).clamp(135.0, 400.0);
                egui::ScrollArea::horizontal().id_salt("status_pages").max_width(pages_w)
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                    .show(ui, |ui| {
                        ui.horizontal_centered(|ui| app.page_tabs(ui, &k));
                    });
                let add = ui.add_enabled_ui(pages < 100, |ui| {
                    icon_button(ui, &k, Icon::Plus, if pages < 100 { k.accent } else { k.disabled }, "Neue Seite", vec2(22.0, 22.0))
                });
                if add.inner.clicked() {
                    app.run("page.add");
                }
                let status_w = (ui.available_width() - if compact { 340.0 } else { 650.0 }).max(0.0);
                if !app.status.is_empty() && status_w > 24.0 {
                    let mut job = egui::text::LayoutJob::simple_singleline(crate::i18n::tr_dyn(&app.status), FontId::proportional(12.5), k.dim);
                    job.wrap = egui::text::TextWrapping::truncate_at_width(status_w);
                    let g = ui.painter().layout_job(job);
                    let (r, resp) = ui.allocate_exact_size(g.size(), Sense::hover());
                    ui.painter().galley(r.min, g, k.dim);
                    resp.on_hover_text(crate::i18n::tr_dyn(&app.status));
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
                    ui.spacing_mut().slider_width = if compact { 76.0 } else { 110.0 };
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
                        let selected = app.s.map.style.layout == kind;
                        super::ribbon::paint_fill(ui, r, 3.0, &resp, &k, selected, true);
                        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, selected, tip));
                        icons::paint(ui.painter(), Rect::from_center_size(r.center(), vec2(14.0, 14.0)), icon, k.dim, k.dim);
                        if resp.on_hover_text(crate::i18n::tr(tip)).clicked() && app.s.map.style.layout != kind {
                            app.set_layout(kind);
                        }
                    }
                    if compact { return; }
                    ui.add_space(10.0);
                    let id = app.s.sel;
                    let d = app.s.map.depth(id);
                    let n = &app.s.map.nodes[id];
                    use crate::i18n::trf;
                    let mut parts = vec![trf("Ebene: {}", &[&d]), trf("Unterpunkte: {}", &[&n.children.len()]), trf("Punkte: {}", &[&app.s.map.count()])];
                    if !app.hits.is_empty() {
                        parts.insert(0, trf("Treffer: {}", &[&app.hits.len()]));
                    }
                    for p in parts.into_iter().rev() {
                        let w = ui.painter().layout_no_wrap(p.clone(), FontId::proportional(12.5), k.dim).size().x;
                        if ui.available_width() < w + 16.0 {
                            break;
                        }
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
    ("Kopfzeile: Titel · Datum · Seite", "paper.headerDefault"),
    ("Kopfzeile entfernen", "paper.headerNone"),
    ("Schriftkopf bearbeiten", "view.titleBlock"),
    ("Schriftkopf-Vorlage: Standard", "paper.tb.standard"),
    ("Schriftkopf-Vorlage: Kompakt", "paper.tb.compact"),
    ("Schriftkopf-Vorlage: Technisch", "paper.tb.technical"),
    ("Schriftkopf-Vorlage: Projekt", "paper.tb.project"),
    ("Schriftkopf-Vorlage: Nur Titel", "paper.tb.minimal"),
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
    ("Ganze Map größer", "font.allBigger"),
    ("Ganze Map kleiner", "font.allSmaller"),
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
    let search_id = egui::Id::unique("mindfrei_command_input");
    let was_open = ctx.read_response(search_id).is_some();
    let area = egui::Area::new(egui::Id::unique("pj_palette"))
        .order(egui::Order::Foreground)
        .fixed_pos(pos2(screen.center().x - 260.0, screen.top() + 70.0))
        .show(ctx, |ui| {
            egui::Frame::popup(ui.style()).fill(k.menu_bg).corner_radius(8).inner_margin(10).show(ui, |ui| {
                ui.set_width(520.0);
                ctx.memory_mut(|m| m.request_focus(search_id));
                let down = ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowDown));
                let up = ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowUp));
                let r = ui.add(egui::TextEdit::singleline(&mut query).id(search_id).hint_text(crate::i18n::tr("Befehl suchen …")).desired_width(f32::INFINITY).margin(vec2(8.0, 6.0)));
                r.request_focus();
                let q = query.to_lowercase();
                let hits: Vec<_> = COMMANDS.iter().filter(|(label, _)| {
                    let translated = crate::i18n::tr(label).to_lowercase();
                    let original = label.to_lowercase();
                    q.split_whitespace().all(|word| translated.contains(word) || original.contains(word))
                }).collect();
                if r.changed() {
                    app.palette_selection = 0;
                }
                let last = hits.len().saturating_sub(1);
                let selected = &mut app.palette_selection;
                *selected = (*selected + usize::from(down)).saturating_sub(usize::from(up)).min(last);
                ui.add_space(6.0);
                if hits.is_empty() {
                    ui.label(RichText::new(crate::i18n::tr("Kein passender Befehl")).color(k.dim));
                }
                egui::ScrollArea::vertical().max_height((screen.height() - 160.0).clamp(100.0, 408.0)).show(ui, |ui| {
                    for (i, (label, id)) in hits.iter().enumerate() {
                        let label = crate::i18n::tr(label);
                        let (rr, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::click());
                        let active = i == *selected;
                        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, active, label));
                        if active && (down || up || r.changed() || r.gained_focus()) {
                            resp.scroll_to_me(None);
                        }
                        if resp.hovered() || active {
                            ui.painter().rect_filled(rr, 4.0, if active { k.accent_soft } else { k.hover });
                        }
                        ui.painter().text(pos2(rr.left() + 10.0, rr.center().y), Align2::LEFT_CENTER, label, FontId::proportional(13.5), k.text);
                        if resp.clicked() {
                            run = Some(*id);
                        }
                    }
                });
                if ui.input(|i| i.key_pressed(Key::Enter)) {
                    run = hits.get(*selected).map(|(_, id)| *id);
                }
                if close || run.is_some() {
                    r.surrender_focus();
                }
            });
        });
    // Der Klick auf die öffnende Schaltfläche gehört noch nicht zum Popup.
    if was_open && area.response.clicked_elsewhere() {
        ctx.memory_mut(|m| m.surrender_focus(search_id));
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn title_uses_free_space_with_asymmetric_controls() {
        let (c, w) = title_slot(pos2(380.0, 19.0), 420.0, 590.0);
        assert!(w > 120.0);
        assert!(c.x - w / 2.0 >= 420.0 && c.x + w / 2.0 <= 590.0);
        assert_eq!(title_slot(c, 430.0, 440.0).1, 0.0);
    }

    #[test]
    fn command_search_from_file_menu_supports_keyboard() {
        let ctx = egui::Context::default();
        let mut app = Mindfrei::with_settings(&ctx, Settings::default());
        app.backstage = Some(super::super::backstage::Page::Home);
        app.run("find.command");
        assert!(app.backstage.is_none());
        let frame = |app: &mut Mindfrei, events| {
            let input = egui::RawInput { events, ..Default::default() };
            let mut out = ctx.run_ui(input, |_| palette(app, &ctx));
            out.textures_delta.clear();
        };
        let key = |key| egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE };
        frame(&mut app, vec![]);
        frame(&mut app, vec![key(Key::ArrowDown)]);
        assert_eq!(app.palette_selection, 1);
        frame(&mut app, vec![egui::Event::Text("Menüband".into())]);
        assert_eq!(app.palette_selection, 0);
        frame(&mut app, vec![key(Key::Enter)]);
        assert!(app.palette.is_none());
        assert!(app.ribbon_collapsed);
    }

    #[test]
    fn knopf_anordnung_lesen() {
        let l = ControlLayout::parse("'appmenu:minimize,maximize,close'\n").unwrap();
        assert!(l.left.is_empty());
        assert_eq!(l.right, vec![Control::Minimize, Control::Maximize, Control::Close]);
        let l = ControlLayout::parse("'close,minimize,maximize:'").unwrap();
        assert_eq!(l.left, vec![Control::Close, Control::Minimize, Control::Maximize]);
        assert!(l.right.is_empty());
        let l = ControlLayout::parse("close:maximize").unwrap();
        assert_eq!((l.left.len(), l.right.len()), (1, 1));
        assert!(ControlLayout::parse("ohne doppelpunkt").is_none());
        assert!(ControlLayout::parse("appmenu:").is_none());
    }

    #[test]
    fn knoepfe_ueberlagern_nie_die_eigenen() {
        let right = ControlLayout::right_default();
        let left = ControlLayout::parse("close,minimize,maximize:").unwrap();
        // Windows/Linux rechts: rechts Platz für drei Knöpfe
        let i = insets_for(false, true, &right, false);
        assert!(i.right >= 3.0 * CONTROL_W && i.left < CONTROL_W);
        // Linux mit Knöpfen links (wie macOS): links Platz, rechts nur Rand
        let i = insets_for(false, true, &left, false);
        assert!(i.left >= 3.0 * CONTROL_W && i.right < CONTROL_W);
        // macOS: Ampel links
        let i = insets_for(true, false, &right, false);
        assert!(i.left >= MAC_LIGHTS_END && i.right < CONTROL_W);
        // Vollbild: keine Knöpfe, kein Platz nötig
        let i = insets_for(true, false, &right, true);
        assert_eq!(i.left, EDGE_PAD);
    }

    #[test]
    fn schmale_fenster_verdichten_statt_zu_ueberlappen() {
        let ins = Insets { left: MAC_CONTENT_LEFT, right: 3.0 * CONTROL_W + EDGE_PAD };
        let (aw, sw) = (90.0, 100.0);
        assert_eq!(density_for(1400.0, ins, aw, sw), Density::Full);
        let mut last = Density::Full;
        for w in (200..1400).rev().step_by(10) {
            let d = density_for(w as f32, ins, aw, sw);
            assert!(d >= last, "Stufe darf beim Schmälerwerden nur dichter werden");
            last = d;
            if d != Density::Minimal {
                let (l, r) = widths(d, aw, sw);
                assert!(ins.left + l + r + ins.right <= w as f32);
            }
        }
        assert_eq!(last, Density::Minimal);
    }
}
