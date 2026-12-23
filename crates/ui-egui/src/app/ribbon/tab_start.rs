//! Register Start mit Auswahl- und Anordnen-Menü.

use super::*;

// ---------- Register ----------

pub(super) fn tab_start(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let is_root = app.s.sel == app.s.map.root;
    // Reihenfolge wie im Register Start von Word: Rückgängig, Zwischenablage … Bearbeiten
    group(ui, k, "Rückgängig", |ui| {
        if big(ui, k, Icon::Undo, "Rück-\ngängig", &keys("Rückgängig (⌘Z)"), false, !app.s.undo.is_empty()).clicked() {
            app.undo();
        }
        if big(ui, k, Icon::Redo, "Wieder-\nholen", &keys("Wiederholen (⇧⌘Z)"), false, !app.s.redo.is_empty()).clicked() {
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
            if small(ui, k, Icon::Cut, "Ausschneiden", &keys("Ausschneiden (⌘X)"), false, !is_root).clicked() {
                app.run("edit.cut");
            }
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                if small(ui, k, Icon::Copy, "Kopieren", &keys("Kopieren (⌘C) – auch als Text für andere Programme"), false, true).clicked() {
                    app.run("edit.copy");
                }
                let r = menu_arrow(ui, k, "Kopieren als: nur Text, nur das Thema oder ein einzelner Inhalt");
                quick::named(ui, "menu.copy", r.rect);
                crate::app::syslook::popup(&r).show(|ui| app.copy_menu(ui));
            });
            // Format übertragen gehört in Word zur Zwischenablage
            let r = small(ui, k, Icon::Brush, "Format übertragen", "Format übertragen: danach Zielpunkt anklicken – Doppelklick für mehrere Ziele", app.painter_from.is_some(), true);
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
        let depth = app.s.map.depth(app.s.sel);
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
                if small(ui, k, Icon::FontBigger, "", "Markierte Punkte je eine Größe größer (Verhältnisse bleiben)", false, true).clicked() {
                    app.run("font.bigger");
                }
                if small(ui, k, Icon::FontSmaller, "", "Markierte Punkte je eine Größe kleiner (Verhältnisse bleiben)", false, true).clicked() {
                    app.run("font.smaller");
                }
                // wie Word: Groß-/Kleinschreibung und Alle Formatierungen löschen in Zeile 1
                case_button(app, ui, k);
                if small(ui, k, Icon::ClearFormat, "", "Alle Formatierungen löschen", false, true).clicked() {
                    app.exec_sel("format.clear", serde_json::json!({}));
                }
            });
            // Zeile 2: fett, kursiv, unterstrichen, durchgestrichen, Hervorhebung, Textfarbe
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 1.0;
                // in einer Tabelle zählt die Zelle, sonst der Punkt
                let bold = if app.cell_cursor().is_some() { n.bold } else { app.s.map.is_bold(app.s.sel, depth) };
                if small(ui, k, Icon::Bold, "", &keys("Fett (⌘B)"), bold, true).clicked() {
                    app.run("node.bold");
                }
                if small(ui, k, Icon::Italic, "", &keys("Kursiv (⌘I)"), n.italic, true).clicked() {
                    app.run("node.italic");
                }
                if small(ui, k, Icon::Underline, "", &keys("Unterstrichen (⌘U)"), n.underline, true).clicked() {
                    app.run("node.underline");
                }
                if small(ui, k, Icon::Strike, "", "Durchgestrichen", n.strike, true).clicked() {
                    app.exec_sel("node.font", serde_json::json!({"strike": !n.strike}));
                }
                ui.add_space(4.0);
                highlight_button(app, ui, k);
                let script = crate::more::script_mode(&n.text);
                for (icon, m, tip) in [(Icon::Subscript, "sub", "Tiefgestellt: Ziffern und + − = ( )"), (Icon::Superscript, "super", "Hochgestellt: Ziffern und + − = ( )")] {
                    if small(ui, k, icon, "", tip, script == m, app.cell_cursor().is_none()).clicked() {
                        app.run(&format!("format.script.{m}"));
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
        let has_kids = !n.children.is_empty();
        ui.vertical(|ui| {
            // drei Reihen à SMALL_H passen mit 1 px Abstand in BIG_H (mit 3 px ragten sie unter
            // Windows mit Segoe UI in den Gruppennamen)
            ui.spacing_mut().item_spacing = vec2(1.0, 1.0);
            ui.horizontal(|ui| {
                for (icon, a, tip) in [(Icon::AlignLeft, "left", "Linksbündig (⌘L)"), (Icon::AlignCenter, "center", "Zentriert (⌘E)"), (Icon::AlignRight, "right", "Rechtsbündig (⌘R)")] {
                    let on = n.align.as_deref() == Some(a);
                    if small(ui, k, icon, "", &keys(tip), on, true).clicked() {
                        app.run(&format!("align.{a}"));
                    }
                }
                line_spacing_button(app, ui, k);
            });
            ui.horizontal(|ui| {
                // erster bzw. letzter Punkt einer Ebene kann nicht weiter nach oben bzw. unten
                let (first, last) = match app.s.map.nodes[app.s.sel].parent.and_then(|p| app.s.map.nodes.get(p)) {
                    Some(p) if app.multi.is_empty() => (p.children.first() == Some(&app.s.sel), p.children.last() == Some(&app.s.sel)),
                    _ => (false, false),
                };
                // Einzug wie in Word; in der Map wandert der Punkt eine Ebene höher bzw. tiefer
                let deep = app.s.map.depth(app.s.sel) >= 2;
                let has_prev = app.s.map.nodes[app.s.sel].parent.is_some_and(|p| app.s.map.nodes[p].children.first() != Some(&app.s.sel));
                if small(ui, k, Icon::Outdent, "", &keys("Einzug verkleinern: eine Ebene höher (⌘←)"), false, deep).clicked() {
                    app.run("node.outdent");
                }
                if small(ui, k, Icon::Indent, "", &keys("Einzug vergrößern: eine Ebene tiefer (⌘→)"), false, !is_root && has_prev).clicked() {
                    app.run("node.indent");
                }
                if small(ui, k, Icon::Up, "", &keys("Punkt nach oben verschieben (⌘↑)"), false, !is_root && !first).clicked() {
                    app.run("node.up");
                }
                if small(ui, k, Icon::Down, "", &keys("Punkt nach unten verschieben (⌘↓)"), false, !is_root && !last).clicked() {
                    app.run("node.down");
                }
            });
            ui.horizontal(|ui| {
                if small(ui, k, Icon::Fold, "", "Unterpunkte ein- oder ausblenden (Leertaste)", n.folded, has_kids && !is_root).clicked() {
                    app.toggle_fold(app.s.sel);
                }
                if small(ui, k, Icon::CollapseAll, "", "Alle Äste der Map einklappen", false, true).clicked() {
                    app.set_fold_all(true);
                }
                if small(ui, k, Icon::ExpandAll, "", "Alle Äste der Map ausklappen", false, true).clicked() {
                    app.set_fold_all(false);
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
            if small(ui, k, Icon::Duplicate, "Duplizieren", &keys("Duplizieren (⇧⌘D)"), false, !is_root).clicked() {
                app.run("edit.duplicate");
            }
            if small(ui, k, Icon::Delete, "Löschen", "Punkt mit Unterpunkten löschen (Entf)", false, !is_root).clicked() {
                app.delete_selected();
            }
            // Text ändern geht mit F2, Doppelklick oder Lostippen; Sperren schützt vor Bearbeiten
            let locked = app.s.map.nodes[app.s.sel].locked();
            if small(ui, k, Icon::Lock, "Sperren", "Thema gegen Bearbeiten, Verschieben und Löschen sperren", locked, true).clicked() {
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
        if ui.button(crate::i18n::tr(label)).clicked() {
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
pub(super) fn arrange_menu(app: &mut Mindfrei, ui: &mut Ui, has_kids: bool) {
    let is_root = app.s.sel == app.s.map.root;
    if ui.add_enabled(has_kids, egui::Button::new(crate::i18n::tr("Unterpunkte A–Z sortieren"))).clicked() {
        app.exec("node.sortChildren", serde_json::json!({}));
        ui.close();
    }
    for (label, id, ok) in [
        ("An den Anfang", "node.moveTop", !is_root),
        ("An das Ende", "node.moveBottom", !is_root),
        ("In Unterthema kopieren", "node.copyInto", true),
        ("Thema teilen (je Zeile)", "node.split", !is_root),
        ("Themen zusammenführen", "node.merge", !app.multi.is_empty()),
    ] {
        if ui.add_enabled(ok, egui::Button::new(crate::i18n::tr(label))).clicked() {
            app.run(id);
            ui.close();
        }
    }
    ui.separator();
    crate::app::syslook::menu_head(ui, crate::i18n::tr("Freie Themen ausrichten"));
    let free = app.targets().iter().filter(|&&i| app.s.map.nodes[i].free.is_some()).count() >= 2;
    ui.add_enabled_ui(free, |ui| {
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
