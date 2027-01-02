//! Kontext-Register „Tabellenlayout“: auswählen, zeichnen, Zeilen und Spalten, verbinden,
//! Größe, Ausrichtung und Daten – Gruppen in der Reihenfolge von Word.

use super::super::icons::Icon;
use super::super::ribbon::{big, big_menu, column, group, group_launch, paint_fill, small, small_menu, Tok};
use super::insert_menu::item;
use super::menu::drawn_sizes;
use super::*;
use crate::i18n::tr;
use egui::Ui;
use mindfrei_core::table::{HAlign, VAlign, HEIGHT_RANGE, WIDTH_RANGE};

fn menu(app: &mut Mindfrei, ui: &mut Ui, k: &Tok, width: f32, items: &[(Icon, &str, &str)]) {
    ui.set_min_width(width);
    for (icon, label, id) in items {
        if item(ui, k, *icon, label, app.gate(id)).clicked() {
            app.run(id);
            ui.close();
        }
    }
}

pub(in crate::app) fn tab_table_layout(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let Some((id, a)) = app.table_target() else { return };
    let Some(t) = app.table_of(id) else { return };
    let (rows, cols) = (t.rows(), t.cols());
    group(ui, k, "Tabelle", |ui| {
        column(ui, |ui| {
            table_select_button(app, ui, k);
            if small(ui, k, Icon::TableGrid, "Gitternetz", "Fehlende Rahmenlinien gestrichelt zeigen (nur am Bildschirm)", app.tbl.gridlines, true).clicked() {
                app.run("table.gridlines");
            }
            if small(ui, k, Icon::TableProps, "Eigenschaften", "Ausrichtung, Abstände, Zeilenhöhe und Spaltenbreite", false, true).clicked() {
                app.run("table.props");
            }
        });
    });
    group(ui, k, "Zeichnen", |ui| {
        column(ui, |ui| {
            if small(ui, k, Icon::TableDraw, "Stift", "Linien in die Tabelle ziehen, um Zellen zu teilen; im Leeren eine neue Tabelle aufziehen", app.tbl.tool == DrawTool::Pen, true).clicked() {
                app.run("table.draw");
            }
            if small(ui, k, Icon::Eraser, "Radierer", "Linien zwischen Zellen wegnehmen: die Zellen werden verbunden", app.tbl.tool == DrawTool::Eraser, true).clicked() {
                app.run("table.erase");
            }
        });
    });
    group(ui, k, "Zeilen und Spalten", |ui| {
        column(ui, |ui| {
            for (icon, label, tip, cmd) in [
                (Icon::RowAbove, "Darüber", "Zeilen oberhalb einfügen", "table.rowAbove"),
                (Icon::RowBelow, "Darunter", "Zeilen unterhalb einfügen", "table.rowBelow"),
                (Icon::CellsInsert, "Zellen …", "Einzelne Zellen einfügen und die übrigen verschieben", "table.insertCellsDialog"),
            ] {
                if small(ui, k, icon, label, tip, false, true).clicked() {
                    app.run(cmd);
                }
            }
        });
        column(ui, |ui| {
            for (icon, label, tip, cmd) in [(Icon::ColLeft, "Links", "Spalten nach links einfügen", "table.colLeft"), (Icon::ColRight, "Rechts", "Spalten nach rechts einfügen", "table.colRight")] {
                if small(ui, k, icon, label, tip, false, true).clicked() {
                    app.run(cmd);
                }
            }
            table_delete_button(app, ui, k);
        });
    });
    group(ui, k, "Zusammenführen", |ui| {
        column(ui, |ui| {
            if small(ui, k, Icon::CellMerge, "Zellen verbinden", "Markierte Zellen zu einer verbinden", false, app.gate("table.mergeCells")).clicked() {
                app.run("table.mergeCells");
            }
            if small(ui, k, Icon::CellSplit, "Zellen teilen", "Markierte Zellen in mehrere teilen", false, app.gate("table.splitDialog")).clicked() {
                app.run("table.splitDialog");
            }
            if small(ui, k, Icon::TableSplit, "Tabelle teilen", "Ab dieser Zeile eine eigene Tabelle in einem neuen Thema", false, app.gate("table.splitHere")).clicked() {
                app.run("table.splitHere");
            }
        });
    });
    let open = group_launch(ui, k, "Zellengröße", ("table.props", "Ausrichtung, Abstände, Zeilenhöhe und Spaltenbreite", app.gate("table.props")), |ui| {
        table_fit_button(app, ui, k);
        column(ui, |ui| {
            cell_size_fields(app, ui, k);
        });
        column(ui, |ui| {
            if small(ui, k, Icon::RowsEven, "Zeilen", "Zeilen gleichmäßig verteilen", false, app.gate("table.distributeRows")).clicked() {
                app.run("table.distributeRows");
            }
            if small(ui, k, Icon::ColsEven, "Spalten", "Spalten gleichmäßig verteilen", false, app.gate("table.distributeCols")).clicked() {
                app.run("table.distributeCols");
            }
        });
    });
    if open {
        app.run("table.props");
    }
    group(ui, k, "Ausrichtung", |ui| {
        let l = t.fmt.look(a.0, a.1, rows, cols);
        // hervorgehoben nur, was alle markierten Zellen gemeinsam haben
        let shared = app.cell_common(|l| (l.h, l.v));
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing = vec2(1.0, 0.0);
            for (y, (v, vn)) in [(VAlign::Top, "oben"), (VAlign::Middle, "mittig"), (VAlign::Bottom, "unten")].into_iter().enumerate() {
                ui.horizontal(|ui| {
                    for (x, (h, hn)) in [(HAlign::Left, "links"), (HAlign::Center, "zentriert"), (HAlign::Right, "rechts")].into_iter().enumerate() {
                        let (r, resp) = ui.allocate_exact_size(vec2(22.0, 23.0), Sense::click());
                        let on = shared == Some((h, v));
                        paint_fill(ui, r, 3.0, &resp, k, on, true);
                        icons::paint(ui.painter(), Rect::from_center_size(r.center(), vec2(17.0, 17.0)), Icon::CellAlign(x as u8, y as u8), k.text, k.accent);
                        quick::named(ui, &format!("table.align.{}.{}", v.id(), h.id()), r);
                        if resp.tip_icon(crate::i18n::trf("Text {} {}", &[&tr(vn), &tr(hn)])).clicked() {
                            app.exec_cells("table.format", json!({"align": h.id(), "valign": v.id()}));
                        }
                    }
                });
            }
        });
        if big(ui, k, Icon::TextTurn, "Text-\nrichtung", "Text in den markierten Zellen drehen", l.turn != 0, true).clicked() {
            app.run("table.turn");
        }
        if big(ui, k, Icon::CellMargins, "Zellen-\nabstände", "Abstand zwischen Rahmen und Text", t.fmt.margins.is_some(), true).clicked() {
            app.run("table.margins");
        }
    });
    group(ui, k, "Daten", |ui| {
        if big(ui, k, Icon::Sort, "Sortieren", "Zeilen nach bis zu drei Spalten sortieren", false, app.gate("table.sortDialog")).clicked() {
            app.run("table.sortDialog");
        }
        column(ui, |ui| {
            if small(ui, k, Icon::TableText, "In Text", "Tabelle in normalen Text umwandeln", false, true).clicked() {
                app.run("table.toTextDialog");
            }
            if small(ui, k, Icon::Fx, "Formel", "In der Zelle rechnen: Summe, Mittelwert, eigene Formel", t.fmt.cells.get(&(a.0, a.1)).is_some_and(|f| f.formula.is_some()), true).clicked() {
                app.run("table.formulaDialog");
            }
            if small(ui, k, Icon::Transpose, "Transponieren", "Zeilen und Spalten vertauschen", false, true).clicked() {
                app.run("table.transpose");
            }
        });
    });
}

/// Zeilenhöhe und Spaltenbreite der markierten Zellen
fn cell_size_fields(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let Some((id, a)) = app.table_target() else { return };
    let (w, h) = drawn_sizes(id).unwrap_or_default();
    // verschieden große Zeilen oder Spalten: leeres Feld wie in Word
    let shared = |l: &[f32], from: usize, to: usize| {
        let part = l.get(from..=to.min(l.len().saturating_sub(1)))?;
        let first = *part.first()?;
        Some(if part.iter().all(|v| (v - first).abs() < 0.5) { first } else { f32::NAN })
    };
    for (icon, tip, now, range, is_row) in [
        (Icon::RowsEven, "Zeilenhöhe", shared(&h, a.0, a.2), HEIGHT_RANGE, true),
        (Icon::ColsEven, "Spaltenbreite", shared(&w, a.1, a.3), WIDTH_RANGE, false),
    ] {
        if let Some(v) = size_field(ui, k, icon, tip, now, range) {
            if is_row {
                app.exec("table.height", json!({"id": id, "row": a.0, "rows": a.2 - a.0 + 1, "height": v}));
            } else {
                app.exec("table.width", json!({"id": id, "col": a.1, "cols": a.3 - a.1 + 1, "width": v}));
            }
        }
    }
}

pub(in crate::app) fn cell_size_button(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let b = small_menu(ui, k, Icon::TableProps, "Größe", "Zeilenhöhe und Spaltenbreite der markierten Zellen", false, true);
    crate::app::syslook::popup(&b).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| cell_size_fields(app, ui, k));
}

/// Zahlenfeld für Höhe bzw. Breite; gibt den Wert zurück, sobald die Eingabe fertig ist.
fn size_field(ui: &mut Ui, k: &Tok, icon: Icon, tip: &str, now: Option<f32>, range: (f32, f32)) -> Option<f32> {
    let row = ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 1.0;
        let (r, _) = ui.allocate_exact_size(vec2(15.0, 23.0), Sense::hover());
        icons::paint(ui.painter(), Rect::from_center_size(r.center(), vec2(15.0, 15.0)), icon, k.text, k.accent);
        let id = ui.scope_id().with(("pj_table_size", tip));
        let held: Option<f32> = ui.data(|d| d.get_temp(id));
        let mut v = held.or(now).unwrap_or(range.0);
        ui.spacing_mut().interact_size.y = 21.0;
        let resp = crate::app::syslook::cm_field(ui, &mut v, range.0..=range.1).tip_icon(tr(tip));
        if resp.changed() {
            ui.data_mut(|d| d.insert_temp(id, v));
        }
        // beim Ziehen und Tippen erst am Ende übernehmen: ein Schritt im Verlauf
        let busy = resp.dragged() || resp.has_focus();
        let done = held.is_some() && !busy;
        if done {
            ui.data_mut(|d| d.remove::<f32>(id));
        }
        done.then_some(v)
    });
    quick::named(ui, "menu.cellSize", row.response.rect);
    row.inner
}

pub(in crate::app) fn table_select_button(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let s = small_menu(ui, k, Icon::Selection, "Auswählen", "Zelle, Spalte, Zeile oder die ganze Tabelle auswählen", false, true);
    crate::app::syslook::popup(&s).show(|ui| {
        menu(app, ui, k, 180.0, &[(Icon::Selection, "Zelle auswählen", "table.selectCell"), (Icon::Selection, "Spalte auswählen", "table.selectCol"), (Icon::Selection, "Zeile auswählen", "table.selectRow"), (Icon::Selection, "Tabelle auswählen", "table.selectTable")])
    });
}

pub(in crate::app) fn table_delete_button(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let d = small_menu(ui, k, Icon::TableDelete, "Löschen", "Zellen, Spalten, Zeilen oder die Tabelle löschen", false, true);
    crate::app::syslook::popup(&d).show(|ui| {
        menu(app, ui, k, 180.0, &[(Icon::CellsDelete, "Zellen löschen …", "table.deleteCellsDialog"), (Icon::ColsDelete, "Spalten löschen", "table.deleteCols"), (Icon::RowsDelete, "Zeilen löschen", "table.deleteRows"), (Icon::TableDelete, "Tabelle löschen", "table.deleteTable")])
    });
}

pub(in crate::app) fn table_fit_button(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let f = big_menu(ui, k, Icon::TableFit, "Auto-\nAnpassen", "Spaltenbreiten an Inhalt oder Fenster anpassen oder festhalten", false, true);
    crate::app::syslook::popup(&f).show(|ui| {
        menu(app, ui, k, 230.0, &[(Icon::TableFit, "Inhalt automatisch anpassen", "table.fit.content"), (Icon::Fit, "Fenster automatisch anpassen", "table.fit.window"), (Icon::Lock, "Feste Spaltenbreite", "table.fit.fixed")])
    });
}
