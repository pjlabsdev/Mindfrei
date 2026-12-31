//! Titelleiste mit Titel, Knöpfen und Platz für die Fensterknöpfe.

use crate::app::syslook::SysUi as _;
use crate::app::quick;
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
            let bg = ui.interact(rect, ui.scope_id().with("drag_title"), Sense::CLICK | Sense::DRAG);
            app.dev.title = Some((bg.id, rect));
            if bg.drag_started() {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
            }
            if bg.double_clicked() {
                let max = ui.ctx().input(|i| i.viewport().maximized.unwrap_or(false));
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Maximized(!max));
            }
            if app.backstage.is_some() {
                file_area_top(ui, &k, rect);
                return;
            }
            let fullscreen = ui.ctx().input(|i| i.viewport().fullscreen.unwrap_or(false));
            let ins = insets(fullscreen);
            let share_label = crate::i18n::tr("Freigeben");
            let text_w = |t: &str| ui.painter().layout_no_wrap(t.to_string(), FontId::proportional(13.5), k.text).size().x;
            let share_w = text_w(share_label) + 50.0;
            let (full, short) = (quick::title_width(app, true, &text_w), quick::title_width(app, false, &text_w));
            let density = density_for(rect.width(), ins, full, short, share_w);
            let avail = left_space(rect.width(), ins, density, share_w);
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = 3.0;
                ui.add_space(ins.left);
                if !app.quick.hidden && !app.quick.below {
                    quick::show(app, ui, &k, avail, false, density == Density::Full);
                }
                title_right(app, ui, &k, rect, ins, density);
            });
        });
}

/// Über dem Bereich „Datei“ wie in Word: Die Seitenspalte reicht bis zum oberen Rand, daneben geht
/// die Seite weiter. Die Knöpfe der Titelleiste gehören zur Arbeitsfläche und fehlen hier.
fn file_area_top(ui: &Ui, k: &Tok, rect: Rect) {
    let page = rect.with_min_x(rect.left() + crate::app::backstage::NAV_W);
    ui.painter().rect_filled(page, 0.0, k.card);
}

/// Rechte Seite der Titelleiste (Befehlssuche, Freigeben, Dunkelmodus) und der Titel in der Mitte.
pub(super) fn title_right(app: &mut Mindfrei, ui: &mut Ui, k: &Tok, rect: Rect, ins: Insets, density: Density) {
    let left_end = ui.min_rect().right();
    let right = ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        ui.add_space(ins.right);
        if round_button(ui, k, Icon::Search, "Befehle suchen (Alt+Q)").clicked() {
            app.run("help.palette");
        }
        let share = share_button(ui, k, Icon::Share, if density == Density::Full { crate::i18n::tr("Freigeben") } else { "" }, crate::i18n::tr("Freigeben: exportieren oder eine Kopie speichern"));
        crate::app::syslook::popup(&share).show(|ui| {
            for (icon, label, id) in [
                (Icon::Export, "Als Markdown exportieren (.md) …", "file.export.md"),
                (Icon::Outline, "Als OPML exportieren (.opml) …", "file.export.opml"),
                (Icon::Image, "Als Bild exportieren (.png) …", "file.export.png"),
                (Icon::Paper, "Als PDF exportieren (.pdf) …", "file.export.pdf"),
                (Icon::Embed, "Als Webseite exportieren (.html) …", "file.export.html"),
                (Icon::Clipart, "Als Grafik exportieren (.svg) …", "file.export.svg"),
                (Icon::Save, "Kopie speichern (.mm) …", "file.saveAs"),
            ] {
                if crate::app::syslook::icon_item(ui, icon, label, true).clicked() {
                    app.run(id);
                }
            }
        });
        if density != Density::Minimal {
            let dark = app.theme().dark;
            let theme = icon_button(ui, k, Icon::UiMode, k.dim, "Dunkelmodus der Oberfläche (Rechtsklick: Oberfläche und Arbeitsfläche getrennt einstellen)", vec2(CW, CH));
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
                    let radio = crate::app::syslook::Radio::new(app.canvas_mode == mode, crate::i18n::tr(label));
                    if ui.add_gated(app.gate("menu.paperMode"), label, radio).clicked() {
                        app.canvas_mode = mode;
                        ui.close();
                    }
                }
            });
        }
        ui.min_rect().left()
    });
    let title = app.window_title();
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

/// „Freigeben“ wie in Word: gefüllter Knopf mit runden Enden in der Akzentfarbe, im Hintergrund grau.
fn share_button(ui: &mut Ui, k: &Tok, icon: Icon, label: &str, tip: &str) -> egui::Response {
    let font = FontId::proportional(13.5);
    let tw = ui.painter().layout_no_wrap(label.to_string(), font.clone(), k.text).size().x;
    let (r, resp) = ui.allocate_exact_size(vec2(tw + 50.0, CH), Sense::click());
    let front = ui.ctx().input(|i| i.viewport().focused.unwrap_or(true));
    let (base, ink) = if front { (k.accent, k.on_accent) } else { (k.pressed, k.text) };
    let hot = motion::flag(ui.ctx(), resp.id.with("pj_hover"), resp.hovered() || resp.has_focus(), motion::QUICK);
    let fill = super::super::ribbon::mix_c(base, ink, hot * if resp.is_pointer_button_down_on() { 0.2 } else { 0.1 });
    let pill = r.shrink2(vec2(0.0, 2.0));
    let p = ui.painter();
    p.rect_filled(pill, pill.height() / 2.0, fill);
    icons::paint(p, Rect::from_center_size(pos2(r.left() + 17.0, r.center().y), vec2(ICON, ICON)), icon, ink, ink);
    p.text(pos2(r.left() + 30.0, r.center().y), Align2::LEFT_CENTER, label, font, ink);
    crate::app::syslook::chevron(p, pos2(r.right() - 12.0, r.center().y + 0.5), ink);
    resp.tip(tip)
}

/// Runder grauer Knopf neben „Freigeben“ (Befehlssuche)
fn round_button(ui: &mut Ui, k: &Tok, icon: Icon, tip: &str) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(vec2(CW, CH), Sense::click());
    ui.painter().circle_filled(r.center(), CH / 2.0 - 2.0, if resp.hovered() || resp.has_focus() { k.pressed } else { k.hover });
    icons::paint(ui.painter(), Rect::from_center_size(r.center(), vec2(ICON, ICON)), icon, k.text, k.text);
    resp.tip_icon(crate::i18n::tr(tip))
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
