//! Backstage-Ansicht des Registers „Datei“: eine ganzseitige Ansicht, die Menüband und
//! Arbeitsfläche ersetzt, bis Esc oder „Zurück“ zur Mindmap führt.
//!
//! Aufbau nach dem Vorbild von GridCraft (github.com/storytold/gridcraft, MIT/Apache-2.0):
//! links eine Navigationsspalte in der Akzentfarbe, rechts die gewählte Seite.

use super::icons::{self, Icon};
use super::ribbon::Tok;
use super::*;
use egui::{RichText, Ui};

const NAV_W: f32 = 196.0;
const CONTENT_W: f32 = 780.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Home,
    New,
    Open,
    Info,
    SaveAs,
    Export,
    Print,
    Options,
}

impl Page {
    fn label(self) -> &'static str {
        match self {
            Page::Home => "Start",
            Page::New => "Neu",
            Page::Open => "Öffnen",
            Page::Info => "Informationen",
            Page::SaveAs => "Speichern unter",
            Page::Export => "Exportieren",
            Page::Print => "Drucken",
            Page::Options => "Optionen",
        }
    }
    fn icon(self) -> Icon {
        match self {
            Page::Home => Icon::Home,
            Page::New => Icon::New,
            Page::Open => Icon::Open,
            Page::Info => Icon::Info,
            Page::SaveAs => Icon::Save,
            Page::Export => Icon::Export,
            Page::Print => Icon::Print,
            Page::Options => Icon::Info,
        }
    }
}

pub use crate::templates::TEMPLATES;

#[derive(Default)]
struct Out {
    close: bool,
    page: Option<Page>,
    quit: bool,
}

pub fn show(app: &mut PjMind, root: &mut Ui) {
    let Some(page) = app.backstage else { return };
    let k = Tok::of(app.theme());
    let t = app.theme().clone();
    let mut out = Out::default();
    let (nav_bg, nav_text, nav_sel) = if t.dark {
        (Color32::from_rgb(0x12, 0x3d, 0x3f), k.text, Color32::from_white_alpha(30))
    } else {
        (k.accent, Color32::WHITE, Color32::from_black_alpha(46))
    };
    egui::Panel::left("backstage_nav")
        .exact_size(NAV_W)
        .resizable(false)
        .show_separator_line(false)
        .frame(egui::Frame::NONE.fill(nav_bg).inner_margin(egui::Margin { left: 0, right: 0, top: 10, bottom: 10 }))
        .show(root, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            if nav_item(ui, Icon::Back, "Zurück", false, nav_text, nav_sel).clicked() {
                out.close = true;
            }
            ui.add_space(10.0);
            for p in [Page::Home, Page::New, Page::Open] {
                if nav_item(ui, p.icon(), p.label(), page == p, nav_text, nav_sel).clicked() {
                    out.page = Some(p);
                }
            }
            nav_separator(ui, nav_text);
            if nav_item(ui, Icon::Info, "Informationen", page == Page::Info, nav_text, nav_sel).clicked() {
                out.page = Some(Page::Info);
            }
            if nav_item(ui, Icon::Save, "Speichern", false, nav_text, nav_sel).clicked() {
                if app.s.path.is_some() {
                    if app.save(false) {
                        out.close = true;
                    }
                } else {
                    out.page = Some(Page::SaveAs);
                }
            }
            if nav_item(ui, Icon::Import, "Importieren", false, nav_text, nav_sel).clicked() {
                app.request(Pending::Import);
                out.close = true;
            }
            for p in [Page::SaveAs, Page::Print, Page::Export] {
                if nav_item(ui, p.icon(), p.label(), page == p, nav_text, nav_sel).clicked() {
                    out.page = Some(p);
                }
            }
            if nav_item(ui, Icon::Close, "Schließen", false, nav_text, nav_sel).clicked() {
                app.request(Pending::Template(0));
                out.close = true;
            }
            #[cfg(not(target_arch = "wasm32"))]
            ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                if nav_item(ui, Icon::Close, "Beenden", false, nav_text, nav_sel).clicked() {
                    out.quit = true;
                }
                if nav_item(ui, Page::Options.icon(), "Optionen", page == Page::Options, nav_text, nav_sel).clicked() {
                    out.page = Some(Page::Options);
                }
            });
        });
    egui::CentralPanel::default().frame(egui::Frame::NONE.fill(k.card)).show(root, |ui| {
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            egui::Frame::NONE.inner_margin(egui::Margin { left: 44, right: 32, top: 26, bottom: 32 }).show(ui, |ui| {
                ui.set_max_width(CONTENT_W);
                let heading = if page == Page::Home { greeting() } else { page.label().to_string() };
                ui.label(RichText::new(heading).size(28.0).color(k.text));
                ui.add_space(18.0);
                match page {
                    Page::Home => {
                        section(ui, &k, "Neu");
                        templates(app, ui, &k, &t, &mut out, 3);
                        ui.add_space(26.0);
                        section(ui, &k, "Zuletzt verwendet");
                        recent(app, ui, &k, &mut out);
                    }
                    Page::New => templates(app, ui, &k, &t, &mut out, TEMPLATES.len()),
                    Page::Open => {
                        #[cfg(not(target_arch = "wasm32"))]
                        if tile_row(ui, &k, Icon::Open, "Durchsuchen …", "Eine .mm-Datei von Freeplane, FreeMind oder PJmind öffnen").clicked() {
                            app.request(Pending::Open);
                            out.close = true;
                        }
                        ui.add_space(20.0);
                        section(ui, &k, "Zuletzt verwendet");
                        recent(app, ui, &k, &mut out);
                    }
                    Page::Info => info(app, ui, &k),
                    Page::SaveAs => {
                        let target = app.s.path.as_ref().map(|p| p.display().to_string()).unwrap_or_else(|| "noch nicht gespeichert".into());
                        ui.label(RichText::new(format!("Aktuell: {target}")).color(k.dim));
                        ui.add_space(12.0);
                        #[cfg(not(target_arch = "wasm32"))]
                        if tile_row(ui, &k, Icon::Save, "Speicherort wählen …", "Als .mm speichern – lesbar in Freeplane und FreeMind").clicked()
                            && app.save(true)
                        {
                            out.close = true;
                        }
                    }
                    Page::Print => print_page(app, ui, &k, &mut out),
                    Page::Options => options_page(app, ui, &k),
                    Page::Export => {
                        #[cfg(not(target_arch = "wasm32"))]
                        for (kind, title, desc) in [
                            ("png", "Bild (.png)", "Die ganze Map als Bild in doppelter Auflösung"),
                            ("jpg", "Bild (.jpg)", "Kleiner als PNG, ohne Transparenz"),
                            ("bmp", "Bild (.bmp)", "Unkomprimiertes Bitmap"),
                            ("tiff", "Bild (.tiff)", "Für Druckereien und Bildarchive"),
                            ("webp", "Bild (.webp)", "Kompakt für Webseiten"),
                            ("docx", "Word (.docx)", "Gliederung mit Überschriften, Listen, Notizen und Aufgaben"),
                            ("xlsx", "Excel (.xlsx)", "Eine Zeile je Punkt mit Ebene, Nummer, Notiz, Link, Aufgabe, Tags"),
                            ("pptx", "PowerPoint (.pptx)", "Titelfolie, Bild der Map und eine Folie je Hauptast"),
                            ("xmind", "XMind (.xmind)", "Für XMind 2020 und neuer"),
                            ("mmap", "MindManager (.mmap)", "Für MindManager"),
                            ("mm", "FreeMind/Freeplane (.mm)", "Kopie im offenen Mindmap-Format (auch EdrawMind kann es öffnen)"),
                            ("pdf", "PDF (.pdf)", "Die ganze Map als Vektor-PDF zum Drucken und Weitergeben"),
                            ("svg", "Vektorgrafik (.svg)", "Für Präsentationen, Webseiten und Grafikprogramme"),
                            ("html", "Webseite (.html)", "Aufklappbare Gliederung mit Notizen, Links, Aufgaben und Tags"),
                            ("md", "Markdown (.md)", "Gliederung mit Überschriften und Listen, mit Notizen und Links"),
                            ("opml", "OPML (.opml)", "Gliederung für Outliner, Notiz-Apps und Freeplane"),
                            ("txt", "Text (.txt)", "Eingerückte Gliederung als reiner Text"),
                        ] {
                            if tile_row(ui, &k, Icon::Export, title, desc).clicked() {
                                app.export(kind);
                            }
                            ui.add_space(6.0);
                        }
                    }
                }
            });
        });
    });

    if !ui_has_focus(root) && root.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
        out.close = true;
    }
    if let Some(p) = out.page {
        app.backstage = Some(p);
    }
    if out.close {
        app.backstage = None;
    }
    if out.quit {
        app.backstage = None;
        root.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
    }
}

fn print_page(app: &mut PjMind, ui: &mut Ui, k: &Tok, out: &mut Out) {
    use crate::page::{Orientation, PageSetup, PAPERS};
    let mut ps = app.s.map.style.page.as_deref().map(PageSetup::decode).unwrap_or_default();
    let before = ps.clone();
    ui.horizontal_top(|ui| {
        ui.vertical(|ui| {
            ui.set_width(330.0);
            ui.label(RichText::new("Seite einrichten").size(15.0).strong().color(k.text));
            ui.add_space(8.0);
            egui::Grid::new("page").num_columns(2).spacing(vec2(12.0, 10.0)).show(ui, |ui| {
                ui.label("Papierformat");
                egui::ComboBox::from_id_salt("paper").width(210.0).selected_text(ps.label()).show_ui(ui, |ui| {
                    for group in [("DIN A", "A"), ("DIN B", "B")] {
                        ui.label(RichText::new(group.0).small().color(k.dim));
                        for p in PAPERS.iter().filter(|p| p.id.starts_with(group.1) && p.id.len() == 2) {
                            ui.selectable_value(&mut ps.paper, p.id.to_string(), p.label);
                        }
                    }
                    ui.label(RichText::new("US und ANSI").small().color(k.dim));
                    for p in PAPERS.iter().filter(|p| p.id.len() > 2) {
                        ui.selectable_value(&mut ps.paper, p.id.to_string(), p.label);
                    }
                    ui.separator();
                    ui.selectable_value(&mut ps.paper, "custom".to_string(), "Frei wählbar …");
                });
                ui.end_row();
                if ps.paper == "custom" {
                    ui.label("Größe (mm)");
                    ui.horizontal(|ui| {
                        ui.add(egui::DragValue::new(&mut ps.custom.0).range(20.0..=5000.0).suffix(" mm"));
                        ui.label("×");
                        ui.add(egui::DragValue::new(&mut ps.custom.1).range(20.0..=5000.0).suffix(" mm"));
                    });
                    ui.end_row();
                }
                ui.label("Ausrichtung");
                ui.horizontal(|ui| {
                    ui.radio_value(&mut ps.orientation, Orientation::Auto, "Automatisch");
                    ui.radio_value(&mut ps.orientation, Orientation::Portrait, "Hoch");
                    ui.radio_value(&mut ps.orientation, Orientation::Landscape, "Quer");
                });
                ui.end_row();
                ui.label("Rand");
                ui.add(egui::Slider::new(&mut ps.margin_mm, 0.0..=40.0).suffix(" mm").fixed_decimals(0));
                ui.end_row();
                ui.label("Hintergrund");
                ui.checkbox(&mut ps.background, "Hintergrundfarbe mitdrucken");
                ui.end_row();
            });
            ui.add_space(16.0);
            #[cfg(not(target_arch = "wasm32"))]
            {
                if tile_row(ui, k, Icon::Print, "Drucken …", "Öffnet die Druckvorschau des Systems mit dieser Seiteneinrichtung").clicked() {
                    app.run("file.print");
                    out.close = true;
                }
                ui.add_space(6.0);
                if tile_row(ui, k, Icon::Export, "Als PDF speichern …", "Vektor-PDF in diesem Papierformat").clicked() {
                    app.run("file.export.pdf");
                }
            }
        });
        ui.add_space(30.0);
        // Vorschau: Seite mit eingepasster Map
        let (bw, bh) = app.last_layout.as_ref().map(|l| (l.bounds.w, l.bounds.h)).unwrap_or((400.0, 250.0));
        let (pw, ph) = ps.page_pt(bw, bh);
        let s = (300.0 / pw).min(380.0 / ph);
        let (rect, _) = ui.allocate_exact_size(vec2(pw * s + 20.0, ph * s + 40.0), Sense::hover());
        let page = Rect::from_min_size(rect.min + vec2(10.0, 10.0), vec2(pw * s, ph * s));
        let p = ui.painter();
        p.rect_filled(page.translate(vec2(3.0, 3.0)), 2.0, Color32::from_black_alpha(40));
        let t = app.theme().clone();
        p.rect_filled(page, 2.0, if ps.background { t.background } else { Color32::WHITE });
        let m = ps.margin_mm * crate::page::MM_TO_PT * s;
        let inner = page.shrink(m);
        p.rect_stroke(inner, 0.0, Stroke::new(1.0, k.border), StrokeKind::Inside);
        let z = (inner.width() / bw.max(1.0)).min(inner.height() / bh.max(1.0));
        let mr = Rect::from_center_size(inner.center(), vec2(bw * z, bh * z));
        if let Some(l) = &app.last_layout {
            let off = mr.center() - vec2(l.bounds.x + l.bounds.w / 2.0, l.bounds.y + l.bounds.h / 2.0) * z;
            for pl in &l.placed {
                let r = Rect::from_min_size(off + vec2(pl.rect.x, pl.rect.y) * z, vec2(pl.rect.w, pl.rect.h) * z);
                let col = if pl.depth == 0 { t.root_fill } else { draw::branch_color(&app.s.map, &t, pl.id) };
                p.rect_filled(r, 1.0, col.gamma_multiply(if pl.depth >= 2 { 0.5 } else { 1.0 }));
            }
        }
        let (wmm, hmm) = (pw / crate::page::MM_TO_PT, ph / crate::page::MM_TO_PT);
        p.text(pos2(page.center().x, page.bottom() + 16.0), Align2::CENTER_CENTER, format!("{wmm:.0} × {hmm:.0} mm"), FontId::proportional(12.0), k.dim);
    });
    if ps != before {
        app.exec("style.set", serde_json::json!({"page": ps.encode()}));
    }
}

fn ui_has_focus(ui: &Ui) -> bool {
    ui.ctx().memory(|m| m.focused().is_some())
}

fn greeting() -> String {
    "Willkommen".into()
}

fn section(ui: &mut Ui, k: &Tok, title: &str) {
    ui.label(RichText::new(title).size(15.0).strong().color(k.text));
    ui.add_space(8.0);
}

fn nav_item(ui: &mut Ui, icon: Icon, label: &str, selected: bool, text: Color32, sel: Color32) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(vec2(NAV_W, 40.0), Sense::click());
    if selected {
        ui.painter().rect_filled(r, 0.0, sel);
    } else if resp.hovered() {
        ui.painter().rect_filled(r, 0.0, sel.gamma_multiply(0.6));
    }
    icons::paint(ui.painter(), Rect::from_center_size(pos2(r.left() + 30.0, r.center().y), vec2(18.0, 18.0)), icon, text, text);
    ui.painter().text(pos2(r.left() + 52.0, r.center().y), Align2::LEFT_CENTER, label, FontId::proportional(14.0), text);
    resp
}

fn nav_separator(ui: &mut Ui, text: Color32) {
    ui.add_space(8.0);
    let (r, _) = ui.allocate_exact_size(vec2(NAV_W, 1.0), Sense::hover());
    ui.painter().line_segment([pos2(r.left() + 20.0, r.center().y), pos2(r.right() - 20.0, r.center().y)], Stroke::new(1.0, text.gamma_multiply(0.35)));
    ui.add_space(8.0);
}

/// Breite Zeile mit Icon, Titel und Beschreibung.
fn tile_row(ui: &mut Ui, k: &Tok, icon: Icon, title: &str, desc: &str) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width().min(CONTENT_W), 58.0), Sense::click());
    let p = ui.painter();
    p.rect_filled(r, 8.0, if resp.hovered() { k.hover } else { k.card });
    p.rect_stroke(r, 8.0, Stroke::new(1.0, k.border), StrokeKind::Inside);
    icons::paint(p, Rect::from_center_size(pos2(r.left() + 30.0, r.center().y), vec2(26.0, 26.0)), icon, k.text, k.accent);
    p.text(pos2(r.left() + 58.0, r.top() + 19.0), Align2::LEFT_CENTER, title, FontId::new(14.0, family(true)), k.text);
    p.text(pos2(r.left() + 58.0, r.top() + 39.0), Align2::LEFT_CENTER, desc, FontId::proportional(12.5), k.dim);
    resp
}

fn templates(app: &mut PjMind, ui: &mut Ui, k: &Tok, t: &Theme, out: &mut Out, n: usize) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(14.0, 14.0);
        for (i, (name, desc, branches)) in TEMPLATES.iter().enumerate().take(n) {
            let (r, resp) = ui.allocate_exact_size(vec2(168.0, 150.0), Sense::click());
            let p = ui.painter();
            let thumb = Rect::from_min_size(r.min, vec2(168.0, 104.0));
            p.rect_filled(thumb, 8.0, t.background);
            p.rect_stroke(
                thumb,
                8.0,
                Stroke::new(if resp.hovered() { 2.0 } else { 1.0 }, if resp.hovered() { k.accent } else { k.border }),
                StrokeKind::Inside,
            );
            let c = thumb.center();
            let count = branches.len();
            for j in 0..count {
                let left = j % 2 == 1;
                let row = (j / 2) as f32;
                let rows = count.div_ceil(2) as f32;
                let y = c.y + (row - (rows - 1.0) / 2.0) * 22.0;
                let dir = if left { -1.0 } else { 1.0 };
                let a = c + vec2(dir * 22.0, 0.0);
                let b = pos2(c.x + dir * 50.0, y);
                let col = t.branches[j % t.branches.len()];
                let mx = (a.x + b.x) / 2.0;
                p.add(egui::epaint::CubicBezierShape::from_points_stroke([a, pos2(mx, a.y), pos2(mx, b.y), b], false, Color32::TRANSPARENT, Stroke::new(2.0, col)));
                let pill = Rect::from_min_size(if left { pos2(b.x - 24.0, b.y - 5.0) } else { pos2(b.x, b.y - 5.0) }, vec2(24.0, 10.0));
                p.rect_filled(pill, 4.0, col);
            }
            p.rect_filled(Rect::from_center_size(c, vec2(44.0, 16.0)), 8.0, t.root_fill);
            p.text(pos2(r.left() + 2.0, r.top() + 118.0), Align2::LEFT_CENTER, *name, FontId::new(13.5, family(true)), k.text);
            p.text(pos2(r.left() + 2.0, r.top() + 138.0), Align2::LEFT_CENTER, *desc, FontId::proportional(11.5), k.dim);
            if resp.on_hover_text(format!("Neue Mindmap: {name}")).clicked() {
                app.request(Pending::Template(i));
                out.close = true;
            }
        }
    });
}

fn recent(app: &mut PjMind, ui: &mut Ui, k: &Tok, out: &mut Out) {
    if app.recent.is_empty() {
        ui.label(RichText::new("Noch keine Dateien geöffnet.").color(k.dim));
        return;
    }
    for path in app.recent.clone() {
        let pb = PathBuf::from(&path);
        let name = pb.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or(path.clone());
        let dir = pb.parent().map(|d| d.display().to_string()).unwrap_or_default();
        #[cfg(not(target_arch = "wasm32"))]
        let exists = pb.exists();
        #[cfg(target_arch = "wasm32")]
        let exists = true;
        let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width().min(CONTENT_W), 46.0), Sense::click());
        let p = ui.painter();
        if resp.hovered() {
            p.rect_filled(r, 6.0, k.hover);
        }
        icons::paint(p, Rect::from_center_size(pos2(r.left() + 22.0, r.center().y), vec2(20.0, 20.0)), Icon::LayoutMind, k.text, k.accent);
        p.text(pos2(r.left() + 46.0, r.top() + 15.0), Align2::LEFT_CENTER, &name, FontId::new(13.5, family(true)), if exists { k.text } else { k.dim });
        let sub = if exists { dir } else { format!("{dir}  ·  nicht gefunden") };
        p.text(pos2(r.left() + 46.0, r.top() + 32.0), Align2::LEFT_CENTER, sub, FontId::proportional(11.5), k.dim);
        if resp.on_hover_text(&path).clicked() && exists {
            app.request(Pending::OpenPath(path));
            out.close = true;
        }
    }
}

fn info(app: &mut PjMind, ui: &mut Ui, k: &Tok) {
    let m = &app.s.map;
    let ids = m.preorder();
    let notes = ids.iter().filter(|&&i| !m.nodes[i].note.is_empty()).count();
    let links = ids.iter().filter(|&&i| m.nodes[i].link.is_some()).count();
    let depth = ids.iter().map(|&i| m.depth(i)).max().unwrap_or(0);
    let marked = ids.iter().filter(|&&i| m.nodes[i].background.is_some()).count();
    let rows: Vec<(&str, String)> = vec![
        ("Titel", m.nodes[m.root].text.replace('\n', " ")),
        ("Datei", app.s.path.as_ref().map(|p| p.display().to_string()).unwrap_or_else(|| "noch nicht gespeichert".into())),
        ("Zustand", if app.s.dirty { "ungespeicherte Änderungen".into() } else { "gespeichert".into() }),
        ("Punkte", ids.len().to_string()),
        ("Hauptäste", m.nodes[m.root].children.len().to_string()),
        ("Tiefste Ebene", depth.to_string()),
        ("Notizen", notes.to_string()),
        ("Links", links.to_string()),
        ("Markierte Punkte", marked.to_string()),
    ];
    egui::Grid::new("info").num_columns(2).spacing(vec2(28.0, 10.0)).show(ui, |ui| {
        for (a, b) in rows {
            ui.label(RichText::new(a).color(k.dim));
            ui.label(RichText::new(b).color(k.text));
            ui.end_row();
        }
    });
}


/// Optionen wie in den Office- und Crafting-Apps: alle dauerhaften Einstellungen an einem Ort.
fn options_page(app: &mut PjMind, ui: &mut Ui, k: &Tok) {
    section(ui, k, "Allgemein");
    ui.horizontal(|ui| {
        ui.label("Name für Kommentare:");
        ui.add(egui::TextEdit::singleline(&mut app.author).desired_width(220.0));
    });
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.label("Darstellung:");
        for (m, l) in [(UiMode::System, "Wie das System"), (UiMode::Light, "Hell"), (UiMode::Dark, "Dunkel")] {
            if ui.radio(app.ui_mode == m, l).clicked() {
                app.ui_mode = m;
            }
        }
    });
    ui.add_space(14.0);
    section(ui, k, "Speichern");
    ui.checkbox(&mut app.autosave, "AutoSave: Änderungen sofort in die geöffnete Datei schreiben");
    ui.label(RichText::new("Unabhängig davon sichert PJmind ungespeicherte Änderungen jede Minute zur Wiederherstellung nach einem Absturz.").small().color(k.dim));
    ui.add_space(14.0);
    section(ui, k, "Bearbeiten");
    ui.checkbox(&mut app.free_move, "Ziehen verschiebt Punkte frei (sonst: Umschalt + Ziehen); Alt beim Loslassen hängt um");
    ui.checkbox(&mut app.mini_toolbar, "Kleine Formatleiste über dem ausgewählten Punkt zeigen");
    ui.checkbox(&mut app.minimap, "Übersichtskarte unten rechts zeigen");
    ui.add_space(14.0);
    section(ui, k, "Updates");
    ui.checkbox(&mut app.auto_update, "Beim Start nach Updates suchen (einmal täglich)");
    #[cfg(not(target_arch = "wasm32"))]
    if ui.button("Jetzt nach Updates suchen").clicked() {
        app.run("help.update");
    }
    ui.label(RichText::new(format!("Installierte Version: {}", env!("CARGO_PKG_VERSION"))).small().color(k.dim));
}
