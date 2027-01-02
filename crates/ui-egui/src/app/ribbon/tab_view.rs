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
        // (nie gedrückt gezeigt: Mond oder Sonne sagen, was gilt)
        if big(ui, k, Icon::UiMode, "Modi\nwechseln", "Programm zwischen hell und dunkel umschalten; das Papier stellt der Knopf daneben ein", false, true).clicked() {
            app.run("view.darkMode");
        }
        paper_mode_button(app, ui, k);
    });
    let open = group_launch(ui, k, "Anzeigen", ("view.gridSettings", GRID_TIP, app.gate("view.gridSettings")), |ui| {
        // wie Lineal, Gitternetzlinien und Navigationsbereich in Word: Kontrollkästchen; der kleine
        // Pfeil öffnet wie in PowerPoint die Einstellungen des Rasters
        column(ui, |ui| {
            if check(ui, "Eigenschaften", "Seitenleiste mit Text, Notiz, Aufgabe …", app.show_panel) {
                app.run("view.panel");
            }
            if check_if(ui, "Formatleiste", "Kleine Formatleiste am ausgewählten Punkt, als Leiste oder Kreis", app.mini_toolbar, app.gate("view.miniBar")) {
                app.run("view.miniBar");
            }
            if check_if(ui, "Übersichtskarte", "Kleine Gesamtansicht unten rechts", app.minimap, app.gate("view.minimap")) {
                app.run("view.minimap");
            }
        });
        column(ui, |ui| {
            if check_if(ui, "Raster", "Raster im Hintergrund", app.s.map.style.grid, app.gate("style.grid")) {
                app.run("style.grid");
            }
        });
    });
    if open {
        app.run("view.gridSettings");
    }
    let open = group_launch(ui, k, "Zoom", ("dialog.zoom", "Zoom: feste Stufen, ganze Map, Auswahl oder eigener Wert", app.gate("dialog.zoom")), |ui| {
        // Gliederung, Kanban und Brainstorming haben keinen Zoom
        let now = app.view_zoom();
        let on = app.gate("dialog.zoom");
        if big(ui, k, Icon::Zoom, "Zoom", "Zoom: feste Stufen, ganze Map, Auswahl oder eigener Wert", false, on.clone()).clicked() {
            app.run("dialog.zoom");
        }
        column(ui, |ui| {
            if small(ui, k, Icon::Fit, "Einpassen", &keys("Ganze Map zeigen (⌘⌥0)"), false, on.clone()).clicked() {
                app.run("view.fit");
            }
            if small(ui, k, Icon::Zoom100, "100 %", &crate::i18n::trf("Originalgröße (jetzt {} %)", &[&format!("{:.0}", now.unwrap_or(1.0) * 100.0)]), false, on.clone()).clicked() {
                app.run("view.zoom100");
            }
            // nebeneinander und nur als Symbol, damit das Register ins Fenster passt
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 1.0;
                for (icon, name, tip, id) in [
                    (Icon::Selection, "Auswahl zeigen", "Auf die ausgewählten Punkte zoomen", "view.selection"),
                    (Icon::ZoomOut, "Verkleinern", "Verkleinern (⌘-)", "view.zoomOut"),
                    (Icon::ZoomIn, "Vergrößern", "Vergrößern (⌘+)", "view.zoomIn"),
                ] {
                    let b = small(ui, k, icon, "", &keys(tip), false, app.gate(id));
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
    // die Gantt-Ansicht zeigt alle Aufgaben unabhängig vom Einklappen
    if app.view != View::Gantt {
        group(ui, k, "Gliederung", |ui| {
            column(ui, |ui| {
                let now = app.current_level();
                // die Zahl steht im Symbol; ohne Beschriftung passt das Register ins Standardfenster
                for lv in 1..=3 {
                    let id = format!("view.level.{lv}");
                    // was die Map gerade zeigt, ist hervorgehoben statt ausgegraut
                    let here = now == Some(lv);
                    let on = if here { gate(true, "") } else { app.gate(&id) };
                    if small(ui, k, Icon::Level(lv), "", &crate::i18n::trf("Nur bis Ebene {} zeigen", &[&lv]), here, on).clicked() && !here {
                        app.run(&id);
                    }
                }
            });
            column(ui, |ui| {
                let folded = app.common(|a, i| a.s.map.nodes[i].folded) == Some(true);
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
    }
    group(ui, k, "Fenster", |ui| {
        windows_button(app, ui, k);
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

/// Ein neues Fenster und alle offenen; ein Klick holt eines nach vorne.
pub(in crate::app) fn windows_button(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let b = big_menu(ui, k, Icon::Windows, "Fenster\nwechseln", &keys("Mehrere Mindmaps zugleich: neues Fenster oder zu einem offenen wechseln (⌘F6)"), false, app.gate("menu.windows"));
    #[cfg(not(target_arch = "wasm32"))]
    crate::app::syslook::popup(&b).show(|ui| {
        ui.set_width(260.0);
        if office::menu_row(ui, k, Lead::Icon(Icon::Plus), tr("Neues Fenster"), "", false, true).clicked() {
            app.run("window.new");
        }
        if office::menu_row(ui, k, Lead::None, tr("Neues Fenster für diese Mindmap"), "", false, app.gate("window.twin")).clicked() {
            app.run("window.twin");
        }
        ui.separator();
        let pair = crate::app::windows::paired();
        for (label, id, on) in [("Nebeneinander anzeigen", "window.sideBySide", pair.is_some()), ("Gemeinsam scrollen", "window.syncScroll", pair == Some(true))] {
            if office::menu_row(ui, k, Lead::None, tr(label), "", on, app.gate(id)).clicked() {
                app.run(id);
            }
        }
        ui.separator();
        for (i, (title, own)) in crate::app::windows::names().into_iter().enumerate() {
            if office::menu_row(ui, k, Lead::None, &title, "", own, true).clicked() {
                app.show_window(i);
            }
        }
    });
    #[cfg(target_arch = "wasm32")]
    let _ = b;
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
