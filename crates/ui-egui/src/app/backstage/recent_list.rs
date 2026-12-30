//! Liste der zuletzt geöffneten Mindmaps und der Favoriten auf den Seiten Start und Öffnen.

use super::*;

/// Breite der rechten Spalte mit dem Zeitpunkt
const WHEN_W: f32 = 170.0;
/// Vorschaubild am Anfang der Zeile und sein Platz samt Rand
const SHOT: Vec2 = vec2(58.0, 38.0);
const SHOT_W: f32 = 78.0;
/// Größe des Bilds im Infotext
const SHOT_BIG: Vec2 = vec2(320.0, 200.0);
/// Fläche des Sterns zwischen Name und Zeitpunkt
const STAR: f32 = 28.0;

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
                if syslook::page_tab(ui, k, favorites == fav, crate::i18n::tr(title), 15.0) {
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
    let w = ui.available_width().min(CONTENT_W);
    let files = search(app, ui, files, w);
    if files.is_empty() {
        ui.label(RichText::new(crate::i18n::tr("Keine Mindmap in der Liste passt dazu.")).color(k.dim));
        return;
    }
    // Tabelle wie im Startfenster von Word: Name mit Ordner, Stern, rechts der Zeitpunkt
    let (h, _) = ui.allocate_exact_size(vec2(w, 26.0), Sense::hover());
    for (x, t) in [(indent(app), "Name"), (w - WHEN_W, "Zuletzt geöffnet")] {
        ui.painter().text(pos2(h.left() + x, h.center().y), Align2::LEFT_CENTER, crate::i18n::tr(t), FontId::proportional(12.0), k.dim);
    }
    ui.painter().line_segment([h.left_bottom(), h.right_bottom()], Stroke::new(1.0, k.border));
    ui.add_space(4.0);
    ui.spacing_mut().item_spacing.y = 0.0;
    #[cfg(not(target_arch = "wasm32"))]
    {
        crate::app::recent::there::ask(ui.ctx(), &files);
        if app.beh.recent_previews {
            crate::app::recent::previews::ask(ui.ctx(), &files);
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    let mut may_arrange = true;
    // Favoriten und Treffer stehen ohne Überschriften da
    #[cfg(not(target_arch = "wasm32"))]
    let (now, by_day) = (chrono::Local::now().naive_local(), !favorites && app.recent_find.trim().is_empty());
    #[cfg(not(target_arch = "wasm32"))]
    let mut day = "";
    for (i, path) in files.iter().enumerate() {
        #[cfg(not(target_arch = "wasm32"))]
        if by_day {
            let of = crate::app::recent::day_group(app.recent_times.get(path).copied(), now);
            if of != day {
                day = of;
                let (r, _) = ui.allocate_exact_size(vec2(w, if i == 0 { 26.0 } else { 34.0 }), Sense::hover());
                ui.painter().text(pos2(r.left() + 10.0, r.bottom() - 13.0), Align2::LEFT_CENTER, crate::i18n::tr(of), FontId::new(12.5, draw::ui_bold()), k.text);
            }
        }
        // nur für Zeilen, die zu sehen sind
        let row = Rect::from_min_size(ui.cursor().min, vec2(w, 46.0));
        #[cfg(not(target_arch = "wasm32"))]
        let shot = if app.beh.recent_previews && ui.is_rect_visible(row) { app.recent_shot(ui.painter(), path, &mut may_arrange) } else { None };
        #[cfg(target_arch = "wasm32")]
        let shot = None;
        file_row(app, ui, k, out, (i, w), (path, shot), favorites);
    }
}

/// Suchfeld über der Liste wie in Word; gibt die Dateien zurück, die dazu passen.
fn search(app: &mut Mindfrei, ui: &mut Ui, files: Vec<String>, w: f32) -> Vec<String> {
    let id = egui::Id::unique("pj_recent_find");
    let name = crate::i18n::tr("Mindmaps suchen");
    let r = ui.add(egui::TextEdit::singleline(&mut app.recent_find).id(id).hint_text(name).desired_width(w.min(320.0)).char_limit(200));
    // Esc leert zuerst das Feld und schließt den Bereich erst beim nächsten Mal
    if r.lost_focus() && !app.recent_find.is_empty() && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
        app.recent_find.clear();
        r.request_focus();
    }
    r.accessible_name(name);
    ui.add_space(8.0);
    crate::app::recent::matching(files, &app.recent_find)
}

/// Beginn der Texte einer Zeile: hinter dem Dateisymbol oder dem Vorschaubild.
fn indent(app: &Mindfrei) -> f32 {
    if app.beh.recent_previews && cfg!(not(target_arch = "wasm32")) { SHOT_W } else { 46.0 }
}

/// Vorschau in `r`, mit Rahmen in der Farbe des Blatts.
fn paint_shot(app: &Mindfrei, p: &egui::Painter, r: Rect, k: &Tok, shot: &crate::app::ribbon::Shot) {
    shot.paint(app, p, r, false);
    p.rect_stroke(r, 2.0, Stroke::new(1.0, k.border), StrokeKind::Outside);
}

const GONE: &str = "Die Datei liegt nicht mehr an dieser Stelle";

fn file_row(app: &mut Mindfrei, ui: &mut Ui, k: &Tok, out: &mut Out, (i, w): (usize, f32), (path, shot): (&str, Option<std::sync::Arc<crate::app::ribbon::Shot>>), in_favorites: bool) {
    let pb = PathBuf::from(path);
    let name = pb.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or(path.to_string());
    let dir = pb.parent().map(|d| d.display().to_string()).unwrap_or_default();
    #[cfg(not(target_arch = "wasm32"))]
    let (exists, when) = (crate::app::recent::there::there(path), app.recent_times.get(path).map(|t| crate::app::recent::opened_at(*t, chrono::Local::now().naive_local())).unwrap_or_default());
    #[cfg(target_arch = "wasm32")]
    let (exists, when) = (true, String::new());
    let (r, resp) = ui.allocate_exact_size(vec2(w, 46.0), Sense::click());
    let left = indent(app);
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
    let front = pos2(r.left() + left / 2.0, r.center().y);
    match &shot {
        Some(s) => paint_shot(app, p, Rect::from_center_size(front, SHOT), k, s),
        None => file_icon(p, Rect::from_center_size(front, vec2(20.0, 26.0)), &ext, k),
    }
    let line = |y: f32, t: String, font: FontId, c: Color32| {
        let mut job = egui::text::LayoutJob::simple_singleline(t, font, c);
        job.wrap = egui::text::TextWrapping::truncate_at_width(star.left() - r.left() - left - 8.0);
        let g = p.layout_job(job);
        p.galley(pos2(r.left() + left, r.top() + y - g.size().y / 2.0), g, c);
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
    star_resp.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Button, true, crate::i18n::tr(label)));
    if star_resp.tip_icon(crate::i18n::tr(label)).clicked() {
        app.toggle_favorite(path);
    }
    let resp = syslook::tip_with(resp, path.to_string(), |ui| {
        if let Some(s) = &shot {
            let (r, _) = ui.allocate_exact_size(SHOT_BIG, Sense::hover());
            paint_shot(app, ui.painter(), r, k, s);
        }
    });
    // beim Öffnen zählt, was jetzt gilt, nicht die letzte Antwort
    #[cfg(not(target_arch = "wasm32"))]
    let exists = if resp.clicked() { pb.exists() } else { exists };
    if resp.clicked() && exists {
        app.request(Pending::OpenPath(path.to_string()));
        out.close = true;
    } else if resp.clicked() {
        app.missing = Some(path.to_string());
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
        #[cfg(not(target_arch = "wasm32"))]
        {
            ui.separator();
            if syslook::icon_item(ui, Icon::Open, "Dateispeicherort öffnen", gate(exists, GONE)).clicked() {
                app.show_in_folder(&pb);
            }
            if syslook::icon_item(ui, Icon::Copy, "Pfad kopieren", true).clicked() {
                app.copy_path(path);
            }
        }
        if in_favorites {
            return;
        }
        ui.separator();
        if syslook::icon_item(ui, Icon::Close, "Aus Liste entfernen", true).clicked() {
            app.forget_recent(path);
        }
        if syslook::icon_item(ui, Icon::Delete, "Liste leeren", true).clicked() {
            app.ask_clear_recent();
        }
    });
}
