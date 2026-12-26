//! Register Daten: filtern, Ansichten, Regeln, hochrechnen, Reihen und doppelte Punkte, Quellen.

use super::*;

pub(super) fn tab_data(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    group(ui, k, "Filtern", |ui| {
        if big(ui, k, Icon::Filter, "Filter", "Nur Punkte mit bestimmtem Tag, Symbol, Verantwortlichen oder Fortschritt zeigen, der Rest tritt zurück", app.pane_on("view.filter"), true).clicked() {
            app.run("view.filter");
        }
        column(ui, |ui| {
            if small(ui, k, Icon::FilterSelect, "Treffer auswählen", "Alle Punkte auswählen, die zum Filter passen", false, app.gate("filter.select")).clicked() {
                app.run("filter.select");
            }
            if small(ui, k, Icon::FilterClear, "Filter aufheben", "Wieder alles zeigen", false, app.gate("filter.clear")).clicked() {
                app.run("filter.clear");
            }
        });
    });
    group(ui, k, "Ansichten", |ui| {
        column(ui, |ui| {
            views_button(app, ui, k);
            if small(ui, k, Icon::ViewSave, "Ansicht speichern", "Zoom, Ausschnitt, eingeklappte Äste und Filter unter einem Namen ablegen", false, true).clicked() {
                app.run("view.save");
            }
        });
    });
    group(ui, k, "Auswerten", |ui| {
        if big(ui, k, Icon::Rules, "Regeln", "Aussehen nach Bedingung, etwa überfällige Aufgaben automatisch rot und erledigte grau", app.pane_on("view.rules"), true).clicked() {
            app.run("view.rules");
        }
        column(ui, |ui| {
            if small(ui, k, Icon::Sum, "Hochrechnen", "Kosten, Stunden oder andere Zahlen der Unterpunkte am Ast als Summe zeigen", !mindfrei_core::rollup::of(&app.s.map).is_empty(), true).clicked() {
                app.run("dialog.sums");
            }
            if small(ui, k, Icon::Value, "Wert eintragen", "Den ausgewählten Punkten eine Zahl geben, etwa Kosten oder Stunden", false, app.gate("node.valueEdit")).clicked() {
                app.run("node.valueEdit");
            }
        });
    });
    group(ui, k, "Punkte", |ui| {
        if big(ui, k, Icon::Series, "Reihe\nfortsetzen", "Aus „Woche 1, Woche 2“ die nächsten Punkte machen, ebenso Monate, Tage und Zahlen", false, app.gate("edit.series")).clicked() {
            app.run("edit.series");
        }
        column(ui, |ui| {
            if small(ui, k, Icon::Duplicates, "Doppelte Punkte", "Punkte mit gleichem Text finden und zusammenführen oder löschen", app.pane_on("review.duplicates"), true).clicked() {
                app.run("review.duplicates");
            }
            if small(ui, k, Icon::Backlinks, "Verweise hierher", "Alle Links und Beziehungen auflisten, die auf den ausgewählten Punkt zeigen", app.pane_on("review.backlinks"), true).clicked() {
                app.run("review.backlinks");
            }
            if small(ui, k, Icon::LinkBack, "Zurück", "Nach einem Link wieder an die Ausgangsstelle (⌥←)", false, app.gate("view.back")).clicked() {
                app.run("view.back");
            }
        });
    });
    group(ui, k, "Quellen", |ui| {
        if big(ui, k, Icon::Sources, "Quellen", "Bücher, Artikel und Webseiten sammeln und an Punkten zitieren", app.pane_on("view.sources"), true).clicked() {
            app.run("view.sources");
        }
        column(ui, |ui| {
            if small(ui, k, Icon::SourceAdd, "Neue Quelle", "Eine Quelle von Hand eintragen", false, true).clicked() {
                app.run("source.add");
            }
            cite_style_button(app, ui, k);
            if small(ui, k, Icon::Bibliography, "Literaturverzeichnis", "Einen Ast mit allen zitierten Quellen anlegen, der sich selbst aktuell hält", false, app.gate("source.bibliography")).clicked() {
                app.run("source.bibliography");
            }
        });
        #[cfg(not(target_arch = "wasm32"))]
        column(ui, |ui| {
            if small(ui, k, Icon::Zotero, "Aus Zotero", "Quellen aus dem laufenden Zotero auf diesem Rechner übernehmen", false, true).clicked() {
                app.run("source.zotero");
            }
            if small(ui, k, Icon::Import, "Aus Datei", "Quellen aus BibTeX, RIS oder CSL-JSON einlesen, etwa aus Citavi oder Mendeley", false, true).clicked() {
                app.run("source.import");
            }
        });
    });
}

pub(in crate::app) fn views_button(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let r = small_menu(ui, k, Icon::Views, "Ansichten", "Gespeicherte Ansichten zeigen und verwalten", false, true);
    egui::Popup::menu(&r).show(|ui| app.views_menu(ui, k));
}

pub(in crate::app) fn cite_style_button(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let r = small_menu(ui, k, Icon::CiteStyle, "Zitierweise", "Form der Verweise und des Literaturverzeichnisses, etwa APA oder MLA", false, true);
    egui::Popup::menu(&r).show(|ui| app.cite_style_menu(ui, k));
}
