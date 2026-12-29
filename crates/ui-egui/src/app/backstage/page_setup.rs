//! „Seite einrichten“ auf den Seiten Drucken und Exportieren: für jede Ansicht dasselbe Papier,
//! dieselbe Skalierung, derselbe Rahmen und Schriftkopf wie für die Mindmap.

use super::*;
use crate::app::output::{PagePick, SheetChoice};
use crate::app::ribbon::{all_templates_menu, band_button, mm_field, mm_text, scale_picker};
use crate::app::syslook::{combo, field_row, pane_button, pane_menu, Check, SysUi as _};
use crate::export::{View as Shown, PER_SHEET};
use crate::i18n::{tr, tr_dyn, trc, trf};
use crate::page::{Corner, FrameKind, OnChange, Orientation, Overflow, PageSetup, TbPages, MARGIN_MAX, MARGIN_PRESETS, PAPERS, SCALES};

/// Breite der Auswahlfelder, die allein in ihrer Zeile stehen
const FIELD_W: f32 = 230.0;

/// Überschrift in der Liste der Papierformate und welche Kennungen darunter stehen
type PaperGroup = (&'static str, fn(&str) -> bool);

/// Der ganze Abschnitt. `print`: Seite Drucken; dort auch, wie das Blatt auf der Arbeitsfläche liegt.
pub(super) fn page_setup(app: &mut Mindfrei, ui: &mut Ui, k: &Tok, print: bool) {
    let mut ps = app.page_setup();
    let before = ps.clone();
    let view = app.export_choice.view.unwrap_or_else(|| app.shown_view());
    // nur diese Inhalte zeichnen die Mindmap selbst
    let map = matches!(view, Shown::Map | Shown::All);
    section(ui, k, "Seite einrichten");
    if app.s.map.page_count() > 1 && app.export_choice.pages != PagePick::Current && !app.export_choice.only_selected {
        let mut same = !app.export_choice.own_setup;
        if ui.sys_checkbox(&mut same, tr("Für alle Seiten der Datei gleich")).tip(tr("Aus: Jede Seite behält ihr eigenes Papierformat, ihren Rahmen und ihren Schriftkopf")).changed() {
            app.export_choice.own_setup = !same;
        }
        ui.add_space(6.0);
    }
    egui::Grid::new("pj_page_setup").num_columns(2).spacing(vec2(12.0, 10.0)).show(ui, |ui| {
        sheets(app, ui);
        paper(ui, k, &mut ps);
        margins(ui, &mut ps);
        scaling(ui, &mut ps, view);
        if map || view == Shown::Slides {
            ui.label(tr("Hintergrund"));
            ui.sys_checkbox(&mut ps.background, tr("Hintergrundfarbe mitdrucken"));
            ui.end_row();
        }
        ui.label(tr("Kopf und Fuß"));
        field_row(ui, |ui| {
            band_button(app, ui, k, &before, false);
            band_button(app, ui, k, &before, true);
        });
        ui.end_row();
        frame(ui, &mut ps);
        title_block(app, ui, k, &mut ps, &before);
        if print && map {
            canvas_sheet(ui, &mut ps);
        }
    });
    let moved = ps.paper != before.paper || ps.orientation != before.orientation;
    if ps.fixed != before.fixed || (moved && ps.on_change == OnChange::Center) {
        ps.pin = None;
    }
    if ps != before {
        app.exec("style.set", serde_json::json!({"page": ps.encode()}));
    }
}

/// Welche Blätter und wie viele Seiten auf eines.
fn sheets(app: &mut Mindfrei, ui: &mut Ui) {
    let c = &mut app.export_choice;
    ui.label(tr("Blätter"));
    field_row(ui, |ui| {
        let own = c.sheets == SheetChoice::Own;
        combo("pj_sheets").width(if own { 150.0 } else { FIELD_W }).selected_text(tr(c.sheets.name())).show_ui(ui, |ui| {
            for (s, name) in SheetChoice::ALL {
                ui.selectable_value(&mut c.sheets, s, tr(name));
            }
        });
        let field = egui::Id::unique("pj_sheet_list");
        // wie in Word: wer „Bestimmte Blätter“ wählt, tippt gleich die Nummern
        if !own && c.sheets == SheetChoice::Own {
            ui.memory_mut(|m| m.request_focus(field));
        }
        if own {
            ui.add(egui::TextEdit::singleline(&mut c.sheet_list).id(field).hint_text("1-3, 5").desired_width(72.0)).tip(tr("Blattnummern und Bereiche, durch Kommas getrennt, z. B. 1-3, 5"));
        }
    });
    ui.end_row();
    ui.label(tr("Seiten pro Blatt"));
    let name = |n: u8| if n <= 1 { tr("1 Seite pro Blatt").to_string() } else { trf("{} Seiten pro Blatt", &[&n]) };
    combo("pj_per_sheet").width(FIELD_W).selected_text(name(c.per_sheet)).show_ui(ui, |ui| {
        for n in PER_SHEET {
            if ui.selectable_label(c.per_sheet.max(1) == n, name(n)).clicked() {
                c.per_sheet = n;
            }
        }
    });
    ui.end_row();
}

fn paper(ui: &mut Ui, k: &Tok, ps: &mut PageSetup) {
    ui.label(tr("Papierformat"));
    combo("paper").width(FIELD_W).selected_text(tr_dyn(&ps.label())).show_ui(ui, |ui| {
        let groups: [PaperGroup; 3] = [("DIN A", |id| id.len() == 2 && id.starts_with('A')), ("DIN B", |id| id.len() == 2 && id.starts_with('B')), ("US und ANSI", |id| id.len() > 2)];
        for (title, has) in groups {
            ui.label(RichText::new(tr(title)).small().color(k.dim));
            for p in PAPERS.iter().filter(|p| has(p.id)) {
                ui.selectable_value(&mut ps.paper, p.id.to_string(), tr(p.label));
            }
        }
        ui.separator();
        ui.selectable_value(&mut ps.paper, "custom".to_string(), tr("Frei wählbar …"));
    });
    ui.end_row();
    if ps.paper == "custom" {
        ui.label(tr("Größe (mm)"));
        field_row(ui, |ui| {
            if let Some(w) = mm_field(ui, "pj_out_w", tr("Breite"), ps.custom.0, 20.0..=5000.0) {
                ps.custom.0 = w;
            }
            if let Some(h) = mm_field(ui, "pj_out_h", tr("Höhe"), ps.custom.1, 20.0..=5000.0) {
                ps.custom.1 = h;
            }
        });
        ui.end_row();
    }
    ui.label(tr("Ausrichtung"));
    field_row(ui, |ui| {
        for (o, name) in [(Orientation::Auto, "Automatisch"), (Orientation::Portrait, "Hoch"), (Orientation::Landscape, "Quer")] {
            ui.sys_radio_value(&mut ps.orientation, o, tr(name));
        }
    });
    ui.end_row();
}

/// Seitenränder: Vorlagen wie in Word, darunter jede Seite einzeln.
fn margins(ui: &mut Ui, ps: &mut PageSetup) {
    ui.label(tr("Seitenränder"));
    let now = ps.margin_preset();
    let name = MARGIN_PRESETS.iter().find(|p| Some(p.0) == now).map_or(tr("Benutzerdefiniert"), |p| trc("Seitenrand", p.1));
    combo("pj_out_margins").width(FIELD_W).selected_text(name).show_ui(ui, |ui| {
        for (id, name, m) in MARGIN_PRESETS {
            let [l, t, r, b] = m.map(|v| mm_text(v.into()));
            let size = if m.iter().all(|v| *v == m[0]) { format!("{l} mm") } else { format!("{t} / {b} / {l} / {r} mm") };
            if ui.selectable_label(now == Some(id), format!("{} ({size})", trc("Seitenrand", name))).tip(tr("Oben / Unten / Links / Rechts")).clicked() {
                ps.set_margins(m);
            }
        }
    });
    ui.end_row();
    ui.label("");
    ui.vertical(|ui| {
        let mut m = ps.margins();
        for row in [[(1, "Oben"), (3, "Unten")], [(0, "Links"), (2, "Rechts")]] {
            ui.horizontal(|ui| {
                for (i, name) in row {
                    if let Some(v) = mm_field(ui, &format!("pj_out_margin{i}"), trc("Seitenrand", name), m[i], 0.0..=MARGIN_MAX) {
                        m[i] = v;
                        ps.set_margins(m);
                    }
                }
            });
        }
    });
    ui.end_row();
}

/// Einpassen oder fester Maßstab.
fn scaling(ui: &mut Ui, ps: &mut PageSetup, view: Shown) {
    ui.label(tr("Skalierung"));
    let map = matches!(view, Shown::Map | Shown::All);
    // ohne Blatt auf der Arbeitsfläche kommt die Mindmap immer ganz auf eine Seite
    let one = ps.fit_one || (view == Shown::Map && !ps.canvas && !ps.fit_width);
    let free = !one && !ps.fit_width;
    let ratio = |f: f32, name: &str| trf("Maßstab {}", &[&format!("{name} ({:.0} %)", f * 100.0)]);
    let text = match (one, ps.fit_width) {
        (true, _) => tr("Auf eine Seite einpassen").to_string(),
        (_, true) => tr("Auf Seitenbreite einpassen").to_string(),
        _ => ratio(ps.scale(), &crate::page::scale_ratio(ps.scale())),
    };
    let mut pick = None;
    field_row(ui, |ui| {
        combo("pj_out_scale").width(FIELD_W - 82.0).height(420.0).truncate().selected_text(&text).show_ui(ui, |ui| {
            if ui.selectable_label(one, tr("Auf eine Seite einpassen")).clicked() {
                (ps.fit_one, ps.fit_width) = (true, false);
            }
            if ui.selectable_label(!one && ps.fit_width, tr("Auf Seitenbreite einpassen")).clicked() {
                (ps.fit_one, ps.fit_width) = (false, true);
            }
            ui.separator();
            for (f, name) in SCALES {
                if ui.selectable_label(free && (ps.scale() - f).abs() < 0.005, ratio(f, name)).clicked() {
                    pick = Some(f * 100.0);
                }
            }
        })
        .response
        .tip(&text);
        if let Some(pct) = scale_picker(ui, "pj_print_scale", free.then_some(ps.scale_pct)) {
            pick = Some(pct);
        }
    });
    if let Some(pct) = pick {
        ps.scale_pct = pct;
        (ps.fit_one, ps.fit_width) = (false, false);
        // die Mindmap hat nur auf einem Blatt der Arbeitsfläche einen festen Maßstab
        ps.canvas |= map;
    }
    ui.end_row();
}

fn frame(ui: &mut Ui, ps: &mut PageSetup) {
    ui.label(tr("Zeichnungsrahmen"));
    combo("pj_frame_kind").width(FIELD_W).selected_text(tr(ps.frame.kind.name())).show_ui(ui, |ui| {
        for (kind, _, name) in FrameKind::ALL {
            ui.selectable_value(&mut ps.frame.kind, kind, tr(name));
        }
    });
    ui.end_row();
    if ps.frame.on() {
        ui.label("");
        field_row(ui, |ui| {
            ui.sys_checkbox(&mut ps.frame.filing, tr("Heftrand")).tip(tr("Linker Rand 20 mm zum Abheften (sonst 10 mm)"));
            let norm = gate(ps.frame.kind == FrameKind::Norm, gates::NORM_ONLY);
            ui.add_gated(norm, "Feldeinteilung", Check::new(&mut ps.frame.zones, tr("Feldeinteilung")));
        });
        ui.end_row();
    }
}

/// Schriftkopf: Vorlage, Felder, Ecke und auf welchen Blättern er steht. `now`: Stand der Map.
fn title_block(app: &mut Mindfrei, ui: &mut Ui, k: &Tok, ps: &mut PageSetup, now: &PageSetup) {
    let tb = &mut ps.title_block;
    ui.label(tr("Schriftkopf"));
    if ui.sys_checkbox(&mut tb.on, tr("Schriftkopf zeigen")).changed() && tb.on && tb.fields.is_empty() {
        tb.default_fields();
    }
    ui.end_row();
    if !tb.on {
        return;
    }
    ui.label("");
    field_row(ui, |ui| {
        let b = pane_menu(ui, tr("Vorlagen"));
        all_templates_menu(app, k, &b, now);
        if pane_button(ui, Icon::Fields, tr("Felder …")).tip(tr("Alle Felder als Tabelle bearbeiten: Bezeichnung, Inhalt, Breite, Größe, Reihenfolge")).clicked() {
            app.open_fields_dialog();
        }
    });
    ui.end_row();
    ui.label(tr("Lage"));
    field_row(ui, |ui| {
        combo("pj_tb_corner").width(108.0).selected_text(tr(Corner::ALL.iter().find(|c| c.0 == tb.corner).map_or("", |c| c.2))).show_ui(ui, |ui| {
            for (c, _, name) in Corner::ALL {
                ui.selectable_value(&mut tb.corner, c, tr(name));
            }
        });
        combo("pj_tb_pages").width(150.0).truncate().selected_text(tr(TbPages::ALL.iter().find(|p| p.0 == tb.pages).map_or("", |p| p.2))).show_ui(ui, |ui| {
            for (p, _, name) in TbPages::ALL {
                ui.selectable_value(&mut tb.pages, p, tr(name));
            }
        });
    });
    ui.end_row();
}

/// Blatt auf der Arbeitsfläche der Mindmap: zeigen, fixieren, Verhalten.
fn canvas_sheet(ui: &mut Ui, ps: &mut PageSetup) {
    ui.label(tr("Arbeitsfläche"));
    ui.sys_checkbox(&mut ps.canvas, tr("Blatt auf der Arbeitsfläche zeigen"));
    ui.end_row();
    let can = gate(ps.canvas, "Zuerst „Blatt auf der Arbeitsfläche zeigen“ einschalten").and(!ps.fit_one && !ps.fit_width, gates::FITTED);
    ui.label("");
    ui.add_gated(can.clone(), "Blatt fixieren", Check::new(&mut ps.fixed, tr("Blatt fixieren"))).tip(tr("Zweige verschieben das Blatt nicht mit"));
    ui.end_row();
    let on = can.and(ps.fixed, gates::NOT_FIXED);
    ui.label(tr("Map ragt hinaus"));
    ui.gated(on.clone(), "Map ragt hinaus", |ui| {
        combo("pj_sheet_overflow").width(FIELD_W).selected_text(tr(Overflow::ALL.iter().find(|o| o.0 == ps.overflow).map_or("", |o| o.2))).show_ui(ui, |ui| {
            for (o, _, name) in Overflow::ALL {
                ui.selectable_value(&mut ps.overflow, o, tr(name));
            }
        });
    });
    ui.end_row();
    ui.label(tr("Anderes Papier"));
    ui.gated(on, "Anderes Papier", |ui| {
        combo("pj_sheet_change").width(FIELD_W).selected_text(tr(OnChange::ALL.iter().find(|o| o.0 == ps.on_change).map_or("", |o| o.2))).show_ui(ui, |ui| {
            for (o, _, name) in OnChange::ALL {
                ui.selectable_value(&mut ps.on_change, o, tr(name));
            }
        });
    });
    ui.end_row();
}
