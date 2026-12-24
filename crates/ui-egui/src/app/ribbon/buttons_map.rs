//! Menü-Knöpfe für Gestaltung der Map, Prüfen und Schriftkopf, im Menüband und im Schnellzugriff.

use super::*;
use super::tab_design::PAPERS;
use super::tab_review::language_menu;
use super::title_block::all_templates_menu;
use crate::app::sheet_ui::SPANS;
use crate::i18n::tr;
use crate::app::sheet_ui::office::{self, Lead};
use crate::app::syslook::{icon_item, popup};

pub(in crate::app) fn layouts_button(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let cur = app.s.map.style.layout;
    let gallery = layout_button(ui, k, cur);
    crate::app::syslook::popup(&gallery).show(|ui| {
        crate::app::syslook::menu_head(ui, crate::i18n::tr("Anordnungen"));
        let groups = layout_groups();
        let picked = gallery_grid(ui, k, "layouts", 6, &groups, |ui, &kind| layout_card(ui, k, kind, cur == kind).clicked());
        if let Some(&kind) = picked.and_then(|i| groups.iter().flat_map(|g| &g.1).nth(i)) {
            app.set_layout(kind);
            ui.close();
        }
    });
}

pub(in crate::app) fn direction_button(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let cur = app.s.map.style.layout;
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
}

pub(in crate::app) fn line_button(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let cur = app.s.map.style.line;
    let lines = [(LineStyle::Curve, Icon::LineCurve), (LineStyle::Taper, Icon::LineTaper), (LineStyle::Elbow, Icon::LineElbow), (LineStyle::RoundElbow, Icon::LineRoundElbow), (LineStyle::Arc, Icon::LineArc), (LineStyle::Straight, Icon::LineStraight)];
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
}

pub(in crate::app) fn designs_button(app: &mut Mindfrei, ui: &mut Ui, k: &Tok, large: bool) {
    let button = if large { big_menu } else { small_menu };
    let all = button(ui, k, Icon::Design, "Alle Designs", "Alle Designvorlagen zeigen", false, true);
    crate::app::syslook::popup(&all).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| design_gallery(app, ui, k));
}

pub(in crate::app) fn colors_button(app: &mut Mindfrei, ui: &mut Ui, k: &Tok, large: bool) {
    let button = if large { big_menu } else { small_menu };
    let colors = button(ui, k, Icon::ThemeColors, "Farben", "Nur die Farben wechseln – Formen und Linien bleiben", false, true);
    crate::app::syslook::popup(&colors).show(|ui| color_gallery(app, ui, k));
}

pub(in crate::app) fn background_button(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let st = app.s.map.style.clone();
    let bgb = big_menu(ui, k, Icon::Marker, "Seiten-\nfarbe", "Seitenfarbe, Muster, Bild und handgezeichneter Stil", st.background.is_some() || st.texture.is_some() || st.hand_drawn, true);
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
}

pub(in crate::app) fn watermark_button(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let st = app.s.map.style.clone();
    let wmb = big_menu(ui, k, Icon::Watermark, "Wasser-\nzeichen", "Text schwach über die ganze Map, auch in Export und Druck", st.watermark.is_some(), true);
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
}

pub(in crate::app) fn align_grid_button(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let b = small_menu(ui, k, Icon::SnapGrid, "Jetzt ausrichten", "Punkte auf die nächste freie Stelle des Rasters legen", false, true);
    crate::app::syslook::popup(&b).show(|ui| {
        ui.set_width(260.0);
        if office::menu_row(ui, k, Lead::Icon(Icon::Selection), tr("Ausgewählte Punkte mit ihrem Zweig"), "", false, app.gate("grid.align")).clicked() {
            app.run("grid.align");
        }
        if office::menu_row(ui, k, Lead::Icon(Icon::LayoutMind), tr("Alle Punkte der Map"), "", false, true).clicked() {
            app.run("grid.alignAll");
        }
    });
}

pub(in crate::app) fn spell_language_button(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let b = small_menu(ui, k, Icon::Language, "Sprache", "Wörterbuch für die Rechtschreibprüfung wählen", false, true);
    popup(&b).show(|ui| language_menu(app, ui));
}

pub(in crate::app) fn comment_delete_button(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let b = small_menu(ui, k, Icon::CommentDelete, "Löschen", "Kommentar löschen, alle des Punkts, alle aufgelösten oder alle der Map", false, app.gate("menu.commentDelete"));
    popup(&b).show(|ui| {
        for (label, id) in [("Kommentar löschen", "comment.delete"), ("Alle Kommentare des Punkts löschen", "comment.deleteTopic"), ("Alle aufgelösten Kommentare löschen", "comment.deleteResolved"), ("Alle Kommentare der Map löschen", "comment.deleteAll")] {
            if icon_item(ui, Icon::CommentDelete, label, app.gate(id)).clicked() {
                app.run(id);
                ui.close();
            }
        }
    });
}

pub(in crate::app) fn protect_button(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let locked = app.is_on("node.lock");
    let b = big_menu(ui, k, Icon::Protect, "Schützen", "Punkte sperren oder die Datei mit einem Kennwort verschlüsseln", false, true);
    popup(&b).show(|ui| {
        for (icon, label, id) in [
            (Icon::Lock, if locked { "Punkt entsperren" } else { "Punkt sperren" }, "node.lock"),
            (Icon::Selection, "Alle gesperrten Themen", "select.with.locked"),
            (Icon::Protect, "Mit Kennwort schützen …", "file.protect"),
        ] {
            if icon_item(ui, icon, label, app.gate(id)).clicked() {
                app.run(id);
                ui.close();
            }
        }
    });
}

pub(in crate::app) fn macros_button(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let on = app.s.recorder.is_some();
    let b = big_menu(ui, k, Icon::Macro, "Makros", "Änderungen aufzeichnen und an anderen Themen wiederholen", on, true);
    let opened = b.clicked();
    crate::app::syslook::popup(&b).show(|ui| app.macro_menu(ui, k, opened));
}

pub(in crate::app) fn sheet_templates_button(app: &mut Mindfrei, ui: &mut Ui, k: &Tok, large: bool) {
    let ps = app.page_setup();
    let button = if large { big_menu } else { small_menu };
    let all = button(ui, k, Icon::Paper, "Alle Vorlagen", "Alle mitgelieferten und eigenen Normblätter", false, true);
    all_templates_menu(app, k, &all, &ps);
}

pub(in crate::app) fn sheet_pages_button(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    use crate::page::TbPages;
    let tb = app.page_setup().title_block;
    let (label, tip) = match tb.pages {
        TbPages::All => ("Jedes Blatt", "Auf jedem Blatt"),
        TbPages::First => ("Erstes Blatt", "Nur auf dem ersten Blatt"),
        TbPages::Last => ("Letztes Blatt", "Nur auf dem letzten Blatt"),
    };
    let b = small_menu(ui, k, Icon::Paper, label, tip, false, true);
    crate::app::syslook::popup(&b).show(|ui| {
        ui.set_width(220.0);
        for (pg, id, name) in TbPages::ALL {
            if office::menu_row(ui, k, Lead::None, crate::i18n::tr(name), "", tb.pages == pg, true).clicked() && tb.pages != pg {
                app.exec("style.paper", serde_json::json!({"titleBlock": {"pages": id}}));
            }
        }
    });
}

/// Größe des ganzen Schriftkopfs samt Schrift.
pub(in crate::app) fn sheet_size_button(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let now = app.page_setup().title_block.size_pct;
    let b = small_menu(ui, k, Icon::Zoom, "Größe", crate::app::sheet_ui::TB_SIZE_TIP, false, true);
    crate::app::syslook::popup(&b).show(|ui| {
        ui.set_width(200.0);
        for (pct, name) in crate::page::TB_SIZES {
            let on = (now - pct).abs() < 0.5;
            if office::menu_row(ui, k, Lead::None, crate::i18n::tr(name), &format!("{pct:.0} %"), on, true).clicked() && !on {
                app.commit_tb_edit();
                app.exec("style.paper", serde_json::json!({"titleBlock": {"size": pct}}));
            }
        }
    });
}

pub(in crate::app) fn placeholder_button(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    use crate::page::HEADER_FIELDS;
    let tb = app.page_setup().title_block;
    let sel = app.tb_sel.filter(|&i| i < tb.fields.len());
    let ph = small_menu(ui, k, Icon::Placeholder, "Platzhalter", "Automatischen Inhalt in das gewählte Feld einfügen: Titel, Datum, Seite …", false, app.gate("menu.placeholder"));
    crate::app::syslook::popup(&ph).show(|ui| {
        ui.set_width(300.0);
        for (f, tip) in HEADER_FIELDS {
            if office::menu_row(ui, k, Lead::None, crate::i18n::tr(tip), f, false, true).clicked() {
                if let Some(e) = app.tb_edit.as_mut() {
                    e.value.push_str(f);
                } else if let Some(i) = sel {
                    let v = format!("{}{}", tb.fields[i].1, f);
                    app.exec("style.paper", serde_json::json!({"titleBlock": {"set": {"index": i, "value": v}}}));
                }
            }
        }
    });
}

pub(in crate::app) fn field_width_button(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let tb = app.page_setup().title_block;
    let sel = app.tb_sel.filter(|&i| i < tb.fields.len());
    let cur = sel.and_then(|i| tb.spans().get(i).copied());
    let b = small_menu(ui, k, Icon::TopicSize, "Breite", "Breite des gewählten Felds im Schriftkopf", false, app.gate("menu.fieldWidth"));
    crate::app::syslook::popup(&b).show(|ui| {
        ui.set_width(200.0);
        for (span, name) in SPANS {
            if office::menu_row(ui, k, Lead::Span(span), crate::i18n::tr(name), &format!("{span}/12"), cur.is_some_and(|c| c.span == span), true).clicked() {
                if let Some(i) = sel {
                    app.commit_tb_edit();
                    app.exec("style.paper", serde_json::json!({"titleBlock": {"set": {"index": i, "span": span}}}));
                }
            }
        }
    });
}
