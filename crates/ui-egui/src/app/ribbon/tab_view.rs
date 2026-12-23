//! Register Ansicht, Folien und Hilfe.

use super::*;
use crate::app::sheet_ui::office::{self, Lead};
use crate::i18n::tr;

pub(super) fn tab_view(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    // Gruppen wie im Register Ansicht von Word: Ansichten, Fokus, Dunkler Modus, Anzeigen, Zoom
    group(ui, k, "Ansichten", |ui| {
        if big(ui, k, Icon::LayoutMind, "Mindmap", "Map zeichnen", app.view == View::Map, true).clicked() {
            app.view = View::Map;
        }
        if big(ui, k, Icon::Outline, "Gliede-\nrung", "Als Gliederung bearbeiten", app.view == View::Outline, true).clicked() {
            app.view = View::Outline;
        }
        if big(ui, k, Icon::Gantt, "Gantt", "Aufgaben mit Start und Ende als Balken", app.view == View::Gantt, true).clicked() {
            app.view = View::Gantt;
        }
        if big(ui, k, Icon::Brainstorm, "Brain-\nstorming", "Ideen schnell sammeln und in Gruppen ziehen", app.view == View::Brainstorm, true).clicked() {
            app.run("view.brainstorm");
        }
        if big(ui, k, Icon::Kanban, "Kanban", "Hauptäste als Spalten, Unterpunkte als Karten", app.view == View::Kanban, true).clicked() {
            app.run("view.kanban");
        }
    });
    group(ui, k, "Fokus", |ui| {
        if big(ui, k, Icon::Focus, "Fokus", "Nur den ausgewählten Teilbaum zeigen", app.view_root.is_some(), true).clicked() {
            app.run("view.focus");
        }
        column(ui, |ui| {
            if small(ui, k, Icon::Present, "Präsentation", "Folien im Vollbild zeigen (F5)", false, true).clicked() {
                app.run("view.present");
            }
            if small(ui, k, Icon::Zen, "Zen-Modus", "Ablenkungsfrei im Vollbild (F11, Esc beendet)", app.zen, true).clicked() {
                app.run("view.zen");
            }
            if small(ui, k, Icon::Ribbon, "Menüband", "Nur die Register zeigen (Doppelklick auf ein Register)", false, true).clicked() {
                app.ribbon_collapsed = true;
            }
        });
    });
    group(ui, k, "Dunkler Modus", |ui| {
        // wie in Word: schaltet das Programm um; das Papier richtet sich nach Design und Einstellung
        let dark = app.ui_dark();
        if big(ui, k, Icon::Moon, "Modi\nwechseln", "Programm zwischen hell und dunkel umschalten; das Papier stellt Format › Arbeitsfläche ein", dark, true).clicked() {
            app.run("view.darkMode");
        }
    });
    group(ui, k, "Anzeigen", |ui| {
        // wie Lineal, Gitternetzlinien und Navigationsbereich in Word: Kontrollkästchen
        column(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                if check(ui, "Raster", "Raster im Hintergrund", app.s.map.style.grid) {
                    app.run("style.grid");
                }
                grid_menu(app, ui, k);
            });
            if check(ui, "Übersichtskarte", "Kleine Gesamtansicht unten rechts", app.minimap) {
                app.run("view.minimap");
            }
            if check(ui, "Eigenschaften", "Seitenleiste mit Text, Notiz, Aufgabe …", app.show_panel) {
                app.show_panel = !app.show_panel;
            }
        });
        // in der Gantt-Ansicht: Zeitachse per Kontrollkästchen, wie Lineal und Gitternetzlinien
        // im Register Ansicht von Word
        if app.view == View::Gantt {
            column(ui, |ui| {
                let g = app.gantt;
                if check(ui, "Heute-Linie", "Gantt: senkrechte rote Linie beim heutigen Datum", g.today) {
                    app.run("view.ganttToday");
                }
                if check(ui, "Jahr", "Gantt: Zeile mit dem Jahr über den Monaten", g.year) {
                    app.run("view.ganttYear");
                }
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    if check(ui, "Wochen", "Gantt: Zeile mit den Kalenderwochen (KW nach ISO 8601)", g.weeks) {
                        app.run("view.ganttWeeks");
                    }
                    week_menu(app, ui, k);
                });
            });
        }
    });
    let open = group_launch(ui, k, "Zoom", "Zoom: feste Stufen, ganze Map, Auswahl oder eigener Wert", |ui| {
        // Gliederung, Kanban und Brainstorming haben keinen Zoom
        let now = app.view_zoom();
        let on = now.is_some();
        if big(ui, k, Icon::Zoom, "Zoom", "Zoom: feste Stufen, ganze Map, Auswahl oder eigener Wert", false, on).clicked() {
            app.run("dialog.zoom");
        }
        if big(ui, k, Icon::Zoom100, "100 %", &crate::i18n::trf("Originalgröße (jetzt {} %)", &[&format!("{:.0}", now.unwrap_or(1.0) * 100.0)]), false, on).clicked() {
            app.run("view.zoom100");
        }
        if big(ui, k, Icon::Fit, "Einpassen", &keys("Ganze Map zeigen (⌘0)"), false, on).clicked() {
            app.run("view.fit");
        }
        column(ui, |ui| {
            if small(ui, k, Icon::Selection, "Auswahl zeigen", "Auf die ausgewählten Punkte zoomen", false, app.view == View::Map).clicked() {
                app.run("view.selection");
            }
            if small(ui, k, Icon::ZoomIn, "Vergrößern", &keys("Vergrößern (⌘+)"), false, on).clicked() {
                app.run("view.zoomIn");
            }
            if small(ui, k, Icon::ZoomOut, "Verkleinern", &keys("Verkleinern (⌘-)"), false, on).clicked() {
                app.run("view.zoomOut");
            }
        });
    });
    if open {
        app.run("dialog.zoom");
    }
    // Alles ein-/ausklappen steht im Register Start (Anordnen); die Gantt-Ansicht zeigt alle
    // Aufgaben unabhängig vom Einklappen, dort steht stattdessen die Zeitachse unter Anzeigen
    if app.view == View::Gantt {
        return;
    }
    group(ui, k, "Gliederung", |ui| {
        column(ui, |ui| {
            for lv in 1..=3 {
                if small(ui, k, Icon::Level(lv), &crate::i18n::trf("Ebene {}", &[&lv]), &crate::i18n::trf("Nur bis Ebene {} zeigen", &[&lv]), false, true).clicked() {
                    app.exec("view.showLevel", serde_json::json!({"level": lv}));
                    app.fit_next = true;
                }
            }
        });
    });
    group(ui, k, "Makros", |ui| {
        let on = app.s.recorder.is_some();
        let b = big_menu(ui, k, Icon::Macro, "Makros", "Änderungen aufzeichnen und an anderen Themen wiederholen", on, true);
        let opened = b.clicked();
        crate::app::syslook::popup(&b).show(|ui| app.macro_menu(ui, k, opened));
    });
}

/// Pfeil neben „Wochen“: „KW 52“ oder nur „52“.
fn week_menu(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let b = menu_arrow(ui, k, "Beschriftung der Kalenderwochen");
    keytips::register(ui.ctx(), tr("Beschriftung der Kalenderwochen"), b.rect);
    crate::app::syslook::popup(&b).show(|ui| {
        ui.set_width(220.0);
        if office::menu_row(ui, k, Lead::None, tr("„KW“ vor der Wochenzahl"), "", app.gantt.week_label, app.gantt.weeks).clicked() {
            app.run("view.ganttWeekLabel");
        }
        ui.separator();
        if office::menu_row(ui, k, Lead::None, tr("Zeitachse und Sammelbalken …"), "", false, true).clicked() {
            app.run("dialog.gantt");
        }
    });
}

pub(super) fn tab_slides(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    // wie das Register Bildschirmpräsentation: Folien erstellen, vorführen, Übersicht, Export
    let own = !mindfrei_core::slides::slides(&app.s.map).is_empty();
    group(ui, k, "Folien erstellen", |ui| {
        if big(ui, k, Icon::Plus, "Folie aus\nThema", "Neue Folie mit dem ausgewählten Thema und seinen Unterpunkten", false, true).clicked() {
            app.run("slide.add");
        }
        column(ui, |ui| {
            if small(ui, k, Icon::AutoSlides, "Automatisch erstellen", "Folien neu: Übersicht, dann je Hauptast eine Folie", false, true).clicked() {
                app.run("slide.auto");
            }
            if small(ui, k, Icon::Delete, "Alle Folien löschen", "Eigene Folien löschen, zurück zur automatischen Folge", false, own).clicked() {
                app.run("slide.clear");
            }
        });
    });
    group(ui, k, "Präsentation starten", |ui| {
        if big(ui, k, Icon::Present, "Von Beginn\nan", "Präsentation ab der ersten Folie (F5)", false, true).clicked() {
            app.run("view.present");
        }
        column(ui, |ui| {
            if small(ui, k, Icon::PresentHere, "Ab aktueller Folie", "Präsentation ab der Folie mit dem ausgewählten Thema (Umschalt+F5)", false, true).clicked() {
                app.run("view.presentFrom");
            }
            if small(ui, k, Icon::Traverse, "Ast für Ast", "Die Map wächst Punkt für Punkt in Leserichtung, mit Zeitnehmer", false, true).clicked() {
                app.run("view.presentTraverse");
            }
        });
    });
    group(ui, k, "Anzeigen", |ui| {
        if big(ui, k, Icon::SlideSorter, "Folien-\nübersicht", "Folienleiste links: Folien ordnen, umbenennen, Tiefe wählen", app.slides.open, true).clicked() {
            app.run("view.slides");
        }
    });
    #[cfg(not(target_arch = "wasm32"))]
    group(ui, k, "Exportieren", |ui| {
        if big(ui, k, Icon::Export, "Power-\nPoint", "Folien als PowerPoint-Präsentation speichern", false, true).clicked() {
            app.run("file.export.pptx");
        }
    });
}

pub(super) fn tab_help(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    group(ui, k, "Erste Schritte", |ui| {
        if big(ui, k, Icon::Command, "Befehl\nsuchen", "Jeden Befehl über seinen Namen finden und ausführen (Alt+Q)", app.palette.is_some(), true).clicked() {
            app.palette = Some(String::new());
        }
        if big(ui, k, Icon::Home, "Vorlagen", "Neue Mindmap aus einer Vorlage anlegen", false, true).clicked() {
            app.commit_edit();
            app.backstage = Some(super::super::backstage::Page::New);
        }
    });
    group(ui, k, "Hilfe", |ui| {
        if big(ui, k, Icon::Manual, "Bedienungs-\nhilfe", "Ausführliche Anleitung zu allen Funktionen, mit Suche (F1)", app.manual.open, true).clicked() {
            if app.manual.open {
                app.manual.open = false;
            } else {
                app.run("help.manual");
            }
        }
        if big(ui, k, Icon::Keyboard, "Tasten-\nkürzel", "Alle Tastenkürzel anzeigen", app.show_help, true).clicked() {
            app.show_help = !app.show_help;
        }
        if big(ui, k, Icon::Info, "Über\nMindfrei", "Version und Lizenz", app.show_about, true).clicked() {
            app.show_about = !app.show_about;
        }
        if big(ui, k, Icon::Settings, "Einstel-\nlungen", "Sprache, Darstellung, Schriften, Bearbeiten, Speichern, Updates …", false, true).clicked() {
            app.run("file.options");
        }
        if big(ui, k, Icon::Update, "Nach\nUpdates", "Auf GitHub nach einer neuen Version suchen und installieren", false, !cfg!(target_arch = "wasm32")).clicked() {
            app.run("help.update");
        }
    });
}

/// Markierungs- bzw. Füllfarben: `None` wie das Design, „none“ keine Füllung.
pub const MARKERS: [(&str, Option<&str>); 7] = [
    ("Standard (wie das Design)", None),
    ("rosa", Some("#f7dcdc")),
    ("gelb", Some("#fbefb3")),
    ("grün", Some("#d6f0dc")),
    ("blau", Some("#d8e7f8")),
    ("lila", Some("#e6dcf5")),
    ("Keine Farbe", Some(crate::theme::NO_COLOR)),
];
