//! Register Einfügen, Format und Symbolbibliothek.

use super::*;

pub(super) fn tab_insert(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let is_root = app.s.sel == app.s.map.root;
    let has_kids = !app.s.map.nodes[app.s.sel].children.is_empty();
    group(ui, k, "Thema", |ui| {
        if big(ui, k, Icon::Child, "Unterpunkt", "Unterpunkt anlegen (Tab)", false, true).clicked() {
            app.add_child();
        }
        column(ui, |ui| {
            if small(ui, k, Icon::Sibling, "Nachbarpunkt", "Nachbarpunkt anlegen (Enter)", false, !is_root).clicked() {
                app.add_sibling();
            }
            if small(ui, k, Icon::Sibling, "Thema davor", "Nachbarpunkt vor dem ausgewählten anlegen", false, !is_root).clicked() {
                app.run("node.before");
            }
            if small(ui, k, Icon::Floating, "Freies Thema", "Thema ohne Verbindung (auch: Doppelklick ins Leere)", false, true).clicked() {
                app.run("node.floating");
            }
        });
        column(ui, |ui| {
            if small(ui, k, Icon::MainBranch, "Hauptast", "Neuen Hauptast am zentralen Thema anlegen", false, true).clicked() {
                app.run("node.main");
            }
            // den ausgewählten Punkt selbst umhängen; „Hauptast“ darüber legt einen neuen an
            let ok = app.multi.is_empty() && app.s.can("node.makeMain");
            if small(ui, k, Icon::ToMainBranch, "Zum Hauptast", "Ausgewählten Punkt samt Unterpunkten zum Hauptast am zentralen Thema machen", false, ok).clicked() {
                app.run("node.makeMain");
            }
            let free = app.s.map.nodes[app.s.sel].free.is_some();
            // nur Befehle, die Themen anlegen oder lösen; Inhalte stehen unter Inhalt › Weitere,
            // Inhalte einfügen unter Start › Einfügen
            let more = small_menu(ui, k, Icon::More, "Weitere", "Mehrere Themen auf einmal, Klebezettel, Thema lösen oder anhängen", false, true);
            crate::app::syslook::popup(&more).show(|ui| {
                for (label, id, ok) in [
                    ("Elternthema", "node.parent", !is_root),
                    ("Mehrere Themen …", "edit.addMultiple", true),
                    ("Klebezettel", "node.sticky", true),
                    (if free { "Anhängen" } else { "Lösen" }, if free { "node.attach" } else { "node.detach" }, !is_root),
                ] {
                    if ui.add_enabled(ok, egui::Button::new(crate::i18n::tr(label))).clicked() {
                        app.run(id);
                        ui.close();
                    }
                }
            });
        });
    });
    // wie in EdrawMind: Beziehung, Umrandung, Zusammenfassung und Callout nebeneinander
    group(ui, k, crate::i18n::trc("Gruppe", "Elemente"), |ui| {
        if big(ui, k, Icon::Relation, "Beziehung", "Pfeil zu einem anderen Punkt: danach den Zielpunkt anklicken", app.link_from.is_some(), true).clicked() {
            app.run("arrow.start");
        }
        column(ui, |ui| {
            let b = app.s.map.nodes[app.s.sel].boundary.is_some();
            if small(ui, k, Icon::Boundary, "Umrandung", "Rahmen um den Punkt und seine Unterpunkte", b, true).clicked() {
                app.run("node.boundary");
            }
            let sm = app.s.map.nodes[app.s.sel].summary.is_some();
            if small(ui, k, Icon::Summary, "Zusammenfassung", "Klammer mit Zusammenfassung neben den Unterpunkten", sm, has_kids).clicked() {
                app.run("node.summary");
            }
            let n = &app.s.map.nodes[app.s.sel];
            if small(ui, k, Icon::Callout, "Callout", "Sprechblase am Punkt", n.callout.is_some(), true).clicked() {
                app.run("node.callout");
            }
        });
    });
    group(ui, k, "Inhalt", |ui| {
        let n = &app.s.map.nodes[app.s.sel];
        let (has_note, has_link, has_task, has_tags) = (!n.note.is_empty(), n.link.is_some(), n.has_task(), !n.tags().is_empty());
        if big(ui, k, Icon::Note, "Notiz", "Notiz zum Punkt schreiben", has_note, true).clicked() {
            app.run("node.note");
        }
        column(ui, |ui| {
            if small(ui, k, Icon::Link, "Link", "Link oder Datei am Punkt hinterlegen", has_link, true).clicked() {
                app.run("node.link");
            }
            if small(ui, k, Icon::Task, "Aufgabe", "Start, Ende, Verantwortlich, Fortschritt", has_task, true).clicked() {
                app.run("node.taskEdit");
            }
            if small(ui, k, Icon::Tag, "Tags", "Schlagwörter am Punkt", has_tags, true).clicked() {
                app.run("node.tagsEdit");
            }
        });
        let n = app.s.map.nodes[app.s.sel].clone();
        column(ui, |ui| {
            let image_button = if n.image.is_some() { small_menu } else { small };
            let ib = image_button(ui, k, Icon::Image, "Bild", "Bild in den Punkt einfügen (oder Datei auf den Punkt ziehen); mit Bild: drehen, spiegeln, zuschneiden, Größe, Lage", n.image.is_some(), true);
            if n.image.is_some() {
                crate::app::syslook::popup(&ib).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| app.image_menu(ui));
            } else if ib.clicked() {
                app.run("node.imagePick");
            }
            if small(ui, k, Icon::Comment, "Kommentar", "Kommentar mit Name und Datum", !n.comments().is_empty(), true).clicked() {
                app.run("node.commentEdit");
            }
            let more = small_menu(ui, k, Icon::More, "Weitere", "Link zu Punkt, Links in beide Richtungen, Anhang, Erinnerung, Tags verwalten", app.link_pick.is_some(), true);
            crate::app::syslook::popup(&more).show(|ui| {
                let two = app.multi.len() == 1;
                for (i, (label, id, ok)) in [
                    ("Link zu Punkt", "node.linkPick", true),
                    ("Links beidseitig", "node.linkBoth", two),
                    ("Anhang …", "node.attachment", true),
                    ("Erinnerung …", "node.remindEdit", true),
                    ("Tags verwalten …", "tags.manage", true),
                    ("Tag-Gruppen …", "tags.groupsEdit", true),
                ]
                .into_iter()
                .enumerate()
                {
                    if i == 4 {
                        ui.separator();
                    }
                    if ui.add_enabled(ok, egui::Button::new(crate::i18n::tr(label))).clicked() {
                        app.run(id);
                        ui.close();
                    }
                }
            });
        });
    });
    group(ui, k, "Objekte", |ui| {
        let n = app.s.map.nodes[app.s.sel].clone();
        let tb = big_menu(ui, k, Icon::Table, "Tabelle", "Tabelle einfügen: Größe im Raster aufziehen, zeichnen, aus Text oder als Schnelltabelle", n.table.is_some(), true);
        crate::app::syslook::popup(&tb).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| crate::app::table_ui::table_menu(app, ui));
        column(ui, |ui| {
        if small(ui, k, Icon::Formula, "Formel", "Formel in TeX-Schreibweise mit Vorschau, z. B. \\frac{a}{b}", n.formula.is_some(), true).clicked() {
            app.run("node.formulaEdit");
        }
        let is_clip = n.image.as_deref().is_some_and(|i| i.starts_with("clip:"));
        let cb = small_menu(ui, k, Icon::Clipart, "Clipart", "Eingebaute Bilder: Idee, Stern, Rakete, Team …", is_clip, true);
        crate::app::syslook::popup(&cb).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
            ui.label(RichText::new(crate::i18n::tr("Clipart")).size(11.5).color(k.dim));
            let gid = egui::Id::unique("clipart_group");
            let mut g: usize = ui.ctx().data(|d| d.get_temp(gid)).unwrap_or(0);
            ui.horizontal_wrapped(|ui| {
                for (gi, (gname, _)) in crate::media::CLIPART_GROUPS.iter().enumerate() {
                    if ui.selectable_label(g == gi, crate::i18n::trc("Clipart", gname)).clicked() {
                        g = gi;
                    }
                }
            });
            g = g.min(crate::media::CLIPART_GROUPS.len() - 1);
            ui.ctx().data_mut(|d| d.insert_temp(gid, g));
            egui::Grid::new("clipart_grid").spacing(vec2(3.0, 3.0)).show(ui, |ui| {
                let names = crate::media::CLIPART_GROUPS[g].1;
                for (i, name) in names.iter().enumerate() {
                    let label = crate::media::CLIPARTS.iter().find(|(c, _)| c == name).map_or(*name, |(_, l)| *l);
                    let (r, resp) = ui.allocate_exact_size(vec2(40.0, 40.0), Sense::click());
                    let on = n.image.as_deref() == Some(&format!("clip:{name}"));
                    paint_fill(ui, r, 5.0, &resp, k, on, true);
                    draw::clipart(&mut draw::EguiPen { painter: ui.painter() }, r.shrink(5.0), name, k.accent, k.dark);
                    if resp.tip_icon(crate::i18n::tr(label)).clicked() {
                        app.exec_sel("node.clipart", serde_json::json!({"name": name}));
                    }
                    if i % 7 == 6 {
                        ui.end_row();
                    }
                }
            });
            if is_clip && ui.button(crate::i18n::tr("Clipart entfernen")).clicked() {
                app.exec_sel("node.clipart", serde_json::json!({"name": null}));
            }
        });
        let linked = app.s.map.nodes.iter().any(|n| n.alive && n.image.as_deref().is_some_and(|i| !i.starts_with("data:") && !i.starts_with("clip:") && !i.contains("://")))
            || app.s.map.pages.iter().any(|p| p.map.nodes.iter().any(|n| n.alive && n.image.as_deref().is_some_and(|i| !i.starts_with("data:") && !i.starts_with("clip:") && !i.contains("://"))));
        if small(ui, k, Icon::Embed, "Bilder einbetten", "Verknüpfte Bilddateien in die Datei übernehmen, damit sie überall mitkommen", false, linked).clicked() {
            app.run("file.embedImages");
        }
        });
    });
    // wie „Kopf- und Fußzeile“ im Register Einfügen von Word
    group(ui, k, "Kopf- und Fußzeile", |ui| {
        let ps = app.s.map.style.page.as_deref().map(crate::page::PageSetup::decode).unwrap_or_default();
        column(ui, |ui| {
            band_button(app, ui, k, &ps, false);
            band_button(app, ui, k, &ps, true);
            page_number_button(app, ui, k, &ps);
        });
        title_block_button(app, ui, k, &ps);
    });
}

/// Format des ausgewählten Themas: Astfarbe, Markierung, Symbole (Schrift liegt wie in Word unter Start).
pub(super) fn tab_format(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let depth = app.s.map.depth(app.s.sel);
    group(ui, k, "Astfarbe", |ui| {
        ui.add_enabled_ui(depth >= 1, |ui| {
            let branch = app.s.map.branch_of(app.s.sel).unwrap_or(app.s.sel);
            let palette = app.branch_choices();
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing = vec2(1.0, 3.0);
                for row in palette.chunks(4) {
                    ui.horizontal(|ui| {
                        for &c in row {
                            let hex = to_hex(c);
                            let current = app.s.map.nodes[branch].color.as_deref().is_some_and(|s| s.eq_ignore_ascii_case(&hex));
                            if swatch(ui, c, current, &hex).clicked() {
                                app.exec("format.branchColor", serde_json::json!({"color": hex}));
                            }
                        }
                    });
                }
                ui.horizontal(|ui| {
                    if swatch_none(ui, crate::theme::is_no_color(app.s.map.nodes[branch].color.as_deref()))
                        .tip(crate::i18n::tr("Neutrale Linien, Hauptthema ohne Füllung"))
                        .clicked()
                    {
                        app.exec("format.branchColor", serde_json::json!({"color": crate::theme::NO_COLOR}));
                    }
                    app.branch_wheel(ui, branch);
                    if small(ui, k, Icon::AutoColor, "Automatisch", "Farbe aus dem Thema verwenden", app.s.map.nodes[branch].color.is_none(), depth >= 1).clicked() {
                        app.exec("format.branchColor", serde_json::json!({"color": null}));
                    }
                });
            });
        });
    });
    group(ui, k, "Markierung", |ui| {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing = vec2(1.0, 3.0);
            // Fett steht wie in Word unter Start › Schriftart
            ui.horizontal(|ui| marker_row(app, ui));
            ui.horizontal(|ui| {
                let cur = app.s.map.nodes[app.s.sel].background.clone();
                let quick: Vec<&str> = MARKERS.iter().filter_map(|m| m.1).collect();
                app.color_wheel(ui, ColorTarget::Sel("format.marker", "color"), cur.as_deref(), &quick, MenuOpts { auto: Some("Wie das Design"), none: true });
            });
        });
    });
    topic_group(app, ui, k);
    group(ui, k, "Symbole", |ui| {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing = vec2(1.0, 2.0);
            for row in [0usize, 1, 2] {
                ui.horizontal(|ui| {
                    for (name, _) in mindfrei_core::model::ICON_GROUPS[row].icons.iter().take(6) {
                        icon_cell(app, ui, k, name);
                    }
                });
            }
        });
        column(ui, |ui| {
            let more = small_menu(ui, k, Icon::Smiley, "Weitere", "Symbolbibliothek: Pfeile, Ampeln, Bewertungen, Zeichen und mehr", false, true);
            crate::app::syslook::popup(&more).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| icon_library(app, ui, k));
            if small(ui, k, Icon::Delete, "Entfernen", "Alle Symbole des Punkts entfernen", false, !app.s.map.nodes[app.s.sel].icons.is_empty()).clicked() {
                app.exec("node.clearIcons", serde_json::json!({}));
            }
        });
    });
}

/// Ein Symbol im Menüband; Klick schaltet es am ausgewählten Punkt um.
pub(super) fn icon_cell(app: &mut Mindfrei, ui: &mut Ui, k: &Tok, name: &str) {
    let (r, resp) = ui.allocate_exact_size(vec2(21.0, 21.0), Sense::click());
    let on = app.s.map.nodes[app.s.sel].icons.iter().any(|i| i == name);
    paint_fill(ui, r, 4.0, &resp, k, on, true);
    draw::paint_icon(&mut draw::EguiPen { painter: ui.painter() }, name, r.center(), 15.0);
    if resp.tip_icon(icon_label(name)).clicked() {
        app.exec("node.icon", serde_json::json!({"icon": name}));
    }
}

pub fn icon_label(name: &str) -> String {
    crate::i18n::tr_dyn(mindfrei_core::model::icon_label(name).unwrap_or(name))
}

/// Die ganze Symbolbibliothek mit Suchfeld, Gruppen in vier Spalten.
pub fn icon_library(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let id = egui::Id::unique("icon_library_search");
    let mut q: String = ui.data_mut(|d| d.get_temp(id).unwrap_or_default());
    ui.horizontal(|ui| {
        crate::app::syslook::menu_head(ui, crate::i18n::tr("Symbolbibliothek"));
        ui.add_space(12.0);
        crate::app::syslook::menu_fields(ui, |ui| ui.add(egui::TextEdit::singleline(&mut q).hint_text(crate::i18n::tr("Symbol suchen …")).desired_width(170.0)));
    });
    ui.data_mut(|d| d.insert_temp(id, q.clone()));
    let q = q.trim().to_lowercase();
    let groups: Vec<(&str, Vec<&'static str>)> = mindfrei_core::model::ICON_GROUPS
        .iter()
        .filter_map(|g| {
            let title = crate::i18n::tr(g.title);
            let hit_group = q.is_empty() || title.to_lowercase().contains(&q);
            let names: Vec<&'static str> = g.icons.iter().map(|(n, _)| *n).filter(|n| hit_group || icon_label(n).to_lowercase().contains(&q)).collect();
            (!names.is_empty()).then_some((title, names))
        })
        .collect();
    if groups.is_empty() {
        ui.label(RichText::new(crate::i18n::tr("Kein Symbol gefunden")).color(k.dim));
        return;
    }
    egui::ScrollArea::vertical().max_height(520.0).show(ui, |ui| {
        egui::Grid::new("icon_library").spacing(vec2(18.0, 4.0)).show(ui, |ui| {
            for (i, (title, names)) in groups.iter().enumerate() {
                ui.vertical(|ui| {
                    ui.label(RichText::new(*title).size(11.5).color(k.dim));
                    ui.horizontal_wrapped(|ui| {
                        ui.set_max_width(9.0 * 22.0);
                        ui.spacing_mut().item_spacing = vec2(1.0, 1.0);
                        for name in names {
                            icon_cell(app, ui, k, name);
                        }
                    });
                });
                if i % 4 == 3 {
                    ui.end_row();
                }
            }
        });
    });
}
