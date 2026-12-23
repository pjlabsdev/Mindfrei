//! Seiten Drucken und Exportieren.

use crate::app::syslook::SysUi as _;
use super::*;

pub(super) fn print_page(app: &mut Mindfrei, ui: &mut Ui, k: &Tok, out: &mut Out) {
    use crate::page::{Orientation, PageSetup, PAPERS};
    let mut ps = app.s.map.style.page.as_deref().map(PageSetup::decode).unwrap_or_default();
    let before = ps.clone();
    // im schmalen Fenster steht die Vorschau unter den Einstellungen
    #[cfg(not(target_arch = "wasm32"))]
    let below = ui.available_width() < 700.0;
    ui.horizontal_top(|ui| {
        ui.vertical(|ui| {
            ui.set_width(400.0);
            // wie in Word: zuerst der Knopf, darunter die Einstellungen
            #[cfg(not(target_arch = "wasm32"))]
            {
                if app.printer_block(ui, k) {
                    out.close = true;
                }
                ui.add_space(12.0);
                if tile_row(ui, k, Icon::Open, "Im PDF-Programm öffnen …", "Ansehen und mit allen Einstellungen drucken").clicked() {
                    app.run("file.print");
                    out.close = true;
                }
                ui.add_space(6.0);
                if tile_row(ui, k, Icon::Export, "Als PDF speichern …", "Vektor-PDF in diesem Papierformat").clicked() {
                    app.run("file.export.pdf");
                }
            }
            ui.add_space(18.0);
            content_choice(app, ui, k, "Was drucken", true);
            ui.add_space(18.0);
            ui.label(RichText::new(crate::i18n::tr("Seite einrichten")).size(15.0).strong().color(k.text));
            ui.add_space(8.0);
            egui::Grid::new("page").num_columns(2).spacing(vec2(12.0, 10.0)).show(ui, |ui| {
                ui.label(crate::i18n::tr("Papierformat"));
                crate::app::syslook::combo("paper").width(210.0).selected_text(crate::i18n::tr_dyn(&ps.label())).show_ui(ui, |ui| {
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
                    crate::app::syslook::field_row(ui, |ui| {
                        crate::app::syslook::spin(ui, &mut ps.custom.0, 20.0..=5000.0, 1.0, 88.0, |d| d.max_decimals(1).suffix(" mm"));
                        ui.label(crate::i18n::tr("×"));
                        crate::app::syslook::spin(ui, &mut ps.custom.1, 20.0..=5000.0, 1.0, 88.0, |d| d.max_decimals(1).suffix(" mm"));
                    });
                    ui.end_row();
                }
                ui.label(crate::i18n::tr("Ausrichtung"));
                crate::app::syslook::field_row(ui, |ui| {
                    ui.sys_radio_value(&mut ps.orientation, Orientation::Auto, crate::i18n::tr("Automatisch"));
                    ui.sys_radio_value(&mut ps.orientation, Orientation::Portrait, crate::i18n::tr("Hoch"));
                    ui.sys_radio_value(&mut ps.orientation, Orientation::Landscape, crate::i18n::tr("Quer"));
                });
                ui.end_row();
                ui.label(crate::i18n::tr("Rand"));
                if ps.sides.is_some() {
                    // Ränder je Seite: kein einzelner Wert passt, deshalb alle vier zeigen
                    let [l, t, r, b] = ps.margins().map(|v| crate::app::ribbon::mm_text(v.into()));
                    crate::app::syslook::field_row(ui, |ui| {
                        ui.label(format!("{t} / {b} / {l} / {r} mm")).tip(crate::i18n::tr("Oben / Unten / Links / Rechts"));
                        if ui.button(crate::i18n::tr("Überall gleich")).clicked() {
                            ps.sides = None;
                        }
                    });
                } else {
                    let slider = crate::app::syslook::Slider::new(&mut ps.margin_mm, 0.0..=40.0).suffix(" mm").fixed_decimals(0);
                    ui.add(slider).tip(crate::i18n::tr("Gilt für alle vier Seiten; einzeln im Register Papierformat"));
                }
                ui.end_row();
                ui.label(crate::i18n::tr("Maßstab"));
                crate::app::syslook::field_row(ui, |ui| {
                    use crate::export::View as Shown;
                    let view = app.export_choice.view.unwrap_or_else(|| app.shown_view());
                    // ohne Blatt auf der Arbeitsfläche kommt die Map immer ganz auf ein Blatt
                    let mut one = ps.fit_one || (view == Shown::Map && !ps.canvas);
                    ui.add_enabled_ui(!one, |ui| {
                        if let Some(pct) = crate::app::ribbon::scale_picker(ui, "pj_print_scale", ps.scale_pct) {
                            ps.scale_pct = pct;
                            ps.canvas |= view == Shown::All;
                        }
                    });
                    if ui.sys_checkbox(&mut one, crate::i18n::tr("Auf ein Blatt verkleinern")).changed() {
                        ps.fit_one = one;
                        ps.canvas |= !one && matches!(view, Shown::Map | Shown::All);
                    }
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
                crate::app::syslook::field_row(ui, |ui| {
                    crate::app::syslook::combo("pj_frame_kind").selected_text(crate::i18n::tr(ps.frame.kind.name())).show_ui(ui, |ui| {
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
                    .tip(crate::i18n::tr("Zweige verschieben das Blatt nicht mit"));
                ui.end_row();
                let on = ps.canvas && !ps.fit_one && ps.fixed;
                ui.label(crate::i18n::tr("Map ragt hinaus"));
                ui.add_enabled_ui(on, |ui| {
                    crate::app::syslook::combo("pj_sheet_overflow").width(210.0).selected_text(crate::i18n::tr(crate::page::Overflow::ALL.iter().find(|o| o.0 == ps.overflow).map_or("", |o| o.2))).show_ui(ui, |ui| {
                        for (o, _, name) in crate::page::Overflow::ALL {
                            ui.selectable_value(&mut ps.overflow, o, crate::i18n::tr(name));
                        }
                    });
                });
                ui.end_row();
                ui.label(crate::i18n::tr("Anderes Papier"));
                ui.add_enabled_ui(on, |ui| {
                    crate::app::syslook::combo("pj_sheet_change").width(210.0).selected_text(crate::i18n::tr(crate::page::OnChange::ALL.iter().find(|o| o.0 == ps.on_change).map_or("", |o| o.2))).show_ui(ui, |ui| {
                        for (o, _, name) in crate::page::OnChange::ALL {
                            ui.selectable_value(&mut ps.on_change, o, crate::i18n::tr(name));
                        }
                    });
                });
                ui.end_row();
            });
        });
        #[cfg(not(target_arch = "wasm32"))]
        if !below {
            ui.add_space(30.0);
            preview_column(app, ui, k, true);
        }
    });
    #[cfg(not(target_arch = "wasm32"))]
    if below {
        ui.add_space(24.0);
        preview_column(app, ui, k, true);
    }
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
pub(crate) const IMAGE_TYPES: [(&str, &str, &str); 8] = [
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
pub(crate) type FileType = (&'static str, &'static str, &'static str);

/// Dateitypen in Gruppen
pub(crate) const FILE_TYPES: [(&str, &[FileType]); 3] = [
    (
        "Office-Dateitypen",
        &[
            ("docx", "Word-Dokument", "Gliederung mit Überschriften, Listen, Notizen und Aufgaben"),
            ("xlsx", "Excel-Arbeitsmappe", "Alle Punkte als Liste, Gantt-Diagramm oder Kanban-Tafel"),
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
    const CATS: [(ExportCat, Icon, &str); 3] = [
        (ExportCat::Pdf, Icon::Print, "PDF-Dokument erstellen"),
        (ExportCat::Image, Icon::Image, "Bild erstellen"),
        (ExportCat::FileType, Icon::Export, "Dateityp ändern"),
    ];
    // im sehr schmalen Fenster steht die Wahl der Aufgabe über der Seite
    if ui.available_width() < 700.0 {
        ui.horizontal_wrapped(|ui| {
            grey_choice(ui, k);
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            for (cat, _, label) in CATS {
                ui.selectable_value(&mut app.export_cat, cat, crate::i18n::tr(label));
            }
        });
        ui.add_space(16.0);
        ui.set_max_width(ui.available_width().min(500.0));
        export_choice(app, ui, k);
        return;
    }
    // im Standardfenster rücken die Spalten zusammen, damit die Vorschau Platz hat
    let narrow = ui.available_width() < 1150.0;
    ui.horizontal_top(|ui| {
        ui.vertical(|ui| {
            ui.set_width(if narrow { 215.0 } else { 250.0 });
            for (cat, icon, label) in CATS {
                if cat_item(ui, k, icon, label, app.export_cat == cat).clicked() {
                    app.export_cat = cat;
                }
            }
        });
        // senkrechte Trennlinie wie in Word
        let (line, _) = ui.allocate_exact_size(vec2(25.0, page_height(ui)), Sense::hover());
        let choice = ui.vertical(|ui| {
            ui.set_width(if narrow && app.export_cat == ExportCat::Pdf { 440.0 } else { 500.0 });
            export_choice(app, ui, k);
        });
        ui.painter().vline(line.center().x, line.top()..=line.bottom().max(choice.response.rect.bottom()), Stroke::new(1.0, k.separator));
        // Vorschau rechts daneben, wenn das Fenster breit genug ist
        #[cfg(not(target_arch = "wasm32"))]
        if app.export_cat != ExportCat::FileType && ui.available_width() > 280.0 {
            ui.add_space(16.0);
            let paged = app.export_cat == ExportCat::Pdf;
            preview_column(app, ui, k, paged);
        }
    });
}

/// Erklärung, Auswahl und Schaltfläche der gewählten Aufgabe.
fn export_choice(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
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
            content_choice(app, ui, k, "Was exportieren", true);
            ui.add_space(14.0);
            if big_button(ui, k, Icon::Print, "PDF-Dokument\nerstellen").clicked() {
                do_export(app, "pdf");
            }
        }
        ExportCat::Image => {
            section(ui, k, "Bildformate");
            type_grid(ui, k, &IMAGE_TYPES, &mut app.export_image);
            ui.add_space(12.0);
            content_choice(app, ui, k, "Was exportieren", true);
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
            content_choice(app, ui, k, "Was exportieren", app.export_doc == "ps");
            ui.add_space(14.0);
            if big_button(ui, k, Icon::Save, "Speichern\nunter").clicked() {
                let kind = app.export_doc;
                do_export(app, kind);
            }
            ui.add_space(18.0);
            section(ui, k, "Weitere Exporte");
            if tile_row(ui, k, Icon::Print, "Stapelexport …", "Mehrere Mindmap-Dateien auf einmal exportieren, Format und Inhalt wählbar").clicked() {
                app.run("file.exportBatch");
            }
        }
    }
}

/// Höhe, die unter der Überschrift der Seite ohne Rollen zu sehen ist.
fn page_height(ui: &Ui) -> f32 {
    (ui.clip_rect().height() - 122.0).max(300.0)
}

/// Vorschau über die ganze Höhe wie in Word; sie bleibt beim Rollen der Einstellungen stehen.
#[cfg(not(target_arch = "wasm32"))]
fn preview_column(app: &mut Mindfrei, ui: &mut Ui, k: &Tok, paged: bool) {
    let size = vec2((ui.available_width() - 8.0).clamp(260.0, 1100.0), page_height(ui));
    ui.vertical(|ui| {
        ui.add_space((ui.clip_rect().top() + 26.0 - ui.cursor().top()).max(0.0));
        preview(app, ui, k, size, paged);
    });
}

pub(super) fn do_export(app: &mut Mindfrei, kind: &str) {
    #[cfg(not(target_arch = "wasm32"))]
    app.export(kind);
    #[cfg(target_arch = "wasm32")]
    let _ = (app, kind);
}
