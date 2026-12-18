//! Register Schriftkopf.

use super::*;

/// Kontext-Register „Schriftkopf“: Vorlagen, Lage, Felder.
pub(super) fn tab_title_block(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    use crate::page::{Corner, FrameKind, PageSetup, TbPages, HEADER_FIELDS, TITLE_BLOCK_MAX};
    let ps = app.s.map.style.page.as_deref().map(PageSetup::decode).unwrap_or_default();
    let tb = ps.title_block.clone();
    let n = tb.fields.len();
    let sel = app.tb_sel.filter(|&i| i < n);

    group(ui, k, "Vorlagen", |ui| {
        for id in GALLERY {
            let Some(p) = crate::page::TbPreset::find(id) else { continue };
            let t = mindfrei_core::sheet::SheetTemplate::from_preset(p);
            if preset_tile(ui, k, &t, t.matches(&ps)).clicked() {
                app.commit_tb_edit();
                app.tb_sel = None;
                app.exec("sheet.apply", serde_json::json!({"id": p.id}));
            }
        }
        column(ui, |ui| {
            let all = small(ui, k, Icon::Paper, "Alle Vorlagen", "Alle mitgelieferten und eigenen Normblätter", false, true);
            all_templates_menu(app, &all, &ps);
            if small(ui, k, Icon::Save, "Speichern …", "Schriftkopf und Rahmen als eigene Vorlage speichern", false, !tb.fields.is_empty()).clicked() {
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
            let b = small(ui, k, Icon::Grid, ps.frame.kind.name(), "Rahmen des Blatts: ohne, einfache Linie oder Normrahmen nach ISO 5457", ps.frame.on(), true);
            egui::Popup::menu(&b).show(|ui| {
                for (kind, id, name) in FrameKind::ALL {
                    if ui.selectable_label(ps.frame.kind == kind, crate::i18n::tr(name)).clicked() {
                        app.exec("style.paper", serde_json::json!({"frame": id}));
                    }
                }
            });
            if small(ui, k, Icon::AlignLeft, "Heftrand", "Linker Rand 20 mm zum Abheften (sonst 10 mm)", ps.frame.on() && ps.frame.filing, ps.frame.on()).clicked() {
                app.exec("style.paper", serde_json::json!({"frame": {"filing": !ps.frame.filing}}));
            }
            if small(ui, k, Icon::Table, "Feldeinteilung", "Felder 1, 2, 3 … und A, B, C … am Rand zum Auffinden von Stellen auf dem Blatt", ps.frame.kind == FrameKind::Norm && ps.frame.zones, ps.frame.kind == FrameKind::Norm).clicked() {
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
                        if corner_button(ui, k, c, tb.corner == c, name).clicked() && tb.corner != c {
                            app.exec("style.paper", serde_json::json!({"titleBlock": {"corner": id}}));
                        }
                    }
                });
            }
        });
        column(ui, |ui| {
            if small(ui, k, Icon::Table, "Anzeigen", "Schriftkopf auf dem Blatt ein- oder ausblenden – die Felder bleiben erhalten", tb.on, true).clicked() {
                app.commit_tb_edit();
                app.exec("style.paper", serde_json::json!({"titleBlock": {"on": !tb.on}}));
            }
            let (label, tip) = match tb.pages {
                TbPages::All => ("Jedes Blatt", "Auf jedem Blatt"),
                TbPages::First => ("Erstes Blatt", "Nur auf dem ersten Blatt"),
                TbPages::Last => ("Letztes Blatt", "Nur auf dem letzten Blatt"),
            };
            let b = small(ui, k, Icon::Paper, label, tip, false, true);
            egui::Popup::menu(&b).show(|ui| {
                for (pg, id, name) in TbPages::ALL {
                    if ui.selectable_label(tb.pages == pg, crate::i18n::tr(name)).clicked() && tb.pages != pg {
                        app.exec("style.paper", serde_json::json!({"titleBlock": {"pages": id}}));
                    }
                }
            });
        });
    });

    group(ui, k, "Felder", |ui| {
        if big(ui, k, Icon::Plus, "Feld\nhinzufügen", "Neues Feld hinter dem gewählten Feld (oder am Ende) und gleich beschriften", false, n < TITLE_BLOCK_MAX).clicked() {
            app.commit_tb_edit();
            let at = sel.map_or(n, |i| i + 1);
            if app.exec("style.paper", serde_json::json!({"titleBlock": {"add": [crate::i18n::tr("Feld").to_string(), ""], "at": at}})).is_some() {
                app.start_tb_edit(at);
            }
        }
        column(ui, |ui| {
            if small(ui, k, Icon::Edit, "Bearbeiten", "Gewähltes Feld auf dem Blatt bearbeiten (oder Feld doppelklicken)", app.tb_edit.is_some(), sel.is_some()).clicked() {
                if let Some(i) = sel {
                    app.start_tb_edit(i);
                }
            }
            if small(ui, k, Icon::Delete, "Entfernen", "Gewähltes Feld aus dem Schriftkopf entfernen", false, sel.is_some() && n > 1).clicked() {
                if let Some(i) = sel {
                    app.tb_edit = None;
                    app.exec("style.paper", serde_json::json!({"titleBlock": {"remove": i}}));
                    app.tb_sel = if n > 1 { Some(i.min(n - 2)) } else { None };
                }
            }
            let all = small(ui, k, Icon::Outline, "Alle Felder", "Alle Felder als Liste bearbeiten", false, true);
            all_fields_popup(app, ui, k, &all, &tb);
        });
        column(ui, |ui| {
            if small(ui, k, Icon::Up, "Nach vorne", "Gewähltes Feld eine Stelle nach vorne (das erste Feld ist der Titel)", false, sel.is_some_and(|i| i > 0)).clicked() {
                if let Some(i) = sel {
                    app.commit_tb_edit();
                    app.exec("style.paper", serde_json::json!({"titleBlock": {"move": {"from": i, "to": i - 1}}}));
                    app.tb_sel = Some(i - 1);
                }
            }
            if small(ui, k, Icon::Down, "Nach hinten", "Gewähltes Feld eine Stelle nach hinten", false, sel.is_some_and(|i| i + 1 < n)).clicked() {
                if let Some(i) = sel {
                    app.commit_tb_edit();
                    app.exec("style.paper", serde_json::json!({"titleBlock": {"move": {"from": i, "to": i + 1}}}));
                    app.tb_sel = Some(i + 1);
                }
            }
            let ph = small(ui, k, Icon::Formula, "Platzhalter", "Automatischen Inhalt in das gewählte Feld einfügen: Titel, Datum, Seite …", false, sel.is_some() || app.tb_edit.is_some());
            egui::Popup::menu(&ph).show(|ui| {
                ui.set_min_width(260.0);
                for (f, tip) in HEADER_FIELDS {
                    let text = format!("{}  –  {}", f, crate::i18n::tr(tip));
                    if ui.selectable_label(false, text).clicked() {
                        if let Some(e) = app.tb_edit.as_mut() {
                            e.value.push_str(f);
                        } else if let Some(i) = sel {
                            let v = format!("{}{}", tb.fields[i].1, f);
                            app.exec("style.paper", serde_json::json!({"titleBlock": {"set": {"index": i, "value": v}}}));
                        }
                    }
                }
            });
        });
        column(ui, |ui| {
            let cur = sel.and_then(|i| tb.spans().get(i).copied());
            let b = small(ui, k, Icon::Spacing, "Breite", "Breite des gewählten Felds im Schriftkopf", false, sel.is_some());
            egui::Popup::menu(&b).show(|ui| {
                for (span, name) in SPANS {
                    if ui.selectable_label(cur.is_some_and(|c| c.span == span), crate::i18n::tr(name)).clicked() {
                        if let Some(i) = sel {
                            app.commit_tb_edit();
                            app.exec("style.paper", serde_json::json!({"titleBlock": {"set": {"index": i, "span": span}}}));
                        }
                    }
                }
            });
            let is_big = cur.is_some_and(|c| c.big);
            if small(ui, k, Icon::FontBigger, "Groß", "Gewähltes Feld groß setzen (z. B. Titel, Zeichnungsnummer); die Zeile wird höher", is_big, sel.is_some()).clicked() {
                if let Some(i) = sel {
                    app.commit_tb_edit();
                    app.exec("style.paper", serde_json::json!({"titleBlock": {"set": {"index": i, "big": !is_big}}}));
                }
            }
            if small(ui, k, Icon::Fit, "Automatisch", "Felder automatisch anordnen: Titel über die ganze Breite, dann gleich breite Spalten", !tb.custom_layout(), tb.custom_layout()).clicked() {
                app.exec("style.paper", serde_json::json!({"titleBlock": {"autoLayout": true}}));
            }
        });
    });

    group(ui, k, "Schließen", |ui| {
        if big(ui, k, Icon::Close, "Schriftkopf\nschließen", "Zurück zur Map (Esc oder Klick neben den Schriftkopf)", false, true).clicked() {
            app.close_title_block();
        }
    });
}

/// Vorlagen der Galerie im Menüband (alle übrigen unter „Alle Vorlagen“).
const GALLERY: [&str; 4] = ["standard", "iso7200", "technical", "building"];

/// Breiten für ein Feld (Zwölftel des Kastens).
const SPANS: [(u8, &str); 7] = [(2, "Ein Sechstel"), (3, "Ein Viertel"), (4, "Ein Drittel"), (6, "Halbe Breite"), (8, "Zwei Drittel"), (9, "Drei Viertel"), (12, "Ganze Breite")];

/// Menü aller Vorlagen: mitgelieferte, eigene, Importieren/Exportieren.
fn all_templates_menu(app: &mut Mindfrei, b: &egui::Response, ps: &crate::page::PageSetup) {
    egui::Popup::menu(b).show(|ui| {
        ui.set_min_width(240.0);
        let dir = mindfrei_core::sheet::library_dir();
        let all = mindfrei_core::sheet::all_templates(dir.as_deref());
        let mut pick = None;
        for (head, builtin) in [("Mitgeliefert", true), ("Eigene Vorlagen", false)] {
            let list: Vec<_> = all.iter().filter(|t| t.builtin == builtin).collect();
            if list.is_empty() {
                continue;
            }
            ui.label(egui::RichText::new(crate::i18n::tr(head)).small().strong());
            for t in list {
                if ui.selectable_label(t.matches(ps), crate::app::sheet_ui::template_name(t)).on_hover_text(crate::i18n::tr_dyn(&t.description)).clicked() {
                    pick = Some(t.id.clone());
                }
            }
            ui.separator();
        }
        if ui.button(crate::i18n::tr("Importieren …")).clicked() {
            app.import_sheet();
        }
        if ui.button(crate::i18n::tr("Exportieren …")).clicked() {
            app.commit_tb_edit();
            app.export_sheet(None);
        }
        if let Some(id) = pick {
            app.commit_tb_edit();
            app.tb_sel = None;
            app.exec("sheet.apply", serde_json::json!({"id": id}));
        }
    });
}

/// Vorlage als Kachel mit kleinem Bild des Kastens (Aufteilung wie auf dem Blatt; Rahmen als Winkel).
pub(super) fn preset_tile(ui: &mut Ui, k: &Tok, t: &mindfrei_core::sheet::SheetTemplate, active: bool) -> egui::Response {
    let name = crate::app::sheet_ui::template_name(t);
    let (rect, resp) = ui.allocate_exact_size(vec2(66.0, BIG_H), Sense::click());
    keytips::register(ui.ctx(), &name, rect);
    paint_fill(ui, rect, 5.0, &resp, k, active, true);
    let pt = ui.painter();
    if active {
        pt.rect_stroke(rect, 5.0, Stroke::new(1.0, k.accent.gamma_multiply(0.6)), StrokeKind::Inside);
    }
    let tb = &t.title_block;
    let (_, h) = tb.size_in(f32::MAX);
    let wpt = tb.width_mm * crate::page::MM_TO_PT;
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
    pt.text(pos2(rect.center().x, rect.top() + 50.0), Align2::CENTER_TOP, &name, FontId::proportional(12.0), k.text);
    resp.on_hover_text(crate::i18n::tr_dyn(&t.description))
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
    resp.on_hover_text(crate::i18n::tr(tip))
}

/// Alle Felder als Liste: Bezeichnung und Inhalt nebeneinander.
pub(super) fn all_fields_popup(app: &mut Mindfrei, ui: &mut Ui, k: &Tok, b: &egui::Response, tb: &crate::page::TitleBlock) {
    use crate::page::{HEADER_FIELDS, TITLE_BLOCK_MAX};
    type Row = (String, String, u8, bool);
    let id = egui::Id::unique("pj_title_block_edit");
    egui::Popup::menu(b).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        ui.set_min_width(500.0);
        ui.visuals_mut().widgets.inactive.bg_stroke = Stroke::new(1.0, k.border);
        ui.visuals_mut().widgets.hovered.bg_stroke = Stroke::new(1.0, k.accent);
        // Bearbeitung mit übersetzten Bezeichnungen; unverändert bleibt der Schlüssel erhalten
        let shown = |t: &crate::page::TitleBlock| t.fields.iter().zip(t.spans()).map(|((l, v), sp)| (crate::i18n::tr_dyn(l), v.clone(), sp.span, sp.big)).collect::<Vec<Row>>();
        let mut rows: Vec<Row> = ui.data_mut(|d| d.get_temp(id)).unwrap_or_else(|| shown(tb));
        let mut commit = false;
        let mut layout_changed = false;
        let mut remove = None;
        egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
            egui::Grid::new("pj_tb_grid").num_columns(5).spacing(vec2(6.0, 4.0)).show(ui, |ui| {
                for h in ["Bezeichnung", "Inhalt", "Breite", "Groß"] {
                    ui.label(RichText::new(crate::i18n::tr(h)).small().color(k.dim));
                }
                ui.end_row();
                for (i, (l, v, span, big)) in rows.iter_mut().enumerate() {
                    commit |= ui.add(egui::TextEdit::singleline(l).desired_width(140.0)).lost_focus();
                    commit |= ui.add(egui::TextEdit::singleline(v).desired_width(200.0).hint_text(if i == 0 { "{titel}" } else { "" })).lost_focus();
                    let r = ui.add(egui::DragValue::new(span).range(1..=12).suffix(" / 12")).on_hover_text(crate::i18n::tr("Breite in Zwölfteln des Schriftkopfs"));
                    if r.drag_stopped() || (r.changed() && !r.dragged()) {
                        commit = true;
                        layout_changed = true;
                    }
                    if ui.checkbox(big, "").on_hover_text(crate::i18n::tr("Groß setzen")).changed() {
                        commit = true;
                        layout_changed = true;
                    }
                    if ui.small_button("✕").on_hover_text(crate::i18n::tr("Feld entfernen")).clicked() {
                        remove = Some(i);
                    }
                    ui.end_row();
                }
            });
        });
        if let Some(i) = remove {
            rows.remove(i);
            commit = true;
        }
        if ui.add_enabled(rows.len() < TITLE_BLOCK_MAX, egui::Button::new(crate::i18n::tr("Feld hinzufügen"))).clicked() {
            rows.push((crate::i18n::tr("Feld").to_string(), String::new(), 4, false));
            commit = true;
        }
        ui.label(RichText::new(crate::i18n::tr("Felder stehen nebeneinander, bis 12 Zwölftel voll sind; das letzte Feld einer Zeile füllt sie. Platzhalter im Inhalt:")).small().color(k.dim));
        ui.horizontal_wrapped(|ui| {
            for (f, tip) in HEADER_FIELDS {
                ui.label(RichText::new(*f).small().monospace()).on_hover_text(crate::i18n::tr(tip));
            }
        });
        if rows.is_empty() {
            return;
        }
        let fields: Vec<(String, String)> = rows
            .iter()
            .map(|(l, v, _, _)| match tb.fields.iter().find(|(ol, _)| crate::i18n::tr_dyn(ol) == *l) {
                Some((ol, _)) => (ol.clone(), v.clone()),
                None => (l.clone(), v.clone()),
            })
            .collect();
        let spans: Vec<crate::page::TbSpan> = rows.iter().map(|r| crate::page::TbSpan::new(r.2, r.3)).collect();
        let keep_layout = tb.custom_layout() || layout_changed;
        let layout_differs = keep_layout && spans != tb.layout;
        if commit && (fields != tb.fields || layout_differs) {
            app.tb_edit = None;
            let json: Vec<serde_json::Value> = fields
                .iter()
                .zip(&spans)
                .map(|((l, v), s)| if keep_layout { serde_json::json!([l, v, s.span, s.big]) } else { serde_json::json!([l, v]) })
                .collect();
            app.exec("style.paper", serde_json::json!({"titleBlock": {"fields": json, "on": true}}));
        }
        ui.data_mut(|d| d.insert_temp(id, rows));
    });
    if !b.contains_pointer() && !egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(b)) {
        ui.data_mut(|d| d.remove::<Vec<Row>>(id));
    }
}
