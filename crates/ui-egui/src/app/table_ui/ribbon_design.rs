//! Kontext-Register „Tabellenentwurf“: Optionen, Formatvorlagen, Schattierung und Rahmen.

use super::super::icons::Icon;
use super::super::ribbon::{big, check, column, group, paint_fill, small, Tok};
use super::insert_menu::item;
use super::*;
use crate::i18n::tr;
use egui::{RichText, Ui};
use mindfrei_core::table::{rgb, Line, FAMILIES, STYLE_COLORS};

/// Größe einer Vorlage im Menüband
const CARD: Vec2 = vec2(74.0, 58.0);

/// Farben der Farbwahl: Grundfarben (Reihe 1) mit helleren und dunkleren Stufen darunter
const BASE: [&str; 10] = ["#ffffff", "#000000", "#e7e6e6", "#44546a", "#4472c4", "#ed7d31", "#a5a5a5", "#ffc000", "#5b9bd5", "#70ad47"];
const STANDARD: [&str; 10] = ["#c00000", "#ff0000", "#ffc000", "#ffff00", "#92d050", "#00b050", "#00b0f0", "#0070c0", "#002060", "#7030a0"];

/// Farbwahl wie in Word: Designfarben mit Abstufungen, Standardfarben, automatisch bzw. ohne
/// und eine freie Farbe. `None` = nichts gewählt, `Some(None)` = automatisch bzw. keine Farbe.
pub(super) fn color_menu(ui: &mut Ui, now: Option<&str>, none: &str) -> Option<Option<String>> {
    crate::app::syslook::menu_style(ui);
    let mut out = None;
    let shade = |hex: &str, step: usize| -> String {
        let c = rgb(hex).unwrap_or([0; 3]);
        let light = c.iter().map(|v| u32::from(*v)).sum::<u32>() > 700;
        let dark = c == [0; 3];
        // helle Farben werden stufenweise dunkler, dunkle heller, die übrigen erst heller, dann dunkler
        let f = [0.0, 0.8, 0.6, 0.4, -0.25, -0.5][step];
        let f = if light { -[0.0, 0.05, 0.15, 0.25, 0.35, 0.5][step] } else if dark { [0.0, 0.5, 0.35, 0.25, 0.15, 0.05][step] } else { f };
        let m = c.map(|v| if f >= 0.0 { v as f32 + (255.0 - v as f32) * f } else { v as f32 * (1.0 + f) } as u8);
        mindfrei_core::table::hex(m)
    };
    let cell = |ui: &mut Ui, hex: &str| {
        let (r, resp) = ui.allocate_exact_size(vec2(17.0, 17.0), Sense::click());
        let on = now.is_some_and(|n| n.eq_ignore_ascii_case(hex));
        ui.painter().rect(r.shrink(1.0), 1.0, parse_hex(hex).unwrap_or(Color32::GRAY), Stroke::new(if on || resp.hovered() { 2.0 } else { 0.5 }, if on || resp.hovered() { ui.visuals().selection.stroke.color } else { Color32::from_gray(150) }), StrokeKind::Inside);
        resp.on_hover_text(hex).clicked()
    };
    ui.spacing_mut().item_spacing = vec2(2.0, 1.0);
    ui.label(RichText::new(tr("Designfarben")).size(11.5));
    for step in 0..6 {
        ui.horizontal(|ui| {
            for b in BASE {
                let c = shade(b, step);
                if cell(ui, &c) {
                    out = Some(Some(c));
                }
            }
        });
        if step == 0 {
            ui.add_space(3.0);
        }
    }
    ui.add_space(4.0);
    ui.label(RichText::new(tr("Standardfarben")).size(11.5));
    ui.horizontal(|ui| {
        for c in STANDARD {
            if cell(ui, c) {
                out = Some(Some(c.into()));
            }
        }
    });
    ui.add_space(4.0);
    ui.separator();
    if ui.button(tr(none)).clicked() {
        out = Some(None);
    }
    ui.horizontal(|ui| {
        ui.label(tr("Weitere Farben:"));
        let id = ui.scope_id().with("pj_own_color");
        let mut c = ui.data(|d| d.get_temp::<[u8; 3]>(id)).or_else(|| now.and_then(rgb)).unwrap_or([0x44, 0x72, 0xc4]);
        // erst beim Loslassen übernehmen, sonst entsteht je Zwischenfarbe ein Schritt im Verlauf
        if egui::color_picker::color_edit_button_srgb(ui, &mut c).changed() {
            ui.data_mut(|d| d.insert_temp(id, c));
        }
        if ui.button(tr("Übernehmen")).clicked() {
            out = Some(Some(mindfrei_core::table::hex(c)));
        }
    });
    out
}

/// Vorschau einer Formatvorlage mit den Optionen der Tabelle.
fn style_card(ui: &mut Ui, k: &Tok, id: &str, t: &Table, on: bool, tip: &str) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(CARD, Sense::click());
    paint_fill(ui, r, 4.0, &resp, k, on, true);
    let paper = r.shrink(4.0);
    ui.painter().rect_filled(paper, 1.0, Color32::WHITE);
    let mut s = Table::new(5, 5);
    s.cells.iter_mut().flatten().for_each(|c| *c = "–––".into());
    s.fmt.style = id.into();
    s.fmt.options = t.fmt.options;
    draw::table_thumb(ui.painter(), paper.shrink(2.0), &s);
    if on {
        ui.painter().rect_stroke(r, 4.0, Stroke::new(1.5, k.accent), StrokeKind::Inside);
    }
    resp.on_hover_text(tip)
}

fn style_tip(id: &str) -> String {
    let Some((f, n)) = id.split_once('-') else { return tr("Wie das Thema").into() };
    let fam = FAMILIES.iter().find(|x| x.0 == f).map_or(f, |x| x.1);
    let col = n.parse::<usize>().ok().and_then(|n| STYLE_COLORS.get(n)).map_or("", |c| c.0);
    format!("{} · {}", tr(fam), tr(col))
}

pub(in crate::app) fn tab_table_design(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let Some((id, a)) = app.table_target() else { return };
    let Some(t) = app.table_of(id) else { return };
    let o = t.fmt.options;
    group(ui, k, "Tabellenformatoptionen", |ui| {
        for row in [
            [("Überschrift", "Erste Zeile hervorheben", o.header, "header"), ("Ergebniszeile", "Letzte Zeile hervorheben", o.total, "total"), ("Gebänderte Zeilen", "Zeilen abwechselnd tönen", o.band_rows, "bandRows")],
            [("Erste Spalte", "Erste Spalte hervorheben", o.first_col, "firstCol"), ("Letzte Spalte", "Letzte Spalte hervorheben", o.last_col, "lastCol"), ("Gebänderte Spalten", "Spalten abwechselnd tönen", o.band_cols, "bandCols")],
        ] {
            column(ui, |ui| {
                for (label, tip, on, key) in row {
                    if check(ui, label, tip, on) {
                        app.exec("table.style", json!({"id": id, key: !on}));
                    }
                }
            });
        }
    });
    group(ui, k, "Tabellenformatvorlagen", |ui| {
        // zuerst „wie das Thema“, dann die Bauarten in der Farbe der jetzigen Vorlage
        let color = t.fmt.style.split_once('-').map_or("1", |x| x.1).to_string();
        let mut shown = vec![String::new()];
        shown.extend(["grid", "light", "head", "list"].map(|f| format!("{f}-{color}")));
        if !shown.contains(&t.fmt.style) {
            shown[4] = t.fmt.style.clone();
        }
        let mut pick = None;
        ui.vertical(|ui| {
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                for s in &shown {
                    if style_card(ui, k, s, &t, *s == t.fmt.style, &style_tip(s)).clicked() {
                        pick = Some(s.clone());
                    }
                }
            });
        });
        let more = big(ui, k, Icon::Chevron, "Weitere", "Alle Tabellenformatvorlagen", false, true);
        egui::Popup::menu(&more).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
            if let Some(s) = style_gallery(app, ui, k, id, &t) {
                pick = Some(s);
                ui.close();
            }
        });
        if let Some(s) = pick {
            app.exec("table.style", json!({"id": id, "style": if s.is_empty() { Json::Null } else { json!(s) }}));
        }
    });
    group(ui, k, "Schattierung", |ui| {
        let fill = t.fmt.fill(a.0, a.1).map(String::from);
        let b = big(ui, k, Icon::Shading, "Schattierung", "Hintergrundfarbe der markierten Zellen", fill.is_some(), true);
        egui::Popup::menu(&b).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
            if let Some(c) = color_menu(ui, fill.as_deref(), "Keine Farbe") {
                app.tbl.shade = c.clone();
                app.exec_cells("table.fill", json!({"color": c.unwrap_or_else(|| crate::theme::NO_COLOR.into())}));
                ui.close();
            }
            if ui.button(tr("Wie die Formatvorlage")).clicked() {
                app.exec_cells("table.fill", json!({"color": null}));
                ui.close();
            }
        });
    });
    group(ui, k, "Rahmen", |ui| {
        column(ui, |ui| {
            line_box(app, ui, k);
            width_box(app, ui, k);
            let c = small(ui, k, Icon::TextColor, "Stiftfarbe", "Farbe der Rahmenlinien", false, true);
            if let Some(col) = parse_hex(&app.tbl.line.color) {
                ui.painter().rect_filled(Rect::from_min_size(pos2(c.rect.left() + 5.0, c.rect.bottom() - 5.0), vec2(16.0, 3.5)), 0.0, col);
            }
            egui::Popup::menu(&c).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
                let now = app.tbl.line.color.clone();
                if let Some(c) = color_menu(ui, Some(&now), "Automatisch") {
                    app.tbl.line.color = c.unwrap_or_else(|| "#000000".into());
                    ui.close();
                }
            });
        });
        let b = big(ui, k, Icon::Borders, "Rahmen", "Rahmenlinien der markierten Zellen setzen oder entfernen", false, true);
        egui::Popup::menu(&b).show(|ui| border_menu(app, ui, k));
        let pen = app.tbl.tool == DrawTool::Pen;
        if big(ui, k, Icon::Brush, "Rahmen\nübertragen", "Mit dem Stift über Linien ziehen: sie bekommen Art, Breite und Farbe", pen, true).clicked() {
            app.run("table.draw");
        }
    });
}

fn style_gallery(app: &mut Mindfrei, ui: &mut Ui, k: &Tok, id: NodeId, t: &Table) -> Option<String> {
    let mut pick = None;
    crate::app::syslook::menu_style(ui);
    egui::ScrollArea::vertical().max_height(470.0).show(ui, |ui| {
        ui.spacing_mut().item_spacing = vec2(3.0, 3.0);
        ui.label(RichText::new(tr("Wie das Thema")).size(11.5).color(k.dim));
        if style_card(ui, k, "", t, t.fmt.style.is_empty(), tr("Wie das Thema")).clicked() {
            pick = Some(String::new());
        }
        for (f, name) in FAMILIES {
            ui.label(RichText::new(tr(name)).size(11.5).color(k.dim));
            ui.horizontal(|ui| {
                for n in 0..STYLE_COLORS.len() {
                    let s = format!("{f}-{n}");
                    if style_card(ui, k, &s, t, s == t.fmt.style, &style_tip(&s)).clicked() {
                        pick = Some(s);
                    }
                }
            });
        }
    });
    ui.separator();
    if item(ui, k, Icon::ClearFormat, "Formatierung löschen", true).clicked() {
        app.exec("table.style", json!({"id": id, "style": null, "reset": true}));
        ui.close();
    }
    pick
}

/// Linie so zeichnen, wie sie in der Tabelle aussieht.
fn line_sample(ui: &Ui, r: Rect, l: &Line, k: &Tok) {
    let l = Line { color: mindfrei_core::table::hex([k.text.r(), k.text.g(), k.text.b()]), ..l.clone() };
    draw::table_line(&mut draw::EguiPen { painter: ui.painter() }, r.left_center(), r.right_center(), &l, 1.0);
}

/// Feld mit Linienmuster, das eine Auswahl öffnet.
fn sample_box(ui: &mut Ui, k: &Tok, l: &Line, text: Option<String>, tip: &str) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(vec2(112.0, 21.0), Sense::click());
    paint_fill(ui, r, 3.0, &resp, k, false, true);
    ui.painter().rect_stroke(r, 3.0, Stroke::new(1.0, k.input_border), StrokeKind::Inside);
    let left = if let Some(t) = text {
        ui.painter().text(r.left_center() + vec2(6.0, 0.0), Align2::LEFT_CENTER, t, FontId::proportional(11.5), k.text);
        52.0
    } else {
        8.0
    };
    line_sample(ui, Rect::from_min_max(r.min + vec2(left, 0.0), r.max - vec2(18.0, 0.0)), l, k);
    icons::paint(ui.painter(), Rect::from_center_size(pos2(r.right() - 9.0, r.center().y), vec2(9.0, 9.0)), Icon::Chevron, k.dim, k.dim);
    resp.on_hover_text(tr(tip))
}

fn line_box(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let now = app.tbl.line.clone();
    let b = sample_box(ui, k, &Line { kind: now.kind, width: 1.5, color: now.color }, (now.kind == LineKind::None).then(|| tr("Kein").to_string()), "Stiftart: Muster der Rahmenlinien");
    egui::Popup::menu(&b).show(|ui| {
        crate::app::syslook::menu_style(ui);
        for kind in LineKind::ALL {
            let r = ui.add(egui::Button::new(if kind == LineKind::None { tr("Kein Rahmen") } else { "" }).min_size(vec2(130.0, 22.0)));
            line_sample(ui, r.rect.shrink2(vec2(10.0, 0.0)), &Line { kind, width: 1.5, color: String::new() }, k);
            if r.clicked() {
                app.tbl.line.kind = kind;
                ui.close();
            }
        }
    });
}

fn width_box(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let label = |w: f32| crate::i18n::trf("{} Pt.", &[&format!("{w}").replace('.', if crate::i18n::tr("0,5") == "0.5" { "." } else { "," })]);
    let now = app.tbl.line.width;
    let b = sample_box(ui, k, &Line { kind: LineKind::Solid, width: now, color: String::new() }, Some(label(now)), "Stiftstärke: Breite der Rahmenlinien");
    egui::Popup::menu(&b).show(|ui| {
        crate::app::syslook::menu_style(ui);
        for width in [0.25, 0.5, 0.75, 1.0, 1.5, 2.25, 3.0, 4.5, 6.0] {
            let r = ui.add(egui::Button::new(label(width)).min_size(vec2(140.0, 22.0)));
            line_sample(ui, Rect::from_min_max(r.rect.min + vec2(62.0, 0.0), r.rect.max - vec2(8.0, 0.0)), &Line { kind: LineKind::Solid, width, color: String::new() }, k);
            if r.clicked() {
                app.tbl.line.width = width;
                ui.close();
            }
        }
    });
}

/// Menü „Rahmen“: Reihenfolge wie in Word.
pub(super) fn border_menu(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    crate::app::syslook::menu_style(ui);
    let line = app.tbl.line.clone();
    for (i, (label, which)) in [
        ("Rahmenlinie unten", "bottom"),
        ("Rahmenlinie oben", "top"),
        ("Rahmenlinie links", "left"),
        ("Rahmenlinie rechts", "right"),
        ("Kein Rahmen", "none"),
        ("Alle Rahmenlinien", "all"),
        ("Rahmenlinien außen", "outside"),
        ("Rahmenlinien innen", "inside"),
        ("Innere horizontale Rahmenlinie", "insideH"),
        ("Innere vertikale Rahmenlinie", "insideV"),
    ]
    .into_iter()
    .enumerate()
    {
        if i == 4 || i == 8 {
            ui.separator();
        }
        let r = ui.add(egui::Button::new(format!("       {}", tr(label))).min_size(vec2(230.0, 0.0)));
        border_icon(ui, Rect::from_center_size(pos2(r.rect.left() + 16.0, r.rect.center().y), vec2(14.0, 14.0)), which, k);
        if r.clicked() {
            app.exec_cells("table.border", json!({"which": which, "line": line.kind.id(), "width": line.width, "color": line.color}));
            ui.close();
        }
    }
    ui.separator();
    if item(ui, k, Icon::ClearFormat, "Wie die Formatvorlage", true).clicked() {
        app.exec_cells("table.border", json!({"which": "all", "line": null}));
        ui.close();
    }
    if item(ui, k, Icon::Edit, "Tabelle zeichnen", true).clicked() {
        app.run("table.draw");
        ui.close();
    }
    if item(ui, k, Icon::Grid, "Gitternetzlinien anzeigen", true).clicked() {
        app.run("table.gridlines");
        ui.close();
    }
}

/// Kästchen mit den Linien, die der Eintrag setzt.
fn border_icon(ui: &Ui, r: Rect, which: &str, k: &Tok) {
    let c = r.center();
    let all = which == "all";
    for (a, b, on) in [
        (r.left_top(), r.right_top(), all || matches!(which, "top" | "outside")),
        (r.left_bottom(), r.right_bottom(), all || matches!(which, "bottom" | "outside")),
        (r.left_top(), r.left_bottom(), all || matches!(which, "left" | "outside")),
        (r.right_top(), r.right_bottom(), all || matches!(which, "right" | "outside")),
        (pos2(r.left(), c.y), pos2(r.right(), c.y), all || matches!(which, "inside" | "insideH")),
        (pos2(c.x, r.top()), pos2(c.x, r.bottom()), all || matches!(which, "inside" | "insideV")),
    ] {
        if on {
            ui.painter().line_segment([a, b], Stroke::new(1.6, k.text));
        } else {
            ui.painter().add(egui::Shape::dashed_line(&[a, b], Stroke::new(0.8, k.dim.gamma_multiply(0.7)), 1.5, 2.0));
        }
    }
}
