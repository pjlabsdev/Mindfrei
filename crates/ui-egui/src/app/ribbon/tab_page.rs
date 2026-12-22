//! Kontext-Register „Papierformat“: alles, was das Blatt auf der Arbeitsfläche und im Druck
//! bestimmt, dazu das Raster.

use super::*;
use crate::app::sheet_ui::office::{self, Lead};
use crate::i18n::tr;
use crate::page::{PageSetup, MARGIN_MAX, MARGIN_PRESETS};
use serde_json::json;

pub(super) fn tab_page(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let ps = app.page_setup();
    let page = page_mm(app, &ps);

    group(ui, k, "Papier", |ui| {
        size_button(app, ui, k, &ps);
        column(ui, |ui| {
            for (o, icon, name, tip, id) in [
                (crate::page::Orientation::Portrait, Icon::Portrait, "Hochformat", "Blatt hochkant", "paper.portrait"),
                (crate::page::Orientation::Landscape, Icon::Landscape, "Querformat", "Blatt quer", "paper.landscape"),
                (crate::page::Orientation::Auto, Icon::Fit, "Automatisch", "Hoch oder quer, je nach Form der Map", "paper.auto"),
            ] {
                if small(ui, k, icon, name, tip, ps.canvas && ps.orientation == o, ps.paper != "custom" || !ps.canvas).clicked() {
                    app.run(id);
                }
            }
        });
        // Breite und Höhe wie in „Seite einrichten“: Eingeben macht daraus ein eigenes Format
        column(ui, |ui| {
            let w = mm_field(ui, "pj_page_w", tr("Breite"), page.0, 20.0..=5000.0);
            let h = mm_field(ui, "pj_page_h", tr("Höhe"), page.1, 20.0..=5000.0);
            if w.is_some() || h.is_some() {
                app.exec("style.paper", json!({"paper": "custom", "width": w.unwrap_or(page.0), "height": h.unwrap_or(page.1)}));
                app.fit_next = true;
            }
            scale_button(app, ui, k, &ps);
        });
    });
    group(ui, k, "Seite einrichten", |ui| {
        margins_button(app, ui, k, &ps);
        column(ui, |ui| {
            color_button(app, ui, k);
            if check(ui, "Farbe drucken", "Papierfarbe auch in Druck und PDF; sonst weißes Papier", ps.background) {
                app.exec("style.paper", json!({"printColor": !ps.background}));
            }
            behaviour_button(app, ui, k, &ps);
        });
    });
    group(ui, k, "Auf dem Blatt", |ui| {
        column(ui, |ui| {
            header_button(app, ui, k, &ps);
            title_block_button(app, ui, k, &ps);
            frame_button(app, ui, k, &ps);
        });
    });
    group(ui, k, "Hilfslinien", |ui| {
        let g = ps.guides;
        column(ui, |ui| {
            for (key, on, name, tip) in [
                ("margin", g.margin, "Seitenrand", "Gestrichelte Linie am Seitenrand; wird nicht gedruckt"),
                ("breaks", g.breaks, "Seitenumbrüche", "Gestrichelte Linien zwischen den Blättern; werden nicht gedruckt"),
                ("info", g.info, "Blattangabe", "Format, Größe und Maßstab unter dem Blatt; wird nicht gedruckt"),
            ] {
                if check_if(ui, name, tip, on, ps.canvas) {
                    app.exec("style.paper", json!({"guides": {key: !on}}));
                }
            }
        });
    });
    group(ui, k, "Raster", |ui| {
        if big(ui, k, Icon::Grid, "Raster\neinstellen", "Darstellung, Abstand, Hauptlinien, Farbe, Drucken und Einrasten", app.grid_dlg.is_some(), true).clicked() {
            app.run("view.gridSettings");
        }
        column(ui, |ui| {
            if check(ui, "Raster", "Raster im Hintergrund", app.s.map.style.grid) {
                app.run("style.grid");
            }
            snap_check(app, ui);
            let b = small(ui, k, Icon::Balance, "Jetzt ausrichten", "Punkte auf die nächste freie Stelle des Rasters legen", false, true);
            egui::Popup::menu(&b).show(|ui| {
                ui.set_width(260.0);
                let some = !app.nothing_selected() && app.targets().iter().any(|&i| i != app.s.map.root);
                if office::menu_row(ui, k, Lead::Icon(Icon::Selection), tr("Ausgewählte Punkte mit ihrem Zweig"), "", false, some).clicked() {
                    app.run("grid.align");
                }
                if office::menu_row(ui, k, Lead::Icon(Icon::LayoutMind), tr("Alle Punkte der Map"), "", false, true).clicked() {
                    app.run("grid.alignAll");
                }
            });
        });
    });
    group(ui, k, "Schließen", |ui| {
        if big(ui, k, Icon::Close, "Papierformat\nschließen", "Zurück zur Map (Esc oder Klick auf einen Punkt)", false, true).clicked() {
            app.close_page_tools();
        }
    });
}

/// Pfeil neben dem Kästchen „Raster“ im Register Ansicht: Einrasten, Rastereinstellungen, Papier.
pub(super) fn grid_menu(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let b = small(ui, k, Icon::Chevron, "", "Raster einstellen …", false, true);
    keytips::register(ui.ctx(), tr("Raster\neinstellen"), b.rect);
    egui::Popup::menu(&b).show(|ui| {
        ui.set_width(220.0);
        for (lead, name, id, on) in [
            (Lead::None, "Am Raster ausrichten", "style.gridSnap", app.s.map.style.grid_setup.snap),
            (Lead::Icon(Icon::Grid), "Raster einstellen …", "view.gridSettings", false),
            (Lead::Icon(Icon::Paper), "Papierformat: alle Einstellungen", "view.pageTools", false),
        ] {
            if office::menu_row(ui, k, lead, tr(name), "", on, true).clicked() {
                app.run(id);
            }
        }
    });
}

/// Kästchen „Am Raster ausrichten“.
fn snap_check(app: &mut Mindfrei, ui: &mut Ui) {
    if check(ui, "Am Raster ausrichten", "Frei verschobene Punkte rasten beim Ziehen am Raster ein (Strg bzw. ⌘ setzt es aus)", app.s.map.style.grid_setup.snap) {
        app.run("style.gridSnap");
    }
}

/// Größe des jetzigen Blatts in mm, so wie es liegt.
fn page_mm(app: &Mindfrei, ps: &PageSetup) -> (f32, f32) {
    let b = app.last_layout.as_ref().map_or((400.0, 250.0), |l| (l.bounds.w, l.bounds.h));
    let p = if ps.canvas { ps.sheets((0.0, 0.0, b.0, b.1)).page } else { ps.page_pt(b.0, b.1) };
    let mm = |v: f32| (v / crate::page::MM_TO_PT * 10.0).round() / 10.0;
    (mm(p.0), mm(p.1))
}

/// Zahl ohne überflüssige Nachkommastelle, mit Komma außer im Englischen.
pub(in crate::app) fn mm_text(v: f64) -> String {
    let t = format!("{}", (v * 10.0).round() / 10.0);
    if crate::i18n::current().code == "en" { t } else { t.replace('.', ",") }
}

/// Eingabe mit Komma oder Punkt, mit oder ohne „mm“.
pub(in crate::app) fn mm_parse(t: &str) -> Option<f64> {
    t.trim().trim_end_matches("mm").trim().replace(',', ".").parse().ok()
}

/// Zahlenfeld in mm. Der Wert kommt erst, wenn die Eingabe fertig ist (Eingabetaste, Verlassen
/// oder Loslassen) – so entsteht ein Schritt im Verlauf und nicht einer je Ziffer.
pub(super) fn mm_field(ui: &mut Ui, salt: &str, label: &str, value: f32, range: std::ops::RangeInclusive<f32>) -> Option<f32> {
    let id = egui::Id::unique(("pj_mm", salt));
    let mut v: f32 = ui.data(|d| d.get_temp(id)).unwrap_or(value);
    let r = ui
        .allocate_ui_with_layout(vec2(0.0, SMALL_H), Layout::left_to_right(Align::Center), |ui| {
            ui.set_min_height(SMALL_H);
            ui.add_space(4.0);
            let (cell, _) = ui.allocate_exact_size(vec2(44.0, SMALL_H), Sense::hover());
            ui.painter().text(cell.left_center(), Align2::LEFT_CENTER, label, FontId::proportional(12.5), ui.visuals().text_color());
            ui.spacing_mut().interact_size.y = SMALL_H - 2.0;
            ui.spacing_mut().button_padding.y = 0.0;
            ui.add(egui::DragValue::new(&mut v).range(range).speed(0.5).max_decimals(1).suffix(" mm").custom_formatter(|v, _| mm_text(v)).custom_parser(mm_parse))
        })
        .inner;
    if r.dragged() || r.has_focus() {
        ui.data_mut(|d| d.insert_temp(id, v));
        return None;
    }
    let edited = ui.data_mut(|d| d.remove_temp::<f32>(id)).is_some() || r.changed();
    (edited && (v - value).abs() > 0.04).then_some(v)
}

/// Papiergröße: unbegrenzt, DIN, US und eigenes Format.
fn size_button(app: &mut Mindfrei, ui: &mut Ui, k: &Tok, ps: &PageSetup) {
    let name = if !ps.canvas { "Unbegrenzt" } else if ps.paper == "custom" { "Eigenes" } else { ps.paper.as_str() };
    let b = big(ui, k, Icon::Paper, &format!("{}\n{}", tr("Größe"), crate::i18n::tr_dyn(name)), "Papiergröße der Arbeitsfläche, gilt auch für Drucken und PDF", false, true);
    egui::Popup::menu(&b).show(|ui| {
        ui.set_width(260.0);
        paper_list(app, ui, k, ps);
    });
}

/// Seitenränder: Vorlagen wie in Word, darunter eigene Werte je Seite.
fn margins_button(app: &mut Mindfrei, ui: &mut Ui, k: &Tok, ps: &PageSetup) {
    let b = big(ui, k, Icon::Fit, "Seiten-\nränder", "Freier Rand um die Map: Vorlagen oder eigene Werte je Seite", false, true);
    egui::Popup::menu(&b).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        ui.set_width(330.0);
        let cur = ps.margin_preset();
        for (id, name, m) in MARGIN_PRESETS {
            let [l, t, r, b] = m.map(|v| mm_text(v.into()));
            let extra = if m.iter().all(|v| *v == m[0]) { format!("{l} mm") } else { format!("{t} / {b} / {l} / {r} mm") };
            if office::menu_row(ui, k, Lead::None, crate::i18n::trc("Seitenrand", name), &extra, cur == Some(id), true).on_hover_text(tr("Oben / Unten / Links / Rechts")).clicked() {
                app.exec("style.paper", json!({"margins": id}));
                ui.close();
            }
        }
        office::band(ui, k, tr("Benutzerdefinierte Seitenränder"));
        ui.add_space(4.0);
        // Menüs zeichnen Felder ohne Rahmen; hier sollen sie als Eingabefelder erkennbar sein
        ui.visuals_mut().widgets.inactive.bg_stroke = Stroke::new(1.0, k.border);
        let [l, t, r, b] = ps.margins();
        for row in [[("top", "Oben", t), ("bottom", "Unten", b)], [("left", "Links", l), ("right", "Rechts", r)]] {
            ui.horizontal(|ui| {
                for (key, name, v) in row {
                    if let Some(v) = mm_field(ui, key, crate::i18n::trc("Seitenrand", name), v, 0.0..=MARGIN_MAX) {
                        app.exec("style.paper", json!({"margins": {key: v}}));
                    }
                    ui.add_space(10.0);
                }
            });
        }
    });
}

/// Papierfarbe: helle Papiertöne, freie Farbe, wie das Design, keine.
fn color_button(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let cur = app.s.map.style.background.clone();
    let b = small(ui, k, Icon::Marker, "Papierfarbe", "Farbe des Papiers bzw. der unbegrenzten Arbeitsfläche", cur.is_some(), true);
    egui::Popup::menu(&b).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        ui.set_width(230.0);
        let mut pick: Option<serde_json::Value> = None;
        for row in PAPER_COLORS.chunks(6) {
            ui.horizontal(|ui| {
                for (c, name) in row {
                    let col = crate::theme::parse_hex(c).unwrap_or(Color32::GRAY);
                    let on = cur.as_deref().is_some_and(|x| x.eq_ignore_ascii_case(c));
                    let r = swatch(ui, col, on, name);
                    // weiße Papiere heben sich sonst nicht vom Menü ab
                    ui.painter().circle_stroke(r.rect.center(), 8.0, Stroke::new(1.0, k.border));
                    if r.clicked() {
                        pick = Some(json!(c));
                    }
                }
            });
        }
        ui.horizontal(|ui| {
            ui.label(tr("Eigene Farbe:"));
            let id = egui::Id::unique("pj_paper_color");
            let shown = cur.as_deref().and_then(crate::theme::parse_hex).unwrap_or(app.view_theme().background);
            let mut c: Color32 = ui.data(|d| d.get_temp(id)).unwrap_or(shown);
            let r = ui.color_edit_button_srgba(&mut c);
            if r.changed() {
                ui.data_mut(|d| d.insert_temp(id, c));
            } else if !ui.input(|i| i.pointer.any_down()) && ui.data_mut(|d| d.remove_temp::<Color32>(id)).is_some() {
                // erst beim Loslassen übernehmen: ein Schritt im Verlauf
                pick = Some(json!(crate::theme::to_hex(c)));
            }
        });
        ui.separator();
        if office::menu_row(ui, k, Lead::None, tr("Wie das Design"), "", cur.is_none(), true).clicked() {
            pick = Some(serde_json::Value::Null);
        }
        if office::menu_row(ui, k, Lead::None, tr("Keine Farbe (durchsichtig)"), "", crate::theme::is_no_color(cur.as_deref()), true).clicked() {
            pick = Some(json!(crate::theme::NO_COLOR));
        }
        if let Some(c) = pick {
            app.exec("style.paper", json!({"color": c}));
        }
    });
}

const PAPER_COLORS: [(&str, &str); 12] = [
    ("#ffffff", "Weiß"),
    ("#fffdf5", "Naturweiß"),
    ("#fdf6e3", "Creme"),
    ("#f6f1e8", "Sand"),
    ("#fff9c4", "Hellgelb"),
    ("#fdeaea", "Rosé"),
    ("#eef6f8", "Hellblau"),
    ("#edf7ed", "Hellgrün"),
    ("#f3eefb", "Flieder"),
    ("#eceff1", "Hellgrau"),
    ("#1e1f22", "Schwarz"),
    ("#0d1b2a", "Nachtblau"),
];

/// Lage des Blatts: fixieren, Verhalten beim Hinausragen und bei anderem Papier.
fn behaviour_button(app: &mut Mindfrei, ui: &mut Ui, k: &Tok, ps: &PageSetup) {
    let b = small(ui, k, Icon::Lock, "Blattlage", "Blatt fixieren, neu ausrichten und Verhalten, wenn die Map hinausragt", ps.pins(), ps.canvas);
    egui::Popup::menu(&b).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        ui.set_width(280.0);
        sheet_behaviour(app, ui, k, ps);
    });
}
