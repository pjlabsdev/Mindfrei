//! Bausteine der Seiten, Vorlagen, Zuletzt verwendet und Informationen.

use super::*;

/// Eintrag der linken Spalte (Aufgabe).
pub(super) fn cat_item(ui: &mut Ui, k: &Tok, icon: Icon, label: &str, selected: bool) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width().min(250.0), 52.0), Sense::click());
    let p = ui.painter();
    if selected {
        p.rect_filled(r, 4.0, k.pressed);
    } else if resp.hovered() {
        p.rect_filled(r, 4.0, k.hover);
    }
    let ir = Rect::from_center_size(pos2(r.left() + 26.0, r.center().y), vec2(24.0, 24.0));
    if icon == Icon::Print {
        file_icon(p, Rect::from_center_size(ir.center(), vec2(22.0, 28.0)), "pdf", k);
    } else {
        icons::paint(p, ir, icon, k.text, k.accent);
    }
    p.text(pos2(r.left() + 52.0, r.center().y), Align2::LEFT_CENTER, crate::i18n::tr(label), FontId::proportional(14.0), k.text);
    resp
}

/// Dateitypen in zwei Spalten; der gewählte ist hinterlegt.
pub(super) fn type_grid(ui: &mut Ui, k: &Tok, types: &[(&'static str, &str, &str)], sel: &mut &'static str) {
    for row in types.chunks(2) {
        ui.horizontal(|ui| {
            for &(ext, name, desc) in row {
                let (r, resp) = ui.allocate_exact_size(vec2(246.0, 58.0), Sense::click());
                let p = ui.painter();
                let on = *sel == ext;
                if on {
                    p.rect_filled(r, 4.0, k.pressed);
                } else if resp.hovered() {
                    p.rect_filled(r, 4.0, k.hover);
                }
                file_icon(p, Rect::from_center_size(pos2(r.left() + 22.0, r.top() + 26.0), vec2(24.0, 30.0)), ext, k);
                p.text(pos2(r.left() + 44.0, r.top() + 12.0), Align2::LEFT_TOP, with_ext(ext, name), FontId::new(13.5, draw::ui_bold()), k.text);
                let wrapped = ui.fonts_mut(|f| f.layout(crate::i18n::tr(desc).to_string(), FontId::proportional(12.0), k.dim, 196.0));
                ui.painter().galley(pos2(r.left() + 44.0, r.top() + 29.0), wrapped, k.dim);
                if resp.clicked() {
                    *sel = ext;
                }
            }
        });
        ui.add_space(4.0);
    }
}

/// Dateisymbol: Blatt mit Eselsohr und farbigem Schild mit der Endung.
pub(super) fn file_icon(p: &egui::Painter, r: Rect, ext: &str, k: &Tok) {
    let color = match ext {
        "docx" => Color32::from_rgb(0x2b, 0x57, 0x9a),
        "xlsx" => Color32::from_rgb(0x21, 0x73, 0x46),
        "pptx" => Color32::from_rgb(0xc4, 0x3e, 0x1c),
        "pdf" => Color32::from_rgb(0xd1, 0x34, 0x38),
        "xmind" | "mmap" | "mm" => k.accent,
        "png" | "jpg" | "svg" | "webp" | "tiff" | "bmp" | "gif" | "eps" | "ps" => Color32::from_rgb(0x88, 0x5a, 0xc2),
        _ => Color32::from_rgb(0x5a, 0x62, 0x70),
    };
    let fold = r.width() * 0.32;
    let pts = vec![r.left_top(), pos2(r.right() - fold, r.top()), pos2(r.right(), r.top() + fold), r.right_bottom(), r.left_bottom()];
    p.add(egui::Shape::convex_polygon(pts.clone(), k.card, Stroke::NONE));
    p.add(egui::Shape::closed_line(pts, Stroke::new(1.2, k.dim)));
    p.line_segment([pos2(r.right() - fold, r.top()), pos2(r.right() - fold, r.top() + fold)], Stroke::new(1.0, k.dim));
    p.line_segment([pos2(r.right() - fold, r.top() + fold), pos2(r.right(), r.top() + fold)], Stroke::new(1.0, k.dim));
    let label = ext.to_uppercase();
    let size = (r.width() * 0.36).clamp(6.5, 10.0);
    let w = (label.chars().count() as f32 * size * 0.62 + 4.0).max(r.width() * 0.7);
    let badge = Rect::from_min_size(pos2(r.left() - 3.0, r.bottom() - r.height() * 0.45), vec2(w, size + 4.0));
    p.rect_filled(badge, 2.0, color);
    p.text(badge.center(), Align2::CENTER_CENTER, label, FontId::new(size, draw::ui_bold()), Color32::WHITE);
}

/// Große quadratische Schaltfläche mit Icon und Text darunter (wie in Word).
pub(super) fn big_button(ui: &mut Ui, k: &Tok, icon: Icon, label: &str) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(vec2(104.0, 104.0), Sense::click());
    let p = ui.painter();
    p.rect_filled(r, 4.0, if resp.is_pointer_button_down_on() { k.pressed } else if resp.hovered() { k.hover } else { k.card });
    p.rect_stroke(r, 4.0, Stroke::new(1.0, k.border), StrokeKind::Inside);
    let ir = Rect::from_center_size(pos2(r.center().x, r.top() + 34.0), vec2(34.0, 34.0));
    if icon == Icon::Print {
        file_icon(p, Rect::from_center_size(ir.center(), vec2(30.0, 38.0)), "pdf", k);
    } else {
        icons::paint(p, ir, icon, k.text, k.accent);
    }
    for (i, line) in crate::i18n::tr(label).split('\n').enumerate() {
        p.text(pos2(r.center().x, r.top() + 66.0 + i as f32 * 16.0), Align2::CENTER_TOP, line, FontId::proportional(13.0), k.text);
    }
    resp
}

pub(super) fn ui_has_focus(ui: &Ui) -> bool {
    ui.ctx().memory(|m| m.focused().is_some())
}

pub(super) fn greeting() -> String {
    crate::i18n::tr("Willkommen").into()
}

pub(super) fn section(ui: &mut Ui, k: &Tok, title: &str) {
    let title = crate::i18n::tr(title);
    ui.label(RichText::new(title).size(15.0).strong().color(k.text));
    ui.add_space(8.0);
}

pub(super) fn nav_item(ui: &mut Ui, k: &Tok, icon: Icon, label: &str, selected: bool) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(vec2(NAV_W, 40.0), Sense::click());
    if selected || resp.hovered() {
        let fill = if selected || resp.is_pointer_button_down_on() { k.pressed } else { k.hover };
        ui.painter().rect_filled(r.shrink2(vec2(8.0, 2.0)), 6.0, fill);
    }
    icons::paint(ui.painter(), Rect::from_center_size(pos2(r.left() + 30.0, r.center().y), vec2(20.0, 20.0)), icon, k.text, k.accent);
    ui.painter().text(pos2(r.left() + 52.0, r.center().y), Align2::LEFT_CENTER, crate::i18n::tr(label), FontId::proportional(14.0), k.text);
    resp
}

/// Reiter und Listen im Datei-Bereich: die Auswahl grau hinterlegt und ohne Rand, wie in Word.
pub(super) fn grey_choice(ui: &mut Ui, k: &Tok) {
    let v = ui.visuals_mut();
    v.selection.bg_fill = k.pressed;
    v.selection.stroke = Stroke::new(1.0, k.text);
    for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active] {
        (w.bg_stroke, w.expansion, w.corner_radius) = (Stroke::NONE, 0.0, egui::CornerRadius::same(6));
        w.fg_stroke = Stroke::new(1.0, k.text);
    }
    (v.widgets.hovered.weak_bg_fill, v.widgets.active.weak_bg_fill) = (k.hover, k.pressed);
}

pub(super) fn nav_separator(ui: &mut Ui, k: &Tok) {
    ui.add_space(8.0);
    let (r, _) = ui.allocate_exact_size(vec2(NAV_W, 1.0), Sense::hover());
    ui.painter().line_segment([pos2(r.left() + 20.0, r.center().y), pos2(r.right() - 20.0, r.center().y)], Stroke::new(1.0, k.separator));
    ui.add_space(8.0);
}

/// Breite Zeile mit Icon, Titel und Beschreibung.
pub(super) fn tile_row(ui: &mut Ui, k: &Tok, icon: Icon, title: &str, desc: &str) -> egui::Response {
    tile_row_text(ui, k, icon, crate::i18n::tr(title), crate::i18n::tr(desc))
}

/// Wie [`tile_row`], mit schon übersetztem Text.
pub(in crate::app) fn tile_row_text(ui: &mut Ui, k: &Tok, icon: Icon, title: &str, desc: &str) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width().min(CONTENT_W), 58.0), Sense::click());
    let p = ui.painter();
    p.rect_filled(r, 8.0, if resp.hovered() { k.hover } else { k.card });
    p.rect_stroke(r, 8.0, Stroke::new(1.0, k.border), StrokeKind::Inside);
    icons::paint(p, Rect::from_center_size(pos2(r.left() + 30.0, r.center().y), vec2(30.0, 30.0)), icon, k.text, k.accent);
    p.text(pos2(r.left() + 58.0, r.top() + 19.0), Align2::LEFT_CENTER, title, FontId::new(14.0, draw::ui_bold()), k.text);
    let mut job = egui::text::LayoutJob::simple_singleline(desc.to_string(), FontId::proportional(12.5), k.dim);
    job.wrap = egui::text::TextWrapping::truncate_at_width(r.width() - 70.0);
    let g = p.layout_job(job);
    p.galley(pos2(r.left() + 58.0, r.top() + 39.0 - g.size().y / 2.0), g, k.dim);
    resp
}

pub(super) fn templates(app: &mut Mindfrei, ui: &mut Ui, k: &Tok, _t: &Theme, out: &mut Out, n: usize) {
    use crate::templates::CATEGORIES;
    // Kategorien als Reiter, nur auf der Seite „Neu“ (dort werden alle gezeigt)
    let all = n >= TEMPLATES.len();
    if all {
        ui.horizontal_wrapped(|ui| {
            grey_choice(ui, k);
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            for (i, label) in std::iter::once("Alle").chain(CATEGORIES).enumerate() {
                if ui.selectable_label(app.tpl_cat == i, crate::i18n::tr(label)).clicked() {
                    app.tpl_cat = i;
                }
            }
        });
        ui.add_space(12.0);
    }
    let cat = (all && app.tpl_cat > 0).then(|| CATEGORIES[app.tpl_cat - 1]);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(14.0, 14.0);
        for (i, tp) in TEMPLATES.iter().enumerate().take(n).filter(|(_, tp)| cat.is_none_or(|c| tp.category == c)) {
            let (r, resp) = ui.allocate_exact_size(vec2(168.0, 144.0), Sense::click());
            if !ui.is_rect_visible(r) {
                continue;
            }
            let thumb = Rect::from_min_size(r.min, vec2(168.0, 104.0));
            let mut m = crate::templates::template(i);
            for nd in m.nodes.iter_mut() {
                nd.text = crate::i18n::tr(&nd.text).to_string();
            }
            super::super::ribbon::map_thumb(app, ui.painter(), thumb, &m);
            let p = ui.painter();
            p.rect_stroke(
                thumb,
                8.0,
                Stroke::new(if resp.hovered() { 2.0 } else { 1.0 }, if resp.hovered() { k.accent } else { k.border }),
                StrokeKind::Inside,
            );
            // wie in Word: der Name mittig unter dem Bild, höchstens zwei Zeilen; mehr steht im Infotext
            let mut job = egui::text::LayoutJob::simple(crate::i18n::tr(tp.name).into(), FontId::proportional(13.0), k.text, r.width());
            job.halign = egui::Align::Center;
            job.wrap.max_rows = 2;
            let g = p.layout_job(job);
            p.galley(pos2(r.center().x, thumb.bottom() + 8.0), g, k.text);
            let tip = format!("{}\n{}", crate::i18n::trf("Neue Mindmap: {}", &[&crate::i18n::tr(tp.name)]), crate::i18n::tr(tp.desc));
            if resp.tip(tip).clicked() {
                app.request(Pending::Template(i));
                out.close = true;
            }
        }
    });
}

pub(super) fn recent(app: &mut Mindfrei, ui: &mut Ui, k: &Tok, out: &mut Out) {
    if !app.beh.recent_on {
        return;
    }
    section(ui, k, "Zuletzt geöffnete Mindmaps");
    if app.recent.is_empty() {
        ui.label(RichText::new(crate::i18n::tr("Noch keine Dateien geöffnet.")).color(k.dim));
        return;
    }
    // Tabelle wie im Startfenster von Word: Name mit Ordner, rechts der Zeitpunkt
    const WHEN_W: f32 = 170.0;
    let w = ui.available_width().min(CONTENT_W);
    let (h, _) = ui.allocate_exact_size(vec2(w, 26.0), Sense::hover());
    for (x, t) in [(46.0, "Name"), (w - WHEN_W, "Zuletzt geöffnet")] {
        ui.painter().text(pos2(h.left() + x, h.center().y), Align2::LEFT_CENTER, crate::i18n::tr(t), FontId::proportional(12.0), k.dim);
    }
    ui.painter().line_segment([h.left_bottom(), h.right_bottom()], Stroke::new(1.0, k.border));
    ui.add_space(4.0);
    ui.spacing_mut().item_spacing.y = 0.0;
    for (i, path) in app.recent.clone().into_iter().enumerate() {
        let pb = PathBuf::from(&path);
        let name = pb.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or(path.clone());
        let dir = pb.parent().map(|d| d.display().to_string()).unwrap_or_default();
        #[cfg(not(target_arch = "wasm32"))]
        let (exists, when) = (pb.exists(), app.recent_times.get(&path).map(|t| crate::app::recent::opened_at(*t, chrono::Local::now().naive_local())).unwrap_or_default());
        #[cfg(target_arch = "wasm32")]
        let (exists, when) = (true, String::new());
        let (r, resp) = ui.allocate_exact_size(vec2(w, 46.0), Sense::click());
        let p = ui.painter();
        if resp.hovered() {
            p.rect_filled(r, 6.0, k.hover);
        } else if i % 2 == 1 {
            p.rect_filled(r, 6.0, k.hover.gamma_multiply(0.45));
        }
        let ext = pb.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        file_icon(p, Rect::from_center_size(pos2(r.left() + 23.0, r.center().y), vec2(20.0, 26.0)), &ext, k);
        let line = |y: f32, t: String, font: FontId, c: Color32| {
            let mut job = egui::text::LayoutJob::simple_singleline(t, font, c);
            job.wrap = egui::text::TextWrapping::truncate_at_width(w - WHEN_W - 58.0);
            let g = p.layout_job(job);
            p.galley(pos2(r.left() + 46.0, r.top() + y - g.size().y / 2.0), g, c);
        };
        line(15.0, name, FontId::new(13.5, draw::ui_bold()), if exists { k.text } else { k.dim });
        line(32.0, if exists { dir } else { format!("{dir}  ·  {}", crate::i18n::tr("nicht gefunden")) }, FontId::proportional(11.5), k.dim);
        p.text(pos2(r.right() - WHEN_W, r.center().y), Align2::LEFT_CENTER, when, FontId::proportional(12.5), k.dim);
        let resp = resp.tip(&path);
        if resp.clicked() && exists {
            app.request(Pending::OpenPath(path.clone()));
            out.close = true;
        }
        egui::Popup::context_menu(&resp).show(|ui| {
            syslook::menu_style(ui);
            if syslook::icon_item(ui, Icon::Open, "Öffnen", exists).clicked() {
                app.request(Pending::OpenPath(path.clone()));
                out.close = true;
            }
            if syslook::icon_item(ui, Icon::Close, "Aus Liste entfernen", true).clicked() {
                app.forget_recent(&path);
            }
            ui.separator();
            if syslook::icon_item(ui, Icon::Delete, "Liste leeren", true).clicked() {
                app.clear_recent();
            }
        });
    }
}

/// Zustand der Datei; ohne Datei ist auch eine unveränderte Map nirgends gespeichert.
fn save_state(has_file: bool, dirty: bool) -> &'static str {
    match (has_file, dirty) {
        (_, true) => "ungespeicherte Änderungen",
        (true, false) => "gespeichert",
        (false, false) => "keine Änderungen",
    }
}

pub(super) fn info(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let m = &app.s.map;
    let ids = m.preorder();
    let notes = ids.iter().filter(|&&i| !m.nodes[i].note.is_empty()).count();
    let links = ids.iter().filter(|&&i| m.nodes[i].link.is_some()).count();
    let depth = ids.iter().map(|&i| m.depth(i)).max().unwrap_or(0);
    let marked = ids.iter().filter(|&&i| m.nodes[i].background.is_some() && !crate::theme::is_no_color(m.nodes[i].background.as_deref())).count();
    let rows: Vec<(&str, String)> = vec![
        ("Titel", m.nodes[m.root].text.replace('\n', " ")),
        ("Datei", app.s.path.as_ref().map(|p| p.display().to_string()).unwrap_or_else(|| crate::i18n::tr("noch nicht gespeichert").into())),
        ("Zustand", crate::i18n::tr(save_state(app.s.path.is_some(), app.s.dirty)).into()),
        ("Punkte", ids.len().to_string()),
        ("Hauptäste", m.nodes[m.root].children.len().to_string()),
        ("Tiefste Ebene", depth.to_string()),
        ("Notizen", notes.to_string()),
        ("Links", links.to_string()),
        ("Markierte Punkte", marked.to_string()),
        ("Schutz", crate::i18n::tr(if app.s.password.is_some() { "mit Kennwort verschlüsselt" } else { "kein Kennwort" }).into()),
    ];
    egui::Grid::new("info").num_columns(2).spacing(vec2(28.0, 10.0)).show(ui, |ui| {
        for (a, b) in rows {
            ui.label(RichText::new(crate::i18n::trc("Info", a)).color(k.dim));
            ui.label(RichText::new(b).color(k.text));
            ui.end_row();
        }
    });
    ui.add_space(22.0);
    let (title, desc) = if app.s.password.is_some() {
        ("Kennwort ändern oder aufheben …", "Die Datei wird beim Speichern mit dem Kennwort verschlüsselt")
    } else {
        ("Mit Kennwort schützen …", "Die Datei beim Speichern verschlüsseln – öffnen nur mit Kennwort")
    };
    if tile_row(ui, k, Icon::Protect, title, desc).clicked() {
        app.password_dlg = Some(super::super::protect::PasswordDlg::new(super::super::protect::PwKind::Set));
    }
    if tile_row(ui, k, Icon::Undo, "Versionen …", "Frühere gespeicherte Fassungen ansehen und wiederherstellen").clicked() {
        app.run("file.versions");
    }
    if tile_row(ui, k, Icon::Import, "Dateien zusammenführen …", "Eine andere Mindmap als Hauptast oder als weitere Seiten übernehmen").clicked() {
        app.run("file.merge");
    }
    if tile_row(ui, k, Icon::Open, "Ordnerstruktur importieren …", "Ordner und Dateien als Ast einfügen").clicked() {
        app.run("file.importFolder");
    }
}

/// Name eines Dateityps mit Endung, z. B. „PNG-Bild (.png)“; die Endung steht nur einmal da.
pub(crate) fn with_ext(ext: &str, name: &str) -> String {
    let end = format!(" (.{ext})");
    format!("{}{end}", crate::i18n::tr(name).trim_end_matches(&end))
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_map_without_a_file_is_never_called_saved() {
        assert_eq!(super::save_state(false, false), "keine Änderungen");
        assert_eq!(super::save_state(true, false), "gespeichert");
        assert_eq!((super::save_state(false, true), super::save_state(true, true)), ("ungespeicherte Änderungen", "ungespeicherte Änderungen"));
    }
}
