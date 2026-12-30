//! Register Layout (Aussehen der ganzen Map) und Gestalten.

use super::*;

pub(super) fn tab_design(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    group(ui, k, "Anordnung", |ui| {
        let cur = app.s.map.style.layout;
        for (kind, icon, label) in [(LayoutKind::Mindmap, Icon::LayoutMind, "Mindmap"), (LayoutKind::Logic, Icon::LayoutLogic, "Rechts"), (LayoutKind::OrgChart, Icon::LayoutOrg, "Organi-\ngramm")] {
            if icons_only(ui) {
                // alle stehen auch in der Galerie daneben
                continue;
            }
            if big(ui, k, icon, label, kind.label(), cur == kind, true).clicked() {
                app.set_layout(kind);
            }
        }
        layouts_button(app, ui, k);
        column(ui, |ui| {
            if small(ui, k, Icon::Balance, "Ausgleichen", "Hauptäste gleichmäßig auf beide Seiten verteilen", false, app.gate("layout.balance")).clicked() {
                app.run("layout.balance");
            }
            direction_button(app, ui, k);
            if small(ui, k, Icon::Floating, "Freie Lage", "Ziehen verschiebt Punkte frei, statt sie umzuhängen (sonst: Umschalt + Ziehen). Alt beim Loslassen hängt um.", app.free_move, true).clicked() {
                app.run("layout.freeMove");
            }
        });
        // höchstens drei kleine Schaltflächen je Spalte, sonst liegt die vierte auf dem Gruppennamen
        column(ui, |ui| {
            // mit Umschalt gelten beide der ganzen Map
            let all = ui.input(|i| i.modifiers.shift);
            let g = if all { gate(app.moved(true), "In der Map ist nichts von Hand verschoben") } else { app.gate("node.resetPosition") };
            if small(ui, k, Icon::ResetPos, "Lage zurücksetzen", "Freie Verschiebung des Punkts samt Unterpunkten aufheben (Umschalt: ganze Map)", false, g).clicked() {
                app.reset_place(all);
            }
            let g = if all { gate(app.bent(true), "In der Map ist keine Linie von Hand gebogen") } else { app.gate("line.reset") };
            if small(ui, k, Icon::ResetLine, "Linienform zurücksetzen", "Von Hand gebogene Linien wieder automatisch führen (Umschalt: ganze Map). Biegen: Punkt oder Beziehung wählen und die runden Ziehpunkte ziehen.", false, g).clicked() {
                app.reset_lines(all);
            }
            align_free_button(app, ui, k);
        });
    });
    group(ui, k, "Abstand", |ui| {
        let now = app.s.map.style.spacing;
        column(ui, |ui| {
            for (v, label, icon) in [(0.7f32, "Kompakt", Icon::SpacingTight), (1.0, "Normal", Icon::Spacing), (1.4, "Weit", Icon::SpacingWide)] {
                if small(ui, k, icon, label, "Abstand zwischen den Punkten", (now - v).abs() < 0.05, true).clicked() {
                    app.run(&format!("style.spacing.{v}"));
                }
            }
        });
    });
    group(ui, k, "Form", |ui| {
        let cur = app.s.map.style.one_shape();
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
                    if small(ui, k, *icon, sh.label(), "Form aller Themen der Map außer dem zentralen", cur == Some(*sh), true).clicked() {
                        app.exec("style.set", serde_json::json!({"shape": sh.id()}));
                    }
                }
            });
        }
    });
    let open = group_launch(ui, k, "Linie", ("dialog.mapLook", "Form und Linie der Map: Form, Linienführung, Farben und Abstand"), |ui| {
        let st = app.s.map.style.clone();
        column(ui, |ui| {
            // alle Linienformen in einer Auswahl (spart Platz im Menüband)
            line_button(app, ui, k);
            if small(ui, k, Icon::ColoredLines, "Farbige Linien", "Linien in Astfarbe statt grau", st.colored_lines, app.gate("style.coloredLines")).clicked() {
                app.exec("style.set", serde_json::json!({"coloredLines": !st.colored_lines}));
            }
            if small(ui, k, Icon::Rainbow, "Regenbogen", "Jeder Hauptast in eigener Farbe", st.rainbow, app.gate("style.rainbow")).clicked() {
                app.exec("style.set", serde_json::json!({"rainbow": !st.rainbow}));
            }
        });
    });
    if open {
        app.run("dialog.mapLook");
    }
}

/// Aussehen der ganzen Map: Designvorlage, Text, Seite, Seitenhintergrund.
pub(super) fn tab_style(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    group(ui, k, "Design", |ui| {
        let designs = crate::theme::designs();
        let cur = app.current_design();
        if icons_only(ui) {
            designs_button(app, ui, k, true);
            colors_button(app, ui, k, true);
            return;
        }
        // die ersten drei der gezeigten Gruppen direkt, alle in der Galerie (Platz für die Gruppe Seite)
        let chosen = mindfrei_core::design_groups::load();
        let mut shown: Vec<_> = designs.iter().filter(|d| chosen.shown(d.group)).take(3).collect();
        // das geltende Design ist immer zu sehen, auch wenn es sonst erst in der Galerie steht
        if let Some(d) = designs.iter().find(|d| cur.as_deref() == Some(d.name)).filter(|d| !shown.iter().any(|s| s.name == d.name)) {
            match shown.first_mut() {
                Some(first) => *first = d,
                None => shown.push(d),
            }
        }
        for d in shown {
            let r = design_card(app, ui, k, d, cur.as_deref() == Some(d.name), vec2(72.0, BIG_H));
            quick::named(ui, &format!("design.{}", d.name), r.rect);
            if r.hovered() {
                app.offer_map("style.design", serde_json::json!({"name": d.name}));
            }
            if r.clicked() {
                app.exec("style.design", serde_json::json!({"name": d.name}));
            }
        }
        column(ui, |ui| {
            designs_button(app, ui, k, false);
            colors_button(app, ui, k, false);
            if small(ui, k, Icon::Save, "Als Standard", "Dieses Design für alle neuen Maps verwenden", false, app.gate("style.default")).clicked() {
                app.run("style.default");
            }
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
    // wie „Seitenhintergrund“ in Word; Abstände stehen unter Gestalten, Papier hell/dunkel unter Ansicht
    group(ui, k, "Seitenhintergrund", |ui| {
        watermark_button(app, ui, k);
        background_button(app, ui, k);
    });
}
