//! Menüs und Felder des Menübands für den Schnellzugriff: derselbe Knopf mit demselben Inhalt wie
//! im Menüband, nur in der Form der Symbolleiste.

use super::*;
use crate::app::ribbon as r;
use crate::app::table_ui as t;
use std::cell::Cell;

/// Name (deutsch), Kennung und Register jedes Menüs
pub const MENUS: &[(&str, &str, &str)] = &[
    ("Einfügeoptionen", "menu.paste", "Start"),
    ("Kopieren als", "menu.copy", "Start"),
    ("Schriftart (Feld)", "menu.font", "Start"),
    ("Schrift der ganzen Map", "menu.mapFont", "Layout"),
    ("Schriftgröße (Feld)", "menu.fontSize", "Start"),
    ("Groß-/Kleinschreibung", "menu.case", "Start"),
    ("Hervorhebungsfarbe", "menu.highlight", "Start"),
    ("Schriftfarbe", "menu.fontColor", "Start"),
    ("Zeilenabstand", "menu.lineSpacing", "Start"),
    ("Sortieren und anordnen", "menu.arrange", "Start"),
    ("Formatvorlagen", "menu.topicStyles", "Start"),
    ("Auswählen", "menu.select", "Start"),
    ("Weitere Themen", "menu.topics", "Einfügen"),
    ("Bild (Menü)", "menu.picture", "Einfügen"),
    ("Weitere Inhalte", "menu.contents", "Einfügen"),
    ("Tabelle (Menü)", "menu.table", "Einfügen"),
    ("Cliparts", "menu.clipart", "Einfügen"),
    ("Kopfzeile bearbeiten", "menu.header", "Einfügen"),
    ("Fußzeile bearbeiten", "menu.footer", "Einfügen"),
    ("Seitenzahl (Menü)", "menu.pageNumber", "Einfügen"),
    ("Zeichnungsrahmen", "menu.frame", "Einfügen"),
    ("Astfarbe", "menu.branchColor", "Format"),
    ("Symbolbibliothek", "menu.icons", "Einfügen"),
    ("Form des Themas", "menu.shape", "Format"),
    ("Motiv", "menu.motif", "Format"),
    ("Rahmen des Themas", "menu.border", "Format"),
    ("Füllung des Themas", "menu.fill", "Format"),
    ("Formeffekte", "menu.topicEffects", "Format"),
    ("Größe des Themas", "menu.topicSize", "Format"),
    ("Astlinie", "menu.branchLine", "Format"),
    ("Form der Beziehung", "menu.relationShape", "Linienformat"),
    ("Farbe der Beziehung", "menu.relationColor", "Linienformat"),
    ("Stärke der Beziehung", "menu.relationWidth", "Linienformat"),
    ("Ansatz der Beziehung", "menu.relationSide", "Linienformat"),
    ("Liniensprung der Beziehung", "menu.relationJump", "Linienformat"),
    ("Alle Designs", "menu.designs", "Layout"),
    ("Farben der Map", "menu.colors", "Layout"),
    ("Seitenfarbe und Muster", "menu.background", "Layout"),
    ("Wasserzeichen", "menu.watermark", "Layout"),
    ("Ausrichtung des Blatts", "menu.orientation", "Layout"),
    ("Druckmaßstab", "menu.scale", "Layout"),
    ("Alle Anordnungen", "menu.layouts", "Gestalten"),
    ("Ausrichtung der Äste", "menu.direction", "Gestalten"),
    ("Freie Themen ausrichten", "menu.alignFree", "Gestalten"),
    ("Linienführung", "menu.line", "Gestalten"),
    ("Sprache der Rechtschreibung", "menu.language", "Überprüfen"),
    ("Tempo beim Vorlesen", "menu.speechRate", "Überprüfen"),
    ("Kommentare löschen", "menu.commentDelete", "Überprüfen"),
    ("Markup der Änderungen", "menu.markup", "Überprüfen"),
    #[cfg(not(target_arch = "wasm32"))]
    ("Versionen (Menü)", "menu.versions", "Überprüfen"),
    ("Alle Änderungen (Menü)", "menu.allChanges", "Überprüfen"),
    ("Schützen", "menu.protect", "Überprüfen"),
    ("Gespeicherte Ansichten", "menu.views", "Daten"),
    ("Zitierweise", "menu.citeStyle", "Daten"),
    ("Papier hell oder dunkel", "menu.paperMode", "Ansicht"),
    ("Fenster wechseln", "menu.windows", "Ansicht"),
    ("Makros", "menu.macros", "Ansicht"),
    ("Papiergröße", "menu.paperSize", "Papierformat"),
    ("Seitenränder", "menu.margins", "Papierformat"),
    ("Seitenfarbe", "menu.paperColor", "Papierformat"),
    ("Blattlage", "menu.sheetBehaviour", "Papierformat"),
    ("Am Raster ausrichten", "menu.alignGrid", "Raster"),
    ("Hauptlinien des Rasters", "menu.gridMajor", "Raster"),
    ("Rasterfarbe", "menu.gridColor", "Raster"),
    ("Stelle am Raster", "menu.gridAnchor", "Raster"),
    ("Alle Vorlagen des Schriftkopfs", "menu.sheetTemplates", "Schriftkopf"),
    ("Blätter mit Schriftkopf", "menu.sheetPages", "Schriftkopf"),
    ("Größe des Schriftkopfs", "menu.sheetSize", "Schriftkopf"),
    ("Platzhalter", "menu.placeholder", "Schriftkopf"),
    ("Feldbreite", "menu.fieldWidth", "Schriftkopf"),
    ("Bildkorrekturen", "menu.pictureAdjust", "Bildformat"),
    ("Bildfarbe", "menu.pictureColor", "Bildformat"),
    ("Bildeffekte", "menu.pictureEffects", "Bildformat"),
    ("Bildtransparenz", "menu.pictureTransparency", "Bildformat"),
    ("Bildqualität", "menu.pictureCompress", "Bildformat"),
    ("Alternativtext", "menu.pictureAlt", "Bildformat"),
    ("Bildform", "menu.pictureShape", "Bildformat"),
    ("Bildrahmen", "menu.pictureFrame", "Bildformat"),
    ("Bildposition", "menu.picturePosition", "Bildformat"),
    ("Bild spiegeln", "menu.pictureFlip", "Bildformat"),
    ("Bildgröße", "menu.pictureSize", "Bildformat"),
    ("Tabellenformatvorlagen", "menu.tableStyles", "Tabellenentwurf"),
    ("Schattierung der Zellen", "menu.shading", "Tabellenentwurf"),
    ("Rahmen der Zellen", "menu.borders", "Tabellenentwurf"),
    ("Stiftfarbe", "menu.penColor", "Tabellenentwurf"),
    ("Stiftart", "menu.penLine", "Tabellenentwurf"),
    ("Stiftstärke", "menu.penWidth", "Tabellenentwurf"),
    ("In der Tabelle auswählen", "menu.tableSelect", "Tabellenlayout"),
    ("In der Tabelle löschen", "menu.tableDelete", "Tabellenlayout"),
    ("Zellengröße", "menu.cellSize", "Tabellenlayout"),
    ("Spaltenbreite anpassen", "menu.tableFit", "Tabellenlayout"),
];

pub fn menu_of(id: &str) -> Option<&'static (&'static str, &'static str, &'static str)> {
    MENUS.iter().find(|m| m.1 == id)
}

/// Beschriftung und Kennung des Knopfs, der gerade für die Symbolleiste gezeichnet wird
type Solo = (&'static str, Option<String>);

thread_local! {
    static SOLO: Cell<Option<Solo>> = const { Cell::new(None) };
}

/// Zeichnet den nächsten Knopf eines Menüband-Menüs in der Form der Symbolleiste. Gilt nur für
/// den ersten Knopf: Schaltflächen im aufgeklappten Menü sehen aus wie immer.
pub(in crate::app) fn solo(ui: &mut Ui, k: &Tok, tip: &str, on: bool, gate: &Gate) -> Option<egui::Response> {
    let (id, label) = SOLO.take()?;
    Some(menu_btn(ui, k, id, label.as_deref(), tip, on, gate))
}

/// Menü oder Feld der Symbolleiste zeichnen.
pub(super) fn show_menu(app: &mut Mindfrei, ui: &mut Ui, k: &Tok, id: &str, label: Option<&str>) {
    let Some(&(_, id, _)) = menu_of(id) else { return };
    match id {
        "menu.font" => return r::node_font_field(app, ui, "pj_font_quick"),
        "menu.mapFont" => return r::map_font_field(app, ui, "pj_font_map_quick"),
        "menu.fontSize" => return r::node_size_field(app, ui, "quick"),
        _ => {}
    }
    SOLO.set(Some((id, label.map(String::from))));
    let ps = app.page_setup();
    match id {
        "menu.paste" => r::paste_button(app, ui, k),
        "menu.copy" => r::copy_button(app, ui, k),
        "menu.case" => r::case_button(app, ui, k),
        "menu.highlight" => r::highlight_button(app, ui, k),
        "menu.fontColor" => r::text_color_button(app, ui, k),
        "menu.lineSpacing" => r::line_spacing_button(app, ui, k),
        "menu.arrange" => r::arrange_button(app, ui, k),
        "menu.topicStyles" => r::styles_button(app, ui, k, false),
        "menu.select" => r::select_button(app, ui, k),
        "menu.topics" => r::topic_more_button(app, ui, k),
        "menu.picture" => r::picture_button(app, ui, k),
        "menu.contents" => r::content_more_button(app, ui, k),
        "menu.table" => r::table_button(app, ui, k),
        "menu.clipart" => r::clipart_button(app, ui, k),
        "menu.header" => r::band_button(app, ui, k, &ps, false),
        "menu.footer" => r::band_button(app, ui, k, &ps, true),
        "menu.pageNumber" => r::page_number_button(app, ui, k, &ps),
        "menu.branchColor" => r::branch_color_button(app, ui, k),
        "menu.icons" => r::icons_button(app, ui, k, "Weitere"),
        "menu.shape" => r::shape_button(app, ui, k),
        "menu.motif" => r::motif_button(app, ui, k),
        "menu.border" => r::border_button(app, ui, k),
        "menu.fill" => r::fill_button(app, ui, k),
        "menu.topicEffects" => r::topic_effects_button(app, ui, k),
        "menu.topicSize" => r::topic_size_button(app, ui, k),
        "menu.branchLine" => r::branch_line_button(app, ui, k),
        "menu.relationShape" => r::line_shape_button(app, ui, k),
        "menu.relationColor" => r::line_color_button(app, ui, k),
        "menu.relationWidth" => r::line_width_button(app, ui, k),
        "menu.relationSide" => r::line_side_button(app, ui, k),
        "menu.relationJump" => r::line_jump_button(app, ui, k),
        "menu.designs" => r::designs_button(app, ui, k, false),
        "menu.colors" => r::colors_button(app, ui, k, false),
        "menu.alignFree" => r::align_free_button(app, ui, k),
        "menu.paperMode" => r::paper_mode_button(app, ui, k),
        "menu.background" => r::background_button(app, ui, k),
        "menu.watermark" => r::watermark_button(app, ui, k),
        "menu.orientation" => r::orientation_button(app, ui, k),
        "menu.scale" => r::scale_button(app, ui, k, &ps),
        "menu.layouts" => r::layouts_button(app, ui, k),
        "menu.direction" => r::direction_button(app, ui, k),
        "menu.line" => r::line_button(app, ui, k),
        "menu.language" => r::spell_language_button(app, ui, k),
        "menu.speechRate" => r::speech_rate_button(app, ui, k),
        "menu.markup" => r::markup_button(app, ui, k),
        #[cfg(not(target_arch = "wasm32"))]
        "menu.versions" => r::versions_button(app, ui, k),
        "menu.allChanges" => r::all_changes_button(app, ui, k),
        "menu.commentDelete" => r::comment_delete_button(app, ui, k),
        "menu.protect" => r::protect_button(app, ui, k),
        "menu.views" => r::views_button(app, ui, k),
        "menu.citeStyle" => r::cite_style_button(app, ui, k),
        "menu.windows" => r::windows_button(app, ui, k),
        "menu.macros" => r::macros_button(app, ui, k),
        "menu.paperSize" => r::size_button(app, ui, k, &ps),
        "menu.margins" => r::margins_button(app, ui, k, &ps),
        "menu.paperColor" => r::color_button(app, ui, k),
        "menu.sheetBehaviour" => r::behaviour_button(app, ui, k, &ps),
        "menu.alignGrid" => r::align_grid_button(app, ui, k),
        "menu.gridMajor" => r::grid_major_button(app, ui, k),
        "menu.gridColor" => r::grid_color_button(app, ui, k),
        "menu.gridAnchor" => r::grid_anchor_button(app, ui, k),
        "menu.frame" => r::frame_button(app, ui, k, &ps, false),
        "menu.sheetTemplates" => r::sheet_templates_button(app, ui, k, false),
        "menu.sheetPages" => r::sheet_pages_button(app, ui, k),
        "menu.sheetSize" => r::sheet_size_button(app, ui, k),
        "menu.placeholder" => r::placeholder_button(app, ui, k),
        "menu.fieldWidth" => r::field_width_button(app, ui, k),
        "menu.pictureAdjust" => r::picture_adjust_button(app, ui, k),
        "menu.pictureColor" => r::picture_color_button(app, ui, k),
        "menu.pictureEffects" => r::picture_effects_button(app, ui, k),
        "menu.pictureTransparency" => r::picture_transparency_button(app, ui, k),
        "menu.pictureCompress" => r::picture_compress_button(app, ui, k),
        "menu.pictureAlt" => r::picture_alt_button(app, ui, k),
        "menu.pictureShape" => r::picture_shape_button(app, ui, k),
        "menu.pictureFrame" => r::picture_frame_button(app, ui, k),
        "menu.picturePosition" => r::picture_position_button(app, ui, k),
        "menu.pictureFlip" => r::picture_flip_button(app, ui, k),
        "menu.pictureSize" => r::picture_size_button(app, ui, k),
        "menu.cellSize" => t::cell_size_button(app, ui, k),
        "menu.tableStyles" => t::table_styles_button(app, ui, k),
        "menu.shading" => t::shading_button(app, ui, k),
        "menu.borders" => t::borders_button(app, ui, k),
        "menu.penColor" => t::pen_color_button(app, ui, k),
        "menu.penLine" => t::line_box(app, ui, k),
        "menu.penWidth" => t::width_box(app, ui, k),
        "menu.tableSelect" => t::table_select_button(app, ui, k),
        "menu.tableDelete" => t::table_delete_button(app, ui, k),
        "menu.tableFit" => t::table_fit_button(app, ui, k),
        _ => {}
    }
    // nichts gezeichnet: der nächste Knopf im Menüband darf davon nichts abbekommen
    SOLO.set(None);
}
