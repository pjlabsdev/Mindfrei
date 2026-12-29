//! Seiten Drucken und Exportieren.

use crate::app::syslook::SysUi as _;
use super::*;

pub(super) fn print_page(app: &mut Mindfrei, ui: &mut Ui, k: &Tok, out: &mut Out) {
    // im schmalen Fenster steht die Vorschau unter den Einstellungen
    #[cfg(not(target_arch = "wasm32"))]
    let below = ui.available_width() < 700.0;
    ui.horizontal_top(|ui| {
        ui.vertical(|ui| {
            ui.set_width(400.0);
            // wie in Word: zuerst der Knopf, darunter die Einstellungen
            #[cfg(not(target_arch = "wasm32"))]
            {
                app.printing.focus |= out.fresh;
                if app.printer_block(ui, k) {
                    out.close = true;
                }
            }
            ui.add_space(18.0);
            content_choice(app, ui, k, "Was drucken", true);
            ui.add_space(18.0);
            page_setup(app, ui, k, true);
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
pub(crate) const IMAGE_TYPES: [FileType; 8] = [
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
                if ui.selectable_value(&mut app.export_cat, cat, crate::i18n::tr(label)).clicked() {
                    app.export_folded = false;
                }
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
                    app.export_folded = false;
                }
            }
        });
        // senkrechte Trennlinie wie in Word
        let (line, _) = ui.allocate_exact_size(vec2(25.0, page_height(ui)), Sense::hover());
        let choice = ui.vertical(|ui| {
            ui.set_width(if narrow && app.export_cat != ExportCat::FileType { 440.0 } else { 500.0 });
            export_choice(app, ui, k);
        });
        ui.painter().vline(line.center().x, line.top()..=line.bottom().max(choice.response.rect.bottom()), Stroke::new(1.0, k.separator));
        // Vorschau rechts daneben, wenn das Fenster breit genug ist
        #[cfg(not(target_arch = "wasm32"))]
        if app.export_cat != ExportCat::FileType && ui.available_width() > 280.0 {
            ui.add_space(16.0);
            let paged = app.export_cat == ExportCat::Pdf || app.export_choice.on_sheet;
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
                "Papierformat, Maßstab, Rahmen und Schriftkopf sind unten wählbar",
                "Der Inhalt lässt sich nicht einfach ändern",
                "Kostenlose PDF-Viewer gibt es für jedes System",
            ] {
                ui.label(RichText::new(format!("•  {}", crate::i18n::tr(b))).color(k.text));
                ui.add_space(2.0);
            }
            ui.add_space(12.0);
            // der Knopf steht wie in Word vor den Einstellungen, damit er ohne Rollen zu sehen ist
            if big_button(ui, k, Icon::Print, "PDF-Dokument\nerstellen").clicked() {
                do_export(app, "pdf");
            }
            ui.add_space(8.0);
            ui.sys_checkbox(&mut app.beh.open_pdf, crate::i18n::tr("PDF nach dem Erstellen öffnen"));
            exported(app, ui, k);
            ui.add_space(14.0);
            content_choice(app, ui, k, "Was exportieren", true);
            ui.add_space(18.0);
            page_setup(app, ui, k, false);
        }
        ExportCat::Image => {
            type_choice(ui, k, &[("Bildformate", &IMAGE_TYPES)], &mut app.export_image, &mut app.export_folded);
            if big_button(ui, k, Icon::Image, "Bild\nerstellen").clicked() {
                let kind = app.export_image;
                do_export(app, kind);
            }
            exported(app, ui, k);
            ui.add_space(14.0);
            content_choice(app, ui, k, "Was exportieren", true);
            ui.add_space(18.0);
            section(ui, k, "Blatt");
            ui.sys_checkbox(&mut app.export_choice.on_sheet, crate::i18n::tr("Als ganzes Blatt mit Papierformat, Rahmen und Schriftkopf"))
                .tip(crate::i18n::tr("Jedes Blatt wird ein eigenes Bild in 300 dpi; sonst zeigt das Bild nur den Inhalt"));
            if app.export_choice.on_sheet {
                ui.add_space(14.0);
                page_setup(app, ui, k, false);
            }
        }
        ExportCat::FileType => {
            type_choice(ui, k, &FILE_TYPES, &mut app.export_doc, &mut app.export_folded);
            content_choice(app, ui, k, "Was exportieren", app.export_doc == "ps");
            ui.add_space(14.0);
            if big_button(ui, k, Icon::Save, "Speichern\nunter").clicked() {
                let kind = app.export_doc;
                do_export(app, kind);
            }
            exported(app, ui, k);
            ui.add_space(18.0);
            section(ui, k, "Weitere Exporte");
            if tile_row(ui, k, Icon::Export, "Stapelexport …", "Mehrere Mindmap-Dateien auf einmal exportieren").clicked() {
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

/// Was gerade entstanden ist, mit dem Weg dorthin.
fn exported(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(p) = app.exported.clone() {
        ui.add_space(10.0);
        let name = p.file_name().unwrap_or_default().to_string_lossy();
        ui.add(egui::Label::new(RichText::new(crate::i18n::trf("Erstellt: {}", &[&name])).color(k.text)).truncate()).tip(p.display().to_string());
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            if ui.button(crate::i18n::tr("Datei öffnen")).clicked() {
                app.open_outside(&p);
            }
            if ui.button(crate::i18n::tr("Im Ordner zeigen")).clicked() {
                app.show_in_folder(&p);
            }
        });
    }
    #[cfg(target_arch = "wasm32")]
    let _ = (app, ui, k);
}

pub(super) fn do_export(app: &mut Mindfrei, kind: &str) {
    #[cfg(not(target_arch = "wasm32"))]
    app.export(kind);
    #[cfg(target_arch = "wasm32")]
    let _ = (app, kind);
}
