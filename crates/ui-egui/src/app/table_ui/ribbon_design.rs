//! Kontext-Register „Tabellenentwurf“: Optionen, Formatvorlagen, Schattierung und Rahmen.

use super::super::colors_ui::{ColorTarget, MenuOpts};
use super::super::icons::Icon;
use super::super::ribbon::{big, big_menu, check, column, group, icons_only, paint_fill, small_menu, Tok};
use super::insert_menu::item;
use super::*;
use crate::i18n::tr;
use egui::{RichText, Ui};
use mindfrei_core::table::{Edge, Line, Merge, FAMILIES, STYLE_COLORS};

/// Größe einer Vorlage im Menüband
const CARD: Vec2 = vec2(74.0, 58.0);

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
    resp.tip_icon(tip)
}

fn style_tip(id: &str) -> String {
    let Some((f, n)) = id.split_once('-') else { return tr("Wie das Thema").into() };
    let fam = FAMILIES.iter().find(|x| x.0 == f).map_or(f, |x| x.1);
    let col = n.parse::<usize>().ok().and_then(|n| STYLE_COLORS.get(n)).map_or("", |c| c.0);
    format!("{} · {}", tr(fam), tr(col))
}

pub(in crate::app) fn tab_table_design(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let Some((id, _)) = app.table_target() else { return };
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
        if icons_only(ui) {
            shown.clear();
        }
        ui.vertical(|ui| {
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                for s in &shown {
                    let r = style_card(ui, k, s, &t, *s == t.fmt.style, &style_tip(s));
                    quick::named(ui, "menu.tableStyles", r.rect);
                    if r.clicked() {
                        pick = Some(s.clone());
                    }
                }
            });
        });
        table_styles_button(app, ui, k);
        if let Some(s) = pick {
            app.exec("table.style", json!({"id": id, "style": if s.is_empty() { Json::Null } else { json!(s) }}));
        }
    });
    group(ui, k, "Schattierung", |ui| {
        shading_button(app, ui, k);
    });
    group(ui, k, "Rahmen", |ui| {
        column(ui, |ui| {
            line_box(app, ui, k);
            width_box(app, ui, k);
            pen_color_button(app, ui, k);
        });
        borders_button(app, ui, k);
        let pen = app.tbl.tool == DrawTool::Pen;
        if big(ui, k, Icon::BorderBrush, "Rahmen\nübertragen", "Mit dem Stift über Linien ziehen: sie bekommen Art, Breite und Farbe", pen, true).clicked() {
            app.run("table.draw");
        }
    });
}

fn style_gallery(app: &mut Mindfrei, ui: &mut Ui, k: &Tok, id: NodeId, t: &Table) -> Option<String> {
    let mut pick = None;
    egui::ScrollArea::vertical().max_height(462.0).follow(ui, |ui| {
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
    if let Some(r) = quick::solo(ui, k, tip, false, &Gate::OPEN) {
        return r;
    }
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
    crate::app::syslook::chevron(ui.painter(), pos2(r.right() - 9.0, r.center().y), k.text);
    resp.tip_icon(tr(tip))
}

pub(in crate::app) fn line_box(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let now = app.tbl.line.clone();
    let b = sample_box(ui, k, &Line { kind: now.kind, width: 1.5, color: now.color }, (now.kind == LineKind::None).then(|| tr("Kein").to_string()), "Stiftart: Muster der Rahmenlinien");
    quick::named(ui, "menu.penLine", b.rect);
    crate::app::syslook::popup(&b).show(|ui| {
        for kind in LineKind::ALL {
            let (text, tip) = match kind {
                LineKind::None => ("Kein Rahmen", ""),
                LineKind::Solid => ("", "Durchgezogen"),
                LineKind::Dashed => ("", "Gestrichelt"),
                LineKind::Dotted => ("", "Gepunktet"),
                LineKind::Double => ("", "Doppelt"),
            };
            let r = ui.add(egui::Button::new(tr(text)).min_size(vec2(130.0, 22.0))).tip_icon(tr(tip));
            line_sample(ui, r.rect.shrink2(vec2(10.0, 0.0)), &Line { kind, width: 1.5, color: String::new() }, k);
            if r.clicked() {
                app.tbl.line.kind = kind;
                ui.close();
            }
        }
    });
}

pub(in crate::app) fn width_box(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let label = |w: f32| crate::i18n::trf("{} Pt.", &[&format!("{w}").replace('.', if crate::i18n::tr("0,5") == "0.5" { "." } else { "," })]);
    let now = app.tbl.line.width;
    let b = sample_box(ui, k, &Line { kind: LineKind::Solid, width: now, color: String::new() }, Some(label(now)), "Stiftstärke: Breite der Rahmenlinien");
    quick::named(ui, "menu.penWidth", b.rect);
    crate::app::syslook::popup(&b).show(|ui| {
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

impl Mindfrei {
    fn shown_edges(&self, which: &str) -> Vec<Edge> {
        let Some((id, a)) = self.table_target() else { return Vec::new() };
        let area = Merge { row: a.0, col: a.1, rows: a.2 - a.0 + 1, cols: a.3 - a.1 + 1 };
        self.table_of(id).map(|t| t.edges(area, which)).unwrap_or_default()
    }

    /// Sind die Linien `which` der markierten Zellen zu sehen („none“: keine einzige)?
    pub(in crate::app) fn border_on(&self, which: &str) -> bool {
        let all = self.shown_edges(which);
        !all.is_empty() && all.iter().all(|e| (*e == Edge::None) == (which == "none"))
    }

    /// Rahmenlinien mit dem gewählten Stift setzen. Sehen sie schon so aus, nimmt derselbe Befehl sie
    /// wie in Word wieder weg.
    pub(in crate::app) fn set_border(&mut self, name: &str, which: &str) {
        let pen = self.tbl.line.clone();
        let same = Edge::Line(Line::new(pen.kind, pen.width, &pen.color));
        let edges = self.shown_edges(which);
        let off = which != "none" && !edges.is_empty() && edges.iter().all(|e| *e == same);
        let line = if off { "none" } else { pen.kind.id() };
        self.cells_or(name, "table.border", json!({"which": which, "line": line, "width": pen.width, "color": pen.color}), "Die Zellen haben schon diese Linien");
    }
}

/// Menü „Rahmen“: Reihenfolge wie in Word, hervorgehoben ist, was die markierten Zellen haben.
pub(super) fn border_menu(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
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
        let id = format!("table.border.{which}");
        let r = ui.add_gated(app.gate(&id), label, egui::Button::selectable(app.border_on(which), format!("       {}", tr(label))).min_size(vec2(230.0, 0.0)));
        border_icon(ui.painter(), Rect::from_center_size(pos2(r.rect.left() + 16.0, r.rect.center().y), vec2(14.0, 14.0)), which, k.text);
        if r.clicked() {
            app.run(&id);
            ui.close();
        }
    }
    ui.separator();
    if item(ui, k, Icon::ClearFormat, "Wie die Formatvorlage", true).clicked() {
        let before = app.s.revision();
        if app.exec_cells("table.border", json!({"which": "all", "line": null})).is_some() && app.s.revision() == before {
            app.no_change(Some("Wie die Formatvorlage"), "Die Linien sind schon wie in der Formatvorlage");
        }
        ui.close();
    }
    if item(ui, k, Icon::TableDraw, "Tabelle zeichnen", true).clicked() {
        app.run("table.draw");
        ui.close();
    }
    if crate::app::syslook::icon_choice(ui, Icon::TableGrid, "Gitternetzlinien anzeigen", app.tbl.gridlines, true).clicked() {
        app.run("table.gridlines");
        ui.close();
    }
}

/// Kästchen mit den Linien, die der Eintrag setzt.
pub(in crate::app) fn border_icon(p: &egui::Painter, r: Rect, which: &str, ink: Color32) {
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
            p.line_segment([a, b], Stroke::new(1.6, ink));
        } else {
            p.add(egui::Shape::dashed_line(&[a, b], Stroke::new(0.8, ink.gamma_multiply(0.5)), 1.5, 2.0));
        }
    }
}

pub(in crate::app) fn shading_button(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let Some((id, a)) = app.table_target() else { return };
    let Some(t) = app.table_of(id) else { return };
    let fill = t.fmt.fill(a.0, a.1).map(String::from);
    let b = big_menu(ui, k, Icon::Shading, "Schattierung", "Hintergrundfarbe der markierten Zellen", fill.is_some(), true);
    crate::app::syslook::popup(&b).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        app.color_menu(ui, ColorTarget::Cells, fill.as_deref(), MenuOpts { auto: Some("Wie die Formatvorlage"), none: true, ..Default::default() });
    });
}

pub(in crate::app) fn pen_color_button(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let c = small_menu(ui, k, Icon::PenColor, "Stiftfarbe", "Farbe der Rahmenlinien", false, true);
    if let Some(col) = parse_hex(&app.tbl.line.color) {
        ui.painter().rect_filled(Rect::from_min_size(pos2(c.rect.left() + 5.0, c.rect.bottom() - 5.0), vec2(16.0, 3.5)), 0.0, col);
    }
    crate::app::syslook::popup(&c).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        let now = app.tbl.line.color.clone();
        app.color_menu(ui, ColorTarget::Pen, Some(&now), MenuOpts { auto: Some("Automatisch"), none: false, ..Default::default() });
    });
}

pub(in crate::app) fn borders_button(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let b = big_menu(ui, k, Icon::Borders, "Rahmen", "Rahmenlinien der markierten Zellen setzen oder entfernen", false, true);
    crate::app::syslook::popup(&b).show(|ui| border_menu(app, ui, k));
}

pub(in crate::app) fn table_styles_button(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let Some((id, _)) = app.table_target() else { return };
    let Some(t) = app.table_of(id) else { return };
    let label = if icons_only(ui) { "Formatvorlagen" } else { "Weitere" };
    let more = big_menu(ui, k, Icon::Table, label, "Alle Tabellenformatvorlagen", false, true);
    crate::app::syslook::popup(&more).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        if let Some(s) = style_gallery(app, ui, k, id, &t) {
            app.exec("table.style", json!({"id": id, "style": if s.is_empty() { Json::Null } else { json!(s) }}));
            ui.close();
        }
    });
}
