//! Seiten Drucken und Exportieren.

use crate::app::syslook::SysUi as _;
use super::*;

pub(super) fn print_page(app: &mut Mindfrei, ui: &mut Ui, k: &Tok, out: &mut Out) {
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
                    ui.sys_radio_value(&mut ps.orientation, Orientation::Auto, crate::i18n::tr("Automatisch"));
                    ui.sys_radio_value(&mut ps.orientation, Orientation::Portrait, crate::i18n::tr("Hoch"));
                    ui.sys_radio_value(&mut ps.orientation, Orientation::Landscape, crate::i18n::tr("Quer"));
                });
                ui.end_row();
                ui.label(crate::i18n::tr("Rand"));
                if ps.sides.is_some() {
                    // Ränder je Seite: kein einzelner Wert passt, deshalb alle vier zeigen
                    let [l, t, r, b] = ps.margins().map(|v| crate::app::ribbon::mm_text(v.into()));
                    ui.horizontal(|ui| {
                        ui.label(format!("{t} / {b} / {l} / {r} mm")).on_hover_text(crate::i18n::tr("Oben / Unten / Links / Rechts"));
                        if ui.button(crate::i18n::tr("Überall gleich")).clicked() {
                            ps.sides = None;
                        }
                    });
                } else {
                    let slider = crate::app::syslook::Slider::new(&mut ps.margin_mm, 0.0..=40.0).suffix(" mm").fixed_decimals(0);
                    ui.add(slider).on_hover_text(crate::i18n::tr("Gilt für alle vier Seiten; einzeln im Register Papierformat"));
                }
                ui.end_row();
                ui.label(crate::i18n::tr("Maßstab"));
                ui.horizontal(|ui| {
                    ui.add_enabled_ui(!ps.fit_one, |ui| {
                        if let Some(pct) = crate::app::ribbon::scale_picker(ui, "pj_print_scale", ps.scale_pct) {
                            ps.scale_pct = pct;
                        }
                    });
                    ui.sys_checkbox(&mut ps.fit_one, crate::i18n::tr("Auf ein Blatt verkleinern"));
                });
                ui.end_row();
                ui.label(crate::i18n::tr("Hintergrund"));
                ui.sys_checkbox(&mut ps.background, crate::i18n::tr("Hintergrundfarbe mitdrucken"));
                ui.end_row();
                ui.label(crate::i18n::tr("Schriftkopf"));
                if ui.sys_checkbox(&mut ps.title_block.on, crate::i18n::tr("Schriftkopf zeigen")).changed() && ps.title_block.on && ps.title_block.fields.is_empty() {
                    ps.title_block.fields = crate::page::TITLE_BLOCK_DEFAULT.iter().map(|(l, v)| (l.to_string(), v.to_string())).collect();
                }
                ui.end_row();
                ui.label(crate::i18n::tr("Zeichnungsrahmen"));
                ui.horizontal(|ui| {
                    egui::ComboBox::from_id_salt("pj_frame_kind").selected_text(crate::i18n::tr(ps.frame.kind.name())).show_ui(ui, |ui| {
                        for (kind, _, name) in crate::page::FrameKind::ALL {
                            ui.selectable_value(&mut ps.frame.kind, kind, crate::i18n::tr(name));
                        }
                    });
                    ui.add_enabled(ps.frame.on(), crate::app::syslook::Check::new(&mut ps.frame.filing, crate::i18n::tr("Heftrand")));
                });
                ui.end_row();
                ui.label(crate::i18n::tr("Arbeitsfläche"));
                ui.sys_checkbox(&mut ps.canvas, crate::i18n::tr("Blatt auf der Arbeitsfläche zeigen"));
                ui.end_row();
                ui.label("");
                ui.add_enabled(ps.canvas && !ps.fit_one, crate::app::syslook::Check::new(&mut ps.fixed, crate::i18n::tr("Blatt fixieren")))
                    .on_hover_text(crate::i18n::tr("Zweige verschieben das Blatt nicht mit"));
                ui.end_row();
                let on = ps.canvas && !ps.fit_one && ps.fixed;
                ui.label(crate::i18n::tr("Map ragt hinaus"));
                ui.add_enabled_ui(on, |ui| {
                    egui::ComboBox::from_id_salt("pj_sheet_overflow").width(210.0).selected_text(crate::i18n::tr(crate::page::Overflow::ALL.iter().find(|o| o.0 == ps.overflow).map_or("", |o| o.2))).show_ui(ui, |ui| {
                        for (o, _, name) in crate::page::Overflow::ALL {
                            ui.selectable_value(&mut ps.overflow, o, crate::i18n::tr(name));
                        }
                    });
                });
                ui.end_row();
                ui.label(crate::i18n::tr("Anderes Papier"));
                ui.add_enabled_ui(on, |ui| {
                    egui::ComboBox::from_id_salt("pj_sheet_change").width(210.0).selected_text(crate::i18n::tr(crate::page::OnChange::ALL.iter().find(|o| o.0 == ps.on_change).map_or("", |o| o.2))).show_ui(ui, |ui| {
                        for (o, _, name) in crate::page::OnChange::ALL {
                            ui.selectable_value(&mut ps.on_change, o, crate::i18n::tr(name));
                        }
                    });
                });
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
        let [il, it, ir, ib] = ps.insets();
        p.rect_stroke(Rect::from_min_max(page.min + vec2(il, it) * s, page.max - vec2(ir, ib) * s), 0.0, Stroke::new(1.0, k.border), StrokeKind::Inside);
        if ps.frame.on() {
            for r in 0..sheets.rows {
                for c in 0..sheets.cols {
                    let top = page.min + vec2(c as f32 * sheets.page.0, r as f32 * sheets.page.1) * s;
                    draw::paint_frame(p, &ps, sheets.page, top, s, if ps.background { t.text } else { Color32::from_gray(40) });
                }
            }
        }
        if ps.title_block.visible() {
            let n = sheets.count();
            for r in 0..sheets.rows {
                for c in 0..sheets.cols {
                    if ps.title_block.on_page(r * sheets.cols + c + 1, n) {
                        let ((x, y, w, h), _) = ps.title_cells(sheets.page);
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
        let (wmm, hmm, ratio) = (format!("{wmm:.0}"), format!("{hmm:.0}"), crate::page::scale_ratio(sheets.scale));
        let info = if n > 1 { crate::i18n::trf("{} × {} mm · {} Seiten · Maßstab {}", &[&wmm, &hmm, &n, &ratio]) } else { crate::i18n::trf("{} × {} mm · Maßstab {}", &[&wmm, &hmm, &ratio]) };
        p.text(pos2(page.center().x, page.bottom() + 16.0), Align2::CENTER_CENTER, info, FontId::proportional(12.0), k.dim);
    });
    let moved = ps.paper != before.paper || ps.orientation != before.orientation;
    if ps.fixed != before.fixed || (moved && ps.on_change == crate::page::OnChange::Center) {
        ps.pin = None;
    }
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
pub(super) const IMAGE_TYPES: [(&str, &str, &str); 8] = [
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
pub(super) type FileType = (&'static str, &'static str, &'static str);

/// Dateitypen in Gruppen
pub(super) const FILE_TYPES: [(&str, &[FileType]); 3] = [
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
pub(super) fn export_page(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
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

pub(super) fn do_export(app: &mut Mindfrei, kind: &str) {
    #[cfg(not(target_arch = "wasm32"))]
    app.export(kind);
    #[cfg(target_arch = "wasm32")]
    let _ = (app, kind);
}

/// Seitenauswahl, nur bei Dateien mit mehreren Seiten.
pub(super) fn pages_choice(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    if app.s.map.page_count() <= 1 {
        return;
    }
    ui.horizontal(|ui| {
        ui.label(RichText::new(crate::i18n::tr("Seiten:")).color(k.text));
        ui.sys_radio_value(&mut app.export_all_pages, false, crate::i18n::tr("Nur aktuelle Seite"));
        ui.sys_radio_value(&mut app.export_all_pages, true, crate::i18n::tr("Alle Seiten"));
    });
    if app.export_all_pages {
        ui.label(RichText::new(crate::i18n::tr("Bilder und SVG: eine Datei je Seite; PDF, Word, Excel, PowerPoint, XMind und Textformate: alle Seiten in einer Datei")).small().color(k.dim));
    }
}
