//! Register Schriftkopf.

use super::*;

/// Kontext-Register „Schriftkopf“: Vorlagen, Lage, Felder.
pub(super) fn tab_title_block(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    use crate::page::{Corner, PageSetup, TbPages, HEADER_FIELDS, TITLE_BLOCK_MAX, TITLE_BLOCK_PRESETS};
    let ps = app.s.map.style.page.as_deref().map(PageSetup::decode).unwrap_or_default();
    let tb = ps.title_block.clone();
    let n = tb.fields.len();
    let sel = app.tb_sel.filter(|&i| i < n);

    group(ui, k, "Schriftkopf", |ui| {
        if big(ui, k, Icon::Table, "Schriftkopf\nzeigen", "Schriftkopf auf dem Blatt ein- oder ausblenden – die Felder bleiben erhalten", tb.on, true).clicked() {
            app.commit_tb_edit();
            app.exec("style.paper", serde_json::json!({"titleBlock": {"on": !tb.on}}));
        }
    });

    group(ui, k, "Vorlagen", |ui| {
        for p in TITLE_BLOCK_PRESETS {
            let active = tb.on && p.matches(&tb.fields);
            if preset_tile(ui, k, p, active).clicked() {
                app.commit_tb_edit();
                app.tb_sel = None;
                app.exec("style.paper", serde_json::json!({"titleBlock": {"preset": p.id}}));
            }
        }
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
            for (pg, id, name, tip) in [
                (TbPages::All, "all", "Jedes Blatt", "Auf jedem Blatt"),
                (TbPages::First, "first", "Erstes Blatt", "Nur auf dem ersten Blatt"),
                (TbPages::Last, "last", "Letztes Blatt", "Nur auf dem letzten Blatt"),
            ] {
                if small(ui, k, Icon::Paper, name, tip, tb.pages == pg, true).clicked() && tb.pages != pg {
                    app.exec("style.paper", serde_json::json!({"titleBlock": {"pages": id}}));
                }
            }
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
    });

    group(ui, k, "Schließen", |ui| {
        if big(ui, k, Icon::Close, "Schriftkopf\nschließen", "Zurück zur Map (Esc oder Klick neben den Schriftkopf)", false, true).clicked() {
            app.close_title_block();
        }
    });
}

/// Vorlage als Kachel mit kleinem Bild des Kastens.
pub(super) fn preset_tile(ui: &mut Ui, k: &Tok, p: &crate::page::TbPreset, active: bool) -> egui::Response {
    let name = crate::i18n::tr(p.name);
    let (rect, resp) = ui.allocate_exact_size(vec2(66.0, BIG_H), Sense::click());
    keytips::register(ui.ctx(), name, rect);
    paint_fill(ui, rect, 5.0, &resp, k, active, true);
    let pt = ui.painter();
    if active {
        pt.rect_stroke(rect, 5.0, Stroke::new(1.0, k.accent.gamma_multiply(0.6)), StrokeKind::Inside);
    }
    // Kasten wie auf dem Blatt: Titel oben, darunter Felder in drei Spalten
    let rest = p.fields.len().saturating_sub(1);
    let rows = rest.div_ceil(3).max(1);
    let box_w = 50.0;
    let title_h = 9.0;
    let row_h = ((34.0 - title_h) / rows as f32).min(7.0);
    let h = title_h + rows as f32 * row_h * (rest > 0) as u8 as f32;
    let b = Rect::from_min_size(pos2(rect.center().x - box_w / 2.0, rect.top() + 6.0 + (36.0 - h) / 2.0), vec2(box_w, h));
    pt.rect_filled(b, 1.0, if k.dark { Color32::from_gray(245) } else { Color32::WHITE });
    let ink = Color32::from_gray(70);
    let thin = Stroke::new(0.8, Color32::from_gray(150));
    pt.rect_filled(Rect::from_min_size(b.min + vec2(3.0, 3.0), vec2(box_w * 0.55, 3.0)), 1.0, k.accent);
    for r in 0..rows.min(if rest > 0 { rows } else { 0 }) {
        let y = b.top() + title_h + r as f32 * row_h;
        pt.line_segment([pos2(b.left(), y), pos2(b.right(), y)], thin);
        let in_row = (rest - r * 3).min(3);
        let cw = box_w / 3.0;
        for c in 0..in_row {
            let x = b.left() + c as f32 * cw;
            if c > 0 {
                pt.line_segment([pos2(x, y), pos2(x, y + row_h)], thin);
            }
            let w = if c + 1 == in_row { box_w - c as f32 * cw } else { cw };
            pt.line_segment([pos2(x + 2.0, y + row_h * 0.6), pos2(x + (w * 0.6).min(w - 3.0), y + row_h * 0.6)], Stroke::new(1.0, ink.gamma_multiply(0.7)));
        }
    }
    pt.rect_stroke(b, 1.0, Stroke::new(1.0, ink), StrokeKind::Middle);
    pt.text(pos2(rect.center().x, rect.top() + 50.0), Align2::CENTER_TOP, name, FontId::proportional(12.0), k.text);
    resp.on_hover_text(crate::i18n::tr(p.tip))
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
    let id = egui::Id::unique("pj_title_block_edit");
    egui::Popup::menu(b).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        ui.set_min_width(420.0);
        ui.visuals_mut().widgets.inactive.bg_stroke = Stroke::new(1.0, k.border);
        ui.visuals_mut().widgets.hovered.bg_stroke = Stroke::new(1.0, k.accent);
        // Bearbeitung mit übersetzten Bezeichnungen; unverändert bleibt der Schlüssel erhalten
        let shown = |f: &[(String, String)]| f.iter().map(|(l, v)| (crate::i18n::tr_dyn(l), v.clone())).collect::<Vec<_>>();
        let mut rows: Vec<(String, String)> = ui.data_mut(|d| d.get_temp(id)).unwrap_or_else(|| shown(&tb.fields));
        let mut commit = false;
        let mut remove = None;
        egui::Grid::new("pj_tb_grid").num_columns(3).spacing(vec2(6.0, 4.0)).show(ui, |ui| {
            ui.label(RichText::new(crate::i18n::tr("Bezeichnung")).small().color(k.dim));
            ui.label(RichText::new(crate::i18n::tr("Inhalt")).small().color(k.dim));
            ui.end_row();
            for (i, (l, v)) in rows.iter_mut().enumerate() {
                commit |= ui.add(egui::TextEdit::singleline(l).desired_width(130.0)).lost_focus();
                commit |= ui.add(egui::TextEdit::singleline(v).desired_width(220.0).hint_text(if i == 0 { "{titel}" } else { "" })).lost_focus();
                if ui.small_button("✕").on_hover_text(crate::i18n::tr("Feld entfernen")).clicked() {
                    remove = Some(i);
                }
                ui.end_row();
            }
        });
        if let Some(i) = remove {
            rows.remove(i);
            commit = true;
        }
        if ui.add_enabled(rows.len() < TITLE_BLOCK_MAX, egui::Button::new(crate::i18n::tr("Feld hinzufügen"))).clicked() {
            rows.push((crate::i18n::tr("Feld").to_string(), String::new()));
            commit = true;
        }
        ui.label(RichText::new(crate::i18n::tr("Das erste Feld steht groß über die ganze Breite. Platzhalter im Inhalt:")).small().color(k.dim));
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
            .zip(tb.fields.iter().map(Some).chain(std::iter::repeat(None)))
            .map(|((l, v), orig)| match orig {
                Some((ol, _)) if crate::i18n::tr_dyn(ol) == *l => (ol.clone(), v.clone()),
                _ => (l.clone(), v.clone()),
            })
            .collect();
        if commit && fields != tb.fields {
            app.tb_edit = None;
            let json: Vec<[String; 2]> = fields.iter().map(|(l, v)| [l.clone(), v.clone()]).collect();
            app.exec("style.paper", serde_json::json!({"titleBlock": {"fields": json, "on": true}}));
        }
        ui.data_mut(|d| d.insert_temp(id, rows));
    });
    if !b.contains_pointer() && !egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(b)) {
        ui.data_mut(|d| d.remove::<Vec<(String, String)>>(id));
    }
}
