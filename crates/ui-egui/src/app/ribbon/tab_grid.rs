//! Kontext-Register „Raster“: Vorlagen, Darstellung, Ausrichten und Standard des Rasters.

use super::*;
use crate::app::sheet_ui::office::{self, Lead};
use crate::i18n::{tr, trf};
use mindfrei_core::grid::{Anchor, GridKind, GridSetup, MAJOR_MAX, PRESETS, STEP_MM};
use serde_json::json;

/// Auswahl im Menü „Hauptlinien“ (0 = keine)
pub(in crate::app) const MAJORS: [u32; 7] = [0, 2, 4, 5, 8, 10, MAJOR_MAX];

/// Rasterarten mit Symbol, Beschriftung und Infotext
const KINDS: [(GridKind, Icon, &str, &str); 3] = [
    (GridKind::Dots, Icon::GridDots, "Punktraster", "Ein Punkt an jeder Rasterstelle"),
    (GridKind::Lines, Icon::Grid, "Linienraster", "Durchgehende Linien wie auf kariertem Papier"),
    (GridKind::Crosses, Icon::GridCrosses, "Kreuzraster", "Ein kleines Kreuz an jeder Rasterstelle"),
];

pub(super) fn tab_grid(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let g = app.s.map.style.grid_setup.clone();
    let shown = app.s.map.style.grid;

    group(ui, k, "Vorlagen", |ui| {
        let paper = app.view_theme();
        for (id, name, kind, step_mm, major) in PRESETS {
            let look = GridSetup { kind, step_mm, major, color: g.color.clone(), strength: g.strength, ..Default::default() };
            // der volle Name steht im Infotext
            let short = match id {
                "drawing" => "Zeichenraster",
                "millimeter" => "Millimeter",
                _ => name,
            };
            if preset(ui, k, &look, &paper, (tr(short), tr(name)), shown && g.is_preset(id), &format!("grid.preset.{id}")).clicked() {
                app.run(&format!("grid.preset.{id}"));
            }
        }
    });
    group(ui, k, "Darstellung", |ui| {
        column(ui, |ui| {
            for (kind, icon, name, tip) in KINDS {
                if small(ui, k, icon, name, tip, g.kind == kind, true).clicked() {
                    app.run(&format!("grid.kind.{}", kind.id()));
                }
            }
        });
        column(ui, |ui| {
            let label_w = [tr("Abstand"), tr("Deckkraft")].iter().map(|t| text_w(ui, t)).fold(44.0, f32::max) + 6.0;
            let step = Field { salt: "pj_grid_step", label: tr("Abstand"), label_w, command: "view.gridSettings", step: 0.5, suffix: " mm" };
            if let Some(v) = step.show(ui, g.step_mm, STEP_MM.0..=STEP_MM.1) {
                app.exec("grid.set", json!({"step": v}));
            }
            let strength = Field { salt: "pj_grid_strength", label: tr("Deckkraft"), label_w, command: "view.gridSettings", step: 5.0, suffix: " %" };
            if let Some(v) = strength.show(ui, g.strength as f32, 10.0..=100.0) {
                app.exec("grid.set", json!({"strength": v.round() as u32}));
            }
            grid_major_button(app, ui, k);
        });
        column(ui, |ui| {
            grid_color_button(app, ui, k);
            if check(ui, "Raster anzeigen", "Raster im Hintergrund", shown) {
                app.run("style.grid");
            }
            if check(ui, "Raster drucken", "In Druck, PDF und Bildern zeigen", g.print) {
                app.run("grid.print");
            }
        });
    });
    group(ui, k, "Ausrichten", |ui| {
        column(ui, |ui| {
            snap_check(app, ui);
            grid_anchor_button(app, ui, k);
            align_grid_button(app, ui, k);
        });
    });
    group(ui, k, "Neue Maps", |ui| {
        column(ui, |ui| {
            if small(ui, k, Icon::Save, "Als Standard", "Dieses Raster für alle neuen Maps verwenden", false, !app.grid_is_default()).clicked() {
                app.run("grid.default");
            }
            let plain = shown && g == GridSetup::default();
            if small(ui, k, Icon::Undo, "Zurücksetzen", "Raster dieser Map auf die Werte ab Werk setzen: Punkte, 10 mm, ohne Einrasten", false, !plain).clicked() {
                app.run("grid.reset");
            }
        });
    });
    group(ui, k, "Schließen", |ui| {
        if big(ui, k, Icon::Close, "Raster\nschließen", "Zurück zur Map (Esc); das Raster bleibt", false, true).clicked() {
            app.close_grid_tools();
        }
    });
}

fn text_w(ui: &Ui, t: &str) -> f32 {
    ui.painter().layout_no_wrap(t.to_string(), FontId::proportional(12.5), Color32::WHITE).size().x
}

/// Kachel mit einem Stück des Rasters auf dem Papier der Map.
fn preset(ui: &mut Ui, k: &Tok, look: &GridSetup, paper: &Theme, (short, name): (&str, &str), on: bool, command: &str) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(80.0, BIG_H), Sense::click());
    quick::named(ui, command, rect);
    paint_fill(ui, rect, 5.0, &resp, k, on, true);
    let p = ui.painter();
    if on {
        p.rect_stroke(rect, 5.0, Stroke::new(1.0, k.accent.gamma_multiply(0.6)), StrokeKind::Inside);
    }
    let sheet = Rect::from_min_size(pos2(rect.center().x - 32.0, rect.top() + 6.0), vec2(64.0, 40.0));
    p.rect_filled(sheet, 1.0, paper.background);
    // Millimeterpapier näher heran, sonst blieben nur seine Hauptlinien
    let zoom = if look.step_mm < 2.0 { 1.5 } else { 0.6 };
    draw::paint_grid(&p.with_clip_rect(sheet.intersect(ui.clip_rect())), sheet, sheet.center(), zoom, look, paper);
    p.rect_stroke(sheet, 1.0, Stroke::new(1.0, k.border), StrokeKind::Middle);
    syslook::tile_label(p, pos2(rect.center().x, rect.top() + 57.0), rect.width() - 6.0, short, 12.0, k.text);
    resp.tip(name)
}

/// Infotext des kleinen Pfeils an Ansicht › Anzeigen, der das Register öffnet
pub(super) const GRID_TIP: &str = "Alle Einstellungen des Rasters im eigenen Register: Vorlagen, Abstand, Farbe, Ausrichten und Drucken";

/// Kästchen „Am Raster ausrichten“.
fn snap_check(app: &mut Mindfrei, ui: &mut Ui) {
    if check(ui, "Am Raster ausrichten", "Frei verschobene Punkte rasten beim Ziehen am Raster ein (⌘ + Ziehen setzt es aus)", app.s.map.style.grid_setup.snap) {
        app.run("style.gridSnap");
    }
}

/// Jede wievielte Linie kräftiger ist.
pub(in crate::app) fn grid_major_button(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let cur = app.s.map.style.grid_setup.major;
    let b = small_menu(ui, k, Icon::GridMajor, "Hauptlinien", "Jede wievielte Linie des Rasters kräftiger ist", cur > 0, true);
    syslook::popup(&b).show(|ui| {
        ui.set_width(180.0);
        for n in MAJORS {
            let name = if n == 0 { tr("Keine").to_string() } else { trf("Jede {}. Linie", &[&n]) };
            if office::menu_row(ui, k, Lead::None, &name, "", cur == n, true).clicked() {
                app.run(&format!("grid.major.{n}"));
            }
        }
    });
}

/// Farbe des Rasters: passend zum Papier oder eine eigene.
pub(in crate::app) fn grid_color_button(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let color = app.s.map.style.grid_setup.color.clone();
    let b = small_menu(ui, k, Icon::PenColor, "Rasterfarbe", "Farbe der Punkte und Linien des Rasters", color.is_some(), true);
    syslook::popup(&b).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        app.color_menu(ui, ColorTarget::Exec("grid.set", "color", json!({})), color.as_deref(), MenuOpts { auto: Some("Passend zum Papier"), none: false });
    });
}

/// Welche Stelle eines Punkts am Raster liegt.
pub(in crate::app) fn grid_anchor_button(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let cur = app.s.map.style.grid_setup.anchor;
    let name = Anchor::ALL.iter().find(|a| a.0 == cur).map_or("", |a| a.2);
    let b = small_menu(ui, k, Icon::GridAnchor, name, "Welche Stelle eines Punkts am Raster liegt", false, true);
    quick::named(ui, "menu.gridAnchor", b.rect);
    syslook::popup(&b).show(|ui| {
        ui.set_width(200.0);
        for (a, id, name) in Anchor::ALL {
            if office::menu_row(ui, k, Lead::None, tr(name), "", cur == a, true).clicked() {
                app.run(&format!("grid.anchor.{id}"));
            }
        }
    });
}
