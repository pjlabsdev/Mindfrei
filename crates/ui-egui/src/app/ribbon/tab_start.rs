//! Register Start mit Auswahl- und Anordnen-Menü.

use super::*;

// ---------- Register ----------

pub(super) fn tab_start(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    // Reihenfolge wie im Register Start von Word: Rückgängig, Zwischenablage … Bearbeiten
    group(ui, k, "Rückgängig", |ui| {
        if big(ui, k, Icon::Undo, "Rück-\ngängig", &keys("Rückgängig (⌘Z)"), false, app.gate("edit.undo")).clicked() {
            app.undo();
        }
        if big(ui, k, Icon::Redo, "Wieder-\nholen", &keys("Wiederholen (⇧⌘Z)"), false, app.gate("edit.redo")).clicked() {
            app.redo();
        }
    });
    let open = group_launch(ui, k, "Zwischenablage", "Inhalte einfügen: Text einfügen und die Art wählen", |ui| {
        // wie in Word: das Symbol fügt ein, der Winkel daneben und die Beschriftung öffnen die Einfügeoptionen
        let r = big_menu(ui, k, Icon::Paste, "Einfügen", &keys("Einfügen (⌘V): Punkte oder Text als Gliederung – Pfeil: Inhalte einfügen"), false, true);
        let lower = r.interact_pointer_pos().is_some_and(|p| p.y > r.rect.top() + 36.0 || p.x > r.rect.center().x + 10.0);
        let menu_id = r.id.with("paste_menu");
        if r.clicked() {
            if lower {
                egui::Popup::toggle_id(ui.ctx(), menu_id);
            } else {
                app.run("edit.paste");
            }
        }
        egui::Popup::from_response(&r).id(menu_id).open_memory(None).kind(egui::PopupKind::Menu).layout(Layout::top_down_justified(Align::Min)).gap(2.0).style(crate::app::syslook::office_style).show(|ui| {
            if crate::app::syslook::icon_item(ui, Icon::Paste, "Einfügen", true).clicked() {
                app.run("edit.paste");
                ui.close();
            }
            ui.separator();
            app.paste_menu(ui);
        });
        column(ui, |ui| {
            if small(ui, k, Icon::Cut, "Ausschneiden", &keys("Ausschneiden (⌘X)"), false, app.gate("edit.cut")).clicked() {
                app.run("edit.cut");
            }
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                if small(ui, k, Icon::Copy, "Kopieren", &keys("Kopieren (⌘C) – auch als Text für andere Programme"), false, app.gate("edit.copy")).clicked() {
                    app.run("edit.copy");
                }
                let r = menu_arrow(ui, k, "Kopieren als: nur Text, nur das Thema oder ein einzelner Inhalt", app.gate("menu.copy"));
                quick::named(ui, "menu.copy", r.rect);
                crate::app::syslook::popup(&r).show(|ui| app.copy_menu(ui));
            });
            // Format übertragen gehört in Word zur Zwischenablage
            let r = small(ui, k, Icon::Brush, "Format übertragen", "Format übertragen: danach Zielpunkt anklicken – Doppelklick für mehrere Ziele", app.painter_from.is_some(), app.gate("format.painter"));
            if r.double_clicked() {
                app.run("format.painterMulti");
            } else if r.clicked() {
                app.run("format.painter");
            }
        });
    });
    if open {
        app.run("edit.pasteSpecial");
    }
    let open = group_launch(ui, k, "Schriftart", "Schriftart: Schrift, Schnitt, Größe, Farbe und Effekte mit Vorschau", |ui| {
        let n = app.format_node();
        column(ui, |ui| {
            // zwei Reihen auf die Höhe von dreien verteilt, mit Luft dazwischen wie in Word
            ui.spacing_mut().item_spacing.y = 11.0;
            ui.add_space(4.0);
            // Zeile 1 wie im Menüband von GridCraft/Excel: Schriftart, Größe, größer, kleiner
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                node_font_field(app, ui, "pj_font_node");
                node_size_field(app, ui, "node");
                if small(ui, k, Icon::FontBigger, "", "Markierte Punkte je eine Größe größer (Verhältnisse bleiben)", false, app.gate("font.bigger")).clicked() {
                    app.run("font.bigger");
                }
                if small(ui, k, Icon::FontSmaller, "", "Markierte Punkte je eine Größe kleiner (Verhältnisse bleiben)", false, app.gate("font.smaller")).clicked() {
                    app.run("font.smaller");
                }
                // wie Word: Groß-/Kleinschreibung und Alle Formatierungen löschen in Zeile 1
                case_button(app, ui, k);
                if small(ui, k, Icon::ClearFormat, "", "Alle Formatierungen löschen", false, app.gate("format.clearChar")).clicked() {
                    app.run("format.clearChar");
                }
            });
            // Zeile 2: fett, kursiv, unterstrichen, durchgestrichen, Hervorhebung, Textfarbe
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 1.0;
                for (icon, tip, id) in [
                    (Icon::Bold, "Fett (⌘B)", "node.bold"),
                    (Icon::Italic, "Kursiv (⌘I)", "node.italic"),
                    (Icon::Underline, "Unterstrichen (⌘U)", "node.underline"),
                    (Icon::Strike, "Durchgestrichen", "node.strike"),
                ] {
                    if small(ui, k, icon, "", &keys(tip), app.is_on(id), app.gate(id)).clicked() {
                        app.run(id);
                    }
                }
                ui.add_space(4.0);
                highlight_button(app, ui, k);
                let script = crate::more::script_mode(&n.text);
                for (icon, m, tip) in [(Icon::Subscript, "sub", "Tiefgestellt: Ziffern und + − = ( )"), (Icon::Superscript, "super", "Hochgestellt: Ziffern und + − = ( )")] {
                    let id = format!("format.script.{m}");
                    if small(ui, k, icon, "", tip, script == m, app.gate(&id)).clicked() {
                        app.run(&id);
                    }
                }
                ui.add_space(4.0);
                text_color_button(app, ui, k);
            });
        });
    });
    if open {
        app.run("dialog.font");
    }
    // wie „Absatz“ in Word: Ausrichtung, Reihenfolge, Sortieren, Gliederung
    let open = group_launch(ui, k, "Absatz", "Absatz: Ausrichtung, Zeilenabstand, Textbreite und Innenrand", |ui| {
        let n = app.format_node();
        ui.vertical(|ui| {
            // drei Reihen à SMALL_H passen mit 1 px Abstand in BIG_H (mit 3 px ragten sie unter
            // Windows mit Segoe UI in den Gruppennamen)
            ui.spacing_mut().item_spacing = vec2(1.0, 1.0);
            ui.horizontal(|ui| {
                for (icon, a, tip) in [(Icon::AlignLeft, "left", "Linksbündig (⌘L)"), (Icon::AlignCenter, "center", "Zentriert (⌘E)"), (Icon::AlignRight, "right", "Rechtsbündig (⌘R)")] {
                    let id = format!("align.{a}");
                    if small(ui, k, icon, "", &keys(tip), app.is_on(&id), app.gate(&id)).clicked() {
                        app.run(&id);
                    }
                }
                line_spacing_button(app, ui, k);
            });
            ui.horizontal(|ui| {
                // Einzug wie in Word: In der Map wandert der Punkt eine Ebene höher bzw. tiefer
                for (icon, tip, id) in [
                    (Icon::Outdent, "Einzug verkleinern: eine Ebene höher (⌘←)", "node.outdent"),
                    (Icon::Indent, "Einzug vergrößern: eine Ebene tiefer (⌘→)", "node.indent"),
                    (Icon::Up, "Punkt nach oben verschieben (⌘↑)", "node.up"),
                    (Icon::Down, "Punkt nach unten verschieben (⌘↓)", "node.down"),
                ] {
                    if small(ui, k, icon, "", &keys(tip), false, app.gate(id)).clicked() {
                        app.run(id);
                    }
                }
            });
            ui.horizontal(|ui| {
                if small(ui, k, Icon::Fold, "", "Unterpunkte ein- oder ausblenden (Leertaste)", n.folded, app.gate("node.fold")).clicked() {
                    app.run("node.fold");
                }
                if small(ui, k, Icon::CollapseAll, "", "Alle Äste der Map einklappen", false, app.gate("view.collapseAll")).clicked() {
                    app.run("view.collapseAll");
                }
                if small(ui, k, Icon::ExpandAll, "", "Alle Äste der Map ausklappen", false, app.gate("view.expandAll")).clicked() {
                    app.run("view.expandAll");
                }
                arrange_button(app, ui, k);
            });
        });
    });
    if open {
        app.run("dialog.paragraph");
    }
    style_group(app, ui, k);
    // wie „Bearbeiten“ in Word: Suchen, Ersetzen, Markieren
    group(ui, k, "Bearbeiten", |ui| {
        if big(ui, k, Icon::Search, "Suchen", &keys("Im Text suchen (⌘F)"), false, true).clicked() {
            app.open_search();
        }
        column(ui, |ui| {
            if small(ui, k, Icon::Replace, "Ersetzen", &keys("Suchen und Ersetzen (⌘H)"), app.replace.is_some(), true).clicked() {
                app.run("find.replace");
            }
            select_button(app, ui, k);
            if small(ui, k, Icon::Command, "Befehl suchen", "Jeden Befehl über seinen Namen finden und ausführen (Alt+Q)", app.palette.is_some(), true).clicked() {
                app.palette = Some(String::new());
            }
        });
        column(ui, |ui| {
            if small(ui, k, Icon::Duplicate, "Duplizieren", &keys("Duplizieren (⇧⌘D)"), false, app.gate("edit.duplicate")).clicked() {
                app.run("edit.duplicate");
            }
            if small(ui, k, Icon::Delete, "Löschen", "Punkt mit Unterpunkten löschen (Entf)", false, app.gate("node.delete")).clicked() {
                app.run("node.delete");
            }
            // Text ändern geht mit F2, Doppelklick oder Lostippen; Sperren schützt vor Bearbeiten
            if small(ui, k, Icon::Lock, "Sperren", "Thema gegen Bearbeiten, Verschieben und Löschen sperren", app.is_on("node.lock"), app.gate("node.lock")).clicked() {
                app.run("node.lock");
            }
        });
    });
}

pub(super) fn marker_row(app: &mut Mindfrei, ui: &mut Ui) {
    let id = app.s.sel;
    for (i, (name, col)) in MARKERS.into_iter().enumerate() {
        let current = app.s.map.nodes[id].background.as_deref() == col;
        let r = swatch_value(ui, col, current, &crate::i18n::trf("Markierung {}", &[&crate::i18n::tr(name)]));
        quick::named(ui, &format!("format.marker.{i}"), r.rect);
        if r.clicked() {
            app.exec_sel("format.marker", serde_json::json!({"color": col}));
        }
    }
}

/// Menü „Auswählen“ (Start → Bearbeiten).
pub(super) fn select_menu(app: &mut Mindfrei, ui: &mut Ui) {
    for (label, id) in [
        ("Alles auswählen", "edit.selectAll"),
        ("Gleiche Ebene auswählen", "select.sameLevel"),
        ("Nächste Ebene auswählen", "select.nextLevel"),
        ("Gleichen Typ auswählen", "select.sameType"),
        ("Ast auswählen", "select.branch"),
        ("Auswahl umkehren", "select.invert"),
    ] {
        if ui.button_if(app.gate(id), label).clicked() {
            app.run(id);
            ui.close();
        }
    }
    ui.separator();
    for (label, what) in [
        ("Alle freien Themen", "floating"),
        ("Alle Umrandungen", "boundary"),
        ("Alle Zusammenfassungen", "summary"),
        ("Alle Callouts", "callout"),
        ("Alle Themen mit Beziehung", "arrow"),
        ("Alle Themen mit Notiz", "note"),
        ("Alle Aufgaben", "task"),
        ("Alle gesperrten Themen", "locked"),
    ] {
        if ui.button(crate::i18n::tr(label)).clicked() {
            app.run(&format!("select.with.{what}"));
            ui.close();
        }
    }
    ui.separator();
    ui.menu_button(crate::i18n::tr("Nach Tag"), |ui| app.select_by_tag_menu(ui));
}

/// Menü „Zeilenabstand“ (Start → Absatz) mit den Stufen aus Word.
pub(super) fn spacing_menu(app: &mut Mindfrei, ui: &mut Ui, cur: f32) {
    for v in [1.0f32, 1.15, 1.5, 2.0, 2.5, 3.0] {
        let text = crate::i18n::localized(if v == 1.15 { "1.15".into() } else { format!("{v:.1}") });
        if ui.selectable_label((cur - v).abs() < 0.01, text).clicked() {
            app.exec_sel("node.lineSpacing", serde_json::json!({"value": v}));
            ui.close();
        }
    }
    ui.separator();
    if ui.button(crate::i18n::tr("Zeilenabstandsoptionen …")).clicked() {
        app.run("dialog.paragraph");
        ui.close();
    }
}

/// Menü zum Ordnen (Start → Absatz).
pub(super) fn arrange_menu(app: &mut Mindfrei, ui: &mut Ui) {
    for (label, id) in [
        ("Unterpunkte A–Z sortieren", "node.sortChildren"),
        ("An den Anfang", "node.moveTop"),
        ("An das Ende", "node.moveBottom"),
        ("In Unterthema kopieren", "node.copyInto"),
        ("Thema teilen (je Zeile)", "node.split"),
        ("Themen zusammenführen", "node.merge"),
    ] {
        if ui.button_if(app.gate(id), label).clicked() {
            app.run(id);
            ui.close();
        }
    }
    ui.separator();
    crate::app::syslook::menu_head(ui, crate::i18n::tr("Freie Themen ausrichten"));
    ui.gated(app.gate("node.alignFree.left"), "Freie Themen ausrichten", |ui| {
        egui::Grid::new("align_free").show(ui, |ui| {
            for (i, (label, m)) in [("Links", "left"), ("Mitte", "center"), ("Rechts", "right"), ("Oben", "top"), ("Mittig", "middle"), ("Unten", "bottom"), ("Waagrecht verteilen", "distributeH"), ("Senkrecht verteilen", "distributeV")].into_iter().enumerate() {
                if ui.button(crate::i18n::tr(label)).clicked() {
                    app.run(&format!("node.alignFree.{m}"));
                }
                if i % 3 == 2 {
                    ui.end_row();
                }
            }
        });
    });
}
