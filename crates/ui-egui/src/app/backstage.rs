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
            Page::Options => "Einstellungen",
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
            Page::Options => Icon::Settings,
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

pub fn show(app: &mut Mindfrei, root: &mut Ui) {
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
                if nav_item(ui, Page::Options.icon(), "Einstellungen", page == Page::Options, nav_text, nav_sel).clicked() {
                    out.page = Some(Page::Options);
                }
            });
        });
    egui::CentralPanel::default().frame(egui::Frame::NONE.fill(k.card)).show(root, |ui| {
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            egui::Frame::NONE.inner_margin(egui::Margin { left: 44, right: 32, top: 26, bottom: 32 }).show(ui, |ui| {
                ui.set_max_width(CONTENT_W);
                let heading = if page == Page::Home { greeting() } else { crate::i18n::tr(page.label()).to_string() };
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
                        if tile_row(ui, &k, Icon::Open, "Durchsuchen …", "Eine .mm-Datei von Freeplane, FreeMind oder Mindfrei öffnen").clicked() {
                            app.request(Pending::Open);
                            out.close = true;
                        }
                        ui.add_space(20.0);
                        section(ui, &k, "Zuletzt verwendet");
                        recent(app, ui, &k, &mut out);
                    }
                    Page::Info => info(app, ui, &k),
                    Page::SaveAs => {
                        let target = app.s.path.as_ref().map(|p| p.display().to_string()).unwrap_or_else(|| crate::i18n::tr("noch nicht gespeichert").into());
                        ui.label(RichText::new(crate::i18n::trf("Aktuell: {}", &[&target])).color(k.dim));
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
                    Page::Export => export_page(app, ui, &k),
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

fn print_page(app: &mut Mindfrei, ui: &mut Ui, k: &Tok, out: &mut Out) {
    use crate::page::{Orientation, PageSetup, PAPERS};
    let mut ps = app.s.map.style.page.as_deref().map(PageSetup::decode).unwrap_or_default();
    let before = ps.clone();
    ui.horizontal_top(|ui| {
        ui.vertical(|ui| {
            ui.set_width(330.0);
            ui.label(RichText::new(crate::i18n::tr("Seite einrichten")).size(15.0).strong().color(k.text));
            ui.add_space(8.0);
            egui::Grid::new("page").num_columns(2).spacing(vec2(12.0, 10.0)).show(ui, |ui| {
                ui.label(crate::i18n::tr("Papierformat"));
                egui::ComboBox::from_id_salt("paper").width(210.0).selected_text(crate::i18n::tr_dyn(&ps.label())).show_ui(ui, |ui| {
                    for group in [("DIN A", "A"), ("DIN B", "B")] {
                        ui.label(RichText::new(crate::i18n::tr(group.0)).small().color(k.dim));
                        for p in PAPERS.iter().filter(|p| p.id.starts_with(group.1) && p.id.len() == 2) {
                            ui.selectable_value(&mut ps.paper, p.id.to_string(), crate::i18n::tr(p.label));
                        }
                    }
                    ui.label(RichText::new(crate::i18n::tr("US und ANSI")).small().color(k.dim));
                    for p in PAPERS.iter().filter(|p| p.id.len() > 2) {
                        ui.selectable_value(&mut ps.paper, p.id.to_string(), crate::i18n::tr(p.label));
                    }
                    ui.separator();
                    ui.selectable_value(&mut ps.paper, "custom".to_string(), crate::i18n::tr("Frei wählbar …"));
                });
                ui.end_row();
                if ps.paper == "custom" {
                    ui.label(crate::i18n::tr("Größe (mm)"));
                    ui.horizontal(|ui| {
                        ui.add(egui::DragValue::new(&mut ps.custom.0).range(20.0..=5000.0).suffix(" mm"));
                        ui.label(crate::i18n::tr("×"));
                        ui.add(egui::DragValue::new(&mut ps.custom.1).range(20.0..=5000.0).suffix(" mm"));
                    });
                    ui.end_row();
                }
                ui.label(crate::i18n::tr("Ausrichtung"));
                ui.horizontal(|ui| {
                    ui.radio_value(&mut ps.orientation, Orientation::Auto, crate::i18n::tr("Automatisch"));
                    ui.radio_value(&mut ps.orientation, Orientation::Portrait, crate::i18n::tr("Hoch"));
                    ui.radio_value(&mut ps.orientation, Orientation::Landscape, crate::i18n::tr("Quer"));
                });
                ui.end_row();
                ui.label(crate::i18n::tr("Rand"));
                ui.add(egui::Slider::new(&mut ps.margin_mm, 0.0..=40.0).suffix(" mm").fixed_decimals(0));
                ui.end_row();
                ui.label(crate::i18n::tr("Maßstab"));
                ui.horizontal(|ui| {
                    ui.add_enabled(!ps.fit_one, egui::DragValue::new(&mut ps.scale_pct).range(10.0..=400.0).speed(1.0).suffix(" %"));
                    ui.checkbox(&mut ps.fit_one, crate::i18n::tr("Auf ein Blatt verkleinern"));
                });
                ui.end_row();
                ui.label(crate::i18n::tr("Hintergrund"));
                ui.checkbox(&mut ps.background, crate::i18n::tr("Hintergrundfarbe mitdrucken"));
                ui.end_row();
                ui.label(crate::i18n::tr("Schriftkopf"));
                if ui.checkbox(&mut ps.title_block.on, crate::i18n::tr("Schriftkopf zeigen")).changed() && ps.title_block.on && ps.title_block.fields.is_empty() {
                    ps.title_block.fields = crate::page::TITLE_BLOCK_DEFAULT.iter().map(|(l, v)| (l.to_string(), v.to_string())).collect();
                }
                ui.end_row();
                ui.label(crate::i18n::tr("Arbeitsfläche"));
                ui.checkbox(&mut ps.canvas, crate::i18n::tr("Blatt auf der Arbeitsfläche zeigen"));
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
        // Vorschau: Blätter mit der Map im gewählten Maßstab
        let lb = app.last_layout.as_ref().map(|l| l.bounds).unwrap_or(crate::layout::Rect { x: 0.0, y: 0.0, w: 400.0, h: 250.0 });
        let sheets = ps.sheets((lb.x, lb.y, lb.w, lb.h));
        let (pw, ph) = (sheets.cols as f32 * sheets.page.0, sheets.rows as f32 * sheets.page.1);
        let s = (300.0 / pw).min(380.0 / ph);
        let (rect, _) = ui.allocate_exact_size(vec2(pw * s + 20.0, ph * s + 40.0), Sense::hover());
        let page = Rect::from_min_size(rect.min + vec2(10.0, 10.0), vec2(pw * s, ph * s));
        let p = ui.painter();
        p.rect_filled(page.translate(vec2(3.0, 3.0)), 2.0, Color32::from_black_alpha(40));
        let t = app.theme().clone();
        p.rect_filled(page, 2.0, if ps.background { t.background } else { Color32::WHITE });
        for c in 1..sheets.cols {
            let x = page.left() + c as f32 * sheets.page.0 * s;
            p.line_segment([pos2(x, page.top()), pos2(x, page.bottom())], Stroke::new(1.0, k.dim));
        }
        for r in 1..sheets.rows {
            let y = page.top() + r as f32 * sheets.page.1 * s;
            p.line_segment([pos2(page.left(), y), pos2(page.right(), y)], Stroke::new(1.0, k.dim));
        }
        let m = ps.margin_mm * crate::page::MM_TO_PT * s;
        p.rect_stroke(page.shrink(m), 0.0, Stroke::new(1.0, k.border), StrokeKind::Inside);
        if ps.title_block.visible() {
            let n = sheets.count();
            for r in 0..sheets.rows {
                for c in 0..sheets.cols {
                    if ps.title_block.on_page(r * sheets.cols + c + 1, n) {
                        let ((x, y, w, h), _) = ps.title_block.cells(sheets.page, ps.margin_mm * crate::page::MM_TO_PT);
                        let o = page.min + vec2(c as f32 * sheets.page.0 + x, r as f32 * sheets.page.1 + y) * s;
                        p.rect_stroke(Rect::from_min_size(o, vec2(w, h) * s), 0.0, Stroke::new(1.0, t.text.gamma_multiply(0.7)), StrokeKind::Inside);
                    }
                }
            }
        }
        let z = sheets.scale * s;
        if let Some(l) = &app.last_layout {
            let off = page.min - vec2(sheets.origin.0, sheets.origin.1) * z;
            for pl in &l.placed {
                let r = Rect::from_min_size(off + vec2(pl.rect.x, pl.rect.y) * z, vec2(pl.rect.w, pl.rect.h) * z);
                let col = if pl.depth == 0 { t.root_fill } else { draw::branch_color(&app.s.map, &t, pl.id) };
                p.rect_filled(r, 1.0, col.gamma_multiply(if pl.depth >= 2 { 0.5 } else { 1.0 }));
            }
        }
        let (wmm, hmm) = (sheets.page.0 / crate::page::MM_TO_PT, sheets.page.1 / crate::page::MM_TO_PT);
        let n = sheets.count();
        let (wmm, hmm, pct) = (format!("{wmm:.0}"), format!("{hmm:.0}"), format!("{:.0}", sheets.scale * 100.0));
        let info = if n > 1 { crate::i18n::trf("{} × {} mm · {} Seiten · Maßstab {} %", &[&wmm, &hmm, &n, &pct]) } else { crate::i18n::trf("{} × {} mm · Maßstab {} %", &[&wmm, &hmm, &pct]) };
        p.text(pos2(page.center().x, page.bottom() + 16.0), Align2::CENTER_CENTER, info, FontId::proportional(12.0), k.dim);
    });
    if ps != before {
        app.exec("style.set", serde_json::json!({"page": ps.encode()}));
    }
}

/// Bereiche der Export-Seite (wie Datei › Exportieren in Word: links die Aufgabe, rechts die Wahl).
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum ExportCat {
    #[default]
    Pdf,
    Image,
    FileType,
}

/// Bildformate: (Endung, Name, Beschreibung)
const IMAGE_TYPES: [(&str, &str, &str); 8] = [
    ("png", "PNG-Bild", "Scharfes Bild in doppelter Auflösung, mit Transparenz"),
    ("jpg", "JPEG-Bild", "Kleiner als PNG, ohne Transparenz"),
    ("svg", "Vektorgrafik", "Beliebig vergrößerbar, für Webseiten und Grafikprogramme"),
    ("webp", "WebP-Bild", "Kompakt für Webseiten"),
    ("tiff", "TIFF-Bild", "Für Druckereien und Bildarchive"),
    ("bmp", "Bitmap", "Unkomprimiertes Bild"),
    ("gif", "GIF-Bild", "Für ältere Programme und E-Mails"),
    ("eps", "EPS", "Encapsulated PostScript für Satz- und Grafikprogramme"),
];

/// Ein Dateityp: (Endung, Name, Beschreibung)
type FileType = (&'static str, &'static str, &'static str);

/// Dateitypen in Gruppen
const FILE_TYPES: [(&str, &[FileType]); 3] = [
    (
        "Office-Dateitypen",
        &[
            ("docx", "Word-Dokument", "Gliederung mit Überschriften, Listen, Notizen und Aufgaben"),
            ("xlsx", "Excel-Arbeitsmappe", "Eine Zeile je Punkt mit Ebene, Nummer, Notiz, Link, Aufgabe, Tags"),
            ("pptx", "PowerPoint-Präsentation", "Titelfolie, Bild der Map und eine Folie je Hauptast"),
        ],
    ),
    (
        "Mindmap-Dateitypen",
        &[
            ("xmind", "XMind", "Für XMind 2020 und neuer"),
            ("mmap", "MindManager", "Für MindManager"),
            ("mm", "FreeMind/Freeplane", "Kopie im offenen Mindmap-Format"),
            ("km", "KityMinder (.km)", "Für Mindmap-Webanwendungen im .km-Format"),
        ],
    ),
    (
        "Andere Dateitypen",
        &[
            ("html", "Webseite", "Aufklappbare Gliederung mit Notizen, Links, Aufgaben und Tags"),
            ("md", "Markdown", "Überschriften und Listen, mit Notizen und Links"),
            ("opml", "OPML", "Gliederung für Outliner und Notiz-Apps"),
            ("txt", "Nur-Text", "Eingerückte Gliederung als reiner Text"),
            ("json", "JSON", "Baum mit Text, Notizen, Links, Symbolen und Attributen"),
            ("ics", "Kalender (.ics)", "Aufgaben mit Termin als Kalendereinträge mit Erinnerung"),
            ("csv", "Tabelle (.csv)", "Aufgaben mit Arbeitstagen als CSV für Tabellenprogramme"),
            ("enex", "Evernote", "Notiz mit der Gliederung als Liste"),
            ("ps", "PostScript", "Druckfertige Datei"),
        ],
    ),
];

/// Datei › Exportieren nach dem Aufbau von Word: links „PDF erstellen“, „Bild erstellen“,
/// „Dateityp ändern“, rechts Erklärung, Auswahl und eine große Schaltfläche.
fn export_page(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    ui.horizontal_top(|ui| {
        ui.vertical(|ui| {
            ui.set_width(250.0);
            for (cat, icon, label) in [
                (ExportCat::Pdf, Icon::Print, "PDF-Dokument erstellen"),
                (ExportCat::Image, Icon::Image, "Bild erstellen"),
                (ExportCat::FileType, Icon::Export, "Dateityp ändern"),
            ] {
                if cat_item(ui, k, icon, label, app.export_cat == cat).clicked() {
                    app.export_cat = cat;
                }
            }
        });
        // senkrechte Trennlinie wie in Word
        let (r, _) = ui.allocate_exact_size(vec2(25.0, 660.0), Sense::hover());
        ui.painter().line_segment([pos2(r.center().x, r.top()), pos2(r.center().x, r.bottom())], Stroke::new(1.0, k.separator));
        ui.vertical(|ui| {
            ui.set_width(500.0);
            match app.export_cat {
                ExportCat::Pdf => {
                    ui.label(RichText::new(crate::i18n::tr("PDF-Dokument erstellen")).size(17.0).color(k.text));
                    ui.add_space(10.0);
                    for b in [
                        "Layout, Farben, Schriften und Bilder bleiben erhalten",
                        "Papierformat, Maßstab und Schriftkopf wie unter „Drucken“ eingestellt",
                        "Der Inhalt lässt sich nicht einfach ändern",
                        "Kostenlose PDF-Viewer gibt es für jedes System",
                    ] {
                        ui.label(RichText::new(format!("•  {}", crate::i18n::tr(b))).color(k.text));
                        ui.add_space(2.0);
                    }
                    ui.add_space(12.0);
                    pages_choice(app, ui, k);
                    ui.add_space(14.0);
                    if big_button(ui, k, Icon::Print, "PDF-Dokument\nerstellen").clicked() {
                        do_export(app, "pdf");
                    }
                }
                ExportCat::Image => {
                    section(ui, k, "Bildformate");
                    type_grid(ui, k, &IMAGE_TYPES, &mut app.export_image);
                    ui.add_space(12.0);
                    pages_choice(app, ui, k);
                    ui.add_space(14.0);
                    if big_button(ui, k, Icon::Image, "Bild\nerstellen").clicked() {
                        let kind = app.export_image;
                        do_export(app, kind);
                    }
                }
                ExportCat::FileType => {
                    for (group, types) in FILE_TYPES {
                        section(ui, k, group);
                        type_grid(ui, k, types, &mut app.export_doc);
                        ui.add_space(12.0);
                    }
                    pages_choice(app, ui, k);
                    ui.add_space(14.0);
                    if big_button(ui, k, Icon::Save, "Speichern\nunter").clicked() {
                        let kind = app.export_doc;
                        do_export(app, kind);
                    }
                    ui.add_space(18.0);
                    section(ui, k, "Weitere Exporte");
                    if tile_row(ui, k, Icon::Export, "Ast exportieren …", "Nur den ausgewählten Punkt mit seinen Unterpunkten als eigene Datei").clicked() {
                        app.run("file.exportBranch");
                    }
                    if tile_row(ui, k, Icon::Print, "Stapelexport …", "Mehrere Mindmap-Dateien auf einmal als PDF exportieren").clicked() {
                        app.run("file.exportBatch");
                    }
                }
            }
        });
    });
}

fn do_export(app: &mut Mindfrei, kind: &str) {
    #[cfg(not(target_arch = "wasm32"))]
    app.export(kind);
    #[cfg(target_arch = "wasm32")]
    let _ = (app, kind);
}

/// Seitenauswahl, nur bei Dateien mit mehreren Seiten.
fn pages_choice(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    if app.s.map.page_count() <= 1 {
        return;
    }
    ui.horizontal(|ui| {
        ui.label(RichText::new(crate::i18n::tr("Seiten:")).color(k.text));
        ui.radio_value(&mut app.export_all_pages, false, crate::i18n::tr("Nur aktuelle Seite"));
        ui.radio_value(&mut app.export_all_pages, true, crate::i18n::tr("Alle Seiten"));
    });
    if app.export_all_pages {
        ui.label(RichText::new(crate::i18n::tr("Bilder und SVG: eine Datei je Seite; PDF, Word, Excel, PowerPoint, XMind und Textformate: alle Seiten in einer Datei")).small().color(k.dim));
    }
}

/// Eintrag der linken Spalte (Aufgabe).
fn cat_item(ui: &mut Ui, k: &Tok, icon: Icon, label: &str, selected: bool) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(vec2(250.0, 52.0), Sense::click());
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
fn type_grid(ui: &mut Ui, k: &Tok, types: &[(&'static str, &str, &str)], sel: &mut &'static str) {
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
                p.text(pos2(r.left() + 44.0, r.top() + 12.0), Align2::LEFT_TOP, format!("{} (.{ext})", crate::i18n::tr(name)), FontId::new(13.5, draw::ui_bold()), k.text);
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
fn file_icon(p: &egui::Painter, r: Rect, ext: &str, k: &Tok) {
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
fn big_button(ui: &mut Ui, k: &Tok, icon: Icon, label: &str) -> egui::Response {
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

fn ui_has_focus(ui: &Ui) -> bool {
    ui.ctx().memory(|m| m.focused().is_some())
}

fn greeting() -> String {
    crate::i18n::tr("Willkommen").into()
}

fn section(ui: &mut Ui, k: &Tok, title: &str) {
    let title = crate::i18n::tr(title);
    ui.label(RichText::new(title).size(15.0).strong().color(k.text));
    ui.add_space(8.0);
}

fn nav_item(ui: &mut Ui, icon: Icon, label: &str, selected: bool, text: Color32, sel: Color32) -> egui::Response {
    let label = crate::i18n::tr(label);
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
    let (title, desc) = (crate::i18n::tr(title), crate::i18n::tr(desc));
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width().min(CONTENT_W), 58.0), Sense::click());
    let p = ui.painter();
    p.rect_filled(r, 8.0, if resp.hovered() { k.hover } else { k.card });
    p.rect_stroke(r, 8.0, Stroke::new(1.0, k.border), StrokeKind::Inside);
    icons::paint(p, Rect::from_center_size(pos2(r.left() + 30.0, r.center().y), vec2(26.0, 26.0)), icon, k.text, k.accent);
    p.text(pos2(r.left() + 58.0, r.top() + 19.0), Align2::LEFT_CENTER, title, FontId::new(14.0, draw::ui_bold()), k.text);
    p.text(pos2(r.left() + 58.0, r.top() + 39.0), Align2::LEFT_CENTER, desc, FontId::proportional(12.5), k.dim);
    resp
}

fn templates(app: &mut Mindfrei, ui: &mut Ui, k: &Tok, _t: &Theme, out: &mut Out, n: usize) {
    use crate::templates::CATEGORIES;
    // Kategorien als Reiter, nur auf der Seite „Neu“ (dort werden alle gezeigt)
    let all = n >= TEMPLATES.len();
    if all {
        ui.horizontal_wrapped(|ui| {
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
            let (r, resp) = ui.allocate_exact_size(vec2(168.0, 150.0), Sense::click());
            if !ui.is_rect_visible(r) {
                continue;
            }
            let thumb = Rect::from_min_size(r.min, vec2(168.0, 104.0));
            let mut m = crate::templates::template(i);
            for nd in m.nodes.iter_mut() {
                nd.text = crate::i18n::tr(&nd.text).to_string();
            }
            super::ribbon::map_thumb(app, ui.painter(), thumb, &m);
            let p = ui.painter();
            p.rect_stroke(
                thumb,
                8.0,
                Stroke::new(if resp.hovered() { 2.0 } else { 1.0 }, if resp.hovered() { k.accent } else { k.border }),
                StrokeKind::Inside,
            );
            p.text(pos2(r.left() + 2.0, r.top() + 118.0), Align2::LEFT_CENTER, crate::i18n::tr(tp.name), FontId::new(13.5, draw::ui_bold()), k.text);
            p.text(pos2(r.left() + 2.0, r.top() + 138.0), Align2::LEFT_CENTER, crate::i18n::tr(tp.desc), FontId::proportional(11.5), k.dim);
            if resp.on_hover_text(crate::i18n::trf("Neue Mindmap: {}", &[&crate::i18n::tr(tp.name)])).clicked() {
                app.request(Pending::Template(i));
                out.close = true;
            }
        }
    });
}

fn recent(app: &mut Mindfrei, ui: &mut Ui, k: &Tok, out: &mut Out) {
    if app.recent.is_empty() {
        ui.label(RichText::new(crate::i18n::tr("Noch keine Dateien geöffnet.")).color(k.dim));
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
        p.text(pos2(r.left() + 46.0, r.top() + 15.0), Align2::LEFT_CENTER, &name, FontId::new(13.5, draw::ui_bold()), if exists { k.text } else { k.dim });
        let sub = if exists { dir } else { format!("{dir}  ·  {}", crate::i18n::tr("nicht gefunden")) };
        p.text(pos2(r.left() + 46.0, r.top() + 32.0), Align2::LEFT_CENTER, sub, FontId::proportional(11.5), k.dim);
        if resp.on_hover_text(&path).clicked() && exists {
            app.request(Pending::OpenPath(path));
            out.close = true;
        }
    }
}

fn info(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let m = &app.s.map;
    let ids = m.preorder();
    let notes = ids.iter().filter(|&&i| !m.nodes[i].note.is_empty()).count();
    let links = ids.iter().filter(|&&i| m.nodes[i].link.is_some()).count();
    let depth = ids.iter().map(|&i| m.depth(i)).max().unwrap_or(0);
    let marked = ids.iter().filter(|&&i| m.nodes[i].background.is_some() && !crate::theme::is_no_color(m.nodes[i].background.as_deref())).count();
    let rows: Vec<(&str, String)> = vec![
        ("Titel", m.nodes[m.root].text.replace('\n', " ")),
        ("Datei", app.s.path.as_ref().map(|p| p.display().to_string()).unwrap_or_else(|| crate::i18n::tr("noch nicht gespeichert").into())),
        ("Zustand", crate::i18n::tr(if app.s.dirty { "ungespeicherte Änderungen" } else { "gespeichert" }).into()),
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
    if tile_row(ui, k, Icon::Lock, title, desc).clicked() {
        app.password_dlg = Some(super::protect::PasswordDlg::new(super::protect::PwKind::Set));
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


/// Kategorien der Einstellungen (wie Datei › Optionen in Word, Excel, GridCraft und WordCraft).
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum OptCat {
    #[default]
    General,
    Language,
    Fonts,
    Editing,
    Saving,
    Updates,
    Shortcuts,
    Advanced,
}

impl OptCat {
    pub(crate) const ALL: [OptCat; 8] = [OptCat::General, OptCat::Language, OptCat::Fonts, OptCat::Editing, OptCat::Saving, OptCat::Updates, OptCat::Shortcuts, OptCat::Advanced];
    fn label(self) -> &'static str {
        match self {
            OptCat::General => "Allgemein",
            OptCat::Language => "Sprache",
            OptCat::Fonts => "Schriften und Text",
            OptCat::Editing => "Bearbeiten und Auswahl",
            OptCat::Saving => "Speichern und Wiederherstellung",
            OptCat::Updates => "Updates",
            OptCat::Shortcuts => "Tastenkürzel",
            OptCat::Advanced => "Erweitert",
        }
    }
}

/// Einstellungen: links die Kategorien, rechts die Seite. Alles wirkt sofort und bleibt gespeichert.
fn options_page(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    ui.horizontal_top(|ui| {
        ui.allocate_ui_with_layout(vec2(210.0, 400.0), egui::Layout::top_down_justified(egui::Align::Min), |ui| {
            ui.spacing_mut().button_padding = vec2(10.0, 7.0);
            for c in OptCat::ALL {
                let on = app.opt_cat == c;
                if ui.selectable_label(on, RichText::new(crate::i18n::tr(c.label())).size(13.5)).clicked() {
                    app.opt_cat = c;
                }
            }
        });
        ui.separator();
        ui.vertical(|ui| {
            ui.set_max_width(CONTENT_W - 240.0);
            match app.opt_cat {
                OptCat::General => opt_general(app, ui, k),
                OptCat::Language => opt_language(app, ui, k),
                OptCat::Fonts => opt_fonts(app, ui, k),
                OptCat::Editing => opt_editing(app, ui, k),
                OptCat::Saving => opt_saving(app, ui, k),
                OptCat::Updates => opt_updates(app, ui, k),
                OptCat::Shortcuts => opt_shortcuts(ui, k),
                OptCat::Advanced => opt_advanced(app, ui, k),
            }
        });
    });
}

fn hint(ui: &mut Ui, k: &Tok, t: &str) {
    ui.label(RichText::new(crate::i18n::tr(t)).small().color(k.dim));
}

fn opt_general(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    section(ui, k, "Allgemein");
    egui::Grid::new("opt_general").num_columns(2).spacing(vec2(18.0, 10.0)).show(ui, |ui| {
        ui.label(crate::i18n::tr("Name für Kommentare:"));
        ui.add(egui::TextEdit::singleline(&mut app.author).desired_width(220.0));
        ui.end_row();
        ui.label(crate::i18n::tr("Darstellung:"));
        ui.horizontal(|ui| {
            for (m, l) in [(UiMode::System, "Wie das System"), (UiMode::Light, "Hell"), (UiMode::Dark, "Dunkel")] {
                if ui.radio(app.ui_mode == m, crate::i18n::tr(l)).clicked() {
                    app.ui_mode = m;
                }
            }
        });
        ui.end_row();
        ui.label(crate::i18n::tr("Arbeitsfläche:"));
        ui.horizontal(|ui| {
            for (m, l) in [(CanvasMode::Light, "Hell"), (CanvasMode::Dark, "Dunkel"), (CanvasMode::FollowUi, "Wie die Oberfläche")] {
                if ui.radio(app.canvas_mode == m, crate::i18n::tr(l)).clicked() {
                    app.canvas_mode = m;
                }
            }
        });
        ui.end_row();
        ui.label("");
        hint(ui, k, "Hell zeigt die Map wie gedruckt, auch bei dunkler Oberfläche.");
        ui.end_row();
        ui.label(crate::i18n::tr("Zoom beim Öffnen"));
        ui.horizontal(|ui| {
            if ui.radio(app.fit_on_open, crate::i18n::tr("An Fenster anpassen")).clicked() {
                app.fit_on_open = true;
            }
            if ui.radio(!app.fit_on_open, "100 %").clicked() {
                app.fit_on_open = false;
            }
        });
        ui.end_row();
        ui.label(crate::i18n::tr("Animationen"));
        ui.checkbox(&mut app.animations, crate::i18n::tr("Animationen beim Klicken (wie in Office)"));
        ui.end_row();
    });
    ui.add_space(14.0);
    section(ui, k, "Ansicht");
    ui.checkbox(&mut app.minimap, crate::i18n::tr("Übersichtskarte unten rechts zeigen"));
    ui.checkbox(&mut app.mini_toolbar, crate::i18n::tr("Kleine Formatleiste über dem ausgewählten Punkt zeigen"));
    ui.checkbox(&mut app.show_panel, crate::i18n::tr("Seitenleiste mit Text, Notiz, Aufgabe …"));
}

fn opt_language(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    section(ui, k, "Sprache der Oberfläche");
    let system = crate::i18n::languages().iter().find(|l| l.code == crate::i18n::system_code()).map(|l| l.name).unwrap_or("English");
    let mut choice: Option<Option<String>> = None;
    if ui.radio(app.language.is_none(), format!("{} ({system})", crate::i18n::tr("Wie das System"))).clicked() {
        choice = Some(None);
    }
    ui.add_space(4.0);
    for l in crate::i18n::languages() {
        if ui.radio(app.language.as_deref() == Some(l.code), l.name).clicked() {
            choice = Some(Some(l.code.to_string()));
        }
    }
    if let Some(c) = choice {
        app.language = c;
        crate::i18n::set(app.language.as_deref());
    }
    hint(ui, k, "Wird sofort übernommen.");
    ui.add_space(8.0);
    hint(ui, k, "Weitere Sprachen: Katalog assets/i18n/<code>.tsv anlegen (Deutsch, Übersetzung).");
}

fn opt_fonts(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    section(ui, k, "Oberfläche");
    egui::Grid::new("opt_ui_font").num_columns(2).spacing(vec2(18.0, 10.0)).show(ui, |ui| {
        ui.label(crate::i18n::tr("Schrift der Oberfläche"));
        ui.vertical(|ui| {
            let office = Mindfrei::system_ui_font_available().map_or_else(|| crate::i18n::tr("auf diesem System nicht vorhanden").to_string(), |n| crate::i18n::tr_dyn(n).to_string());
            if ui.radio(app.ui_font.is_none(), crate::i18n::trf("Wie Office ({})", &[&office])).clicked() {
                app.set_ui_font(None);
            }
            ui.horizontal(|ui| {
                let own = app.ui_font.clone();
                if ui.radio(own.is_some(), crate::i18n::tr("Mitgelieferte Schrift:")).clicked() && own.is_none() {
                    app.set_ui_font(Some(crate::fonts::DEFAULT.to_string()));
                }
                let cur = own.unwrap_or_else(|| crate::fonts::DEFAULT.to_string());
                if let Some(Some(c)) = super::ribbon::font_picker(ui, "opt_ui_font_pick", &cur, false, false) {
                    app.set_ui_font(Some(c));
                }
            });
        });
        ui.end_row();
        ui.label("");
        hint(ui, k, "Menüband, Menüs und Dialoge; die Map behält ihre eigene Schrift. Wird sofort übernommen.");
        ui.end_row();
    });
    ui.add_space(14.0);
    section(ui, k, "Neue Maps");
    egui::Grid::new("opt_fonts").num_columns(2).spacing(vec2(18.0, 10.0)).show(ui, |ui| {
        ui.label(crate::i18n::tr("Standardschrift neuer Maps"));
        let cur = app.default_font.clone().unwrap_or_else(|| crate::fonts::DEFAULT.to_string());
        if let Some(c) = super::ribbon::font_picker(ui, "opt_default_font", &cur, false, false) {
            app.default_font = c.filter(|c| c != crate::fonts::DEFAULT);
        }
        ui.end_row();
    });
    ui.add_space(14.0);
    section(ui, k, "Schriften und Text");
    let mut group = "";
    egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
        for (name, g, _, _) in crate::fonts::FONTS {
            if *g != group {
                group = g;
                ui.add_space(6.0);
                ui.label(RichText::new(crate::i18n::tr(g)).small().color(k.dim));
            }
            ui.horizontal(|ui| {
                ui.add_sized([170.0, 22.0], egui::Label::new(*name));
                ui.label(RichText::new(crate::i18n::tr("Schriftbeispiel: Die Mindmap ordnet Gedanken.")).size(16.0).family(egui::FontFamily::Name((*name).into())));
            });
        }
    });
}

fn opt_editing(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    section(ui, k, "Bearbeiten und Auswahl");
    ui.checkbox(&mut app.marquee_select, crate::i18n::tr("Ziehen im Leeren wählt Punkte mit einem Rahmen aus (sonst: Fläche verschieben)"));
    hint(ui, k, "Fläche verschieben: rechte oder mittlere Maustaste, Leertaste + Ziehen oder Scrollen");
    ui.add_space(6.0);
    ui.checkbox(&mut app.free_move, crate::i18n::tr("Ziehen verschiebt Punkte frei (sonst: Umschalt + Ziehen); Alt beim Loslassen hängt um"));
    section(ui, k, "Rechtschreibung");
    ui.checkbox(&mut app.spell_check, crate::i18n::tr("Falsch geschriebene Wörter beim Schreiben rot unterstreichen"));
    let dicts = mindfrei_core::spell::available();
    ui.horizontal(|ui| {
        ui.label(crate::i18n::tr("Wörterbuch:"));
        let auto = crate::i18n::trf("Automatisch ({})", &[&app.spell_lang()]);
        let shown = app.spell_lang.clone().unwrap_or_else(|| auto.clone());
        egui::ComboBox::from_id_salt("spell_lang").selected_text(shown).show_ui(ui, |ui| {
            ui.selectable_value(&mut app.spell_lang, None, auto);
            for d in &dicts {
                ui.selectable_value(&mut app.spell_lang, Some(d.lang.clone()), &d.lang);
            }
        });
    });
    if dicts.is_empty() {
        hint(ui, k, "Kein Wörterbuch gefunden. Mindfrei nutzt Hunspell-Wörterbücher des Systems (Linux: Paket hunspell-de-de) oder von LibreOffice; eigener Ordner über MINDFREI_DICT_PATH.");
    } else {
        hint(ui, k, "Mindfrei nutzt Hunspell-Wörterbücher des Systems oder von LibreOffice. Eigene Wörter (Hinzufügen) gelten für alle Dateien.");
    }
}

fn opt_saving(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    section(ui, k, "Speichern und Wiederherstellung");
    ui.checkbox(&mut app.autosave, crate::i18n::tr("AutoSpeichern: Änderungen sofort in die geöffnete Datei schreiben"));
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.label(crate::i18n::tr("Absturzsicherung alle"));
        ui.add(egui::DragValue::new(&mut app.backup_secs).range(15..=900).speed(5));
        ui.label(crate::i18n::tr("Sekunden"));
    });
    hint(ui, k, "Ungespeicherte Änderungen werden in diesem Abstand zur Wiederherstellung nach einem Absturz gesichert.");
}

fn opt_updates(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    section(ui, k, "Updates");
    ui.checkbox(&mut app.auto_update, crate::i18n::tr("Beim Start nach Updates suchen (einmal täglich)"));
    #[cfg(not(target_arch = "wasm32"))]
    if ui.button(crate::i18n::tr("Jetzt nach Updates suchen")).clicked() {
        app.run("help.update");
    }
    ui.label(RichText::new(format!("{}: {}", crate::i18n::tr("Installierte Version"), env!("CARGO_PKG_VERSION"))).small().color(k.dim));
}

fn opt_shortcuts(ui: &mut Ui, k: &Tok) {
    section(ui, k, "Tastenkürzel");
    egui::Grid::new("opt_keys").striped(true).num_columns(2).spacing(vec2(24.0, 6.0)).show(ui, |ui| {
        for (key, what) in super::SHORTCUTS {
            ui.label(RichText::new(super::keys(key)).monospace());
            ui.label(crate::i18n::tr(what));
            ui.end_row();
        }
    });
}

fn opt_advanced(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    section(ui, k, "Optionen für Agenten (MCP)");
    hint(ui, k, "Zeigt die Einstellung für Agenten wie Claude Desktop:");
    let snippet = r#"{ "mcpServers": { "mindfrei": { "command": "mindfrei-cli", "args": ["mcp", "/pfad/zur/map.mm"] } } }"#;
    let mut s = snippet.to_string();
    ui.add(egui::TextEdit::multiline(&mut s).code_editor().desired_rows(2).desired_width(f32::INFINITY));
    if ui.button(crate::i18n::tr("Kopieren")).clicked() {
        ui.ctx().copy_text(snippet.into());
    }
    ui.add_space(18.0);
    section(ui, k, "Einstellungen zurücksetzen");
    if ui.button(crate::i18n::tr("Alle Einstellungen auf Standard")).clicked() {
        app.reset_settings();
    }
}
