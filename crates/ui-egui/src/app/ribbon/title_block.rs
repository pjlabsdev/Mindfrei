//! Register Schriftkopf.

use super::*;
use crate::app::sheet_ui::office::{self, Lead};

/// Kontext-Register „Schriftkopf“: Vorlagen, Lage, Felder.
pub(super) fn tab_title_block(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    use crate::page::{Corner, FrameKind, PageSetup};
    let ps = app.s.map.style.page.as_deref().map(PageSetup::decode).unwrap_or_default();
    let tb = ps.title_block.clone();
    let n = tb.fields.len();
    let sel = app.tb_sel.filter(|&i| i < n);

    group(ui, k, "Vorlagen", |ui| {
        let few = icons_only(ui);
        if few {
            sheet_templates_button(app, ui, k, true);
        }
        for id in GALLERY.into_iter().filter(|_| !few) {
            let Some(p) = crate::page::TbPreset::find(id) else { continue };
            let t = mindfrei_core::sheet::SheetTemplate::from_preset(p);
            let r = preset_tile(ui, k, &t, t.matches(&ps));
            quick::named(ui, &format!("paper.tb.{}", p.id), r.rect);
            if r.clicked() {
                app.commit_tb_edit();
                app.tb_sel = None;
                app.exec_sheet("sheet.apply", serde_json::json!({"id": p.id}));
            }
        }
        column(ui, |ui| {
            if !few {
                sheet_templates_button(app, ui, k, false);
            }
            if small(ui, k, Icon::Save, "Speichern …", "Schriftkopf und Rahmen als eigene Vorlage speichern", false, app.gate("view.sheetSave")).clicked() {
                app.commit_tb_edit();
                app.open_sheet_save();
            }
            if small(ui, k, Icon::Settings, "Verwalten …", "Vorlagen ansehen, anwenden, umbenennen, löschen, als Standard festlegen, importieren und exportieren", app.sheet_dlg.is_some(), true).clicked() {
                app.commit_tb_edit();
                app.open_sheet_manager(None);
            }
        });
    });

    group(ui, k, "Zeichnungsrahmen", |ui| {
        column(ui, |ui| {
            frame_button(app, ui, k, &ps, false);
            if check_if(ui, "Heftrand", "Linker Rand 20 mm zum Abheften (sonst 10 mm)", ps.frame.on() && ps.frame.filing, app.gate("titleBlock.filing")) {
                app.exec("style.paper", serde_json::json!({"frame": {"filing": !ps.frame.filing}}));
            }
            if check_if(ui, "Feldeinteilung", "Felder 1, 2, 3 … und A, B, C … am Rand zum Auffinden von Stellen auf dem Blatt", ps.frame.kind == FrameKind::Norm && ps.frame.zones, app.gate("titleBlock.zones")) {
                app.exec("style.paper", serde_json::json!({"frame": {"zones": !ps.frame.zones}}));
            }
        });
    });

    group(ui, k, "Position", |ui| {
        ui.allocate_ui_with_layout(vec2(0.0, BIG_H), Layout::top_down(Align::Min), |ui| {
            ui.spacing_mut().item_spacing = vec2(2.0, 2.0);
            for row in [[Corner::TopLeft, Corner::TopRight], [Corner::BottomLeft, Corner::BottomRight]] {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    for c in row {
                        let (_, id, name) = Corner::ALL.iter().find(|x| x.0 == c).copied().unwrap_or(Corner::ALL[0]);
                        let r = corner_button(ui, k, c, tb.corner == c, name);
                        quick::named(ui, &format!("titleBlock.corner.{id}"), r.rect);
                        if r.clicked() && tb.corner != c {
                            app.exec("style.paper", serde_json::json!({"titleBlock": {"corner": id}}));
                        }
                    }
                });
            }
        });
        column(ui, |ui| {
            if check(ui, "Anzeigen", "Schriftkopf auf dem Blatt ein- oder ausblenden – die Felder bleiben erhalten", tb.on) {
                app.commit_tb_edit();
                app.exec_sheet("style.paper", serde_json::json!({"titleBlock": {"on": !tb.on}}));
            }
            sheet_pages_button(app, ui, k);
            sheet_size_button(app, ui, k);
        });
    });

    let open = group_launch(ui, k, "Felder", ("view.sheetFields", "Alle Felder als Tabelle bearbeiten: Bezeichnung, Inhalt, Breite, Größe, Reihenfolge", app.gate("view.sheetFields")), |ui| {
        if big(ui, k, Icon::Plus, "Feld\nhinzufügen", "Neues Feld hinter dem gewählten Feld (oder am Ende) und gleich beschriften", false, app.gate("titleBlock.fieldAdd")).clicked() {
            app.field_step("Add");
        }
        column(ui, |ui| {
            if small(ui, k, Icon::Edit, "Bearbeiten", "Gewähltes Feld auf dem Blatt bearbeiten (oder Feld doppelklicken)", app.tb_edit.is_some(), app.gate("titleBlock.fieldEdit")).clicked() {
                app.field_step("Edit");
            }
            if small(ui, k, Icon::Delete, "Entfernen", "Gewähltes Feld aus dem Schriftkopf entfernen", false, app.gate("titleBlock.fieldRemove")).clicked() {
                app.field_step("Remove");
            }
            if small(ui, k, Icon::Fields, "Alle Felder …", "Alle Felder als Tabelle bearbeiten: Bezeichnung, Inhalt, Breite, Größe, Reihenfolge", false, true).clicked() {
                app.open_fields_dialog();
            }
        });
        column(ui, |ui| {
            if small(ui, k, Icon::Up, "Nach vorne", "Gewähltes Feld eine Stelle nach vorne (das erste Feld ist der Titel)", false, app.gate("titleBlock.fieldForward")).clicked() {
                app.field_step("Forward");
            }
            if small(ui, k, Icon::Down, "Nach hinten", "Gewähltes Feld eine Stelle nach hinten", false, app.gate("titleBlock.fieldBack")).clicked() {
                app.field_step("Back");
            }
            placeholder_button(app, ui, k);
        });
        column(ui, |ui| {
            let cur = sel.and_then(|i| tb.spans().get(i).copied());
            field_width_button(app, ui, k);
            let is_big = cur.is_some_and(|c| c.big);
            if small(ui, k, Icon::FontBigger, "Groß", "Gewähltes Feld groß setzen (z. B. Titel, Zeichnungsnummer); die Zeile wird höher", is_big, app.gate("titleBlock.fieldBig")).clicked() {
                app.field_step("Big");
            }
            if small(ui, k, Icon::Fit, "Automatisch", "Felder automatisch anordnen: Titel über die ganze Breite, dann gleich breite Spalten", false, app.gate("titleBlock.auto")).clicked() {
                app.exec("style.paper", serde_json::json!({"titleBlock": {"autoLayout": true}}));
            }
        });
    });
    if open {
        app.run("view.sheetFields");
    }

    group(ui, k, "Schließen", |ui| {
        if big(ui, k, Icon::Close, "Schriftkopf\nschließen", "Zurück zur Map (Esc oder Klick neben den Schriftkopf)", false, true).clicked() {
            app.close_title_block();
        }
    });
}

/// Art des Zeichnungsrahmens, auch im Register Papierformat.
pub(in crate::app) fn frame_button(app: &mut Mindfrei, ui: &mut Ui, k: &Tok, ps: &crate::page::PageSetup, large: bool) {
    // ohne Blatt auf der Arbeitsfläche ist auch kein Rahmen zu sehen
    let kind = if ps.canvas { ps.frame.kind } else { crate::page::FrameKind::None };
    let on = kind != crate::page::FrameKind::None;
    let tip = "Rahmen des Blatts: ohne, einfache Linie oder Normrahmen nach ISO 5457";
    let b = if large {
        big_menu(ui, k, Icon::Frame, crate::i18n::trc("Blatt", "Rahmen"), tip, on, true)
    } else {
        small_menu(ui, k, Icon::Frame, kind.name(), tip, on, true)
    };
    crate::app::syslook::popup(&b).show(|ui| {
        ui.set_width(240.0);
        for (choice, id, name) in crate::page::FrameKind::ALL {
            if office::menu_row(ui, k, Lead::Frame(choice), crate::i18n::tr(name), "", kind == choice, true).clicked() {
                app.exec_sheet("style.paper", serde_json::json!({"frame": id}));
            }
        }
    });
}

/// Vorlagen der Galerie im Menüband (alle übrigen unter „Alle Vorlagen“).
const GALLERY: [&str; 4] = ["standard", "iso7200", "technical", "building"];

/// „Alle Vorlagen“ als Galerie wie „Designs“ in Word: Abschnitte mit Blattvorschau,
/// darunter Befehle zum Verwalten, Speichern, Importieren und Exportieren.
pub(in crate::app) fn all_templates_menu(app: &mut Mindfrei, k: &Tok, b: &egui::Response, ps: &crate::page::PageSetup) {
    crate::app::syslook::popup(b).show(|ui| {
        let dir = mindfrei_core::sheet::library_dir();
        let all = mindfrei_core::sheet::all_templates(dir.as_deref());
        let default = dir.as_deref().and_then(mindfrei_core::sheet::default_template);
        let mut pick = None;
        ui.set_width(5.0 * 104.0 + 4.0 * 4.0 + 8.0);
        // in niedrigen Fenstern rollen die Vorlagen, die Befehle darunter bleiben zu sehen
        let room = (ui.ctx().content_rect().height() - 290.0).clamp(110.0, 470.0);
        egui::ScrollArea::vertical().max_height(room).follow(ui, |ui| {
            for (head, builtin) in [("Mitgeliefert", true), ("Eigene Vorlagen", false)] {
                let list: Vec<_> = all.iter().filter(|t| t.builtin == builtin).collect();
                if list.is_empty() {
                    continue;
                }
                office::band(ui, k, crate::i18n::tr(head));
                ui.add_space(4.0);
                for chunk in list.chunks(5) {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
                        ui.add_space(4.0);
                        for t in chunk {
                            let mut preview = ps.clone();
                            t.apply(&mut preview);
                            let name = crate::app::sheet_ui::template_name(t);
                            let is_def = default.as_deref() == Some(t.id.as_str());
                            let r = office::sheet_tile(ui, k, vec2(104.0, 92.0), &name, false, (is_def, t.matches(ps)), |p, r| crate::app::sheet_ui::paint_title_preview(p, r, &preview, k));
                            if r.tip(crate::i18n::tr_dyn(&t.description)).clicked() {
                                pick = Some(t.id.clone());
                            }
                        }
                    });
                }
                ui.add_space(6.0);
            }
        });
        ui.separator();
        let tr = crate::i18n::tr;
        if office::menu_row(ui, k, Lead::Icon(Icon::Settings), tr("Vorlagen verwalten …"), "", false, true).clicked() {
            app.commit_tb_edit();
            app.open_sheet_manager(None);
        }
        if office::menu_row(ui, k, Lead::Icon(Icon::Save), tr("Aktuelles Normblatt als Vorlage speichern …"), "", false, true).clicked() {
            app.commit_tb_edit();
            app.open_sheet_save();
        }
        if office::menu_row(ui, k, Lead::Icon(Icon::Import), tr("Vorlage importieren …"), "", false, true).clicked() {
            app.import_sheet();
        }
        if office::menu_row(ui, k, Lead::Icon(Icon::Export), tr("Aktuelles Normblatt exportieren …"), "", false, true).clicked() {
            app.commit_tb_edit();
            app.export_sheet(None);
        }
        if let Some(id) = pick {
            app.commit_tb_edit();
            app.tb_sel = None;
            app.apply_sheet(&id);
        }
    });
}

/// Vorlage als Kachel mit kleinem Bild des Kastens (Aufteilung wie auf dem Blatt; Rahmen als Winkel).
pub(super) fn preset_tile(ui: &mut Ui, k: &Tok, t: &mindfrei_core::sheet::SheetTemplate, active: bool) -> egui::Response {
    let name = crate::app::sheet_ui::template_name(t);
    let (rect, resp) = ui.allocate_exact_size(vec2(64.0, BIG_H), Sense::click());
    keytips::register(ui.ctx(), &name, rect);
    paint_fill(ui, rect, 5.0, &resp, k, active, true);
    let pt = ui.painter();
    if active {
        pt.rect_stroke(rect, 5.0, Stroke::new(1.0, k.accent.gamma_multiply(0.6)), StrokeKind::Inside);
    }
    let tb = &t.title_block;
    let (_, h) = tb.size_in(f32::MAX);
    let wpt = tb.box_mm() * crate::page::MM_TO_PT;
    let box_w = 50.0;
    let s = box_w / wpt;
    let bh = (h * s).min(34.0);
    let sy = bh / h.max(1.0);
    let b = Rect::from_min_size(pos2(rect.center().x - box_w / 2.0 + 2.0, rect.top() + 6.0 + (36.0 - bh) / 2.0 + 1.0), vec2(box_w, bh));
    let paper = if k.dark { Color32::from_gray(245) } else { Color32::WHITE };
    let ink = Color32::from_gray(70);
    if t.frame.is_some_and(|f| f.on()) {
        // Ecke eines gerahmten Blatts: Rahmenlinie links und oben um den Kasten
        let f = b.expand2(vec2(4.0, 4.0));
        pt.rect_filled(f, 1.0, paper);
        let thick = Stroke::new(1.6, ink);
        pt.line_segment([f.left_top(), f.right_top()], thick);
        pt.line_segment([f.left_top(), f.left_bottom()], thick);
        pt.line_segment([f.right_top(), f.right_bottom()], thick);
        pt.line_segment([f.left_bottom(), f.right_bottom()], thick);
    }
    pt.rect_filled(b, 1.0, paper);
    let thin = Stroke::new(0.8, Color32::from_gray(150));
    let (_, cells) = tb.cells_in((0.0, 0.0, wpt, h));
    for c in &cells {
        let r = Rect::from_min_size(b.min + vec2(c.x * s, c.y * sy), vec2(c.w * s, c.h * sy));
        if c.y > 0.1 {
            pt.line_segment([r.left_top(), r.right_top()], thin);
        }
        if c.x > 0.1 {
            pt.line_segment([r.left_top(), r.left_bottom()], thin);
        }
        let y = r.top() + r.height() * 0.62;
        let len = (r.width() * if c.big { 0.65 } else { 0.5 }).min(r.width() - 3.0).max(1.0);
        let st = if c.big { Stroke::new(2.0, k.accent) } else { Stroke::new(0.9, ink.gamma_multiply(0.7)) };
        pt.line_segment([pos2(r.left() + 2.0, y), pos2(r.left() + 2.0 + len, y)], st);
    }
    pt.rect_stroke(b, 1.0, Stroke::new(1.0, ink), StrokeKind::Middle);
    let mut job = egui::text::LayoutJob::simple_singleline(name.clone(), FontId::proportional(12.0), k.text);
    job.wrap = egui::text::TextWrapping::truncate_at_width(rect.width() - 4.0);
    let g = pt.layout_job(job);
    let cut = g.elided;
    pt.galley(pos2(rect.center().x - g.size().x / 2.0, rect.top() + 50.0), g, k.text);
    let about = crate::i18n::tr_dyn(&t.description);
    // ein gekürzter Name steht ganz im Infotext
    resp.tip(if cut { format!("{name}: {about}") } else { about })
}

/// Ecke als kleines Blatt mit markiertem Kasten.
pub(super) fn corner_button(ui: &mut Ui, k: &Tok, c: crate::page::Corner, on: bool, tip: &str) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(34.0, 33.0), Sense::click());
    paint_fill(ui, rect, 4.0, &resp, k, on, true);
    let pt = ui.painter();
    if on {
        pt.rect_stroke(rect, 4.0, Stroke::new(1.0, k.accent.gamma_multiply(0.6)), StrokeKind::Inside);
    }
    let page = Rect::from_center_size(rect.center(), vec2(24.0, 19.0));
    pt.rect_filled(page, 1.0, if k.dark { Color32::from_gray(235) } else { Color32::WHITE });
    pt.rect_stroke(page, 1.0, Stroke::new(1.0, k.dim), StrokeKind::Middle);
    let s = vec2(11.0, 6.0);
    let x = if c.right() { page.right() - 2.0 - s.x } else { page.left() + 2.0 };
    let y = if c.bottom() { page.bottom() - 2.0 - s.y } else { page.top() + 2.0 };
    pt.rect_filled(Rect::from_min_size(pos2(x, y), s), 1.0, if on { k.accent } else { k.dim });
    resp.tip_icon(crate::i18n::tr(tip))
}
