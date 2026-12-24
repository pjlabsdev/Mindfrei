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
        if big(ui, k, Icon::Gantt, "Gantt", "Aufgaben mit Start und Ende als Balken", app.view == View::Gantt, true).clicked() {
            app.view = View::Gantt;
        }
        column(ui, |ui| {
            if small(ui, k, Icon::Outline, "Gliederung", "Als Gliederung bearbeiten", app.view == View::Outline, true).clicked() {
                app.view = View::Outline;
            }
            if small(ui, k, Icon::Brainstorm, "Brainstorming", "Ideen schnell sammeln und in Gruppen ziehen", app.view == View::Brainstorm, true).clicked() {
                app.run("view.brainstorm");
            }
            if small(ui, k, Icon::Kanban, "Kanban", "Hauptäste als Spalten, Unterpunkte als Karten", app.view == View::Kanban, true).clicked() {
                app.run("view.kanban");
            }
        });
    });
    group(ui, k, "Fokus", |ui| {
        column(ui, |ui| {
            if small(ui, k, Icon::Focus, "Fokus", "Nur den ausgewählten Teilbaum zeigen", app.view_root.is_some(), app.gate("view.focus")).clicked() {
                app.run("view.focus");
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
        if big(ui, k, Icon::UiMode, "Modi\nwechseln", "Programm zwischen hell und dunkel umschalten; das Papier stellt der Knopf daneben ein", dark, true).clicked() {
            app.run("view.darkMode");
        }
        paper_mode_button(app, ui, k);
    });
    let open = group_launch(ui, k, "Anzeigen", GRID_TIP, |ui| {
        // wie Lineal, Gitternetzlinien und Navigationsbereich in Word: Kontrollkästchen; der kleine
        // Pfeil öffnet wie in PowerPoint die Einstellungen des Rasters
        column(ui, |ui| {
            if check(ui, "Raster", "Raster im Hintergrund", app.s.map.style.grid) {
                app.run("style.grid");
            }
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
    if open {
        app.run("view.gridSettings");
    }
    let open = group_launch(ui, k, "Zoom", "Zoom: feste Stufen, ganze Map, Auswahl oder eigener Wert", |ui| {
        // Gliederung, Kanban und Brainstorming haben keinen Zoom
        let now = app.view_zoom();
        let on = app.gate("dialog.zoom");
        if big(ui, k, Icon::Zoom, "Zoom", "Zoom: feste Stufen, ganze Map, Auswahl oder eigener Wert", false, on.clone()).clicked() {
            app.run("dialog.zoom");
        }
        if big(ui, k, Icon::Zoom100, "100 %", &crate::i18n::trf("Originalgröße (jetzt {} %)", &[&format!("{:.0}", now.unwrap_or(1.0) * 100.0)]), false, on.clone()).clicked() {
            app.run("view.zoom100");
        }
        column(ui, |ui| {
            if small(ui, k, Icon::Fit, "Einpassen", &keys("Ganze Map zeigen (⌘0)"), false, on.clone()).clicked() {
                app.run("view.fit");
            }
            if small(ui, k, Icon::Selection, "Auswahl zeigen", "Auf die ausgewählten Punkte zoomen", false, app.gate("view.selection")).clicked() {
                app.run("view.selection");
            }
            // beides nur als Symbol nebeneinander, damit das Register ins Fenster passt
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 1.0;
                for (icon, name, tip, id) in [(Icon::ZoomOut, "Verkleinern", "Verkleinern (⌘-)", "view.zoomOut"), (Icon::ZoomIn, "Vergrößern", "Vergrößern (⌘+)", "view.zoomIn")] {
                    let b = small(ui, k, icon, "", &keys(tip), false, on.clone());
                    // ohne Beschriftung meldet der Knopf seinen Namen nicht selbst
                    keytips::register(ui.ctx(), tr(name), b.rect);
                    if b.clicked() {
                        app.run(id);
                    }
                }
            });
        });
    });
    if open {
        app.run("dialog.zoom");
    }
    // die Gantt-Ansicht zeigt alle
    // Aufgaben unabhängig vom Einklappen, dort steht stattdessen die Zeitachse unter Anzeigen
    if app.view == View::Gantt {
        return;
    }
    group(ui, k, "Gliederung", |ui| {
        column(ui, |ui| {
            for lv in 1..=3 {
                let id = format!("view.level.{lv}");
                if small(ui, k, Icon::Level(lv), &crate::i18n::trf("Ebene {}", &[&lv]), &crate::i18n::trf("Nur bis Ebene {} zeigen", &[&lv]), false, app.gate(&id)).clicked() {
                    app.run(&id);
                }
            }
        });
        column(ui, |ui| {
            let folded = app.s.map.nodes[app.s.sel].folded;
            for (icon, label, tip, on, id) in [
                (Icon::Fold, "Ast einklappen", "Unterpunkte ein- oder ausblenden (Leertaste)", folded, "node.fold"),
                (Icon::CollapseAll, "Alles einklappen", "Alle Äste der Map einklappen", false, "view.collapseAll"),
                (Icon::ExpandAll, "Alles ausklappen", "Alle Äste der Map ausklappen", false, "view.expandAll"),
            ] {
                if small(ui, k, icon, label, tip, on, app.gate(id)).clicked() {
                    app.run(id);
                }
            }
        });
    });
    group(ui, k, "Makros", |ui| {
        macros_button(app, ui, k);
    });
}

/// Papier der Map hell, dunkel oder wie die Oberfläche.
pub(in crate::app) fn paper_mode_button(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let b = big_menu(ui, k, Icon::PaperMode, "Papier", "Papier der Map: hell, dunkel oder wie die Oberfläche", false, app.gate("menu.paperMode"));
    crate::app::syslook::popup(&b).show(|ui| {
        ui.set_width(220.0);
        for (icon, label, mode, id) in [
            (Icon::PaperLight, "Papier hell", CanvasMode::Light, "view.paperLight"),
            (Icon::PaperDark, "Papier dunkel", CanvasMode::Dark, "view.paperDark"),
            (Icon::Panel, "Wie die Oberfläche", CanvasMode::FollowUi, "view.paperUi"),
        ] {
            if office::menu_row(ui, k, Lead::Icon(icon), tr(label), "", app.canvas_mode == mode, true).clicked() {
                app.run(id);
            }
        }
    });
}

/// Pfeil neben „Wochen“: „KW 52“ oder nur „52“.
fn week_menu(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let b = menu_arrow(ui, k, "Beschriftung der Kalenderwochen", true);
    quick::named(ui, "view.ganttWeekLabel", b.rect);
    keytips::register(ui.ctx(), tr("Beschriftung der Kalenderwochen"), b.rect);
    crate::app::syslook::popup(&b).show(|ui| {
        ui.set_width(220.0);
        if office::menu_row(ui, k, Lead::None, tr("„KW“ vor der Wochenzahl"), "", app.gantt.week_label, gate(app.gantt.weeks, "Zuerst „Wochen“ einschalten")).clicked() {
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
    group(ui, k, "Folien erstellen", |ui| {
        if big(ui, k, Icon::Plus, "Folie aus\nThema", "Neue Folie mit dem ausgewählten Thema und seinen Unterpunkten", false, app.gate("slide.add")).clicked() {
            app.run("slide.add");
        }
        column(ui, |ui| {
            if small(ui, k, Icon::AutoSlides, "Automatisch erstellen", "Folien neu: Übersicht, dann je Hauptast eine Folie", false, true).clicked() {
                app.run("slide.auto");
            }
            if small(ui, k, Icon::Delete, "Alle Folien löschen", "Eigene Folien löschen, zurück zur automatischen Folge", false, app.gate("slide.clear")).clicked() {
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
        if big(ui, k, Icon::Update, "Nach\nUpdates", "Auf GitHub nach einer neuen Version suchen und installieren", false, gate(!cfg!(target_arch = "wasm32"), "Im Browser läuft immer die neueste Version")).clicked() {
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
