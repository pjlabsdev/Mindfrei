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
        // wie in Word: oberer Teil fügt ein, der untere (mit ▾) öffnet die Einfügeoptionen
        let r = big(ui, k, Icon::Paste, "Einfügen", &keys("Einfügen (⌘V): Punkte oder Text als Gliederung – unten: Inhalte einfügen"), false, true);
        let c = r.rect.center_bottom() - vec2(0.0, 9.0);
        ui.painter().add(egui::Shape::convex_polygon(vec![c + vec2(-3.5, -2.0), c + vec2(3.5, -2.0), c + vec2(0.0, 2.0)], k.dim, Stroke::NONE));
        let lower = r.interact_pointer_pos().is_some_and(|p| p.y > r.rect.top() + 36.0);
        let menu_id = r.id.with("paste_menu");
        if r.clicked() {
            if lower {
                egui::Popup::toggle_id(ui.ctx(), menu_id);
            } else {
                app.run("edit.paste");
            }
        }
        egui::Popup::from_response(&r).id(menu_id).open_memory(None).kind(egui::PopupKind::Menu).layout(Layout::top_down_justified(Align::Min)).gap(0.0).show(|ui| {
            crate::app::syslook::menu_style(ui);
            if ui.button(crate::i18n::tr("Einfügen")).clicked() {
                app.run("edit.paste");
                ui.close();
            }
            if ui.button(crate::i18n::tr("Inhalte einfügen …")).clicked() {
                app.run("edit.pasteSpecial");
                ui.close();
            }
        });
        column(ui, |ui| {
            if small(ui, k, Icon::Cut, "Ausschneiden", &keys("Ausschneiden (⌘X)"), false, !is_root).clicked() {
                app.run("edit.cut");
            }
            if small(ui, k, Icon::Copy, "Kopieren", &keys("Kopieren (⌘C) – auch als Text für andere Programme"), false, true).clicked() {
                app.run("edit.copy");
            }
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
        let n = app.s.map.nodes[app.s.sel].clone();
        column(ui, |ui| {
            // Zeile 1 wie im Menüband von GridCraft/Excel: Schriftart, Größe, größer, kleiner
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                let map_font = app.s.map.style.font.clone();
                let shown = n.font.clone().or(map_font.clone()).unwrap_or_else(|| crate::fonts::DEFAULT.to_string());
                if let Some(choice) = font_picker(ui, "pj_font_node", &shown, n.font.is_none(), true) {
                    app.exec_sel("node.font", serde_json::json!({"family": choice}));
                }
                let pt = crate::model::base_font_size(depth) * n.font_scale.unwrap_or(1.0);
                if let Some(v) = size_box(ui, pt) {
                    app.exec_sel("node.font", serde_json::json!({"size": v}));
                }
                if small(ui, k, Icon::FontBigger, "", "Markierte Punkte je eine Größe größer (Verhältnisse bleiben)", false, true).clicked() {
                    app.run("font.bigger");
                }
                if small(ui, k, Icon::FontSmaller, "", "Markierte Punkte je eine Größe kleiner (Verhältnisse bleiben)", false, true).clicked() {
                    app.run("font.smaller");
                }
                // wie Word: Groß-/Kleinschreibung und Alle Formatierungen löschen in Zeile 1
                let cc = small(ui, k, Icon::ChangeCase, "", "Groß-/Kleinschreibung ändern", false, true);
                egui::Popup::menu(&cc).show(|ui| {
                    for (mode, label) in [("sentence", "Satzanfang groß."), ("lower", "kleinbuchstaben"), ("upper", "GROSSBUCHSTABEN"), ("title", "Ersten Buchstaben Groß"), ("toggle", "gROSS/kLEIN umkehren")] {
                        if ui.button(crate::i18n::tr(label)).clicked() {
                            app.exec_sel("node.changeCase", serde_json::json!({"mode": mode}));
                        }
                    }
                });
                if small(ui, k, Icon::ClearFormat, "", "Alle Formatierungen löschen", false, true).clicked() {
                    app.exec_sel("format.clear", serde_json::json!({}));
                }
            });
            // Zeile 2: fett, kursiv, unterstrichen, durchgestrichen, Hervorhebung, Textfarbe
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 1.0;
                if small(ui, k, Icon::Bold, "", &keys("Fett (⌘B)"), n.bold, depth >= 2).clicked() {
                    app.run("node.bold");
                }
                if small(ui, k, Icon::Italic, "", &keys("Kursiv (⌘I)"), n.italic, true).clicked() {
                    app.run("node.italic");
                }
                if small(ui, k, Icon::Underline, "", &keys("Unterstrichen (⌘U)"), n.underline, true).clicked() {
                    app.exec_sel("node.font", serde_json::json!({"underline": !n.underline}));
                }
                if small(ui, k, Icon::Strike, "", "Durchgestrichen", n.strike, true).clicked() {
                    app.exec_sel("node.font", serde_json::json!({"strike": !n.strike}));
                }
                ui.add_space(4.0);
                let hl = small(ui, k, Icon::Highlight, "", "Hervorhebung bzw. Füllung (auch „Keine Farbe“)", n.background.is_some(), true);
                egui::Popup::menu(&hl).show(|ui| {
                    ui.horizontal(|ui| marker_row(app, ui));
                });
                // wie x² und x₂ in Word (hier ein Knopf mit Auswahl)
                let sc = small(ui, k, Icon::Superscript, "", "Ziffern und + − = ( ) hoch- oder tiefstellen", false, true);
                egui::Popup::menu(&sc).show(|ui| {
                    for (label, m) in [("Hochgestellt", "super"), ("Tiefgestellt", "sub"), ("Normal", "normal")] {
                        if ui.button(crate::i18n::tr(label)).clicked() {
                            app.run(&format!("format.script.{m}"));
                            ui.close();
                        }
                    }
                });
                ui.add_space(4.0);
                let tc = small(ui, k, Icon::TextColor, "", "Schriftfarbe", n.text_color.is_some(), true);
                egui::Popup::menu(&tc).show(|ui| {
                    ui.horizontal(|ui| {
                        for c in ["#242424", "#c42b1c", "#d08a1f", "#2f8f6b", "#00838a", "#2f6db5", "#8a5cc2", "#ffffff"] {
                            let col = crate::theme::parse_hex(c).unwrap_or(Color32::GRAY);
                            if swatch(ui, col, n.text_color.as_deref() == Some(c), c).clicked() {
                                app.exec_sel("node.font", serde_json::json!({"color": c}));
                            }
                        }
                    });
                    if ui.button(crate::i18n::tr("Automatisch")).clicked() {
                        app.exec_sel("node.font", serde_json::json!({"color": null}));
                    }
                });
            });
        });
    });
    if open {
        app.run("dialog.font");
    }
    // wie „Absatz“ in Word: Ausrichtung, Reihenfolge, Sortieren, Gliederung
    let open = group_launch(ui, k, "Absatz", "Absatz: Ausrichtung, Zeilenabstand, Textbreite und Innenrand", |ui| {
        let n = app.s.map.nodes[app.s.sel].clone();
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
            });
            ui.horizontal(|ui| {
                // erster bzw. letzter Punkt einer Ebene kann nicht weiter nach oben bzw. unten
                let (first, last) = match app.s.map.nodes[app.s.sel].parent.and_then(|p| app.s.map.nodes.get(p)) {
                    Some(p) if app.multi.is_empty() => (p.children.first() == Some(&app.s.sel), p.children.last() == Some(&app.s.sel)),
                    _ => (false, false),
                };
                if small(ui, k, Icon::Up, "", &keys("Punkt nach oben verschieben (⌘↑)"), false, !is_root && !first).clicked() {
                    app.run("node.up");
                }
                if small(ui, k, Icon::Down, "", &keys("Punkt nach unten verschieben (⌘↓)"), false, !is_root && !last).clicked() {
                    app.run("node.down");
                }
                let more = small(ui, k, Icon::Sort, "", "Sortieren, an den Anfang oder an das Ende, teilen, zusammenführen, ausrichten", false, true);
                egui::Popup::menu(&more).show(|ui| arrange_menu(app, ui, has_kids));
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
            });
        });
    });
    if open {
        app.run("dialog.paragraph");
    }
    // wie „Bearbeiten“ in Word: Suchen, Ersetzen, Markieren
    group(ui, k, "Bearbeiten", |ui| {
        if big(ui, k, Icon::Search, "Suchen", &keys("Im Text suchen (⌘F)"), false, true).clicked() {
            app.focus_search = true;
        }
        column(ui, |ui| {
            if small(ui, k, Icon::Replace, "Ersetzen", &keys("Suchen und Ersetzen (⌘H)"), app.replace.is_some(), true).clicked() {
                app.run("find.replace");
            }
            let sel = small(ui, k, Icon::Selection, "Auswählen", "Alles, gleiche Ebene, nächste Ebene, gleicher Typ, Ast, umkehren, Themen mit Umrandung, Notiz …", false, true);
            egui::Popup::menu(&sel).show(|ui| select_menu(app, ui));
            if small(ui, k, Icon::Command, "Befehl suchen", "Jeden Befehl über seinen Namen finden und ausführen (Alt+Q)", app.palette.is_some(), true).clicked() {
                app.palette = Some(String::new());
            }
        });
        column(ui, |ui| {
            if small(ui, k, Icon::Spelling, "Rechtschreibung", "Rechtschreibung der ganzen Map prüfen (F7)", false, true).clicked() {
                app.run("spell.dialog");
            }
            if small(ui, k, Icon::Spelling, "Beim Schreiben prüfen", "Falsch geschriebene Wörter beim Bearbeiten rot unterstreichen", app.spell_check, true).clicked() {
                app.run("spell.toggle");
            }
        });
        column(ui, |ui| {
            if small(ui, k, Icon::Duplicate, "Duplizieren", &keys("Duplizieren (⌘D)"), false, !is_root).clicked() {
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
    for (name, col) in MARKERS {
        let current = app.s.map.nodes[id].background.as_deref() == col;
        if swatch_value(ui, col, current, &crate::i18n::trf("Markierung {}", &[&crate::i18n::tr(name)])).clicked() {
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
    ui.label(RichText::new(crate::i18n::tr("Freie Themen ausrichten")).weak());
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
