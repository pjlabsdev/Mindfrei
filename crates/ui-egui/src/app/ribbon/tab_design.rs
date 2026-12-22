//! Register Format (Aussehen der ganzen Map) und Gestalten.

use super::*;

/// Vorschläge für die Hintergrundfarbe der Map
const PAPERS: [&str; 8] = ["#ffffff", "#f6f1e8", "#eef6f8", "#f2f5ee", "#fff8ef", "#fbf9ff", "#1e1f22", "#0d1b2a"];

pub(super) fn tab_design(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    group(ui, k, "Anordnung", |ui| {
        let cur = app.s.map.style.layout;
        for (kind, icon, label) in [(LayoutKind::Mindmap, Icon::LayoutMind, "Mindmap"), (LayoutKind::Logic, Icon::LayoutLogic, "Rechts"), (LayoutKind::OrgChart, Icon::LayoutOrg, "Organi-\ngramm")] {
            if big(ui, k, icon, label, kind.label(), cur == kind, true).clicked() {
                app.set_layout(kind);
            }
        }
        let gallery = layout_button(ui, k, cur);
        crate::app::syslook::popup(&gallery).show(|ui| {
            crate::app::syslook::menu_head(ui, crate::i18n::tr("Anordnungen"));
            egui::Grid::new("layouts").spacing(vec2(6.0, 6.0)).show(ui, |ui| {
                for (i, kind) in LayoutKind::ALL.into_iter().enumerate() {
                    if layout_card(ui, k, kind, cur == kind).clicked() {
                        app.set_layout(kind);
                        ui.close();
                    }
                    if i % 6 == 5 {
                        ui.end_row();
                    }
                }
            });
        });
        column(ui, |ui| {
            if small(ui, k, Icon::Balance, "Ausgleichen", "Hauptäste gleichmäßig auf beide Seiten verteilen", false, cur.two_sided()).clicked() {
                app.exec("layout.balance", serde_json::json!({}));
            }
            let dir = small_menu(ui, k, Icon::LayoutLogic, crate::i18n::trc("Anordnung", "Ausrichtung"), "Äste nach rechts, links, oben oder unten bzw. zu beiden Seiten ausrichten", false, true);
            crate::app::syslook::popup(&dir).show(|ui| {
                crate::app::syslook::menu_head(ui, crate::i18n::trc("Anordnung", "Ausrichtung"));
                egui::Grid::new("directions").spacing(vec2(6.0, 6.0)).show(ui, |ui| {
                    // Fischgräte: nur die vier Lagen des Kopfs, alles andere wäre eine andere Anordnung
                    let dirs = crate::model::Direction::ALL.into_iter().map(|d| (d, cur.with_direction(d))).filter(|(_, k)| !cur.fishbone() || k.fishbone());
                    for (i, (d, kind)) in dirs.enumerate() {
                        if direction_card(ui, k, d, kind, cur.direction() == Some(d)).clicked() {
                            app.exec("layout.direction", serde_json::json!({"dir": d.id()}));
                            app.fit_next = true;
                            ui.close();
                        }
                        if i % 3 == 2 {
                            ui.end_row();
                        }
                    }
                });
            });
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
        let cur = app.s.map.style.line;
        let st = app.s.map.style.clone();
        let lines = [(LineStyle::Curve, Icon::LineCurve), (LineStyle::Taper, Icon::LineTaper), (LineStyle::Elbow, Icon::LineElbow), (LineStyle::RoundElbow, Icon::LineRoundElbow), (LineStyle::Arc, Icon::LineArc), (LineStyle::Straight, Icon::LineStraight)];
        column(ui, |ui| {
            // alle Linienformen in einer Auswahl (spart Platz im Menüband)
            let icon = lines.iter().find(|(l, _)| *l == cur).map_or(Icon::LineCurve, |(_, i)| *i);
            let b = small_menu(ui, k, icon, cur.label(), "Linienführung: Kurve, verjüngt, Winkel, Winkel abgerundet, Bogen, gerade", false, true);
            crate::app::syslook::popup(&b).show(|ui| {
                for (ls, icon) in lines {
                    if small(ui, k, icon, ls.label(), "Linienführung", cur == ls, true).clicked() {
                        app.exec("style.set", serde_json::json!({"line": ls.id()}));
                        ui.close();
                    }
                }
            });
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
            if design_card(app, ui, k, d, cur.as_deref() == Some(d.name), vec2(72.0, BIG_H)).clicked() {
                app.exec("style.design", serde_json::json!({"name": d.name}));
            }
        }
        column(ui, |ui| {
            let all = small_menu(ui, k, Icon::Design, "Alle Designs", "Alle Designvorlagen zeigen", false, true);
            crate::app::syslook::popup(&all).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| design_gallery(app, ui, k));
            let colors = small_menu(ui, k, Icon::ThemeColors, "Farben", "Nur die Farben wechseln – Formen und Linien bleiben", false, true);
            crate::app::syslook::popup(&colors).show(|ui| color_gallery(app, ui, k));
        });
    });
    group(ui, k, "Text", |ui| {
        let numbering = app.s.map.style.numbering;
        ui.vertical(|ui| {
            ui.set_width(134.0);
            ui.spacing_mut().item_spacing.y = 3.0;
            ui.add(egui::Label::new(egui::RichText::new(crate::i18n::tr("Schrift der ganzen Map")).size(11.5).color(k.dim)).extend());
            let cur = app.s.map.style.font.clone().unwrap_or_else(|| crate::fonts::DEFAULT.to_string());
            if let Some(choice) = font_picker(ui, "pj_font_map", &cur, false, false, true) {
                let v = choice.filter(|c| c != crate::fonts::DEFAULT);
                app.exec("style.set", serde_json::json!({"font": v}));
            }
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
            let bgb = small_menu(ui, k, Icon::Marker, "Hintergrund", "Hintergrundfarbe, Muster, Bild und handgezeichneter Stil", st.background.is_some() || st.texture.is_some() || st.hand_drawn, true);
            crate::app::syslook::popup(&bgb).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
                ui.horizontal(|ui| {
                    for c in PAPERS {
                        let col = crate::theme::parse_hex(c).unwrap_or(Color32::GRAY);
                        if swatch(ui, col, st.background.as_deref() == Some(c), c).clicked() {
                            app.exec("style.set", serde_json::json!({"background": c}));
                        }
                    }
                    if swatch_none(ui, crate::theme::is_no_color(st.background.as_deref()))
                        .tip_icon(crate::i18n::tr("Durchsichtig: Bild-Export ohne Hintergrundfläche"))
                        .clicked()
                    {
                        app.exec("style.set", serde_json::json!({"background": crate::theme::NO_COLOR}));
                    }
                    app.color_wheel_window(ui, ColorTarget::Exec("style.set", "background", serde_json::json!({})), st.background.as_deref(), &PAPERS);
                });
                if ui.button(crate::i18n::tr("Wie das Design")).clicked() {
                    app.exec("style.set", serde_json::json!({"background": null}));
                }
                ui.separator();
                app.canvas_menu(ui);
            });
            let wmb = small_menu(ui, k, Icon::Watermark, "Wasserzeichen", "Text schwach über die ganze Map, auch in Export und Druck", st.watermark.is_some(), true);
            crate::app::syslook::popup(&wmb).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
                ui.set_min_width(220.0);
                for w in ["Entwurf", "Vertraulich", "Intern", "Muster"] {
                    if ui.selectable_label(st.watermark.as_deref() == Some(crate::i18n::tr(w)), crate::i18n::tr(w)).clicked() {
                        app.exec("style.set", serde_json::json!({"watermark": crate::i18n::tr(w)}));
                    }
                }
                let id = ui.make_persistent_id("pj_wm_text");
                let mut t = ui.data_mut(|d| d.get_temp::<String>(id)).unwrap_or_else(|| st.watermark.clone().unwrap_or_default());
                let r = crate::app::syslook::menu_fields(ui, |ui| ui.add(egui::TextEdit::singleline(&mut t).hint_text(crate::i18n::tr("Eigener Text …"))));
                ui.data_mut(|d| d.insert_temp(id, t.clone()));
                if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    app.exec("style.set", serde_json::json!({"watermark": t}));
                }
                if ui.button(crate::i18n::tr("Kein Wasserzeichen")).clicked() {
                    app.exec("style.set", serde_json::json!({"watermark": null}));
                    ui.data_mut(|d| d.remove::<String>(id));
                }
            });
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
