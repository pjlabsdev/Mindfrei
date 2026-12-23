//! Register Format (Aussehen der ganzen Map) und Gestalten.

use super::*;

/// Vorschläge für die Hintergrundfarbe der Map
pub(super) const PAPERS: [&str; 8] = ["#ffffff", "#f6f1e8", "#eef6f8", "#f2f5ee", "#fff8ef", "#fbf9ff", "#1e1f22", "#0d1b2a"];

pub(super) fn tab_design(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    group(ui, k, "Anordnung", |ui| {
        let cur = app.s.map.style.layout;
        for (kind, icon, label) in [(LayoutKind::Mindmap, Icon::LayoutMind, "Mindmap"), (LayoutKind::Logic, Icon::LayoutLogic, "Rechts"), (LayoutKind::OrgChart, Icon::LayoutOrg, "Organi-\ngramm")] {
            if big(ui, k, icon, label, kind.label(), cur == kind, true).clicked() {
                app.set_layout(kind);
            }
        }
        layouts_button(app, ui, k);
        column(ui, |ui| {
            if small(ui, k, Icon::Balance, "Ausgleichen", "Hauptäste gleichmäßig auf beide Seiten verteilen", false, cur.two_sided()).clicked() {
                app.exec("layout.balance", serde_json::json!({}));
            }
            direction_button(app, ui, k);
            if small(ui, k, Icon::Floating, "Freie Lage", "Ziehen verschiebt Punkte frei, statt sie umzuhängen (sonst: Umschalt + Ziehen). Alt beim Loslassen hängt um.", app.free_move, true).clicked() {
                app.run("layout.freeMove");
            }
        });
        // höchstens drei kleine Schaltflächen je Spalte, sonst liegt die vierte auf dem Gruppennamen
        column(ui, |ui| {
            let any = app.s.map.shift() != (0.0, 0.0) || app.s.map.nodes.iter().any(|n| n.alive && n.offset.is_some());
            if small(ui, k, Icon::ResetPos, "Lage zurücksetzen", "Freie Verschiebung des Punkts samt Unterpunkten aufheben (Umschalt: ganze Map)", false, any).clicked() {
                let all = ui.input(|i| i.modifiers.shift);
                app.exec("node.resetPosition", serde_json::json!({"all": all}));
            }
            let bent = app.s.map.nodes.iter().any(|n| n.alive && n.bend.is_some()) || app.s.map.arrows.iter().any(|a| a.bend.is_some());
            if small(ui, k, Icon::ResetLine, "Linienform zurücksetzen", "Von Hand gebogene Linien wieder automatisch führen (Umschalt: ganze Map). Biegen: Punkt oder Beziehung wählen und die runden Ziehpunkte ziehen.", false, bent).clicked() {
                let all = ui.input(|i| i.modifiers.shift);
                app.exec("line.reset", serde_json::json!({"all": all}));
            }
        });
    });
    group(ui, k, "Form", |ui| {
        let cur = app.s.map.style.shape;
        let shapes = [
            (Shape::Underline, Icon::ShapeUnderline),
            (Shape::Rounded, Icon::ShapeRounded),
            (Shape::Rect, Icon::ShapeRect),
            (Shape::Capsule, Icon::ShapeCapsule),
            (Shape::Plain, Icon::ShapePlain),
        ];
        for chunk in shapes.chunks(3) {
            column(ui, |ui| {
                for (sh, icon) in chunk {
                    if small(ui, k, *icon, sh.label(), "Form der Unterpunkte", cur == *sh, true).clicked() {
                        app.exec("style.set", serde_json::json!({"shape": sh.id()}));
                    }
                }
            });
        }
    });
    let open = group_launch(ui, k, "Linie", "Form und Linie der Map: Form, Linienführung, Farben und Abstand", |ui| {
        let st = app.s.map.style.clone();
        column(ui, |ui| {
            // alle Linienformen in einer Auswahl (spart Platz im Menüband)
            line_button(app, ui, k);
            if small(ui, k, Icon::ColoredLines, "Farbige Linien", "Linien in Astfarbe statt grau", st.colored_lines, true).clicked() {
                app.exec("style.set", serde_json::json!({"coloredLines": !st.colored_lines}));
            }
            if small(ui, k, Icon::Rainbow, "Regenbogen", "Jeder Hauptast in eigener Farbe", st.rainbow, true).clicked() {
                app.exec("style.set", serde_json::json!({"rainbow": !st.rainbow}));
            }
        });
    });
    if open {
        app.run("dialog.mapLook");
    }
}

/// Aussehen der ganzen Map: Designvorlage, Text, Seite, Fläche, Arbeitsfläche.
pub(super) fn tab_style(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    group(ui, k, "Design", |ui| {
        let designs = crate::theme::designs();
        let cur = app.current_design();
        // die ersten drei direkt, alle in der Galerie (Platz für die Gruppe Seite)
        for d in designs.iter().take(3) {
            let r = design_card(app, ui, k, d, cur.as_deref() == Some(d.name), vec2(72.0, BIG_H));
            quick::named(ui, &format!("design.{}", d.name), r.rect);
            if r.clicked() {
                app.exec("style.design", serde_json::json!({"name": d.name}));
            }
        }
        column(ui, |ui| {
            designs_button(app, ui, k);
            colors_button(app, ui, k);
        });
    });
    group(ui, k, "Text", |ui| {
        let numbering = app.s.map.style.numbering;
        ui.vertical(|ui| {
            ui.set_width(134.0);
            ui.spacing_mut().item_spacing.y = 3.0;
            let title = ui.add(egui::Label::new(egui::RichText::new(crate::i18n::tr("Schrift der ganzen Map")).size(11.5).color(k.dim)).extend());
            quick::named(ui, "menu.mapFont", title.rect);
            map_font_field(app, ui, "pj_font_map");
            if small(ui, k, Icon::Numbering, "Nummerierung", "Hauptäste und Unterpunkte nummerieren (1., 1.1 …)", numbering, true).clicked() {
                app.exec("style.set", serde_json::json!({"numbering": !numbering}));
            }
        });
        column(ui, |ui| {
            if small(ui, k, Icon::FontBigger, "Alles größer", "Alle Punkte der Map je eine Schriftgröße größer – die Verhältnisse bleiben", false, true).clicked() {
                app.run("font.allBigger");
            }
            if small(ui, k, Icon::FontSmaller, "Alles kleiner", "Alle Punkte der Map je eine Schriftgröße kleiner – die Verhältnisse bleiben", false, true).clicked() {
                app.run("font.allSmaller");
            }
        });
    });
    // Papierformat, Ausrichtung, Maßstab und Ränder: gehört wie das übrige Aussehen der Map hierher
    group(ui, k, "Seite", |ui| {
        paper_button(app, ui, k);
        page_extras(app, ui, k);
    });
    group(ui, k, "Fläche", |ui| {
        let st = app.s.map.style.clone();
        column(ui, |ui| {
            for (v, label) in [(0.7f32, "Kompakt"), (1.0, "Normal"), (1.4, "Weit")] {
                if small(ui, k, Icon::Spacing, label, "Abstand zwischen den Punkten", (st.spacing - v).abs() < 0.05, true).clicked() {
                    app.run(&format!("style.spacing.{v}"));
                }
            }
        });
        column(ui, |ui| {
            if check(ui, "Raster", "Raster im Hintergrund", st.grid) {
                app.run("style.grid");
            }
            background_button(app, ui, k);
            watermark_button(app, ui, k);
        });
    });
    group(ui, k, "Arbeitsfläche", |ui| {
        column(ui, |ui| {
            if small(ui, k, Icon::PaperLight, "Papier hell", "Map hell wie gedruckt, auch bei dunkler Oberfläche", app.canvas_mode == CanvasMode::Light, true).clicked() {
                app.run("view.paperLight");
            }
            if small(ui, k, Icon::Moon, "Papier dunkel", "Map auf dunklem Grund", app.canvas_mode == CanvasMode::Dark, true).clicked() {
                app.run("view.paperDark");
            }
            if small(ui, k, Icon::Panel, "Wie die Oberfläche", "Arbeitsfläche folgt hell/dunkel der Oberfläche", app.canvas_mode == CanvasMode::FollowUi, true).clicked() {
                app.run("view.paperUi");
            }
        });
    });
}
