//! Liste der zuletzt geöffneten Mindmaps und der Favoriten auf den Seiten Start und Öffnen.

use super::*;

/// Breite der rechten Spalte mit dem Zeitpunkt
const WHEN_W: f32 = 170.0;
/// Fläche des Sterns zwischen Name und Zeitpunkt
const STAR: f32 = 28.0;

/// Reiter wie im Startfenster von Word: der gewählte fett und in der Akzentfarbe unterstrichen.
fn tab(ui: &mut Ui, k: &Tok, on: bool, title: &str) -> bool {
    let name = crate::i18n::tr(title);
    // so breit wie die fette Schrift, damit beim Wechseln nichts springt
    let bold = ui.painter().layout_no_wrap(name.into(), FontId::new(15.0, draw::ui_bold()), k.text);
    let (r, resp) = ui.allocate_exact_size(vec2(bold.size().x, 32.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::accesskit::Role::Tab, true, on, name));
    let p = ui.painter();
    let g = if on { bold } else { p.layout_no_wrap(name.into(), FontId::proportional(15.0), if resp.hovered() { k.text } else { k.dim }) };
    p.galley(pos2(r.left(), r.center().y - g.size().y / 2.0), g, k.text);
    if on || resp.hovered() {
        p.rect_filled(Rect::from_min_max(pos2(r.left(), r.bottom() - 3.0), pos2(r.right(), r.bottom() - 1.0)), 1.0, if on { k.accent } else { k.border });
    }
    resp.clicked()
}

pub(super) fn recent(app: &mut Mindfrei, ui: &mut Ui, k: &Tok, out: &mut Out) {
    // ausgeschaltete Liste: Favoriten hat jemand selbst gewählt, sie bleiben
    let favorites = !app.beh.recent_on || app.show_favorites;
    if !app.beh.recent_on {
        if app.favorites.is_empty() {
            return;
        }
        section(ui, k, "Favoriten");
    } else {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 24.0;
            for (fav, title) in [(false, "Zuletzt geöffnete Mindmaps"), (true, "Favoriten")] {
                if tab(ui, k, favorites == fav, title) {
                    app.show_favorites = fav;
                }
            }
        });
        ui.add_space(8.0);
    }
    let files = if favorites { app.favorites.clone() } else { app.recent.clone() };
    if files.is_empty() {
        let t = if favorites { "Noch keine Favoriten. Ein Klick auf den Stern neben einer Mindmap legt sie hier ab." } else { "Noch keine Dateien geöffnet." };
        ui.label(RichText::new(crate::i18n::tr(t)).color(k.dim));
        return;
    }
    // Tabelle wie im Startfenster von Word: Name mit Ordner, Stern, rechts der Zeitpunkt
    let w = ui.available_width().min(CONTENT_W);
    let (h, _) = ui.allocate_exact_size(vec2(w, 26.0), Sense::hover());
    for (x, t) in [(46.0, "Name"), (w - WHEN_W, "Zuletzt geöffnet")] {
        ui.painter().text(pos2(h.left() + x, h.center().y), Align2::LEFT_CENTER, crate::i18n::tr(t), FontId::proportional(12.0), k.dim);
    }
    ui.painter().line_segment([h.left_bottom(), h.right_bottom()], Stroke::new(1.0, k.border));
    ui.add_space(4.0);
    ui.spacing_mut().item_spacing.y = 0.0;
    for (i, path) in files.iter().enumerate() {
        file_row(app, ui, k, out, (i, w), path, favorites);
    }
}

const GONE: &str = "Die Datei liegt nicht mehr an dieser Stelle";

fn file_row(app: &mut Mindfrei, ui: &mut Ui, k: &Tok, out: &mut Out, (i, w): (usize, f32), path: &str, in_favorites: bool) {
    let pb = PathBuf::from(path);
    let name = pb.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or(path.to_string());
    let dir = pb.parent().map(|d| d.display().to_string()).unwrap_or_default();
    #[cfg(not(target_arch = "wasm32"))]
    let (exists, when) = (pb.exists(), app.recent_times.get(path).map(|t| crate::app::recent::opened_at(*t, chrono::Local::now().naive_local())).unwrap_or_default());
    #[cfg(target_arch = "wasm32")]
    let (exists, when) = (true, String::new());
    let (r, resp) = ui.allocate_exact_size(vec2(w, 46.0), Sense::click());
    let star = Rect::from_center_size(pos2(r.right() - WHEN_W - STAR, r.center().y), vec2(STAR, STAR));
    let star_resp = ui.interact(star, resp.id.with("star"), Sense::click());
    let fav = app.is_favorite(path);
    let hovered = resp.hovered() || star_resp.hovered();
    let p = ui.painter();
    if hovered {
        p.rect_filled(r, 6.0, k.hover);
    } else if i % 2 == 1 {
        p.rect_filled(r, 6.0, k.hover.gamma_multiply(0.45));
    }
    let ext = pb.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    file_icon(p, Rect::from_center_size(pos2(r.left() + 23.0, r.center().y), vec2(20.0, 26.0)), &ext, k);
    let line = |y: f32, t: String, font: FontId, c: Color32| {
        let mut job = egui::text::LayoutJob::simple_singleline(t, font, c);
        job.wrap = egui::text::TextWrapping::truncate_at_width(star.left() - r.left() - 54.0);
        let g = p.layout_job(job);
        p.galley(pos2(r.left() + 46.0, r.top() + y - g.size().y / 2.0), g, c);
    };
    line(15.0, name, FontId::new(13.5, draw::ui_bold()), if exists { k.text } else { k.dim });
    line(32.0, if exists { dir } else { format!("{dir}  ·  {}", crate::i18n::tr("nicht gefunden")) }, FontId::proportional(11.5), k.dim);
    p.text(pos2(r.right() - WHEN_W, r.center().y), Align2::LEFT_CENTER, when, FontId::proportional(12.5), k.dim);
    // Stern wie in Word: bei Favoriten immer zu sehen, sonst nur unter der Maus
    if star_resp.hovered() {
        p.rect_filled(star, 4.0, k.pressed);
    }
    if fav || hovered {
        let icon = if fav { Icon::FavoriteOn } else { Icon::Favorite };
        icons::paint(p, Rect::from_center_size(star.center(), vec2(18.0, 18.0)), icon, k.text, k.accent);
    }
    let label = if fav { "Aus Favoriten entfernen" } else { "Zu Favoriten hinzufügen" };
    star_resp.widget_info(|| egui::WidgetInfo::selected(egui::accesskit::Role::Button, true, fav, crate::i18n::tr(label)));
    if star_resp.tip_icon(crate::i18n::tr(label)).clicked() {
        app.toggle_favorite(path);
    }
    let resp = resp.tip(path);
    if resp.clicked() && exists {
        app.request(Pending::OpenPath(path.to_string()));
        out.close = true;
    } else if resp.clicked() {
        app.refuse(Some("Öffnen"), GONE);
    }
    egui::Popup::context_menu(&resp).show(|ui| {
        syslook::menu_style(ui);
        if syslook::icon_item(ui, Icon::Open, "Öffnen", gate(exists, GONE)).clicked() {
            app.request(Pending::OpenPath(path.to_string()));
            out.close = true;
        }
        if syslook::icon_item(ui, if fav { Icon::FavoriteOn } else { Icon::Favorite }, label, true).clicked() {
            app.toggle_favorite(path);
        }
        if in_favorites {
            return;
        }
        if syslook::icon_item(ui, Icon::Close, "Aus Liste entfernen", true).clicked() {
            app.forget_recent(path);
        }
        ui.separator();
        if syslook::icon_item(ui, Icon::Delete, "Liste leeren", true).clicked() {
            app.clear_recent();
        }
    });
}
